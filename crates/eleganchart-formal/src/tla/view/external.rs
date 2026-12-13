use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;
use serde_json::Value as JsonValue;

use crate::tla::ir::{state_text, Shape, State, Step, Vars};

use super::{compute_degrees, is_valid_label, validate_color, vars_to_json, EvaluatedView};

const NODE_VIEW_BRIDGE: &str = r#"
import fs from "node:fs";
import { pathToFileURL } from "node:url";
import { inspect } from "node:util";

const THEME_COLORS = ["blue", "orange", "purple", "yellow", "teal", "tan", "pink"];
const VIEW_EXPORTS = ["state", "step", "group", "colors", "title"];
const list = (items, and = "and") =>
  items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} ${and} ${items.at(-1)}`;
const isPlainObject = (v) =>
  typeof v === "object" && v !== null && [Object.prototype, null].includes(Object.getPrototypeOf(v));
const literal = (v) =>
  typeof v === "string" ? JSON.stringify(v) : inspect(v, { breakLength: Infinity });

async function main() {
  const input = JSON.parse(fs.readFileSync(0, "utf8"));
  const view = await import(pathToFileURL(input.viewPath).href);
  const extra = Object.keys(view).filter((k) => !VIEW_EXPORTS.includes(k));
  if (extra.length) {
    throw new Error(`The view exports ${list(extra)}, which the command does not read. Export only ${list(VIEW_EXPORTS)}.`);
  }
  const wrong = [];
  const pick = (name, kind, ok) => {
    const v = view[name];
    if (v === undefined || ok(v)) return v;
    wrong.push(`${name} must be ${kind}`);
  };
  const stateFn = pick("state", "a function", (v) => typeof v === "function");
  const stepFn = pick("step", "a function", (v) => typeof v === "function");
  const groupFn = pick("group", "a function", (v) => typeof v === "function");
  const exportedColors = pick("colors", "a plain object", isPlainObject);
  const title = pick("title", "a string", (v) => typeof v === "string");
  if (wrong.length) throw new Error(`The view's ${list(wrong)}.`);
  if (groupFn !== undefined && exportedColors === undefined) {
    throw new Error("The view exports group() but no colors. Give each group a color in colors.");
  }
  const colors = Object.create(null);
  const colorEntries = [];
  const bad = [];
  for (const [name, color] of Object.entries(exportedColors ?? {})) {
    if (typeof color === "string" && THEME_COLORS.includes(color)) {
      colors[name] = color;
      colorEntries.push([name, color]);
    } else {
      bad.push(`${JSON.stringify(name)} the color ${literal(color)}`);
    }
  }
  if (bad.length) {
    throw new Error(`The view's colors give ${list(bad)}. Give each group ${list(THEME_COLORS, "or")}.`);
  }
  const statesOut = stateFn
    ? input.states.map((vars) => {
        const res = stateFn(vars);
        if (res === undefined) return { kind: "undef" };
        if (typeof res === "object" && res !== null && !Array.isArray(res)) {
          return { kind: "regions", entries: Object.entries(res) };
        }
        return { kind: "single", value: res };
      })
    : null;
  const stepsOut = stepFn
    ? input.steps.map((st) => {
        const res = stepFn(st.action, input.states[st.from], input.states[st.to]);
        if (res === undefined) throw new Error(`The view's step() returned undefined for the step ${st.action}.`);
        return res;
      })
    : null;
  const groupsOut = groupFn
    ? input.states.map((vars) => {
        const g = groupFn(vars);
        if (g === undefined) return null;
        const key = typeof g === "symbol" ? g : String(g);
        if (!Object.hasOwn(colors, key)) {
          throw new Error(`The view's group() returned ${literal(g)}, which colors does not name. Give each group a color in colors.`);
        }
        return String(g);
      })
    : null;
  process.stdout.write(JSON.stringify({ title: title ?? null, colors: colorEntries, states: statesOut, steps: stepsOut, groups: groupsOut }));
}

main().catch((err) => {
  process.stderr.write(err?.message ? String(err.message) : String(err));
  process.exit(1);
});
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsRuntimeKind { Node, Bun, Deno }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsRunner {
    pub kind: JsRuntimeKind,
    pub bin: String,
}

impl JsRunner {
    pub fn args<'a>(&self, bridge_code: &'a str) -> Vec<&'a str> {
        match self.kind {
            JsRuntimeKind::Node => vec!["--input-type=module", "-e", bridge_code],
            JsRuntimeKind::Bun => vec!["-e", bridge_code],
            JsRuntimeKind::Deno => vec!["eval", "--ext=mjs", bridge_code],
        }
    }
}

fn push_mise_install_bins(out: &mut Vec<String>, home: &Path, tool: &str) {
    let Ok(entries) = std::fs::read_dir(home.join(".local/share/mise/installs")) else { return };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == tool || n.contains(tool)))
        .collect();
    dirs.sort();
    for dir in dirs {
        for sub in ["global", "latest", "lts"] {
            out.push(dir.join(sub).join("bin").join(tool).to_string_lossy().into_owned());
        }
        if let Ok(versions) = std::fs::read_dir(&dir) {
            let mut ver_paths: Vec<PathBuf> = versions.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()).collect();
            ver_paths.sort();
            ver_paths.reverse();
            out.extend(ver_paths.into_iter().map(|vp| vp.join("bin").join(tool).to_string_lossy().into_owned()));
        }
    }
}

fn candidate_bins_for(kind: JsRuntimeKind, home: Option<&Path>) -> Vec<String> {
    let (name, extra_dir) = match kind {
        JsRuntimeKind::Node => ("node", None),
        JsRuntimeKind::Bun => ("bun", Some(".bun/bin")),
        JsRuntimeKind::Deno => ("deno", Some(".deno/bin")),
    };
    let mut out = vec![name.to_string()];
    if let Some(h) = home {
        out.push(h.join(".local/share/mise/shims").join(name).to_string_lossy().into_owned());
        if let Some(ed) = extra_dir {
            out.push(h.join(ed).join(name).to_string_lossy().into_owned());
        }
        push_mise_install_bins(&mut out, h, name);
    }
    out
}

pub(super) fn select_js_runner<F>(home: Option<&Path>, mut probe: F) -> Result<JsRunner, String>
where
    F: FnMut(&str) -> bool,
{
    for kind in [JsRuntimeKind::Node, JsRuntimeKind::Bun, JsRuntimeKind::Deno] {
        if let Some(bin) = candidate_bins_for(kind, home).into_iter().find(|c| probe(c)) {
            return Ok(JsRunner { kind, bin });
        }
    }
    Err("No JavaScript runtime found for .mjs/.js view (tried node, bun, and deno). Use a .view.json or executable plugin instead.".to_string())
}

fn probe_binary_available(bin: &str) -> bool {
    Command::new(bin).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ColorsField {
    Pairs(Vec<[String; 2]>),
    Map(BTreeMap<String, String>),
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum BridgeShape {
    Undef,
    Single { value: JsonValue },
    Regions { entries: Vec<(String, JsonValue)> },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ShapeItem {
    Bridge(BridgeShape),
    Regions(BTreeMap<String, JsonValue>),
    Single(JsonValue),
}

#[derive(Deserialize)]
struct RawEvalResponse {
    title: Option<String>,
    colors: Option<ColorsField>,
    #[serde(alias = "states")]
    shapes: Option<Vec<ShapeItem>>,
    #[serde(alias = "stepLabels", alias = "steps", alias = "edges")]
    step_labels: Option<Vec<JsonValue>>,
    groups: Option<Vec<Option<String>>>,
    badges: Option<Vec<Vec<JsonValue>>>,
    #[serde(alias = "edgeStyles")]
    edge_styles: Option<Vec<JsonValue>>,
}

fn parse_node_path_val(v: &JsonValue, vars: &Vars) -> Result<Vec<String>, String> {
    let bad = || {
        format!(
            "The view's state() returned {v} for the state {}. Return a string, an array of strings, or an object of those.",
            state_text(vars)
        )
    };
    match v {
        JsonValue::String(s) if is_valid_label(s) => Ok(vec![s.clone()]),
        JsonValue::Array(arr) if !arr.is_empty() => arr
            .iter()
            .map(|x| x.as_str().filter(|s| is_valid_label(s)).map(str::to_string).ok_or_else(bad))
            .collect(),
        _ => Err(bad()),
    }
}

fn parse_evaluated_view_response(
    raw_bytes: &[u8],
    states: &[State],
    steps: &[Step],
    source_label: &str,
) -> Result<EvaluatedView, String> {
    let resp: RawEvalResponse = serde_json::from_slice(raw_bytes)
        .map_err(|e| format!("Invalid JSON returned by {source_label}: {e}"))?;

    let mut colors = Vec::new();
    let mut color_keys = BTreeSet::new();
    if let Some(cf) = resp.colors {
        let pairs: Vec<(String, String)> = match cf {
            ColorsField::Pairs(ps) => ps.into_iter().map(|[k, v]| (k, v)).collect(),
            ColorsField::Map(m) => m.into_iter().collect(),
        };
        for (k, v) in pairs {
            validate_color(&k, &v)?;
            color_keys.insert(k.clone());
            colors.push((k, v));
        }
    }

    let shapes = if let Some(items) = resp.shapes {
        if items.len() != states.len() {
            return Err(format!("The {source_label} returned {} shapes/states, expected {}.", items.len(), states.len()));
        }
        let mut out = Vec::with_capacity(items.len());
        for (i, item) in items.into_iter().enumerate() {
            let vars = &states[i].vars;
            let pairs = match item {
                ShapeItem::Bridge(BridgeShape::Undef) => {
                    return Err(format!(
                        "The view's state() returned undefined for the state {}. Return a string, an array of strings, or an object of those.",
                        state_text(vars)
                    ));
                }
                ShapeItem::Bridge(BridgeShape::Single { value }) | ShapeItem::Single(value) => {
                    vec![(String::new(), parse_node_path_val(&value, vars)?)]
                }
                ShapeItem::Bridge(BridgeShape::Regions { entries }) => {
                    if entries.is_empty() {
                        return Err(format!("The view's state() returned {{}} for the state {}.", state_text(vars)));
                    }
                    entries.into_iter().map(|(r, v)| Ok((r, parse_node_path_val(&v, vars)?))).collect::<Result<_, String>>()?
                }
                ShapeItem::Regions(obj) => {
                    if obj.is_empty() {
                        return Err(format!("The view's state() returned {{}} for the state {}.", state_text(vars)));
                    }
                    obj.into_iter().map(|(r, v)| Ok((r, parse_node_path_val(&v, vars)?))).collect::<Result<_, String>>()?
                }
            };
            out.push(Shape(pairs));
        }
        Some(out)
    } else {
        None
    };

    let step_labels = if let Some(items) = resp.step_labels {
        if items.len() != steps.len() {
            return Err(format!("The {source_label} returned {} step labels, expected {}.", items.len(), steps.len()));
        }
        Some(items.into_iter().enumerate().map(|(j, item)| match item {
            JsonValue::Null => Ok(None),
            JsonValue::String(s) if is_valid_label(&s) => Ok(Some(s)),
            other => Err(format!("The view's step() returned {other} for the step {}.", steps[j].action)),
        }).collect::<Result<Vec<_>, _>>()?)
    } else {
        None
    };

    let groups = if let Some(items) = resp.groups {
        if items.len() != states.len() {
            return Err(format!("The {source_label} returned {} groups, expected {}.", items.len(), states.len()));
        }
        for g in items.iter().flatten() {
            if !color_keys.is_empty() && !color_keys.contains(g) {
                return Err(format!("The view's group() returned {g:?}, which colors does not name. Give each group a color in colors."));
            }
        }
        Some(items)
    } else {
        None
    };

    Ok(EvaluatedView {
        title: resp.title,
        colors,
        shapes,
        step_labels,
        groups,
        badges: resp.badges.map(|rows| rows.into_iter().map(|r| r.into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).collect()),
        edge_styles: resp.edge_styles.map(|arr| arr.into_iter().map(|v| v.as_str().map(str::to_string)).collect()),
    })
}

fn run_external_command(
    mut cmd: Command,
    payload: &serde_json::Value,
    spawn_err: &str,
    label: &str,
    raw_stderr_on_fail: bool,
) -> Result<Vec<u8>, String> {
    let body = serde_json::to_string(payload).map_err(|e| format!("Failed serializing {label} payload: {e}"))?;
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{spawn_err}: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(body.as_bytes()).map_err(|e| format!("Failed writing to {label}: {e}"))?;
    }
    let output = child.wait_with_output().map_err(|e| format!("Failed waiting for {label}: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if raw_stderr_on_fail && !stderr.is_empty() {
            stderr
        } else if stderr.is_empty() {
            format!("{label} exited with status {:?}.", output.status.code())
        } else {
            format!("{label} exited with status {:?}: {stderr}", output.status.code())
        });
    }
    Ok(output.stdout)
}

pub(super) fn evaluate_mjs_view(
    view_path: &str,
    states: &[State],
    steps: &[Step],
    from_idx: &[usize],
    to_idx: &[usize],
) -> Result<EvaluatedView, String> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let runner = select_js_runner(home.as_deref(), probe_binary_available)?;
    let mut cmd = Command::new(&runner.bin);
    cmd.args(runner.args(NODE_VIEW_BRIDGE));
    let payload = serde_json::json!({
        "viewPath": view_path,
        "states": states.iter().map(|s| vars_to_json(&s.vars)).collect::<Vec<_>>(),
        "steps": steps.iter().enumerate().map(|(j, st)| serde_json::json!({
            "action": st.action, "from": from_idx[j], "to": to_idx[j],
        })).collect::<Vec<_>>(),
    });
    let stdout = run_external_command(cmd, &payload, &format!("Cannot run JS runtime ({}) for --view {view_path}", runner.bin), "JS view bridge", true)?;
    parse_evaluated_view_response(&stdout, states, steps, "JS view bridge")
}

pub(super) fn evaluate_plugin_view(
    view_path: &str,
    interpreter: Option<&str>,
    states: &[State],
    steps: &[Step],
    from_idx: &[usize],
    to_idx: &[usize],
) -> Result<EvaluatedView, String> {
    let (in_deg, out_deg) = compute_degrees(states.len(), from_idx, to_idx);
    let mut seen = BTreeSet::new();
    let var_names: Vec<String> = states.iter().flat_map(|s| s.vars.iter().map(|(k, _)| k.to_string())).filter(|k| seen.insert(k.clone())).collect();
    let payload = serde_json::json!({
        "protocol": "eleganchart-tla-view/v1",
        "viewPath": view_path,
        "vars": var_names,
        "states": states.iter().enumerate().map(|(i, s)| {
            let breaks: Vec<&str> = s.breaks.iter().map(|r| r.name.as_str()).collect();
            let ends: Vec<&str> = s.ends.iter().map(|r| r.name.as_str()).collect();
            serde_json::json!({
                "index": i, "vars": vars_to_json(&s.vars), "start": s.start, "breaks": breaks, "ends": ends,
                "past": s.past, "excluded": s.excluded, "inDegree": in_deg[i], "outDegree": out_deg[i],
                "terminal": out_deg[i] == 0, "error": !breaks.is_empty() || !ends.is_empty(),
            })
        }).collect::<Vec<_>>(),
        "steps": steps.iter().enumerate().map(|(j, st)| {
            let (fi, ti) = (from_idx[j], to_idx[j]);
            serde_json::json!({
                "index": j, "action": st.action, "from": fi, "to": ti,
                "fromVars": vars_to_json(&states[fi].vars), "toVars": vars_to_json(&states[ti].vars),
            })
        }).collect::<Vec<_>>(),
    });
    let cmd = match interpreter {
        Some(interp) => { let mut c = Command::new(interp); c.arg(view_path); c }
        None => Command::new(view_path),
    };
    let label = format!("view plugin {view_path}");
    let stdout = run_external_command(cmd, &payload, &format!("Cannot execute view plugin {view_path}"), &label, false)?;
    parse_evaluated_view_response(&stdout, states, steps, &label)
}
