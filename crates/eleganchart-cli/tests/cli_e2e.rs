use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_eleganchart")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn scratch_dir() -> PathBuf {
    let dir = repo_root().join("target/cli_e2e_tmp");
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn cli_version_matches_cargo_pkg_version() {
    let out = Command::new(bin_path())
        .arg("--version")
        .output()
        .expect("Failed running eleganchart --version");
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap().trim(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn cli_presets_json_works() {
    let out = Command::new(bin_path())
        .args(["presets", "--json"])
        .output()
        .expect("Failed running eleganchart presets --json");
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let presets = v["presets"].as_array().unwrap();
    assert_eq!(presets.len(), 19);
    assert!(stdout.contains("terminal"));
    assert!(stdout.contains("editorial-focus"));
    assert!(stdout.contains("spec-bands"));
    assert!(stdout.contains("pattern-ink"));
    assert!(stdout.contains("c4"));
}

#[test]
fn cli_render_svg_and_html() {
    let root = repo_root();
    let tmp = scratch_dir().join("render_basic");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let svg_out = tmp.join("checkout.svg");
    let st = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/checkout.mmd").to_str().unwrap(),
            "--preset",
            "c4",
            "--out",
            svg_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running checkout render");
    assert!(st.success());
    let svg = fs::read_to_string(&svg_out).unwrap();
    assert!(svg.contains("viewBox=\"0 0 908 376\""));

    let html_out = tmp.join("mega.html");
    let st2 = Command::new(bin_path())
        .args([
            "mermaid",
            root.join("examples/extreme/c4-fintech-mega.mmd")
                .to_str()
                .unwrap(),
            "--preset",
            "c4",
            "--format",
            "html",
            "--out",
            html_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running mega html render");
    assert!(st2.success());
    let html = fs::read_to_string(&html_out).unwrap();
    assert!(html.contains("<!doctype html>"));
    assert!(html.contains("<svg"));

    let service_out = tmp.join("service.svg");
    let st3 = Command::new(bin_path())
        .args([
            "json",
            root.join("examples/service.json").to_str().unwrap(),
            "--preset",
            "formal",
            "--out",
            service_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running service json render");
    assert!(st3.success());
    let svc_svg = fs::read_to_string(&service_out).unwrap();
    assert!(svc_svg.contains("viewBox=\"0 0 1192 388\""));

    let excalidraw_out = tmp.join("checkout.excalidraw");
    let st4 = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/checkout.mmd").to_str().unwrap(),
            "--format",
            "excalidraw",
            "--preset",
            "c4",
            "--out",
            excalidraw_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running excalidraw render");
    assert!(st4.success());
    let exc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&excalidraw_out).unwrap()).unwrap();
    assert_eq!(exc["type"], "excalidraw");
    assert_eq!(exc["version"], 2);
    assert!(!exc["elements"].as_array().unwrap().is_empty());

    let live_out = tmp.join("checkout_live.svg");
    let st5 = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/checkout.mmd").to_str().unwrap(),
            "--preset",
            "live",
            "--out",
            live_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running live preset render");
    assert!(st5.success());
    let live_svg = fs::read_to_string(&live_out).unwrap();
    assert!(live_svg.contains(":has("));
    assert!(live_svg.contains("@keyframes sc-flow-"));

    let alex_out = tmp.join("pattern_alexander.svg");
    let st6 = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/pattern-alexander.mmd").to_str().unwrap(),
            "--preset",
            "pattern",
            "--out",
            alex_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running pattern-alexander render");
    assert!(st6.success());
    let alex_svg = fs::read_to_string(&alex_out).unwrap();
    assert!(alex_svg.contains("clipPath"));
    assert!(alex_svg.contains("-arr-start-"));

    let web_exc_out = tmp.join("pattern_web.excalidraw");
    let st7 = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/pattern-web-strata.mmd").to_str().unwrap(),
            "--preset",
            "pattern",
            "--format",
            "excalidraw",
            "--out",
            web_exc_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running pattern-web-strata excalidraw render");
    assert!(st7.success());
    let web_exc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&web_exc_out).unwrap()).unwrap();
    assert_eq!(web_exc["type"], "excalidraw");
    assert!(!web_exc["elements"].as_array().unwrap().is_empty());

    let mm_out = tmp.join("mindmap_default.svg");
    let st8 = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/mindmap-architecture.mmd").to_str().unwrap(),
            "--out",
            mm_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running default mindmap render");
    assert!(st8.success());
    let mm_svg = fs::read_to_string(&mm_out).unwrap();
    assert!(mm_svg.contains("clipPath"));
    assert!(mm_svg.contains("API Gateway"));

    // Explicit --format drafftink export
    let df_out = tmp.join("checkout.json");
    let st9 = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/checkout.mmd").to_str().unwrap(),
            "--format",
            "drafftink",
            "--out",
            df_out.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running checkout drafftink render");
    assert!(st9.success());
    let df_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&df_out).unwrap()).unwrap();
    assert_eq!(df_doc["format"], "drafftink");
    assert_eq!(df_doc["version"], 1);
    assert!(!df_doc["elements"].as_array().unwrap().is_empty());

    // Extension auto-detection from .drafftink output path
    let df_auto = tmp.join("auto.drafftink");
    let st10 = Command::new(bin_path())
        .args([
            "render",
            root.join("examples/checkout.mmd").to_str().unwrap(),
            "--out",
            df_auto.to_str().unwrap(),
        ])
        .status()
        .expect("Failed running auto .drafftink render");
    assert!(st10.success());
    let df_auto_doc: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&df_auto).unwrap()).unwrap();
    assert_eq!(df_auto_doc["format"], "drafftink");
    assert_eq!(df_auto_doc["version"], 1);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_renders_all_families_svg_html_and_excalidraw() {
    let root = repo_root();
    let tmp = scratch_dir().join("all_families");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let fixtures = [
        ("seq", "examples/extreme/microservices-saga-sequence.mmd", "c4"),
        ("er", "examples/extreme/enterprise-erp-er.mmd", "c4"),
        ("class", "examples/shapes-class.mmd", "report"),
        ("timeline", "examples/complex/platform-roadmap-timeline.mmd", "executive"),
        ("layers", "examples/complex/cloud-platform-layers.json", "neon"),
        ("gantt", "examples/complex/release-gantt.mmd", "executive"),
        ("sankey", "examples/complex/traffic-funnel-sankey.mmd", "c4"),
        ("quadrant", "examples/complex/architecture-quadrant.mmd", "report"),
        ("gitgraph", "examples/complex/release-gitgraph.mmd", "c4"),
    ];

    for (tag, rel, preset) in fixtures {
        let input = root.join(rel);
        let in_str = input.to_str().unwrap();

        let svg_out = tmp.join(format!("{tag}.svg"));
        let st = Command::new(bin_path())
            .args(["render", in_str, "--preset", preset, "--out", svg_out.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(st.success(), "{tag} SVG render failed");
        let svg = fs::read_to_string(&svg_out).unwrap();
        let trimmed = svg.trim();
        assert!(
            (trimmed.starts_with("<svg") || trimmed.starts_with("<?xml"))
                && trimmed.ends_with("</svg>"),
            "{tag}: incomplete SVG"
        );
        assert!(!trimmed.contains("NaN") && !trimmed.contains("Infinity"), "{tag}: NaN/Inf in SVG");

        let html_out = tmp.join(format!("{tag}.html"));
        let st_html = Command::new(bin_path())
            .args(["render", in_str, "--preset", preset, "--format", "html", "--out", html_out.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(st_html.success(), "{tag} HTML render failed");
        let html = fs::read_to_string(&html_out).unwrap();
        assert!(html.to_ascii_lowercase().contains("<!doctype html>"), "{tag}: missing doctype");
        assert!(html.contains("<svg"), "{tag}: missing embedded SVG");

        let exc_out = tmp.join(format!("{tag}.excalidraw"));
        let st_exc = Command::new(bin_path())
            .args(["render", in_str, "--preset", preset, "--format", "excalidraw", "--out", exc_out.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(st_exc.success(), "{tag} Excalidraw render failed");
        let exc_raw = fs::read_to_string(&exc_out).unwrap();
        assert!(!exc_raw.contains("var(--"), "{tag}: unresolved CSS var in Excalidraw JSON");
        let exc: serde_json::Value = serde_json::from_str(&exc_raw).unwrap();
        assert_eq!(exc["type"], "excalidraw");
        assert_eq!(exc["version"], 2);
        assert!(!exc["elements"].as_array().unwrap().is_empty(), "{tag}: empty Excalidraw scene");
    }

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_recommend_and_compare_work() {
    let root = repo_root();
    let tmp = scratch_dir().join("rec_cmp");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let mega = root.join("examples/extreme/c4-fintech-mega.mmd");
    let rec_out = Command::new(bin_path())
        .args(["recommend", mega.to_str().unwrap(), "--target", "report", "--json"])
        .output()
        .unwrap();
    assert!(rec_out.status.success());
    let rec_json: serde_json::Value = serde_json::from_slice(&rec_out.stdout).unwrap();
    assert_eq!(rec_json["family"], "graph");
    assert_eq!(rec_json["target"], "report");
    assert!(!rec_json["candidates"].as_array().unwrap().is_empty());

    let cmp_html = tmp.join("compare.html");
    let cmp_st = Command::new(bin_path())
        .args(["compare", mega.to_str().unwrap(), "--target", "report", "--out", cmp_html.to_str().unwrap()])
        .status()
        .unwrap();
    assert!(cmp_st.success());
    let html = fs::read_to_string(&cmp_html).unwrap();
    assert!(html.to_ascii_lowercase().contains("<!doctype html>"));
    assert!(html.contains("All Variants"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_formal_tla_and_lean_work() {
    let root = repo_root();
    let tmp = scratch_dir().join("formal_e2e");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let tla_traffic_out = tmp.join("traffic");
    let st_t = Command::new(bin_path())
        .args([
            "tla",
            root.join("examples/formal/TrafficLight.tla").to_str().unwrap(),
            "--config",
            root.join("examples/formal/TrafficLight.cfg").to_str().unwrap(),
            "--view",
            root.join("examples/formal/traffic-view.json").to_str().unwrap(),
            "--out",
            tla_traffic_out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(st_t.success(), "tla TrafficLight JSON view failed");
    assert!(tla_traffic_out.join("chart.svg").exists());
    assert!(tla_traffic_out.join("chart.html").exists());
    assert!(tla_traffic_out.join("report.md").exists());

    let tla_lock_out = tmp.join("lock");
    let st_l = Command::new(bin_path())
        .args([
            "tla",
            root.join("examples/formal/DistributedLock.tla").to_str().unwrap(),
            "--config",
            root.join("examples/formal/DistributedLock.cfg").to_str().unwrap(),
            "--view",
            root.join("examples/formal/lock-view.json").to_str().unwrap(),
            "--out",
            tla_lock_out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(st_l.success(), "tla DistributedLock JSON view failed");
    assert!(tla_lock_out.join("chart.svg").exists());

    let lean_out = tmp.join("lean_proof");
    let st_lean = Command::new(bin_path())
        .args([
            "lean",
            root.join("examples/formal/lean-demo/Proof.lean").to_str().unwrap(),
            "EleganchartDemo.add_zero_roundtrip",
            "--profile",
            "blueprint",
            "--theme",
            "dark",
            "--out",
            lean_out.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(st_lean.success(), "lean Proof.lean failed");
    assert!(lean_out.join("proof.svg").exists());
    assert!(lean_out.join("lemmas.svg").exists());
    assert!(lean_out.join("proof.html").exists());
    assert!(lean_out.join("report.md").exists());

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn cli_help_lists_formats_and_subcommand() {
    let out = Command::new(bin_path())
        .arg("--help")
        .output()
        .expect("Failed running eleganchart --help");
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    for expected in [
        "formats",
        "patternmap",
        "deltaDiagram",
        "swimlane",
        "packet-beta",
        "xychart-beta",
        "pie",
        "wardleyMap",
        "eventModel",
        "deployment",
        "pert",
        "serviceBlueprint",
        "fishbone",
        "traceability",
        "securityMatrix",
        "kanban",
        "flywheel",
        "waterfall",
        "radarChart",
        "heatmap",
        "unitGrid",
        "treemap",
        "funnel",
        "drafftink",
        "drawio",
        "png",
    ] {
        assert!(stdout.contains(expected), "--help missing `{expected}`");
    }
}

#[test]
fn cli_formats_json_and_all_examples_render_to_svg() {
    use std::io::Write;
    use std::process::Stdio;

    let out = Command::new(bin_path())
        .args(["formats", "--json"])
        .output()
        .expect("Failed running eleganchart formats --json");
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["inputFormats"].as_array().unwrap().len(), 7);
    assert_eq!(v["outputFormats"].as_array().unwrap().len(), 8);
    let examples = v["examples"].as_array().unwrap();
    assert!(examples.len() >= 28);

    for ex in examples {
        let name = ex["name"].as_str().unwrap();
        let from = ex["from"].as_str().unwrap();

        let src_out = Command::new(bin_path())
            .args(["formats", name])
            .output()
            .expect("Failed fetching starter example");
        assert!(src_out.status.success(), "eleganchart formats {name} failed");

        let mut child = Command::new(bin_path())
            .args(["render", "-", "--from", from, "--format", "svg"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Failed spawning render for format example");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(&src_out.stdout)
            .unwrap();
        let rendered = child.wait_with_output().unwrap();
        assert!(
            rendered.status.success(),
            "Starter example `{name}` failed to render: {}",
            String::from_utf8_lossy(&rendered.stderr)
        );
        let svg = String::from_utf8(rendered.stdout).unwrap();
        assert!(
            svg.contains("<svg"),
            "Starter example `{name}` did not produce SVG"
        );
    }
}
