pub mod backends;
pub mod frontends;
pub mod ir;
pub mod passes;
pub mod pipeline;
pub mod run;
pub mod toolchain;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use eleganchart_core::{
    builtin_profile, parse_theme_profile_json, resolve_render_options, ProfileSpec, RenderOptions,
};

use self::ir::short_name;
use self::pipeline::compile_lean;
use self::run::extract_facts;

#[derive(Debug, Clone, Default)]
pub struct LeanCommandArgs {
    pub file: String,
    pub theorem: String,
    pub tactics: bool,
    pub preset: Option<String>,
    pub layout: Option<String>,
    pub edge_style: Option<String>,
    pub density: Option<String>,
    pub theme: Option<String>,
    pub profile: Option<String>,
    pub out: Option<String>,
}

fn sanitize_dir_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_underscore = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
            out.push(ch);
            prev_underscore = false;
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }
    if out.is_empty() {
        "_".to_string()
    } else {
        out
    }
}

fn resolve_cli_profile(spec: Option<&str>) -> Result<Option<ProfileSpec>, String> {
    let Some(raw) = spec else {
        return Ok(None);
    };
    let key = raw.trim();
    if key.is_empty() || key == "default" || builtin_profile(key).is_some() {
        return Ok(Some(ProfileSpec::Name(key.to_string())));
    }
    let looks_like_path = key.ends_with(".json") || key.contains('/') || key.contains('\\');
    let p = Path::new(key);
    if !looks_like_path || !p.exists() {
        return Ok(Some(ProfileSpec::Name(key.to_string())));
    }
    let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let abs_str = abs.to_string_lossy();
    let content =
        fs::read_to_string(&abs).map_err(|e| format!("Failed reading profile \"{abs_str}\": {e}"))?;
    let parsed = parse_theme_profile_json(&content, &abs_str)?;
    Ok(Some(ProfileSpec::Profile(parsed)))
}

fn validate_empty_or_new_dir(out_dir: &Path) -> Result<(), String> {
    let display = out_dir.display();
    match fs::read_dir(out_dir) {
        Ok(rd) => {
            let mut entries: Vec<String> = Vec::new();
            for entry in rd {
                let entry = entry.map_err(|e| {
                    format!(
                        "{display} cannot be the output folder. {e}. Pass --out with a new folder."
                    )
                })?;
                entries.push(entry.file_name().to_string_lossy().into_owned());
            }
            if !entries.is_empty() {
                entries.sort();
                return Err(format!(
                    "{display} is not empty. It has {}. The command writes only to a new or empty folder. Pass --out with a new folder.",
                    entries[0]
                ));
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if fs::symlink_metadata(out_dir).is_ok() {
                return Err(format!(
                    "{display} cannot be the output folder. It is a broken link. Pass --out with a new folder."
                ));
            }
            Ok(())
        }
        Err(e) => Err(format!(
            "{display} cannot be the output folder. {e}. Pass --out with a new folder."
        )),
    }
}

pub fn run_lean_command(args: &LeanCommandArgs) -> Result<i32, String> {
    if args.file.trim().is_empty() {
        return Err("Give FILE.lean and THEOREM.".to_string());
    }
    if args.theorem.trim().is_empty() {
        return Err("Give FILE.lean and THEOREM.".to_string());
    }

    let render_options = RenderOptions {
        theme: args.theme.clone(),
        profile: resolve_cli_profile(args.profile.as_deref())?,
        density: args.density.clone(),
        layout: args.layout.clone(),
        edge_style: args.edge_style.clone(),
        motion: None,
        target: None,
        preset: args.preset.clone(),
    };
    let _ = resolve_render_options(Some(&render_options))?;

    let replay_active = env::var("STATECHART_LEAN_REPLAY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    if !replay_active && !Path::new(&args.file).exists() {
        return Err(format!("Cannot find Lean file {}.", args.file));
    }

    let out_dir = match &args.out {
        Some(o) => PathBuf::from(o),
        None => {
            let parent = Path::new(&args.file)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            parent.join(format!(
                "{}-proof",
                sanitize_dir_name(short_name(&args.theorem))
            ))
        }
    };

    validate_empty_or_new_dir(&out_dir)?;

    let facts = extract_facts(&args.file, &args.theorem)?;
    let compiled = compile_lean(&facts, None, args.tactics, Some(&render_options))?;

    validate_empty_or_new_dir(&out_dir)?;
    fs::create_dir_all(&out_dir)
        .map_err(|e| format!("Cannot create output folder {}: {e}", out_dir.display()))?;

    for (name, content) in &compiled.files {
        let dest = out_dir.join(name);
        fs::write(&dest, format!("{content}\n"))
            .map_err(|e| format!("Failed writing {}: {e}", dest.display()))?;
    }

    println!("{}\n\nWrote {}", compiled.report, out_dir.display());
    Ok(compiled.exit)
}

#[cfg(test)]
mod tests {
    use super::backends::mermaid::encode_text;
    use super::frontends::parse_facts;
    use super::ir::{clip_line, is_synthetic_native_ax, LINE_WIDTH};
    use super::pipeline::compile_lean;
    use super::toolchain::{
        assert_supported_lean, parse_lean_toolchain, parse_lean_version_output,
    };
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
    }

    fn test_scratch_dir(name: &str) -> PathBuf {
        let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = repo_root()
            .join("target/lean_test_tmp")
            .join(format!("{name}-{}-{seq}", std::process::id()));
        if dir.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn assert_complete_svg(svg: &str, name: &str) {
        assert!(
            svg.contains("<svg") && svg.contains("</svg>"),
            "{name} is not a complete <svg>...</svg> document"
        );
        assert!(
            !svg.contains("NaN") && !svg.contains("Infinity"),
            "{name} contains NaN or Infinity"
        );
    }

    #[test]
    fn lean_proof_demo_live_blueprint_dark() {
        let root = repo_root();
        let lean_file = root.join("examples/formal/lean-demo/Proof.lean");
        let scratch = test_scratch_dir("proof_demo");
        let out_dir = scratch.join("proof-out");

        let args = LeanCommandArgs {
            file: lean_file.to_string_lossy().into_owned(),
            theorem: "EleganchartDemo.add_zero_roundtrip".to_string(),
            tactics: false,
            profile: Some("blueprint".to_string()),
            theme: Some("dark".to_string()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..LeanCommandArgs::default()
        };

        let code = run_lean_command(&args).expect("Proof.lean run_lean_command failed");
        assert_eq!(code, 0);

        let lemmas_svg = fs::read_to_string(out_dir.join("lemmas.svg")).unwrap();
        let proof_svg = fs::read_to_string(out_dir.join("proof.svg")).unwrap();
        let proof_html = fs::read_to_string(out_dir.join("proof.html")).unwrap();
        let lemmas_html = fs::read_to_string(out_dir.join("lemmas.html")).unwrap();
        let proof_mmd = fs::read_to_string(out_dir.join("proof.mmd")).unwrap();
        let lemmas_mmd = fs::read_to_string(out_dir.join("lemmas.mmd")).unwrap();
        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();
        let facts_json = fs::read_to_string(out_dir.join("facts.json")).unwrap();

        assert_complete_svg(&lemmas_svg, "lemmas.svg");
        assert_complete_svg(&proof_svg, "proof.svg");

        assert!(lemmas_svg.contains("data-theme=\"dark\""));
        assert!(lemmas_svg.contains("--sc-paper: #081426;"));
        assert!(proof_svg.contains("data-theme=\"dark\""));
        assert!(proof_html.contains("data-theme=\"dark\""));
        assert!(proof_html.contains("<!doctype html>"));
        assert!(lemmas_html.contains("<!doctype html>"));
        assert!(proof_mmd.contains("flowchart TD"));
        assert!(lemmas_mmd.contains("flowchart TD"));
        assert!(report_md.contains("Clean. Closed proof"));
        assert!(report_md.contains("Lemmas: 3 drawn of 3"));
        assert!(parse_facts(&facts_json).is_ok());

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn lean_complex_proof_demo_live_tactics_blueprint_dark() {
        let root = repo_root();
        let lean_file = root.join("examples/formal/lean-demo/ComplexProof.lean");
        let scratch = test_scratch_dir("complex_proof");
        let out_dir = scratch.join("proof-out");

        let args = LeanCommandArgs {
            file: lean_file.to_string_lossy().into_owned(),
            theorem: "EleganchartComplex.list_rev_roundtrip".to_string(),
            tactics: true,
            profile: Some("blueprint".to_string()),
            theme: Some("dark".to_string()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..LeanCommandArgs::default()
        };

        let code = run_lean_command(&args).expect("ComplexProof.lean run_lean_command failed");
        assert_eq!(code, 0);

        let lemmas_svg = fs::read_to_string(out_dir.join("lemmas.svg")).unwrap();
        let proof_svg = fs::read_to_string(out_dir.join("proof.svg")).unwrap();
        let proof_html = fs::read_to_string(out_dir.join("proof.html")).unwrap();
        let proof_mmd = fs::read_to_string(out_dir.join("proof.mmd")).unwrap();
        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();

        assert_complete_svg(&lemmas_svg, "lemmas.svg");
        assert_complete_svg(&proof_svg, "proof.svg");

        assert!(lemmas_svg.contains("data-theme=\"dark\""));
        assert!(proof_svg.contains("data-theme=\"dark\""));
        assert!(proof_html.contains("data-theme=\"dark\""));
        assert!(proof_mmd.contains("flowchart TD"));
        assert!(proof_mmd.contains("induction xs with"));
        assert!(report_md.contains("Lemmas: 7 drawn of 7"));
        assert!(report_md.contains("Proof blocks: 7 drawn of 7"));

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn lean_sorry_and_custom_axiom_return_exit_one() {
        let scratch = test_scratch_dir("findings");
        let sorry_file = scratch.join("SorryDemo.lean");
        fs::write(
            &sorry_file,
            "namespace SorryDemo\ntheorem open_gap (n : Nat) : n = n := by\n  sorry\nend SorryDemo\n",
        )
        .unwrap();

        let sorry_out = scratch.join("sorry-out");
        let sorry_code = run_lean_command(&LeanCommandArgs {
            file: sorry_file.to_string_lossy().into_owned(),
            theorem: "SorryDemo.open_gap".to_string(),
            out: Some(sorry_out.to_string_lossy().into_owned()),
            ..LeanCommandArgs::default()
        })
        .expect("SorryDemo should return Ok(1)");
        assert_eq!(sorry_code, 1);
        let sorry_report = fs::read_to_string(sorry_out.join("report.md")).unwrap();
        assert!(sorry_report.contains("Audit findings:"));
        assert!(sorry_report.contains("sorryAx"));
        assert_complete_svg(
            &fs::read_to_string(sorry_out.join("proof.svg")).unwrap(),
            "sorry proof.svg",
        );

        let ax_file = scratch.join("AxiomDemo.lean");
        fs::write(
            &ax_file,
            "namespace AxiomDemo\naxiom magic : 1 = 2\ntheorem uses_magic : 1 = 2 := by\n  exact magic\nend AxiomDemo\n",
        )
        .unwrap();

        let ax_out = scratch.join("axiom-out");
        let ax_code = run_lean_command(&LeanCommandArgs {
            file: ax_file.to_string_lossy().into_owned(),
            theorem: "AxiomDemo.uses_magic".to_string(),
            out: Some(ax_out.to_string_lossy().into_owned()),
            ..LeanCommandArgs::default()
        })
        .expect("AxiomDemo should return Ok(1)");
        assert_eq!(ax_code, 1);
        let ax_report = fs::read_to_string(ax_out.join("report.md")).unwrap();
        assert!(ax_report.contains("AxiomDemo.magic"));
        assert!(ax_report.contains("custom axiom"));

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn lean_default_out_dir_and_validation_errors() {
        let scratch = test_scratch_dir("validation");
        let lean_file = scratch.join("DefaultOut.lean");
        fs::write(
            &lean_file,
            "namespace DefOut\ntheorem triv : True := by trivial\nend DefOut\n",
        )
        .unwrap();

        // Default --out should place <short-theorem>-proof beside FILE.lean
        let code = run_lean_command(&LeanCommandArgs {
            file: lean_file.to_string_lossy().into_owned(),
            theorem: "DefOut.triv".to_string(),
            layout: Some("bands".to_string()),
            edge_style: Some("sharp".to_string()),
            density: Some("compact".to_string()),
            ..LeanCommandArgs::default()
        })
        .expect("DefaultOut should succeed");
        assert_eq!(code, 0);
        let default_out = scratch.join("triv-proof");
        assert!(default_out.join("proof.svg").exists());
        assert!(default_out.join("lemmas.svg").exists());
        assert!(default_out.join("proof.html").exists());
        assert!(default_out.join("proof.mmd").exists());
        assert!(default_out.join("report.md").exists());

        // Re-running into non-empty default_out must fail
        let non_empty_err = run_lean_command(&LeanCommandArgs {
            file: lean_file.to_string_lossy().into_owned(),
            theorem: "DefOut.triv".to_string(),
            out: Some(default_out.to_string_lossy().into_owned()),
            ..LeanCommandArgs::default()
        })
        .unwrap_err();
        assert!(non_empty_err.contains("is not empty"));

        // Missing file must fail
        let missing_err = run_lean_command(&LeanCommandArgs {
            file: scratch.join("DoesNotExist.lean").to_string_lossy().into_owned(),
            theorem: "Foo.bar".to_string(),
            out: Some(scratch.join("unused").to_string_lossy().into_owned()),
            ..LeanCommandArgs::default()
        })
        .unwrap_err();
        assert!(missing_err.contains("Cannot find Lean file"));

        // Invalid theme must fail
        let bad_theme_err = run_lean_command(&LeanCommandArgs {
            file: lean_file.to_string_lossy().into_owned(),
            theorem: "DefOut.triv".to_string(),
            theme: Some("neon".to_string()),
            out: Some(scratch.join("unused2").to_string_lossy().into_owned()),
            ..LeanCommandArgs::default()
        })
        .unwrap_err();
        assert!(bad_theme_err.contains("Unsupported --theme"));

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn lean_ir_toolchain_and_mermaid_unit_checks() {
        assert_eq!(
            parse_lean_toolchain("leanprover/lean4:v4.34.1\n").unwrap(),
            "v4.34.1"
        );
        assert_eq!(parse_lean_toolchain("4.34.1").unwrap(), "v4.34.1");
        assert!(assert_supported_lean("v4.34.1").is_ok());
        assert!(assert_supported_lean("v4.12.0").is_err());
        assert_eq!(
            parse_lean_version_output("Lean (version 4.34.1, arm64-apple-darwin24.6.0, Release)"),
            Some("v4.34.1".to_string())
        );

        assert!(is_synthetic_native_ax("Foo._native.decide_1.ax"));
        assert!(is_synthetic_native_ax("_native.bar.ax_2"));
        assert!(!is_synthetic_native_ax("Foo.native.bar.ax"));

        assert_eq!(clip_line("hello   world", LINE_WIDTH), "hello world");
        assert_eq!(encode_text("direction LR"), "direction#32;LR");
        assert_eq!(encode_text("C4Container"), "C#52;Container");
        assert_eq!(encode_text("a -- b"), "a #45;- b");

        // Compile pipeline directly from minimal synthetic JSON facts
        let raw_facts = serde_json::json!({
            "format": 1,
            "lean": "v4.34.1",
            "file": "Synth.lean",
            "module": "Synth",
            "package": null,
            "target": "Synth.t",
            "targetSpan": { "line": 1, "column": 0, "endLine": 2, "endColumn": 10 },
            "axioms": [],
            "decls": [{
                "name": "Synth.t",
                "userName": "Synth.t",
                "kind": "theorem",
                "visible": true,
                "isUserDef": false,
                "module": "Synth",
                "line": 1,
                "doc": null,
                "statement": "True",
                "group": ["Synth.t"],
                "uses": [],
                "sorries": []
            }],
            "outside": [],
            "script": null,
            "messages": []
        });
        let facts = parse_facts(&raw_facts.to_string()).unwrap();
        let compiled = compile_lean(&facts, None, false, None).unwrap();
        assert_eq!(compiled.exit, 0);
        assert!(compiled.files.contains_key("lemmas.svg"));
        assert!(compiled.files.contains_key("lemmas.html"));
        assert!(compiled.files.contains_key("lemmas.mmd"));
        assert!(compiled.files.contains_key("report.md"));
        assert!(!compiled.files.contains_key("proof.svg"));
    }
}
