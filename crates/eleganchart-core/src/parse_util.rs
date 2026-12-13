use std::collections::BTreeMap;

use crate::editorial::types::{Direction, EditorialPhaseColor, EditorialTone};

pub(crate) fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        t[1..t.len() - 1].trim().to_string()
    } else {
        t.to_string()
    }
}

/// Hyphen-separated lowercase slug, falling back to `fallback` when empty.
pub fn slugify(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = true;
    for ch in raw.to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

/// Underscore-separated lowercase identifier, prefixing non-alphabetic starts with `digit_prefix`.
pub(crate) fn slugify_ident(raw: &str, fallback: &str, digit_prefix: &str) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_us = false;
        } else if !out.is_empty() && !prev_us {
            out.push('_');
            prev_us = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        fallback.to_string()
    } else if !out.as_bytes()[0].is_ascii_alphabetic() {
        format!("{digit_prefix}{out}")
    } else {
        out
    }
}

/// Split at the first `%%` outside `'...'` / `"..."` quotes, returning `(code, Some(trimmed_comment))`.
pub(crate) fn strip_inline_comment(line: &str) -> (&str, Option<&str>) {
    let bytes = line.as_bytes();
    let mut quote: Option<char> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            i += 1;
            continue;
        }
        if bytes[i..].starts_with(b"%%") {
            return (&line[..i], Some(line[i + 2..].trim()));
        }
        i += 1;
    }
    (line, None)
}

/// Split at the first `%%` outside quotes (supporting `\` escapes inside quotes).
pub(crate) fn strip_inline_comment_esc(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if let Some(q) = quote {
            if ch == '\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            i += 1;
            continue;
        }
        if ch == '%' && i + 1 < bytes.len() && bytes[i + 1] == b'%' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

/// Strip a `%%` comment preceded by whitespace and trim the remaining line.
pub(crate) fn strip_ws_inline_comment(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            let ws_start = i;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i + 1 < bytes.len() && bytes[i] == b'%' && bytes[i + 1] == b'%' {
                return raw[..ws_start].trim();
            }
        } else {
            i += 1;
        }
    }
    raw.trim()
}

/// Quote-aware splitter for comma/semicolon lists.
pub(crate) fn split_quoted_delims(spec: &str, delims: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in spec.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            cur.push(ch);
            continue;
        }
        if delims.contains(&ch) {
            let trimmed = cur.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
            cur.clear();
            continue;
        }
        cur.push(ch);
    }
    let trimmed = cur.trim();
    if !trimmed.is_empty() {
        out.push(trimmed.to_string());
    }
    out
}

/// Bracket- and quote-aware splitter over top-level delimiter chars.
pub(crate) fn split_top_level_delims<'a>(
    raw: &'a str,
    delims: &[char],
    backtick_quotes: bool,
    apostrophe_after_punct_only: bool,
) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    let mut prev_ch: Option<char> = None;
    for (idx, ch) in raw.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            prev_ch = Some(ch);
            continue;
        }
        if ch == '"' || (backtick_quotes && ch == '`') {
            quote = Some(ch);
        } else if ch == '\''
            && (!apostrophe_after_punct_only
                || idx == 0
                || prev_ch.is_some_and(|p| p.is_whitespace() || p == ',' || p == ';'))
        {
            quote = Some(ch);
        } else if matches!(ch, '[' | '(' | '{') {
            depth += 1;
        } else if matches!(ch, ']' | ')' | '}') {
            depth = (depth - 1).max(0);
        } else if depth == 0 && delims.contains(&ch) {
            let part = raw[start..idx].trim();
            if !part.is_empty() {
                out.push(part);
            }
            start = idx + ch.len_utf8();
        }
        prev_ch = Some(ch);
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

pub(crate) fn find_outside_brackets_and_quotes(s: &str, needle: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    let mut i = 0usize;
    while i + needle.len() <= bytes.len() {
        let ch = bytes[i] as char;
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            i += 1;
            continue;
        }
        if matches!(ch, '[' | '(' | '{') {
            depth += 1;
            i += 1;
            continue;
        }
        if matches!(ch, ']' | ')' | '}') {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if depth == 0 && s[i..].starts_with(needle) {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub(crate) fn split_trailing_colon_label(rhs: &str) -> (&str, Option<String>) {
    let bytes = rhs.as_bytes();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if matches!(ch, '[' | '(' | '{') {
            depth += 1;
        } else if matches!(ch, ']' | ')' | '}') {
            depth = depth.saturating_sub(1);
        } else if ch == ':' && depth == 0 {
            let left = rhs[..i].trim();
            let lbl = strip_quotes(rhs[i + 1..].trim());
            return (left, if lbl.is_empty() { None } else { Some(lbl) });
        }
        i += 1;
    }
    (rhs.trim(), None)
}

pub(crate) fn split_label_and_sublabel(raw: &str) -> (String, Option<String>, Option<Vec<String>>) {
    let lines: Vec<String> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    if lines.is_empty() {
        return (String::new(), None, None);
    }
    let main = lines[0].clone();
    if lines.len() == 1 {
        (main, None, None)
    } else if lines.len() == 2 {
        (main, Some(lines[1].clone()), None)
    } else {
        (main, None, Some(lines[1..].to_vec()))
    }
}

pub(crate) fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub(crate) fn parse_direction(raw: &str) -> Option<Direction> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "LR" | "RL" => Some(Direction::LR),
        "TD" | "TB" => Some(Direction::TD),
        _ => None,
    }
}

pub(crate) fn parse_direction_stmt(s: &str) -> Option<Direction> {
    let mut parts = s.split_whitespace();
    let kw = parts.next()?;
    let dir = parts.next()?;
    if !kw.eq_ignore_ascii_case("direction") || parts.next().is_some() {
        return None;
    }
    parse_direction(dir)
}

pub(crate) struct MetaDirectives {
    pub title: Option<String>,
    pub phases: BTreeMap<String, (EditorialPhaseColor, Option<String>)>,
    pub tones: BTreeMap<String, EditorialTone>,
}

pub(crate) fn parse_meta_comment_directives(
    directives: &[(String, usize)],
    parse_tones: bool,
) -> Result<MetaDirectives, String> {
    let mut title: Option<String> = None;
    let mut phases: BTreeMap<String, (EditorialPhaseColor, Option<String>)> = BTreeMap::new();
    let mut tones: BTreeMap<String, EditorialTone> = BTreeMap::new();

    for (body, line_no) in directives {
        let Some(colon_pos) = body.find(':') else {
            continue;
        };
        let key_part = body[..colon_pos].trim();
        if key_part.is_empty() || !key_part.bytes().all(|b| b.is_ascii_alphabetic()) {
            continue;
        }
        let val = body[colon_pos + 1..].trim();
        if val.is_empty() {
            continue;
        }
        let key = key_part.to_ascii_lowercase();
        if key == "title" {
            title = Some(strip_quotes(val));
        } else if key == "phase" {
            for item in split_quoted_delims(val, &[',']) {
                let Some(eq) = item.find('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% phase directive \"{item}\"."
                    ));
                };
                if eq == 0 {
                    return Err(format!(
                        "Line {line_no}: invalid %% phase directive \"{item}\"."
                    ));
                }
                let id = item[..eq].trim().to_string();
                let rhs = item[eq + 1..].trim();
                let (color_raw, sublabel) = match rhs.find(':') {
                    Some(c) => (
                        rhs[..c].trim().to_ascii_lowercase(),
                        Some(strip_quotes(&rhs[c + 1..])).filter(|s| !s.is_empty()),
                    ),
                    None => (rhs.trim().to_ascii_lowercase(), None),
                };
                let color = EditorialPhaseColor::parse(&color_raw).ok_or_else(|| {
                    format!("Line {line_no}: unknown phase color \"{color_raw}\".")
                })?;
                phases.insert(id, (color, sublabel));
            }
        } else if parse_tones && key == "tone" {
            for item in split_quoted_delims(val, &[',']) {
                let Some(eq) = item.find('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% tone directive \"{item}\"."
                    ));
                };
                if eq == 0 {
                    return Err(format!(
                        "Line {line_no}: invalid %% tone directive \"{item}\"."
                    ));
                }
                let id = item[..eq].trim().to_string();
                let tone_raw = item[eq + 1..].trim().to_ascii_lowercase();
                let tone = EditorialTone::parse(&tone_raw)
                    .ok_or_else(|| format!("Line {line_no}: unknown tone \"{tone_raw}\"."))?;
                tones.insert(id, tone);
            }
        }
    }

    Ok(MetaDirectives {
        title,
        phases,
        tones,
    })
}
