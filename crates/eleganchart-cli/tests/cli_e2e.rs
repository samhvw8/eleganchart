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
fn cli_presets_json_works() {
    let out = Command::new(bin_path())
        .args(["presets", "--json"])
        .output()
        .expect("Failed running eleganchart presets --json");
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let presets = v["presets"].as_array().unwrap();
    assert_eq!(presets.len(), 15);
    assert!(stdout.contains("spec-bands"));
    assert!(stdout.contains("pattern-ink"));
    assert!(stdout.contains("c4"));
}

#[test]
fn cli_render_svg_and_html() {
    let root = repo_root();
    let tmp = scratch_dir();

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

    let _ = fs::remove_dir_all(&tmp);
}
