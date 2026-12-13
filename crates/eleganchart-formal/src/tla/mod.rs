pub mod backends;
pub mod frontends;
pub mod ir;
pub mod passes;
pub mod run;
pub mod view;

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use eleganchart_core::{
    builtin_profile, parse_theme_profile_json, resolve_render_options, ProfileSpec, RenderOptions,
};

use crate::tla::backends::html::{render_tla_html, render_tla_svg};
use crate::tla::backends::mermaid::mermaid_lines;
use crate::tla::backends::plain_text::plain_text;
use crate::tla::backends::report::report;
use crate::tla::ir::{Bug, Chart, CheckResult, Outcome, RuleKind, Story};
use crate::tla::passes::label::{as_parents, ask, label_graph, stories_of};
use crate::tla::passes::lift::lift;
use crate::tla::passes::loop_check::loop_check;
use crate::tla::passes::reach::{bugs, draw_order, walk};
use crate::tla::passes::region_check::regions_lie;
use crate::tla::passes::regions::draw_regions;
use crate::tla::view::{load_view_for_spec, LoadedView};

#[derive(Debug, Clone, Default)]
pub struct TlaCommandArgs {
    pub spec: String,
    pub config: Option<String>,
    pub view: Option<String>,
    pub preset: Option<String>,
    pub layout: Option<String>,
    pub edge_style: Option<String>,
    pub density: Option<String>,
    pub theme: Option<String>,
    pub profile: Option<String>,
    pub out: Option<String>,
}

struct StageGuard {
    dir: PathBuf,
}

impl Drop for StageGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn resolve_profile(spec: Option<&str>) -> Result<Option<ProfileSpec>, String> {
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
    let content = fs::read_to_string(&abs)
        .map_err(|e| format!("Failed reading profile \"{abs_str}\": {e}"))?;
    let parsed = parse_theme_profile_json(&content, &abs_str)?;
    Ok(Some(ProfileSpec::Profile(parsed)))
}

fn default_config_path(spec_file: &str) -> String {
    if let Some(stem) = spec_file.strip_suffix(".tla") {
        format!("{stem}.cfg")
    } else {
        format!("{spec_file}.cfg")
    }
}

fn default_out_path(spec_file: &str) -> String {
    if let Some(stem) = spec_file.strip_suffix(".tla") {
        format!("{stem}-chart")
    } else {
        format!("{spec_file}-chart")
    }
}

fn prepare_destination(out: &str) -> Result<PathBuf, String> {
    match fs::symlink_metadata(out) {
        Ok(meta) => {
            if !meta.is_dir() {
                return Err(format!(
                    "{out} cannot be the output folder. It is not a directory. Pass --out with a new folder."
                ));
            }
            let mut entries = Vec::new();
            let rd = fs::read_dir(out).map_err(|e| {
                format!("{out} cannot be the output folder. {e}. Pass --out with a new folder.")
            })?;
            for entry in rd {
                let entry = entry.map_err(|e| {
                    format!("{out} cannot be the output folder. {e}. Pass --out with a new folder.")
                })?;
                entries.push(entry.file_name().to_string_lossy().into_owned());
            }
            entries.sort();
            if let Some(first) = entries.first() {
                return Err(format!(
                    "{out} is not empty. It has {first}. The command writes only to a new or empty folder. Pass --out with a new folder."
                ));
            }
            Ok(fs::canonicalize(out).unwrap_or_else(|_| PathBuf::from(out)))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let p = Path::new(out);
            if p.is_absolute() {
                Ok(p.to_path_buf())
            } else {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                Ok(cwd.join(p))
            }
        }
        Err(e) => Err(format!(
            "{out} cannot be the output folder. {e}. Pass --out with a new folder."
        )),
    }
}

fn create_staging_dir(dest: &Path) -> Result<StageGuard, String> {
    let mut base = dest.parent().unwrap_or_else(|| Path::new("."));
    while !base.exists() {
        base = match base.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
    }
    let name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("chart");
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let pid = std::process::id();
    for attempt in 0..32u32 {
        let dir = base.join(format!(".{name}.eleganchart-{pid}-{nanos}-{attempt}"));
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(StageGuard { dir }),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(format!(
                    "Failed creating staging folder {}: {e}",
                    dir.display()
                ))
            }
        }
    }
    Err("Failed creating unique staging folder.".to_string())
}

fn project(
    graph: &ir::Graph,
    walked: &ir::Walk,
    view: &LoadedView,
    found: &[Bug],
) -> Result<(Chart, Vec<Story>), String> {
    let (order, rank) = draw_order(walked);
    let (answers, colors, title) = ask(graph, walked, view)?;

    let first_labels = label_graph(graph, walked, &answers, &rank, found)?;
    let first_chart = draw_regions(
        walked,
        &first_labels,
        &order,
        found,
        title.clone(),
        colors.clone(),
    )?;
    let lie = regions_lie(&first_chart.regions, &first_labels, walked, &order)?;

    let (labels, mut chart, stories) = if let Some(ref lie_msg) = lie {
        let stories = stories_of(graph, found, walked, &first_labels)?;
        let parent_answers = as_parents(&answers);
        let parent_labels = label_graph(graph, walked, &parent_answers, &rank, found)?;
        let mut parent_chart =
            draw_regions(walked, &parent_labels, &order, found, title, colors)?;
        parent_chart.lie = Some(lie_msg.clone());
        (parent_labels, parent_chart, stories)
    } else {
        let stories = stories_of(graph, found, walked, &first_labels)?;
        (first_labels, first_chart, stories)
    };

    loop_check(&chart, &labels, walked, found)?;
    chart = lift(chart)?;
    Ok((chart, stories))
}

struct CompiledOutput {
    report_text: String,
    files: Vec<(String, String)>,
    exit: i32,
}

fn compile(
    result: &CheckResult,
    view: &LoadedView,
    render_options: &RenderOptions,
) -> Result<CompiledOutput, String> {
    let walked = walk(&result.graph)?;
    let mut found = match &result.paths {
        Some(p) => p.clone(),
        None => bugs(&result.graph, &walked)?,
    };
    found.sort_by_key(|b| b.path.len());
    for p in &result.properties {
        if let Some(ref lasso) = p.bug {
            found.push(Bug {
                rule: p.rule.clone(),
                start: lasso.start.clone(),
                path: lasso.path.clone(),
                loop_idx: lasso.loop_idx,
                stutters: Some(lasso.stutters),
            });
        }
    }

    let (chart, stories) = if !found.is_empty() || result.paths.is_none() {
        let (c, s) = project(&result.graph, &walked, view, &found)?;
        (Some(c), s)
    } else {
        (None, Vec::new())
    };

    let report_text = report(result, &found, chart.as_ref(), &stories);
    let mut files = Vec::new();
    if let Some(ref c) = chart {
        files.push(("chart.mmd".to_string(), mermaid_lines(c).join("\n")));
        files.push((
            "chart.html".to_string(),
            render_tla_html(result, &found, c, &stories, Some(render_options))?,
        ));
        files.push((
            "chart.svg".to_string(),
            render_tla_svg(result, &found, c, &stories, Some(render_options))?,
        ));
    }
    files.push(("report.md".to_string(), report_text.clone()));
    files.push(("tlc.out".to_string(), plain_text(&result.messages)));

    let mut drawn = BTreeSet::new();
    for b in &found {
        if b.rule.kind != RuleKind::Property {
            drawn.insert(b.rule.key());
        }
    }
    for v in &result.rules {
        if v.outcome == Outcome::Broken && !drawn.contains(&v.rule.key()) {
            if let Some(ref msgs) = v.messages {
                files.push((format!("tlc-{}.out", v.rule.name), plain_text(msgs)));
            }
        }
    }
    for p in &result.properties {
        if p.outcome == Outcome::Broken && !drawn.contains(&p.rule.key()) {
            if let Some(ref msgs) = p.messages {
                files.push((format!("tlc-{}.out", p.rule.name), plain_text(msgs)));
            }
        }
    }

    Ok(CompiledOutput {
        report_text,
        files,
        exit: result.exit,
    })
}

fn write_excl_file(path: &Path, content: &str) -> Result<(), String> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Failed creating {}: {e}", path.display()))?;
    f.write_all(content.as_bytes())
        .and_then(|_| {
            if !content.ends_with('\n') {
                f.write_all(b"\n")
            } else {
                Ok(())
            }
        })
        .map_err(|e| format!("Failed writing {}: {e}", path.display()))?;
    Ok(())
}

pub fn run_tla_command(args: &TlaCommandArgs) -> Result<i32, String> {
    if args.spec.trim().is_empty() {
        return Err("Give one SPEC.tla.".to_string());
    }
    if !Path::new(&args.spec).exists() {
        return Err(format!("Cannot find TLA+ spec {}.", args.spec));
    }

    let config_file = args
        .config
        .clone()
        .unwrap_or_else(|| default_config_path(&args.spec));
    if !Path::new(&config_file).exists() {
        return Err(format!(
            "Cannot find the TLC config {config_file}. Pass --config FILE."
        ));
    }

    let out = args
        .out
        .clone()
        .unwrap_or_else(|| default_out_path(&args.spec));

    let profile = resolve_profile(args.profile.as_deref())?;
    let render_options = RenderOptions {
        theme: args.theme.clone(),
        profile,
        density: args.density.clone(),
        layout: args.layout.clone(),
        edge_style: args.edge_style.clone(),
        motion: None,
        target: None,
        preset: args.preset.clone(),
    };
    let _ = resolve_render_options(Some(&render_options))?;

    let loaded_view = load_view_for_spec(args.view.as_deref(), Some(&args.spec))?;
    let dest = prepare_destination(&out)?;
    let stage = create_staging_dir(&dest)?;
    let tlc_work = stage.dir.join("tlc");
    let draft = stage.dir.join("draft");

    let check_result = run::check(&args.spec, &config_file, &tlc_work)?;
    let compiled = compile(&check_result, &loaded_view, &render_options)?;

    fs::create_dir(&draft)
        .map_err(|e| format!("Failed creating draft folder {}: {e}", draft.display()))?;
    for (name, content) in &compiled.files {
        write_excl_file(&draft.join(name), content)?;
    }

    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "Failed creating output parent directory {}: {e}",
                    parent.display()
                )
            })?;
        }
    }

    // If dest already exists as an empty directory, remove it right before atomic rename
    if dest.exists() {
        let first_entry = fs::read_dir(&dest)
            .ok()
            .and_then(|mut rd| rd.next())
            .and_then(|res| res.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned());
        if let Some(first) = first_entry {
            return Err(format!(
                "{} appeared while the check ran, so the command wrote nothing. Pass --out with a new folder.",
                Path::new(&out).join(first).display()
            ));
        }
        let _ = fs::remove_dir(&dest);
    }

    fs::rename(&draft, &dest).map_err(|e| {
        format!(
            "Failed moving output to {out}: {e}. Pass --out with a new folder."
        )
    })?;

    println!("{}\n\nWrote {out}", compiled.report_text);
    Ok(compiled.exit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tla::frontends::config::read_config;
    use crate::tla::frontends::dot::parse_dot;
    use crate::tla::frontends::messages::read_messages;
    use crate::tla::frontends::value::parse_value;
    use crate::tla::ir::{show, PrintedAs, Value};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
    }

    fn make_scratch_dir(prefix: &str) -> PathBuf {
        let base = workspace_root().join("target").join("tla_test_tmp");
        fs::create_dir_all(&base).unwrap();
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("{prefix}-{}-{id}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn assert_no_nan_or_inf(text: &str, label: &str) {
        assert!(!text.contains("NaN"), "{label} contains NaN");
        assert!(!text.contains("Infinity"), "{label} contains Infinity");
    }

    #[test]
    fn unit_parse_value_and_show_roundtrip() {
        let v = parse_value("<<1, \"hi\", {2, 3}, [a |-> TRUE, b |-> model_x]>>").unwrap();
        assert_eq!(
            show(&v),
            "<<1, \"hi\", {2, 3}, [a |-> TRUE, b |-> model_x]>>"
        );
        let p = parse_value("(1 :> \"a\" @@ 2 :> 1..3)").unwrap();
        assert!(matches!(
            p,
            Value::Function {
                printed_as: PrintedAs::Pairs,
                ..
            }
        ));
        assert_eq!(show(&p), "(1 :> \"a\" @@ 2 :> 1..3)");
    }

    #[test]
    fn unit_read_config_parses_sections() {
        let cfg = read_config(
            "Test.cfg",
            "\\* comment\nINIT Init\nNEXT Next\nINVARIANT TypeOK MutualExclusion\nCHECK_DEADLOCK FALSE\n",
        )
        .unwrap();
        assert_eq!(cfg.init.as_deref(), Some("Init"));
        assert_eq!(cfg.next.as_deref(), Some("Next"));
        assert_eq!(cfg.invariants, vec!["TypeOK", "MutualExclusion"]);
        assert_eq!(cfg.check_deadlock, Some(false));
    }

    #[test]
    fn unit_parse_dot_and_messages() {
        let dot = "digraph DiskGraph {\n0 [label=\"x = 1\\n/\\\\ y = \\\"a\\\"\",style = filled]\n1 [label=\"x = 2\\n/\\\\ y = \\\"b\\\"\"]\n0 -> 1 [label=\"Step\"]\n}\n";
        let g = parse_dot(dot).unwrap();
        assert_eq!(g.states.len(), 2);
        assert_eq!(g.steps.len(), 1);
        assert!(g.get_state("0").unwrap().start);
        assert!(!g.get_state("1").unwrap().start);

        let msgs = read_messages("@!@!@STARTMSG 2190:0 @!@!@\nFinished computing initial states: 1 distinct state generated.\n@!@!@ENDMSG 2190 @!@!@\n");
        assert_eq!(msgs.len(), 1);
    }

    #[test]
    fn integration_distributed_lock_mjs_view() {
        let root = workspace_root();
        let scratch = make_scratch_dir("lock");
        let out_dir = scratch.join("out");
        let view_mjs = scratch.join("lock-view.mjs");
        fs::write(
            &view_mjs,
            r#"export const title = "Distributed Fencing-Token Lease Lock";

export function state(v) {
  return `owner:${v.owner} ep:${v.epoch}\nc1:${v.c1} · c2:${v.c2}`;
}

export function group(v) {
  if (v.owner === "c1") return "C1 Holds Lease";
  if (v.owner === "c2") return "C2 Holds Lease";
  if (v.c1 === "waiting" || v.c2 === "waiting") return "Contending";
  return "Idle";
}

export const colors = {
  Idle: "tan",
  Contending: "yellow",
  "C1 Holds Lease": "blue",
  "C2 Holds Lease": "teal",
};
"#,
        )
        .unwrap();

        let args = TlaCommandArgs {
            spec: root
                .join("examples/formal/DistributedLock.tla")
                .to_string_lossy()
                .into_owned(),
            config: Some(
                root.join("examples/formal/DistributedLock.cfg")
                    .to_string_lossy()
                    .into_owned(),
            ),
            view: Some(view_mjs.to_string_lossy().into_owned()),
            theme: Some("light".to_string()),
            profile: Some("editorial-warm".to_string()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("DistributedLock should succeed");
        assert_eq!(code, 0);

        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        let html = fs::read_to_string(out_dir.join("chart.html")).unwrap();
        let mmd = fs::read_to_string(out_dir.join("chart.mmd")).unwrap();
        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();
        assert!(out_dir.join("tlc.out").exists());

        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
        assert!(html.contains("Distributed Fencing-Token Lease Lock"));
        assert!(mmd.contains("stateDiagram-v2"));
        assert!(report_md.contains("MutualExclusion"));
        assert_no_nan_or_inf(&svg, "DistributedLock svg");
        assert_no_nan_or_inf(&html, "DistributedLock html");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_two_phase_commit_mjs_blueprint_dark() {
        let root = workspace_root();
        let scratch = make_scratch_dir("tpc");
        let out_dir = scratch.join("out");
        let view_mjs = scratch.join("tpc-view.mjs");
        fs::write(
            &view_mjs,
            r#"export const title = "Two-Phase Commit (2 Resource Managers)";

export function state(v) {
  return `TM:${v.tmState}\nRM1:${v.rm1} · RM2:${v.rm2}`;
}

export function group(v) {
  if (v.rm1 === "committed" && v.rm2 === "committed") return "Committed";
  if (v.tmState === "aborted" || v.rm1 === "aborted" || v.rm2 === "aborted") return "Aborted";
  if (v.tmState === "committed") return "Commit Phase";
  if (v.rm1 === "prepared" || v.rm2 === "prepared") return "Prepared";
  return "Working";
}

export const colors = {
  Working: "tan",
  Prepared: "blue",
  "Commit Phase": "purple",
  Committed: "teal",
  Aborted: "orange",
};
"#,
        )
        .unwrap();

        let args = TlaCommandArgs {
            spec: root
                .join("examples/formal/TwoPhaseCommit.tla")
                .to_string_lossy()
                .into_owned(),
            config: Some(
                root.join("examples/formal/TwoPhaseCommit.cfg")
                    .to_string_lossy()
                    .into_owned(),
            ),
            view: Some(view_mjs.to_string_lossy().into_owned()),
            profile: Some("blueprint".to_string()),
            theme: Some("dark".to_string()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("TwoPhaseCommit should succeed");
        assert_eq!(code, 0);

        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        let html = fs::read_to_string(out_dir.join("chart.html")).unwrap();
        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();

        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(svg.contains("data-theme=\"dark\""));
        assert!(svg.contains("TM:init"));
        assert!(svg.contains("TM:committed"));
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
        assert!(html.contains("data-theme=\"dark\""));
        assert!(report_md.contains("Consistent"));
        assert_no_nan_or_inf(&svg, "TwoPhaseCommit svg");
        assert_no_nan_or_inf(&html, "TwoPhaseCommit html");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_declarative_json_view() {
        let root = workspace_root();
        let scratch = make_scratch_dir("json-view");
        let out_dir = scratch.join("out");
        let view_json = scratch.join("traffic-view.json");
        fs::write(
            &view_json,
            r#"{
  "title": "Traffic Light JSON View",
  "state": "{light}",
  "steps": {
    "Next": "Cycle"
  },
  "group": {
    "by": "light",
    "map": {
      "Green": "Proceed",
      "Yellow": "Caution"
    },
    "default": "Stop"
  },
  "colors": {
    "Stop": "pink",
    "Proceed": "teal",
    "Caution": "yellow"
  }
}"#,
        )
        .unwrap();

        let args = TlaCommandArgs {
            spec: root
                .join("examples/formal/TrafficLight.tla")
                .to_string_lossy()
                .into_owned(),
            config: Some(
                root.join("examples/formal/TrafficLight.cfg")
                    .to_string_lossy()
                    .into_owned(),
            ),
            view: Some(view_json.to_string_lossy().into_owned()),
            theme: Some("light".to_string()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("TrafficLight JSON view should succeed");
        assert_eq!(code, 0);

        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        let html = fs::read_to_string(out_dir.join("chart.html")).unwrap();
        let mmd = fs::read_to_string(out_dir.join("chart.mmd")).unwrap();
        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();

        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(svg.contains("Proceed"));
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
        assert!(html.contains("Traffic Light JSON View"));
        assert!(mmd.contains("stateDiagram-v2"));
        assert!(!report_md.is_empty());
        assert_no_nan_or_inf(&svg, "TrafficLight JSON svg");
        assert_no_nan_or_inf(&html, "TrafficLight JSON html");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_broken_invariant_returns_exit_1_and_renders_counterexample() {
        let scratch = make_scratch_dir("broken-inv");
        let spec_path = scratch.join("Counter.tla");
        let cfg_path = scratch.join("Counter.cfg");
        let view_path = scratch.join("counter-view.json");
        fs::write(
            &spec_path,
            "---- MODULE Counter ----\nEXTENDS Naturals\nVARIABLE x\nInit == x = 0\nNext == x < 3 /\\ x' = x + 1\nSmall == x < 2\n====\n",
        )
        .unwrap();
        fs::write(
            &cfg_path,
            "INIT Init\nNEXT Next\nINVARIANT Small\nCHECK_DEADLOCK FALSE\n",
        )
        .unwrap();
        fs::write(
            &view_path,
            r#"{
  "title": "Bounded Counter",
  "state": "x={x}",
  "group": [
    { "when": { "x": 2 }, "group": "Bad" },
    { "default": "Ok" }
  ],
  "colors": {
    "Ok": "teal",
    "Bad": "orange"
  }
}"#,
        )
        .unwrap();

        // Omit --out to test default <SPEC_STEM>-chart beside the spec
        let args = TlaCommandArgs {
            spec: spec_path.to_string_lossy().into_owned(),
            view: Some(view_path.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("Broken invariant should return Ok(1)");
        assert_eq!(code, 1);

        let default_out = scratch.join("Counter-chart");
        assert!(default_out.exists());
        let svg = fs::read_to_string(default_out.join("chart.svg")).unwrap();
        let html = fs::read_to_string(default_out.join("chart.html")).unwrap();
        let report_md = fs::read_to_string(default_out.join("report.md")).unwrap();

        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(svg.contains("BREAKS"));
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
        assert!(html.contains("Small"));
        assert!(report_md.contains("## Small breaks"));
        assert_no_nan_or_inf(&svg, "Counter svg");
        assert_no_nan_or_inf(&html, "Counter html");

        // Running again on non-empty default out must fail cleanly
        let err = run_tla_command(&args).expect_err("Non-empty --out folder must fail");
        assert!(err.contains("is not empty"));

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_liveness_lasso_returns_exit_1() {
        let scratch = make_scratch_dir("liveness");
        let spec_path = scratch.join("Stuck.tla");
        let cfg_path = scratch.join("Stuck.cfg");
        let out_dir = scratch.join("out");
        fs::write(
            &spec_path,
            "---- MODULE Stuck ----\nVARIABLE s\nInit == s = \"a\"\nStep == s = \"a\" /\\ s' = \"b\"\nStay == s = \"b\" /\\ s' = \"b\"\nNext == Step \\/ Stay\nSpec == Init /\\ [][Next]_s\nEventuallyA == []<>(s = \"a\")\n====\n",
        )
        .unwrap();
        fs::write(
            &cfg_path,
            "SPECIFICATION Spec\nPROPERTY EventuallyA\nCHECK_DEADLOCK FALSE\n",
        )
        .unwrap();

        let args = TlaCommandArgs {
            spec: spec_path.to_string_lossy().into_owned(),
            config: Some(cfg_path.to_string_lossy().into_owned()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("Broken liveness should return Ok(1)");
        assert_eq!(code, 1);

        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        let html = fs::read_to_string(out_dir.join("chart.html")).unwrap();
        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();

        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(svg.contains("CYCLE"));
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
        assert!(report_md.contains("## EventuallyA breaks"));
        assert!(out_dir.join("tlc-EventuallyA.out").exists());
        assert_no_nan_or_inf(&svg, "Stuck svg");
        assert_no_nan_or_inf(&html, "Stuck html");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn error_on_invalid_args_and_missing_files() {
        let err_empty = run_tla_command(&TlaCommandArgs::default()).unwrap_err();
        assert!(err_empty.contains("SPEC.tla"));

        let err_missing = run_tla_command(&TlaCommandArgs {
            spec: "does-not-exist.tla".to_string(),
            ..Default::default()
        })
        .unwrap_err();
        assert!(err_missing.contains("Cannot find TLA+ spec"));
    }

    #[test]
    fn integration_deadlock_returns_exit_1_and_renders_chart() {
        let scratch = make_scratch_dir("deadlock");
        let spec_path = scratch.join("Dead.tla");
        let cfg_path = scratch.join("Dead.cfg");
        let out_dir = scratch.join("out");
        fs::write(
            &spec_path,
            "---- MODULE Dead ----\nVARIABLE s\nInit == s = \"start\"\nNext == s = \"start\" /\\ s' = \"done\"\n====\n",
        )
        .unwrap();
        fs::write(&cfg_path, "INIT Init\nNEXT Next\n").unwrap();

        let args = TlaCommandArgs {
            spec: spec_path.to_string_lossy().into_owned(),
            config: Some(cfg_path.to_string_lossy().into_owned()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("Deadlock should return Ok(1)");
        assert_eq!(code, 1);

        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        let html = fs::read_to_string(out_dir.join("chart.html")).unwrap();
        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();

        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(svg.contains("BREAKS"));
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
        assert!(report_md.contains("NoDeadlock breaks"));
        assert_no_nan_or_inf(&svg, "Deadlock svg");
        assert_no_nan_or_inf(&html, "Deadlock html");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_multi_region_and_nested_json_view() {
        let scratch = make_scratch_dir("regions");
        let spec_path = scratch.join("TwoActors.tla");
        let cfg_path = scratch.join("TwoActors.cfg");
        let view_path = scratch.join("regions-view.json");
        let out_dir = scratch.join("out");
        fs::write(
            &spec_path,
            "---- MODULE TwoActors ----\nVARIABLES a, b\nInit == a = \"idle\" /\\ b = \"idle\"\nStepA == a = \"idle\" /\\ a' = \"busy\" /\\ b' = b\nStepB == b = \"idle\" /\\ b' = \"busy\" /\\ a' = a\nReset == a = \"busy\" /\\ b = \"busy\" /\\ a' = \"idle\" /\\ b' = \"idle\"\nNext == StepA \\/ StepB \\/ Reset\n====\n",
        )
        .unwrap();
        fs::write(&cfg_path, "INIT Init\nNEXT Next\nCHECK_DEADLOCK FALSE\n").unwrap();
        fs::write(
            &view_path,
            r#"{
  "title": "Two Independent Actors",
  "state": {
    "ActorA": "{a}",
    "ActorB": "{b}"
  }
}"#,
        )
        .unwrap();

        let args = TlaCommandArgs {
            spec: spec_path.to_string_lossy().into_owned(),
            config: Some(cfg_path.to_string_lossy().into_owned()),
            view: Some(view_path.to_string_lossy().into_owned()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("TwoActors should return Ok(0)");
        assert_eq!(code, 0);

        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        let html = fs::read_to_string(out_dir.join("chart.html")).unwrap();
        let mmd = fs::read_to_string(out_dir.join("chart.mmd")).unwrap();

        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
        assert!(mmd.contains("At the same time"));
        assert_no_nan_or_inf(&svg, "TwoActors svg");
        assert_no_nan_or_inf(&html, "TwoActors html");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_over_budget_path_graph_fallback() {
        let scratch = make_scratch_dir("over-budget");
        let spec_path = scratch.join("Big.tla");
        let cfg_path = scratch.join("Big.cfg");
        let out_dir = scratch.join("out");
        fs::write(
            &spec_path,
            "---- MODULE Big ----\nEXTENDS Naturals\nVARIABLE x\nInit == x = 0\nNext == x < 600 /\\ x' = x + 1\nWithinLimit == x < 550\n====\n",
        )
        .unwrap();
        fs::write(
            &cfg_path,
            "INIT Init\nNEXT Next\nINVARIANT WithinLimit\nCHECK_DEADLOCK FALSE\n",
        )
        .unwrap();

        let args = TlaCommandArgs {
            spec: spec_path.to_string_lossy().into_owned(),
            config: Some(cfg_path.to_string_lossy().into_owned()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        };

        let code = run_tla_command(&args).expect("Big spec should return Ok(1)");
        assert_eq!(code, 1);

        let report_md = fs::read_to_string(out_dir.join("report.md")).unwrap();
        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        assert!(report_md.contains("chart budget of 500"));
        assert!(report_md.contains("## WithinLimit breaks"));
        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        assert_no_nan_or_inf(&svg, "Big svg");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_tla_auto_discovery_and_zero_config_inference() {
        let scratch = make_scratch_dir("auto-zero");
        let spec_path = scratch.join("Traffic.tla");
        let cfg_path = scratch.join("Traffic.cfg");
        fs::write(
            &spec_path,
            "---- MODULE Traffic ----\nVARIABLE light\nInit == light = \"Red\"\nNext == (light = \"Red\" /\\ light' = \"Green\") \\/ (light = \"Green\" /\\ light' = \"Yellow\") \\/ (light = \"Yellow\" /\\ light' = \"Red\")\n====\n",
        )
        .unwrap();
        fs::write(&cfg_path, "INIT Init\nNEXT Next\nCHECK_DEADLOCK FALSE\n").unwrap();

        // 1. Zero-config run (no view file present) should infer colors/groups/tiers
        let zero_out = scratch.join("zero-out");
        let code0 = run_tla_command(&TlaCommandArgs {
            spec: spec_path.to_string_lossy().into_owned(),
            config: Some(cfg_path.to_string_lossy().into_owned()),
            out: Some(zero_out.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .expect("Zero-config TLA+ run should succeed");
        assert_eq!(code0, 0);
        let zero_svg = fs::read_to_string(zero_out.join("chart.svg")).unwrap();
        assert!(zero_svg.contains("<svg") && zero_svg.contains("</svg>"));
        assert!(zero_svg.contains("Red"));
        assert!(zero_svg.contains("Green"));
        assert_no_nan_or_inf(&zero_svg, "zero-config svg");

        // 2. Auto-discovered <Spec>.view.json when --view is omitted
        let auto_view = scratch.join("Traffic.view.json");
        fs::write(
            &auto_view,
            r#"{
  "version": 2,
  "title": "Auto-Discovered Traffic",
  "state": "{light}",
  "group": [
    { "when": "light == \"Green\"", "group": "Proceed", "color": "teal" },
    { "when": "light == \"Yellow\"", "group": "Caution", "color": "yellow" },
    { "default": "Stop", "color": "pink" }
  ]
}"#,
        )
        .unwrap();
        let auto_out = scratch.join("auto-out");
        let code1 = run_tla_command(&TlaCommandArgs {
            spec: spec_path.to_string_lossy().into_owned(),
            config: Some(cfg_path.to_string_lossy().into_owned()),
            out: Some(auto_out.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .expect("Auto-discovered view run should succeed");
        assert_eq!(code1, 0);
        let auto_html = fs::read_to_string(auto_out.join("chart.html")).unwrap();
        let auto_svg = fs::read_to_string(auto_out.join("chart.svg")).unwrap();
        assert!(auto_html.contains("Auto-Discovered Traffic"));
        assert!(auto_svg.contains("Proceed"));
        assert_no_nan_or_inf(&auto_svg, "auto-discovered svg");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    #[cfg(unix)]
    fn integration_tla_external_executable_plugin() {
        use std::os::unix::fs::PermissionsExt;

        let root = workspace_root();
        let scratch = make_scratch_dir("ext-plugin");
        let plugin_path = scratch.join("traffic.view");
        let out_dir = scratch.join("out");
        fs::write(
            &plugin_path,
            r#"#!/bin/sh
cat >/dev/null
cat <<'EOF'
{
  "title": "External Shell Plugin Traffic",
  "colors": { "Go": "teal", "Wait": "yellow", "Halt": "pink" },
  "shapes": ["Light:Red", "Light:Green", "Light:Yellow"],
  "groups": ["Halt", "Go", "Wait"]
}
EOF
"#,
        )
        .unwrap();
        fs::set_permissions(&plugin_path, fs::Permissions::from_mode(0o755)).unwrap();

        let code = run_tla_command(&TlaCommandArgs {
            spec: root
                .join("examples/formal/TrafficLight.tla")
                .to_string_lossy()
                .into_owned(),
            config: Some(
                root.join("examples/formal/TrafficLight.cfg")
                    .to_string_lossy()
                    .into_owned(),
            ),
            view: Some(plugin_path.to_string_lossy().into_owned()),
            out: Some(out_dir.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .expect("External plugin TLA+ run should succeed");
        assert_eq!(code, 0);

        let html = fs::read_to_string(out_dir.join("chart.html")).unwrap();
        let svg = fs::read_to_string(out_dir.join("chart.svg")).unwrap();
        assert!(html.contains("External Shell Plugin Traffic"));
        assert!(svg.contains("Light:Green"));
        assert_no_nan_or_inf(&svg, "plugin svg");

        let _ = fs::remove_dir_all(&scratch);
    }

    #[test]
    fn integration_tla_example_json_v2_views() {
        let root = workspace_root();
        let scratch = make_scratch_dir("examples-json-v2");

        let lock_out = scratch.join("lock");
        let lock_code = run_tla_command(&TlaCommandArgs {
            spec: root
                .join("examples/formal/DistributedLock.tla")
                .to_string_lossy()
                .into_owned(),
            config: Some(
                root.join("examples/formal/DistributedLock.cfg")
                    .to_string_lossy()
                    .into_owned(),
            ),
            view: Some(
                root.join("examples/formal/lock-view.json")
                    .to_string_lossy()
                    .into_owned(),
            ),
            profile: Some("editorial-warm".to_string()),
            theme: Some("light".to_string()),
            out: Some(lock_out.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .expect("DistributedLock lock-view.json should succeed");
        assert_eq!(lock_code, 0);
        let lock_html = fs::read_to_string(lock_out.join("chart.html")).unwrap();
        assert!(lock_html.contains("Distributed Fencing-Token Lease Lock"));

        let tpc_out = scratch.join("tpc");
        let tpc_code = run_tla_command(&TlaCommandArgs {
            spec: root
                .join("examples/formal/TwoPhaseCommit.tla")
                .to_string_lossy()
                .into_owned(),
            config: Some(
                root.join("examples/formal/TwoPhaseCommit.cfg")
                    .to_string_lossy()
                    .into_owned(),
            ),
            view: Some(
                root.join("examples/formal/tpc-view.json")
                    .to_string_lossy()
                    .into_owned(),
            ),
            profile: Some("blueprint".to_string()),
            theme: Some("dark".to_string()),
            out: Some(tpc_out.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .expect("TwoPhaseCommit tpc-view.json should succeed");
        assert_eq!(tpc_code, 0);
        let tpc_svg = fs::read_to_string(tpc_out.join("chart.svg")).unwrap();
        assert!(tpc_svg.contains("TM:init"));
        assert!(tpc_svg.contains("TM:committed"));

        let traffic_out = scratch.join("traffic");
        let traffic_code = run_tla_command(&TlaCommandArgs {
            spec: root
                .join("examples/formal/TrafficLight.tla")
                .to_string_lossy()
                .into_owned(),
            config: Some(
                root.join("examples/formal/TrafficLight.cfg")
                    .to_string_lossy()
                    .into_owned(),
            ),
            view: Some(
                root.join("examples/formal/traffic-view.json")
                    .to_string_lossy()
                    .into_owned(),
            ),
            out: Some(traffic_out.to_string_lossy().into_owned()),
            ..Default::default()
        })
        .expect("TrafficLight traffic-view.json should succeed");
        assert_eq!(traffic_code, 0);
        let traffic_svg = fs::read_to_string(traffic_out.join("chart.svg")).unwrap();
        assert!(traffic_svg.contains("Proceed"));

        let _ = fs::remove_dir_all(&scratch);
    }
}
