use std::collections::{BTreeMap, BTreeSet};

use crate::editorial::types::{
    Direction, EditorialDiagramKind, EditorialEdge, EditorialNodeShape, EditorialSection,
    EditorialTone,
};

use super::mermaid::{
    is_valid_id, parse_flow_node_token, slugify_id, strip_inline_comment, strip_quotes,
    GraphBuilder, MermaidParseOptions,
};

#[derive(Clone)]
struct EdgeSpec {
    dashed: bool,
    thick: bool,
    bidirectional: bool,
    label: Option<String>,
}

fn match_op_at(s: &str, pos: usize) -> Option<(EdgeSpec, usize)> {
    let rem = &s[pos..];

    // Bidirectional labeled bracket forms: <-[label]->, <-[label]-, -[label]->
    if let Some(after) = rem.strip_prefix("<-[") {
        if let Some(close) = after.find("]->") {
            let lbl = strip_quotes(&after[..close]);
            return Some((
                EdgeSpec {
                    dashed: false,
                    thick: false,
                    bidirectional: true,
                    label: (!lbl.is_empty()).then_some(lbl),
                },
                3 + close + 3,
            ));
        }
    }
    if let Some(after) = rem.strip_prefix("-[") {
        if let Some(close) = after.find("]->") {
            let lbl = strip_quotes(&after[..close]);
            return Some((
                EdgeSpec {
                    dashed: false,
                    thick: false,
                    bidirectional: false,
                    label: (!lbl.is_empty()).then_some(lbl),
                },
                2 + close + 3,
            ));
        }
    }

    for &(lit, dashed, thick, bidirectional) in &[
        ("<-.->", true, false, true),
        ("<==>", false, true, true),
        ("<-->", false, false, true),
        ("<->", false, false, true),
        ("-.->", true, false, false),
        ("==>", false, true, false),
        ("-->", false, false, false),
        ("->", false, false, false),
    ] {
        if let Some(after_op) = rem.strip_prefix(lit) {
            let mut consumed = lit.len();
            let mut label = None;
            if let Some(after_bar) = after_op.strip_prefix('|') {
                if let Some(close) = after_bar.find('|') {
                    let lbl = strip_quotes(&after_bar[..close]);
                    if !lbl.is_empty() {
                        label = Some(lbl);
                    }
                    consumed += 1 + close + 1;
                }
            }
            if rem[consumed..].starts_with(char::is_whitespace) {
                return Some((
                    EdgeSpec {
                        dashed,
                        thick,
                        bidirectional,
                        label,
                    },
                    consumed,
                ));
            }
        }
    }

    None
}

fn find_first_op(s: &str) -> Option<(usize, EdgeSpec, usize)> {
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    let bytes = s.as_bytes();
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
        if ch == '"'
            || (ch == '\''
                && (i == 0 || {
                    let prev = bytes[i - 1] as char;
                    prev.is_whitespace() || prev == ',' || prev == ';'
                }))
        {
            quote = Some(ch);
            i += 1;
            continue;
        }
        if matches!(ch, '[' | '{') {
            depth += 1;
            i += 1;
            continue;
        }
        if matches!(ch, ']' | '}') {
            depth = (depth - 1).max(0);
            i += 1;
            continue;
        }
        if depth == 0 && i > 0 && bytes[i - 1].is_ascii_whitespace() {
            if let Some((spec, len)) = match_op_at(s, i) {
                return Some((i, spec, i + len));
            }
        }
        i += 1;
    }
    None
}

fn split_top_level_delims(raw: &str) -> Vec<&str> {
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
        match ch {
            '"' => quote = Some(ch),
            '\'' if idx == 0
                || prev_ch.is_some_and(|p| p.is_whitespace() || p == ',' || p == ';') =>
            {
                quote = Some(ch);
            }
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = (depth - 1).max(0),
            ',' | ';' if depth == 0 => {
                let part = raw[start..idx].trim();
                if !part.is_empty() {
                    out.push(part);
                }
                start = idx + 1;
            }
            _ => {}
        }
        prev_ch = Some(ch);
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

fn extract_trailing_pattern_num(s: &str) -> Option<(&str, &str)> {
    let trimmed = s.trim();
    if !trimmed.ends_with(')') {
        return None;
    }
    let open = trimmed.rfind('(')?;
    if open == 0 {
        return None;
    }
    let inner = trimmed[open + 1..trimmed.len() - 1].trim();
    if !inner.is_empty() && inner.bytes().all(|b| b.is_ascii_digit()) {
        let head = trimmed[..open].trim();
        if !head.is_empty() {
            return Some((head, inner));
        }
    }
    None
}

fn resolve_or_create_pattern_node(
    raw_tok: &str,
    b: &mut GraphBuilder,
    num_to_id: &mut BTreeMap<String, String>,
    title_to_id: &mut BTreeMap<String, String>,
    declared_lhs: &mut BTreeSet<String>,
    is_declaration: bool,
    cur_zone: Option<&str>,
    cur_stratum: Option<usize>,
    line_no: usize,
) -> Result<String, String> {
    let tok = raw_tok.trim();
    if tok.is_empty() {
        return Err(format!("Line {line_no}: empty pattern node token."));
    }

    // Explicit Mermaid shape syntax like `id[Label]` or `id((Label))`
    let has_shape_bracket =
        tok.contains('[') || tok.contains('{') || tok.contains("((");
    if has_shape_bracket {
        if let Ok(id) = parse_flow_node_token(tok, b, None, line_no) {
            if let Some(&ni) = b.node_idx.get(&id) {
                if is_declaration || !declared_lhs.contains(&id) {
                    if let Some(z) = cur_zone {
                        b.nodes[ni].zone = Some(z.to_string());
                    }
                    if let Some(st) = cur_stratum {
                        b.nodes[ni].rank_hint = Some(st);
                    }
                }
                if is_declaration {
                    declared_lhs.insert(id.clone());
                }
                let lbl_key = b.nodes[ni].label.to_ascii_lowercase();
                title_to_id.entry(lbl_key).or_insert_with(|| id.clone());
            }
            return Ok(id);
        }
    }

    // `#119` or `#119 Arcade`
    let (id, label, sublabel) = if let Some(after_hash) = tok.strip_prefix('#') {
        let num_len = after_hash
            .bytes()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if num_len == 0 {
            return Err(format!(
                "Line {line_no}: expected pattern number after '#' in \"{tok}\"."
            ));
        }
        let num = &after_hash[..num_len];
        let rest_title = strip_quotes(after_hash[num_len..].trim());
        let id = num_to_id
            .get(num)
            .cloned()
            .unwrap_or_else(|| format!("p{num}"));
        num_to_id.insert(num.to_string(), id.clone());
        let lbl = if rest_title.is_empty() {
            format!("#{num}")
        } else {
            rest_title
        };
        (id, lbl, Some(format!("({num})")))
    } else if let Some((title_part, num)) = extract_trailing_pattern_num(tok) {
        let lbl = strip_quotes(title_part);
        let id = num_to_id
            .get(num)
            .cloned()
            .or_else(|| title_to_id.get(&lbl.to_ascii_lowercase()).cloned())
            .unwrap_or_else(|| format!("p{num}"));
        num_to_id.insert(num.to_string(), id.clone());
        (id, lbl, Some(format!("({num})")))
    } else {
        let lbl = strip_quotes(tok);
        let key_lower = lbl.to_ascii_lowercase();
        let id = if let Some(existing) = title_to_id.get(&key_lower) {
            existing.clone()
        } else if is_valid_id(tok) && b.node_idx.contains_key(tok) {
            tok.to_string()
        } else {
            let base = slugify_id(&lbl);
            if !b.node_idx.contains_key(&base) {
                base
            } else {
                let mut k = 2usize;
                loop {
                    let cand = format!("{base}_{k}");
                    if !b.node_idx.contains_key(&cand) {
                        break cand;
                    }
                    k += 1;
                }
            }
        };
        (id, lbl, None)
    };

    let idx = b.ensure_node(&id, None);
    let was_placeholder = b.nodes[idx].label == id || b.nodes[idx].label.starts_with('#');
    if !label.is_empty() && !label.starts_with('#') {
        if was_placeholder || is_declaration {
            b.nodes[idx].label = label.clone();
        }
        title_to_id
            .entry(label.to_ascii_lowercase())
            .or_insert_with(|| id.clone());
    } else if b.nodes[idx].label == id && !label.is_empty() {
        b.nodes[idx].label = label;
    }
    if sublabel.is_some() && b.nodes[idx].sublabel.is_none() {
        b.nodes[idx].sublabel = sublabel;
    }
    if b.nodes[idx].shape.is_none() {
        b.nodes[idx].shape = Some(EditorialNodeShape::Plain);
    }

    // LHS declarations pin true zone & stratum, overriding provisional forward-ref placements
    if is_declaration || !declared_lhs.contains(&id) {
        if let Some(z) = cur_zone {
            b.nodes[idx].zone = Some(z.to_string());
        }
        if let Some(st) = cur_stratum {
            b.nodes[idx].rank_hint = Some(st);
        }
    }
    if is_declaration {
        declared_lhs.insert(id.clone());
    }

    Ok(id)
}

pub(super) fn parse_patternmap(
    lines: &[&str],
    start_line_idx: usize,
    header_dir: Direction,
    opts: Option<&MermaidParseOptions>,
) -> Result<EditorialSection, String> {
    let mut b = GraphBuilder::new(header_dir);
    let mut cur_zone: Option<String> = None;
    let mut cur_stratum: Option<usize> = None;
    let mut num_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut title_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut declared_lhs: BTreeSet<String> = BTreeSet::new();
    let mut indent_stack: Vec<(usize, String)> = Vec::new();

    for (offset, raw_line) in lines[start_line_idx..].iter().enumerate() {
        let line_no = start_line_idx + offset + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            b.apply_directive(rest.trim(), line_no)?;
            continue;
        }
        let clean = strip_inline_comment(trimmed);
        if clean.is_empty() {
            continue;
        }

        // Stratum divider: `--- Level Name ---`
        if clean.starts_with("---") && clean.ends_with("---") && clean.len() > 6 {
            let inner = strip_quotes(clean[3..clean.len() - 3].trim());
            cur_zone = (!inner.is_empty()).then_some(inner);
            cur_stratum = Some(match cur_stratum {
                None => 0,
                Some(s) => s + 1,
            });
            indent_stack.clear();
            continue;
        }

        let indent: usize = raw_line
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();
        while indent_stack.last().is_some_and(|(si, _)| *si >= indent) {
            indent_stack.pop();
        }
        let indent_parent = indent_stack.last().map(|(_, pid)| pid.clone());

        if let Some((op_start, mut cur_spec, op_end)) = find_first_op(clean) {
            let lhs_raw = clean[..op_start].trim();
            let rhs_raw = clean[op_end..].trim();
            if rhs_raw.is_empty() {
                return Err(format!(
                    "Line {line_no}: trailing arrow with missing target in \"{clean}\"."
                ));
            }
            let lhs_id = resolve_or_create_pattern_node(
                lhs_raw,
                &mut b,
                &mut num_to_id,
                &mut title_to_id,
                &mut declared_lhs,
                true,
                cur_zone.as_deref(),
                cur_stratum,
                line_no,
            )?;

            if let Some(ref pid) = indent_parent {
                if pid != &lhs_id {
                    b.edges.push(EditorialEdge {
                        from: pid.clone(),
                        to: lhs_id.clone(),
                        ..Default::default()
                    });
                }
            }

            for seg in split_top_level_delims(rhs_raw) {
                let tok = if let Some((new_spec, len)) = match_op_at(seg, 0) {
                    cur_spec = new_spec;
                    seg[len..].trim()
                } else {
                    seg
                };
                if tok.is_empty() {
                    continue;
                }
                let rhs_id = resolve_or_create_pattern_node(
                    tok,
                    &mut b,
                    &mut num_to_id,
                    &mut title_to_id,
                    &mut declared_lhs,
                    false,
                    cur_zone.as_deref(),
                    cur_stratum,
                    line_no,
                )?;
                b.edges.push(EditorialEdge {
                    from: lhs_id.clone(),
                    to: rhs_id,
                    label: cur_spec.label.clone(),
                    dashed: Some(cur_spec.dashed),
                    thick: Some(cur_spec.thick),
                    bidirectional: if cur_spec.bidirectional {
                        Some(true)
                    } else {
                        None
                    },
                    tone: if cur_spec.thick {
                        Some(EditorialTone::Link)
                    } else {
                        None
                    },
                    ..Default::default()
                });
            }

            indent_stack.push((indent, lhs_id));
            continue;
        }

        // Standalone pattern declaration or indented child node
        let node_id = resolve_or_create_pattern_node(
            clean,
            &mut b,
            &mut num_to_id,
            &mut title_to_id,
            &mut declared_lhs,
            true,
            cur_zone.as_deref(),
            cur_stratum,
            line_no,
        )?;
        if let Some(ref pid) = indent_parent {
            if pid != &node_id {
                b.edges.push(EditorialEdge {
                    from: pid.clone(),
                    to: node_id.clone(),
                    ..Default::default()
                });
            }
        }
        indent_stack.push((indent, node_id));
    }

    let mut sec = b.build(opts)?;
    sec.diagram_kind = Some(EditorialDiagramKind::PatternMap);
    Ok(sec)
}
