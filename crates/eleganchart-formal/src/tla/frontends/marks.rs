use std::collections::BTreeMap;

use crate::tla::frontends::messages::{action_of, message_state};
use crate::tla::frontends::value::{bracket_delta, parse_value, token_end, unreadable};
use crate::tla::ir::{ec, Mark, Part, TraceState, Value};

fn mark_texts<'a>(chunk: &'a str, top: &[usize], inner: &[usize]) -> Option<(Vec<&'a str>, &'a str)> {
    if top.len() != 2 {
        return None;
    }
    let a = top[0];
    let b = top[1];
    let open = chunk[a..].find("<<").map(|off| a + off)?;
    let close = chunk[..b].rfind(">>")?;
    let trimmed_end = chunk.trim_end();
    if trimmed_end.len() < 2 {
        return None;
    }
    let end = trimmed_end.len() - 2;
    if !chunk[a + 1..open].trim().is_empty() || !chunk[close + 2..b].trim().is_empty() {
        return None;
    }
    if !chunk[end..].starts_with(">>") {
        return None;
    }
    let mut cuts = Vec::with_capacity(inner.len() + 2);
    cuts.push(open + 1);
    for &k in inner {
        if k > open && k < close {
            cuts.push(k);
        }
    }
    cuts.push(close);
    let mut texts = Vec::with_capacity(cuts.len() - 1);
    for k in 1..cuts.len() {
        texts.push(&chunk[cuts[k - 1] + 1..cuts[k]]);
    }
    Some((texts, &chunk[b + 1..end]))
}

fn rule_names(v: &Value) -> Option<Vec<String>> {
    let Value::Set(members) = v else {
        return None;
    };
    let mut names = Vec::with_capacity(members.len());
    for m in members {
        let Value::String(s) = m else {
            return None;
        };
        names.push(s.clone());
    }
    Some(names)
}

pub fn read_marks(messages: &[Part], tag: &str) -> Result<Vec<Mark>, String> {
    let mut cache: BTreeMap<String, Value> = BTreeMap::new();
    let mut parse_cached = |s: &str| -> Result<Value, String> {
        if let Some(v) = cache.get(s) {
            return Ok(v.clone());
        }
        let v = parse_value(s)?;
        if cache.len() >= (1 << 16) {
            cache.clear();
        }
        cache.insert(s.to_string(), v.clone());
        Ok(v)
    };

    let start = format!("\"{tag}\",");
    let mut out = Vec::new();
    let mut chunk = String::new();
    let mut depth: i32 = 0;
    let mut top: Vec<usize> = Vec::new();
    let mut inner: Vec<usize> = Vec::new();

    for part in messages {
        let Part::Line(line) = part else {
            continue;
        };
        if chunk.is_empty() {
            let Some(rest) = line.strip_prefix("<<") else {
                continue;
            };
            if !rest.trim_start().starts_with(&start) {
                continue;
            }
            depth = 0;
            top.clear();
            inner.clear();
        }
        let base = chunk.len();
        chunk.push_str(line);
        chunk.push('\n');

        let mut i = 0usize;
        let mut last = 0usize;
        while i < line.len() {
            let ch = line[i..].chars().next().unwrap_or('\0');
            if ch.is_whitespace() {
                i += ch.len_utf8();
                continue;
            }
            let j = token_end(line, i).ok_or_else(|| unreadable(&format!("{line}\n"), last))?;
            let b = line.as_bytes()[i];
            if b == b',' && depth == 1 {
                top.push(base + i);
            } else if b == b',' && depth == 2 {
                inner.push(base + i);
            }
            depth += bracket_delta(b);
            last = j;
            i = j;
        }

        if depth > 0 {
            continue;
        }

        let mut parsed_mark: Option<Mark> = None;
        if let Some((val_texts, rules_text)) = mark_texts(&chunk, &top, &inner) {
            let mut values = Vec::with_capacity(val_texts.len());
            for vt in val_texts {
                values.push(parse_cached(vt)?);
            }
            let rules_val = parse_cached(rules_text)?;
            if let Some(broken) = rule_names(&rules_val) {
                parsed_mark = Some(Mark { values, broken });
            }
        }

        let Some(mark) = parsed_mark else {
            let snippet: String = chunk.chars().take(2000).collect();
            return Err(format!(
                "TLC printed a mark that the command cannot read:\n{snippet}"
            ));
        };
        chunk.clear();
        out.push(mark);
    }

    if !chunk.is_empty() {
        let snippet: String = chunk.chars().take(2000).collect();
        return Err(format!(
            "TLC's output ends inside a marked state, so the command cannot tell which rules it breaks:\n{snippet}"
        ));
    }
    Ok(out)
}

pub fn read_counterexample(messages: &[Part]) -> Result<Vec<TraceState>, String> {
    let mut trace = Vec::new();
    for part in messages {
        let Part::Message(m) = part else {
            continue;
        };
        if m.code == ec::TLC_STATE_PRINT2 {
            if let Some(action) = action_of(m) {
                trace.push(TraceState {
                    action,
                    vars: message_state(m)?,
                });
            }
        } else if m.code == ec::TLC_INVARIANT_VIOLATED_INITIAL
            || m.code == ec::TLC_PROPERTY_VIOLATED_INITIAL
        {
            trace.push(TraceState {
                action: String::new(),
                vars: message_state(m)?,
            });
        }
    }
    Ok(trace)
}
