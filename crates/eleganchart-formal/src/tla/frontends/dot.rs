use std::collections::{BTreeMap, BTreeSet};

use crate::tla::frontends::value::parse_value;
use crate::tla::ir::{Graph, State, Step, Value, Vars};

fn unescape_dot(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('\n' | '\r' | '\u{2028}' | '\u{2029}') => {}
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

pub fn parse_state_with_cache(
    label: &str,
    cache: &mut BTreeMap<String, (String, Value)>,
) -> Result<Vars, String> {
    let trimmed = label.strip_prefix("/\\ ").unwrap_or(label);
    let mut pairs = Vec::new();
    for part in trimmed.split("\n/\\ ") {
        if let Some(pair) = cache.get(part) {
            pairs.push(pair.clone());
            continue;
        }
        let eq_pos = part.find('=');
        let pair = if let Some(eq) = eq_pos {
            let name = part[..eq].trim_end();
            if !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                let val_str = part[eq + 1..].trim_start();
                let val = parse_value(val_str)?;
                (name.to_string(), val)
            } else {
                return Err(format!("cannot read the TLC state line \"{part}\""));
            }
        } else {
            return Err(format!("cannot read the TLC state line \"{part}\""));
        };
        cache.insert(part.to_string(), pair.clone());
        pairs.push(pair);
    }
    Ok(Vars(pairs))
}

pub fn parse_state(label: &str) -> Result<Vars, String> {
    let mut cache = BTreeMap::new();
    parse_state_with_cache(label, &mut cache)
}

pub fn split_lines(text: &str) -> Vec<&str> {
    let trimmed = text.strip_suffix('\r').unwrap_or(text);
    trimmed.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect()
}

fn parse_signed_int_prefix(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut i = if bytes.first().copied() == Some(b'-') { 1 } else { 0 };
    let start_digits = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start_digits {
        return None;
    }
    Some((&s[..i], &s[i..]))
}

fn parse_dot_edge(line: &str) -> Option<(&str, &str, &str)> {
    let (from, rest) = parse_signed_int_prefix(line)?;
    let rest = rest.strip_prefix(" -> ")?;
    let (to, rest) = parse_signed_int_prefix(rest)?;
    let rest = rest.strip_prefix(" [label=\"")?;
    let end = rest.find('"')?;
    Some((from, to, &rest[..end]))
}

fn parse_dot_node(line: &str) -> Option<(&str, &str, bool)> {
    let (id, rest) = parse_signed_int_prefix(line)?;
    let rest = rest.strip_prefix(" [label=\"")?;
    let bytes = rest.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            let label = &rest[..i];
            let tail = &rest[i + 1..];
            let filled = tail.starts_with(",style = filled");
            return Some((id, label, filled));
        }
        i += 1;
    }
    None
}

pub fn parse_dot(text: &str) -> Result<Graph, String> {
    let mut graph = Graph::new();
    let mut step_keys = BTreeSet::new();
    let mut cache = BTreeMap::new();

    for line in split_lines(text) {
        if let Some((from, to, action)) = parse_dot_edge(line) {
            let key = (from.to_string(), to.to_string(), action.to_string());
            if step_keys.insert(key.clone()) {
                graph.steps.push(Step {
                    from: key.0,
                    to: key.1,
                    action: key.2,
                });
            }
            continue;
        }
        if let Some((id, raw_label, start)) = parse_dot_node(line) {
            let vars = parse_state_with_cache(&unescape_dot(raw_label), &mut cache)?;
            graph.insert_state(
                id.to_string(),
                State {
                    vars,
                    start,
                    breaks: Vec::new(),
                    ends: Vec::new(),
                    past: false,
                    excluded: false,
                },
            );
        }
    }

    for loose in &graph.steps {
        if !graph.contains_state(&loose.from) || !graph.contains_state(&loose.to) {
            return Err(format!(
                "The TLC graph dump has a step {} to or from a state that it does not list.",
                loose.action
            ));
        }
    }
    Ok(graph)
}
