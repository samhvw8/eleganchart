pub mod expr;
mod external;
mod infer;
mod json_v2;

#[cfg(test)]
mod tests;

pub use external::{JsRunner, JsRuntimeKind};
pub use infer::infer_zero_config_view;
pub use json_v2::JsonViewSpec;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::tla::ir::{list_words, show, Shape, State, Step, Value, Vars};
use external::{evaluate_mjs_view, evaluate_plugin_view};
use json_v2::{evaluate_json_view, parse_json_view};

pub const THEME_COLORS: [&str; 7] = [
    "blue", "orange", "purple", "yellow", "teal", "tan", "pink",
];

#[derive(Debug, Clone, Default)]
pub struct EvaluatedView {
    pub title: Option<String>,
    pub colors: Vec<(String, String)>,
    pub shapes: Option<Vec<Shape>>,
    pub step_labels: Option<Vec<Option<String>>>,
    pub groups: Option<Vec<Option<String>>>,
    pub badges: Option<Vec<Vec<String>>>,
    pub edge_styles: Option<Vec<Option<String>>>,
}

#[derive(Debug, Clone)]
pub enum LoadedView {
    Default,
    Json(JsonViewSpec),
    Mjs(String),
    Plugin {
        path: String,
        interpreter: Option<String>,
    },
}

fn is_executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.is_file()
            && std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

pub fn discover_view_for_spec(spec_file: &str) -> Option<PathBuf> {
    let spec_path = Path::new(spec_file);
    let dir = spec_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stem = spec_path.file_stem()?.to_str().filter(|s| !s.is_empty())?;

    for ext in [".view.json", "-view.json", ".view.mjs", "-view.mjs"] {
        let p = dir.join(format!("{stem}{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    for ext in [".view", "-view"] {
        let p = dir.join(format!("{stem}{ext}"));
        if is_executable_file(&p) {
            return Some(p);
        }
    }
    None
}

pub fn load_view_for_spec(
    view_file: Option<&str>,
    spec_file: Option<&str>,
) -> Result<LoadedView, String> {
    if let Some(explicit) = view_file {
        return load_view(Some(explicit));
    }
    if let Some(discovered) = spec_file.and_then(discover_view_for_spec) {
        return load_view(Some(&discovered.to_string_lossy()));
    }
    Ok(LoadedView::Default)
}

pub fn load_view(view_file: Option<&str>) -> Result<LoadedView, String> {
    let Some(path_str) = view_file else {
        return Ok(LoadedView::Default);
    };
    let path = Path::new(path_str);
    if !path.exists() {
        return Err(format!("Cannot find the view file {path_str}."));
    }
    let lower = path_str.to_ascii_lowercase();
    if lower.ends_with(".json") {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed reading view file {path_str}: {e}"))?;
        return Ok(LoadedView::Json(parse_json_view(&raw, path_str)?));
    }
    let abs = std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .into_owned();
    if lower.ends_with(".mjs") || lower.ends_with(".js") || lower.ends_with(".cjs") {
        return Ok(LoadedView::Mjs(abs));
    }
    let interpreter = if is_executable_file(Path::new(&abs)) {
        None
    } else if lower.ends_with(".py") {
        Some("python3".to_string())
    } else if lower.ends_with(".sh") {
        Some("sh".to_string())
    } else {
        return Err(format!(
            "The view file {path_str} is not a .json or .mjs/.js view and is not executable."
        ));
    };
    Ok(LoadedView::Plugin {
        path: abs,
        interpreter,
    })
}

pub fn value_to_json(v: &Value) -> JsonValue {
    match v {
        Value::Bool(b) => JsonValue::Bool(*b),
        Value::Int(n) => JsonValue::Number((*n).into()),
        Value::String(s) | Value::Model(s) => JsonValue::String(s.clone()),
        Value::Interval { lo, hi } => JsonValue::Array((*lo..=*hi).map(|k| k.into()).collect()),
        Value::Set(members) => JsonValue::Array(members.iter().map(value_to_json).collect()),
        Value::Function { keys, values, .. } => {
            let mut map = JsonMap::new();
            for (k, val) in keys.iter().zip(values.iter()) {
                let kj = value_to_json(k);
                let key_str = kj.as_str().map(str::to_string).unwrap_or_else(|| kj.to_string());
                map.insert(key_str, value_to_json(val));
            }
            JsonValue::Object(map)
        }
    }
}

pub fn vars_to_json(vars: &Vars) -> JsonValue {
    JsonValue::Object(
        vars.iter()
            .map(|(name, val)| (name.to_string(), value_to_json(val)))
            .collect(),
    )
}

pub(super) fn value_to_template_str(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::String(s) | Value::Model(s) => s.clone(),
        other => show(other),
    }
}

pub(super) fn validate_color(group_name: &str, color: &str) -> Result<(), String> {
    if THEME_COLORS.contains(&color) {
        return Ok(());
    }
    let allowed: Vec<String> = THEME_COLORS.iter().map(|s| (*s).to_string()).collect();
    Err(format!(
        "The view's colors give {:?} the color {:?}. Give each group {}.",
        group_name,
        color,
        list_words(&allowed, "or")
    ))
}

pub(super) fn compute_degrees(n: usize, from_idx: &[usize], to_idx: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let mut in_deg = vec![0usize; n];
    let mut out_deg = vec![0usize; n];
    for (&f, &t) in from_idx.iter().zip(to_idx.iter()) {
        if f < n {
            out_deg[f] += 1;
        }
        if t < n {
            in_deg[t] += 1;
        }
    }
    (in_deg, out_deg)
}

pub(super) fn title_case_word(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
    }
}

pub(super) fn semantic_color_for_label(label: &str, used: &BTreeSet<String>, fallback_idx: usize) -> String {
    let lower = label.to_ascii_lowercase();
    const RULES: [(&[&str], &str); 7] = [
        (&["error", "fail", "abort", "broken", "deadlock", "bad", "crash"], "orange"),
        (&["red", "stop", "reject", "deny", "block"], "pink"),
        (&["warn", "yellow", "caution", "wait", "pending", "contend"], "yellow"),
        (&["commit", "green", "done", "ok", "hold", "proceed", "active", "success"], "teal"),
        (&["init", "start", "prepare", "work"], "blue"),
        (&["terminal", "final", "lock"], "purple"),
        (&["idle", "none", "other"], "tan"),
    ];
    if lower.contains("commit") && lower.contains("phase") {
        return "purple".to_string();
    }
    for (keys, color) in RULES {
        if keys.iter().any(|k| lower.contains(k)) {
            return color.to_string();
        }
    }
    (0..THEME_COLORS.len())
        .map(|off| THEME_COLORS[(fallback_idx + off) % THEME_COLORS.len()])
        .find(|c| !used.contains(*c))
        .unwrap_or(THEME_COLORS[fallback_idx % THEME_COLORS.len()])
        .to_string()
}

pub(super) fn register_color(
    colors: &mut Vec<(String, String)>,
    color_map: &mut BTreeMap<String, String>,
    group: &str,
    color: String,
) {
    if !color_map.contains_key(group) {
        color_map.insert(group.to_string(), color.clone());
        colors.push((group.to_string(), color));
    }
}

pub fn is_valid_label(s: &str) -> bool {
    if s.is_empty() || s.contains("[object Object]") {
        return false;
    }
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    for word in ["undefined", "NaN"] {
        let mut start = 0;
        while let Some(pos) = s[start..].find(word) {
            let abs = start + pos;
            let before_ok = s[..abs].chars().next_back().is_none_or(|c| !is_ident(c));
            let after_ok = s[abs + word.len()..].chars().next().is_none_or(|c| !is_ident(c));
            if before_ok && after_ok {
                return false;
            }
            start = abs + 1;
        }
    }
    true
}

pub fn evaluate_view(
    loaded: &LoadedView,
    states: &[State],
    steps: &[Step],
    from_idx: &[usize],
    to_idx: &[usize],
) -> Result<EvaluatedView, String> {
    match loaded {
        LoadedView::Default => Ok(infer_zero_config_view(states, steps, from_idx, to_idx)),
        LoadedView::Mjs(path) => evaluate_mjs_view(path, states, steps, from_idx, to_idx),
        LoadedView::Plugin { path, interpreter } => evaluate_plugin_view(
            path,
            interpreter.as_deref(),
            states,
            steps,
            from_idx,
            to_idx,
        ),
        LoadedView::Json(spec) => evaluate_json_view(spec, states, steps, from_idx, to_idx),
    }
}
