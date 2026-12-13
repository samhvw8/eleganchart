use super::external::select_js_runner;
use super::json_v2::parse_json_view;
use super::*;
use crate::tla::ir::{PrintedAs, Rule, RuleKind, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static VIEW_TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn make_temp_dir(prefix: &str) -> PathBuf {
    let base = workspace_root().join("target").join("tla_view_test_tmp");
    std::fs::create_dir_all(&base).unwrap();
    let id = VIEW_TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = base.join(format!("{prefix}-{}-{id}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_state(pairs: Vec<(&str, Value)>, start: bool, breaks: Vec<&str>) -> State {
    State {
        vars: Vars(
            pairs
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        ),
        start,
        breaks: breaks
            .into_iter()
            .map(|b| Rule {
                kind: RuleKind::Invariant,
                name: b.to_string(),
            })
            .collect(),
        ends: Vec::new(),
        past: false,
        excluded: false,
    }
}

fn make_record(pairs: Vec<(&str, Value)>) -> Value {
    Value::Function {
        printed_as: PrintedAs::Record,
        keys: pairs
            .iter()
            .map(|(k, _)| Value::String((*k).to_string()))
            .collect(),
        values: pairs.into_iter().map(|(_, v)| v).collect(),
    }
}

#[test]
fn expr_evaluator_covers_operators_paths_and_builtins() {
    let rm_state = make_record(vec![
        ("rm1", Value::String("prepared".to_string())),
        ("rm2", Value::String("committed".to_string())),
    ]);
    let state_rec = make_record(vec![("pc", Value::String("ready".to_string()))]);
    let msgs = Value::Function {
        printed_as: PrintedAs::Tuple,
        keys: vec![Value::Int(1), Value::Int(2)],
        values: vec![
            make_record(vec![("kind", Value::String("Prepare".to_string()))]),
            make_record(vec![("kind", Value::String("Commit".to_string()))]),
        ],
    };
    let vars = Vars(vec![
        ("rmState".to_string(), rm_state),
        ("state".to_string(), state_rec),
        ("msgs".to_string(), msgs),
        ("epoch".to_string(), Value::Int(2)),
        ("owner".to_string(), Value::String("node-1".to_string())),
    ]);
    let mut ctx = expr::EvalCtx::from_vars(&vars);

    assert_eq!(
        expr::eval_expr(r#"rmState["rm1"] == "prepared""#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"state.pc == "ready" && msgs.len == 2"#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"epoch >= 2 && !(epoch < 1)"#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"epoch > 5 || owner startsWith "node""#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"owner endsWith "-1" && owner contains "de-""#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#""rm1" in keys(rmState) && "committed" in values(rmState)"#, &mut ctx)
            .unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"has(rmState, "rm2") && !has(rmState, "rm3")"#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"len(msgs) == 2 && count(values(rmState), "committed") == 1"#, &mut ctx)
            .unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"any(msgs, m => m.kind == "Commit")"#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );
    assert_eq!(
        expr::eval_expr(r#"all(values(rmState), item != "aborted")"#, &mut ctx).unwrap(),
        expr::ExprVal::Bool(true)
    );

    let rendered = expr::interpolate_template(
        r#"pc={state.pc} ep={epoch + 1} n={len(msgs)} rm1={rmState["rm1"]}"#,
        &mut ctx,
    )
    .unwrap();
    assert_eq!(rendered, "pc=ready ep=3 n=2 rm1=prepared");
}

#[test]
fn json_v1_backward_compat_still_works() {
    let raw = r#"{
      "title": "Legacy V1",
      "state": "{light}",
      "steps": { "Next": "Advance", "Skip": null },
      "group": [
        { "when": { "light": "Green" }, "group": "Go" },
        { "whenAny": [{ "light": "Yellow" }], "group": "Warn" },
        { "default": "Stop" }
      ],
      "colors": { "Go": "teal", "Warn": "yellow", "Stop": "pink" }
    }"#;
    let spec = parse_json_view(raw, "v1.json").unwrap();
    let states = vec![
        make_state(vec![("light", Value::String("Red".into()))], true, vec![]),
        make_state(vec![("light", Value::String("Green".into()))], false, vec![]),
    ];
    let steps = vec![
        Step {
            from: "0".into(),
            to: "1".into(),
            action: "Next".into(),
        },
        Step {
            from: "1".into(),
            to: "0".into(),
            action: "Skip".into(),
        },
    ];
    let ev = evaluate_view(&LoadedView::Json(spec), &states, &steps, &[0, 1], &[1, 0])
        .unwrap();
    assert_eq!(ev.title.as_deref(), Some("Legacy V1"));
    assert_eq!(
        ev.groups.as_deref(),
        Some(&[Some("Stop".into()), Some("Go".into())][..])
    );
    assert_eq!(
        ev.step_labels.as_deref(),
        Some(&[Some("Advance".into()), None][..])
    );
}

#[test]
fn json_v2_features_tiers_badges_roles_and_edges() {
    let raw = r#"{
      "version": 2,
      "title": "V2 Demo ({stateCount} states)",
      "state": "pc={pc}",
      "tier": {
        "by": "pc == \"done\" ? \"Finished\" : \"Running\"",
        "default": "Running"
      },
      "sublabel": "count={x}",
      "group": {
        "match": [
          { "when": "x > 1", "unless": "pc == \"err\"", "group": "High", "color": "teal" },
          { "default": "Low", "color": "tan" }
        ]
      },
      "initial": { "badge": "START", "color": "blue", "group": "Boot" },
      "terminal": { "badge": "DONE" },
      "error": { "badge": "FAIL", "color": "orange", "group": "Broken" },
      "edges": [
        { "when": "action == \"Fail\" && $toError", "label": "Boom!", "style": "critical", "badge": "ERR" },
        { "when": "action == \"Internal\"", "hide": true },
        { "default": "{action}->{to.pc}" }
      ]
    }"#;
    let spec = parse_json_view(raw, "v2.json").unwrap();
    let states = vec![
        make_state(
            vec![("pc", Value::String("init".into())), ("x", Value::Int(0))],
            true,
            vec![],
        ),
        make_state(
            vec![("pc", Value::String("done".into())), ("x", Value::Int(2))],
            false,
            vec![],
        ),
        make_state(
            vec![("pc", Value::String("err".into())), ("x", Value::Int(3))],
            false,
            vec!["Safe"],
        ),
    ];
    let steps = vec![
        Step {
            from: "0".into(),
            to: "1".into(),
            action: "Go".into(),
        },
        Step {
            from: "1".into(),
            to: "2".into(),
            action: "Fail".into(),
        },
        Step {
            from: "0".into(),
            to: "0".into(),
            action: "Internal".into(),
        },
    ];
    let ev = evaluate_view(
        &LoadedView::Json(spec),
        &states,
        &steps,
        &[0, 1, 0],
        &[1, 2, 0],
    )
    .unwrap();

    assert_eq!(ev.title.as_deref(), Some("V2 Demo (3 states)"));
    assert_eq!(
        ev.groups.as_deref(),
        Some(&[Some("Boot".into()), Some("High".into()), Some("Broken".into())][..])
    );
    let shapes = ev.shapes.unwrap();
    assert_eq!(shapes[0].0[0].1, vec!["Running", "pc=init [START]\ncount=0"]);
    assert_eq!(shapes[1].0[0].1, vec!["Finished", "pc=done\ncount=2"]);
    assert_eq!(shapes[2].0[0].1, vec!["Running", "pc=err [FAIL] [DONE]\ncount=3"]);

    assert_eq!(
        ev.step_labels.as_deref(),
        Some(&[Some("Go->done".into()), Some("Boom! [ERR]".into()), None][..])
    );
    assert_eq!(
        ev.edge_styles.as_deref(),
        Some(&[None, Some("critical".into()), None][..])
    );
}

#[test]
fn zero_config_inference_assigns_mode_groups_colors_and_tiers() {
    let states = vec![
        make_state(
            vec![
                ("phase", Value::String("idle".into())),
                ("constCfg", Value::Int(1)),
            ],
            true,
            vec![],
        ),
        make_state(
            vec![
                ("phase", Value::String("committed".into())),
                ("constCfg", Value::Int(1)),
            ],
            false,
            vec![],
        ),
        make_state(
            vec![
                ("phase", Value::String("aborted".into())),
                ("constCfg", Value::Int(1)),
            ],
            false,
            vec!["Safe"],
        ),
    ];
    let steps = vec![
        Step {
            from: "0".into(),
            to: "1".into(),
            action: "Commit".into(),
        },
        Step {
            from: "0".into(),
            to: "2".into(),
            action: "Abort".into(),
        },
    ];
    let ev = evaluate_view(&LoadedView::Default, &states, &steps, &[0, 0], &[1, 2]).unwrap();
    assert!(!ev.colors.is_empty());
    assert_eq!(
        ev.groups.as_deref(),
        Some(&[
            Some("phase: idle".into()),
            Some("phase: committed".into()),
            Some("Error".into())
        ][..])
    );
    let shapes = ev.shapes.unwrap();
    assert_eq!(shapes[0].0[0].1.len(), 2);
    assert!(!shapes[0].0[0].1[1].contains("constCfg"));
}

#[test]
fn js_runner_falls_back_from_node_to_bun_and_deno() {
    let r_bun = select_js_runner(None, |b| b == "bun").unwrap();
    assert_eq!(r_bun.kind, JsRuntimeKind::Bun);
    assert_eq!(r_bun.args("code"), vec!["-e", "code"]);

    let r_deno = select_js_runner(None, |b| b == "deno").unwrap();
    assert_eq!(r_deno.kind, JsRuntimeKind::Deno);
    assert_eq!(r_deno.args("code"), vec!["eval", "--ext=mjs", "code"]);

    let err = select_js_runner(None, |_| false).unwrap_err();
    assert!(err.contains("node, bun, and deno"));
}

#[test]
fn auto_discovery_respects_priority_and_executable_view() {
    let dir = make_temp_dir("discover");
    let spec = dir.join("Proto.tla");
    std::fs::write(&spec, "---- MODULE Proto ----\n====").unwrap();

    assert!(discover_view_for_spec(spec.to_str().unwrap()).is_none());

    let mjs = dir.join("Proto.view.mjs");
    std::fs::write(&mjs, "export const title = 'MJS';").unwrap();
    assert_eq!(discover_view_for_spec(spec.to_str().unwrap()), Some(mjs.clone()));

    let dash_json = dir.join("Proto-view.json");
    std::fs::write(&dash_json, r#"{"title":"Dash"}"#).unwrap();
    assert_eq!(
        discover_view_for_spec(spec.to_str().unwrap()),
        Some(dash_json.clone())
    );

    let dot_json = dir.join("Proto.view.json");
    std::fs::write(&dot_json, r#"{"title":"Dot"}"#).unwrap();
    assert_eq!(discover_view_for_spec(spec.to_str().unwrap()), Some(dot_json));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
#[cfg(unix)]
fn external_executable_plugin_protocol_works_and_reports_errors() {
    use std::os::unix::fs::PermissionsExt;

    let dir = make_temp_dir("plugin");
    let ok_plugin = dir.join("custom.view");
    std::fs::write(
        &ok_plugin,
        r#"#!/bin/sh
cat >/dev/null
cat <<'EOF'
{
  "title": "Plugin View",
  "colors": { "Alpha": "blue", "Beta": "teal" },
  "shapes": ["S0", ["Tier1", "S1"]],
  "step_labels": ["Go"],
  "groups": ["Alpha", "Beta"],
  "edge_styles": ["bold"]
}
EOF
"#,
    )
    .unwrap();
    std::fs::set_permissions(&ok_plugin, std::fs::Permissions::from_mode(0o755)).unwrap();

    let loaded = load_view(Some(ok_plugin.to_str().unwrap())).unwrap();
    let states = vec![
        make_state(vec![("x", Value::Int(0))], true, vec![]),
        make_state(vec![("x", Value::Int(1))], false, vec![]),
    ];
    let steps = vec![Step {
        from: "0".into(),
        to: "1".into(),
        action: "Next".into(),
    }];
    let ev = evaluate_view(&loaded, &states, &steps, &[0], &[1]).unwrap();
    assert_eq!(ev.title.as_deref(), Some("Plugin View"));
    assert_eq!(ev.shapes.as_ref().unwrap()[1].0[0].1, vec!["Tier1", "S1"]);
    assert_eq!(
        ev.step_labels.as_deref(),
        Some(&[Some("Go".into())][..])
    );
    assert_eq!(
        ev.edge_styles.as_deref(),
        Some(&[Some("bold".into())][..])
    );

    let bad_plugin = dir.join("bad.view");
    std::fs::write(&bad_plugin, "#!/bin/sh\necho 'boom' >&2\nexit 2\n").unwrap();
    std::fs::set_permissions(&bad_plugin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let err = evaluate_view(
        &load_view(Some(bad_plugin.to_str().unwrap())).unwrap(),
        &states,
        &steps,
        &[0],
        &[1],
    )
    .unwrap_err();
    assert!(err.contains("exited with status Some(2)"));
    assert!(err.contains("boom"));

    let bad_json_plugin = dir.join("badjson.view");
    std::fs::write(&bad_json_plugin, "#!/bin/sh\necho 'not-json'\n").unwrap();
    std::fs::set_permissions(&bad_json_plugin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let err2 = evaluate_view(
        &load_view(Some(bad_json_plugin.to_str().unwrap())).unwrap(),
        &states,
        &steps,
        &[0],
        &[1],
    )
    .unwrap_err();
    assert!(err2.contains("Invalid JSON returned by view plugin"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn example_json_views_parse_and_match_mjs_semantics() {
    let root = workspace_root();
    let tpc = load_view(Some(
        root.join("examples/formal/tpc-view.json").to_str().unwrap(),
    ))
    .unwrap();
    let lock = load_view(Some(
        root.join("examples/formal/lock-view.json").to_str().unwrap(),
    ))
    .unwrap();
    let traffic = load_view(Some(
        root.join("examples/formal/traffic-view.json")
            .to_str()
            .unwrap(),
    ))
    .unwrap();

    let tpc_states = vec![
        make_state(
            vec![
                ("tmState", Value::String("init".into())),
                ("rm1", Value::String("working".into())),
                ("rm2", Value::String("working".into())),
            ],
            true,
            vec![],
        ),
        make_state(
            vec![
                ("tmState", Value::String("committed".into())),
                ("rm1", Value::String("committed".into())),
                ("rm2", Value::String("committed".into())),
            ],
            false,
            vec![],
        ),
    ];
    let tpc_ev = evaluate_view(&tpc, &tpc_states, &[], &[], &[]).unwrap();
    assert_eq!(
        tpc_ev.groups.as_deref(),
        Some(&[Some("Working".into()), Some("Committed".into())][..])
    );
    assert_eq!(
        tpc_ev.shapes.as_ref().unwrap()[0].0[0].1[0],
        "TM:init\nRM1:working · RM2:working"
    );

    let lock_states = vec![
        make_state(
            vec![
                ("owner", Value::String("none".into())),
                ("epoch", Value::Int(0)),
                ("c1", Value::String("waiting".into())),
                ("c2", Value::String("idle".into())),
            ],
            false,
            vec![],
        ),
        make_state(
            vec![
                ("owner", Value::String("c2".into())),
                ("epoch", Value::Int(1)),
                ("c1", Value::String("idle".into())),
                ("c2", Value::String("holding".into())),
            ],
            false,
            vec![],
        ),
    ];
    let lock_ev = evaluate_view(&lock, &lock_states, &[], &[], &[]).unwrap();
    assert_eq!(
        lock_ev.groups.as_deref(),
        Some(&[Some("Contending".into()), Some("C2 Holds Lease".into())][..])
    );

    let traffic_states = vec![
        make_state(vec![("light", Value::String("Green".into()))], false, vec![]),
        make_state(vec![("light", Value::String("Yellow".into()))], false, vec![]),
        make_state(vec![("light", Value::String("Red".into()))], true, vec![]),
    ];
    let traffic_ev = evaluate_view(&traffic, &traffic_states, &[], &[], &[]).unwrap();
    assert_eq!(
        traffic_ev.groups.as_deref(),
        Some(&[Some("Proceed".into()), Some("Caution".into()), Some("Stop".into())][..])
    );
}
