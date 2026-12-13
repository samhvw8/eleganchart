use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{key, Shape, State, Step, Value, Vars};

use super::{
    compute_degrees, register_color, semantic_color_for_label, title_case_word,
    value_to_template_str, EvaluatedView,
};

fn mode_name_bonus(name: &str) -> i32 {
    let lower = name.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "state" | "phase" | "mode" | "status" | "stage" | "pc" | "light" | "owner"
    ) {
        40
    } else if ["state", "phase", "mode", "status", "stage"]
        .iter()
        .any(|suf| lower.ends_with(suf))
    {
        30
    } else if matches!(lower.as_str(), "role" | "step" | "s" | "lock") {
        20
    } else {
        0
    }
}

fn infer_dominant_mode_var(states: &[State]) -> Option<String> {
    let mut seen = BTreeSet::new();
    let mut var_names = Vec::new();
    for s in states {
        for (k, _) in s.vars.iter() {
            if seen.insert(k.to_string()) {
                var_names.push(k.to_string());
            }
        }
    }

    var_names
        .into_iter()
        .filter_map(|name| {
            let mut distinct = BTreeSet::new();
            let mut all_symbolic = true;
            for s in states {
                let v = s.vars.get(&name)?;
                match v {
                    Value::String(_) | Value::Model(_) => {}
                    Value::Bool(_) | Value::Int(_) => all_symbolic = false,
                    _ => return None,
                }
                distinct.insert(key(v));
                if distinct.len() > 7 {
                    return None;
                }
            }
            if distinct.len() < 2 {
                return None;
            }
            let score = mode_name_bonus(&name)
                + if all_symbolic { 25 } else { 0 }
                + if distinct.len() <= 5 { 10 } else { 0 };
            Some(((score, Reverse(name.len())), name))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, name)| name)
}

fn format_compact_vars(vars: &Vars, constant_vars: &BTreeSet<String>) -> String {
    let mut chosen: Vec<(&str, &Value)> = vars
        .iter()
        .filter(|(k, _)| !constant_vars.contains(*k))
        .collect();
    if chosen.is_empty() {
        chosen = vars.iter().collect();
    }
    if chosen.len() == 1 {
        return value_to_template_str(chosen[0].1);
    }
    chosen
        .iter()
        .map(|(k, v)| format!("{k}:{}", value_to_template_str(v)))
        .collect::<Vec<_>>()
        .chunks(2)
        .map(|chunk| chunk.join(" · "))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn infer_zero_config_view(
    states: &[State],
    steps: &[Step],
    from_idx: &[usize],
    to_idx: &[usize],
) -> EvaluatedView {
    let n = states.len();
    if n == 0 {
        return EvaluatedView::default();
    }

    let (_, out_deg) = compute_degrees(n, from_idx, to_idx);

    let mut distinct_per_var: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for s in states {
        for (k, v) in s.vars.iter() {
            distinct_per_var
                .entry(k.to_string())
                .or_default()
                .insert(key(v));
        }
    }
    let constant_vars: BTreeSet<String> = distinct_per_var
        .into_iter()
        .filter(|(_, vals)| vals.len() <= 1)
        .map(|(k, _)| k)
        .collect();

    let mode_var = infer_dominant_mode_var(states);
    let mut colors = Vec::new();
    let mut color_map = BTreeMap::new();
    let mut used_palette = BTreeSet::new();
    let mut groups = Vec::with_capacity(n);
    let mut shapes = Vec::with_capacity(n);
    let mut badges = Vec::with_capacity(n);

    for (i, s) in states.iter().enumerate() {
        let is_error = !s.breaks.is_empty() || !s.ends.is_empty();
        let is_terminal = out_deg[i] == 0;

        let group_name = if is_error {
            "Error".to_string()
        } else if let Some(ref mv) = mode_var {
            let val = s
                .vars
                .get(mv)
                .map(value_to_template_str)
                .unwrap_or_else(|| "Other".to_string());
            if states[0].vars.len() == 1 {
                title_case_word(&val)
            } else {
                format!("{mv}: {val}")
            }
        } else if s.start {
            "Initial".to_string()
        } else if is_terminal {
            "Terminal".to_string()
        } else {
            "Active".to_string()
        };

        if !color_map.contains_key(&group_name) {
            let c = semantic_color_for_label(&group_name, &used_palette, colors.len());
            used_palette.insert(c.clone());
            register_color(&mut colors, &mut color_map, &group_name, c);
        }

        let badge = match (s.start, is_error, is_terminal && n > 1) {
            (true, true, _) => Some("INIT·ERR"),
            (false, true, _) => Some("ERR"),
            (true, false, _) if n > 1 => Some("INIT"),
            (false, false, true) => Some("END"),
            _ => None,
        };
        badges.push(badge.into_iter().map(str::to_string).collect::<Vec<_>>());

        let label = format_compact_vars(&s.vars, &constant_vars);
        let path = if n > 1 {
            let tier = if group_name != label {
                group_name.clone()
            } else {
                format!("Phase: {group_name}")
            };
            vec![tier, label]
        } else {
            vec![label]
        };
        shapes.push(Shape(vec![(String::new(), path)]));
        groups.push(Some(group_name));
    }

    EvaluatedView {
        title: None,
        colors,
        shapes: Some(shapes),
        step_labels: (!steps.is_empty())
            .then(|| steps.iter().map(|st| Some(st.action.clone())).collect()),
        groups: Some(groups),
        badges: badges.iter().any(|b| !b.is_empty()).then_some(badges),
        edge_styles: None,
    }
}
