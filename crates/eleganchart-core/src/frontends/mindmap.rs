use std::collections::BTreeMap;

use crate::editorial::types::{
    Direction, EditorialDiagramKind, EditorialEdge, EditorialNodeShape, EditorialPhaseColor,
    EditorialSection, EditorialTone,
};

use super::mermaid::{
    is_valid_id, slugify_id, strip_inline_comment, strip_quotes, GraphBuilder,
    MermaidParseOptions,
};

const MINDMAP_PALETTE: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Pink,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Yellow,
];

fn clean_mindmap_label(raw: &str) -> String {
    let mut s = strip_quotes(raw);
    if s.starts_with('`') && s.ends_with('`') && s.len() >= 2 {
        s = s[1..s.len() - 1].trim().to_string();
    }
    s = s
        .replace("<br/>", " ")
        .replace("<br />", " ")
        .replace("<br>", " ")
        .replace("**", "")
        .replace("__", "");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn try_split_id_shape(tok: &str, open: &str, close: &str) -> Option<(Option<String>, String)> {
    let close_pos = tok.ends_with(close).then(|| tok.len() - close.len())?;
    let before_close = &tok[..close_pos];
    let open_pos = before_close.find(open)?;
    let prefix = before_close[..open_pos].trim();
    let inner = &before_close[open_pos + open.len()..];
    if inner.trim().is_empty() {
        return None;
    }
    if prefix.is_empty() {
        Some((None, clean_mindmap_label(inner)))
    } else if is_valid_id(prefix) {
        Some((Some(prefix.to_string()), clean_mindmap_label(inner)))
    } else {
        None
    }
}

fn unique_node_id(base: &str, b: &GraphBuilder) -> String {
    if !b.node_idx.contains_key(base) {
        return base.to_string();
    }
    let mut k = 2usize;
    loop {
        let cand = format!("{base}_{k}");
        if !b.node_idx.contains_key(&cand) {
            return cand;
        }
        k += 1;
    }
}

struct ParsedMindmapNode {
    id: String,
    label: String,
    shape: Option<EditorialNodeShape>,
    tone: Option<EditorialTone>,
}

fn parse_mindmap_node_token(
    raw_tok: &str,
    b: &mut GraphBuilder,
    label_to_id: &mut BTreeMap<String, String>,
) -> ParsedMindmapNode {
    let tok = raw_tok.trim();
    let specs: &[(&str, &str, EditorialNodeShape, Option<EditorialTone>)] = &[
        ("))", "((", EditorialNodeShape::Diamond, Some(EditorialTone::Focal)),
        ("((", "))", EditorialNodeShape::Circle, None),
        ("{{", "}}", EditorialNodeShape::Hexagon, None),
        ("[(", ")]", EditorialNodeShape::Database, None),
        ("([", "])", EditorialNodeShape::Queue, None),
        ("[[", "]]", EditorialNodeShape::Subroutine, None),
        (")", "(", EditorialNodeShape::External, None),
        ("[", "]", EditorialNodeShape::Box, None),
        ("(", ")", EditorialNodeShape::Box, None),
    ];
    for &(open, close, shape, tone) in specs {
        if let Some((explicit_id, lbl)) = try_split_id_shape(tok, open, close) {
            let final_id = if let Some(id) = explicit_id {
                id
            } else if let Some(existing) = label_to_id.get(&lbl.to_ascii_lowercase()) {
                existing.clone()
            } else {
                unique_node_id(&slugify_id(&lbl), b)
            };
            let idx = b.ensure_node(&final_id, None);
            if !lbl.is_empty() {
                b.nodes[idx].label = lbl.clone();
                label_to_id
                    .entry(lbl.to_ascii_lowercase())
                    .or_insert_with(|| final_id.clone());
            }
            b.nodes[idx].shape = Some(shape);
            if let Some(t) = tone {
                b.nodes[idx].tone = Some(t);
            }
            return ParsedMindmapNode {
                id: final_id,
                label: lbl,
                shape: Some(shape),
                tone,
            };
        }
    }

    let cleaned = clean_mindmap_label(tok);
    let key_lower = cleaned.to_ascii_lowercase();
    let id = if is_valid_id(tok) {
        if b.node_idx.contains_key(tok) {
            tok.to_string()
        } else if let Some(existing) = label_to_id.get(&key_lower) {
            existing.clone()
        } else {
            tok.to_string()
        }
    } else if let Some(existing) = label_to_id.get(&key_lower) {
        existing.clone()
    } else {
        unique_node_id(&slugify_id(&cleaned), b)
    };
    let idx = b.ensure_node(&id, None);
    let final_lbl = if cleaned.is_empty() {
        id.clone()
    } else {
        cleaned
    };
    if b.nodes[idx].label == id && final_lbl != id {
        b.nodes[idx].label = final_lbl.clone();
    } else if !is_valid_id(tok) {
        b.nodes[idx].label = final_lbl.clone();
    }
    label_to_id
        .entry(final_lbl.to_ascii_lowercase())
        .or_insert_with(|| id.clone());
    ParsedMindmapNode {
        id,
        label: final_lbl,
        shape: None,
        tone: None,
    }
}

struct CrossLink<'a> {
    lhs: &'a str,
    op: &'static str,
    label: Option<String>,
    rhs: &'a str,
}

fn find_mindmap_cross_link(s: &str) -> Option<CrossLink<'_>> {
    let ops = [
        "<-.->", "<==>", "<-->", "-.->", "==>", "-->", "<->", "->",
    ];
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
            || ch == '`'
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
            let rem = &s[i..];
            for &op in &ops {
                if let Some(after) = rem.strip_prefix(op) {
                    let mut label = None;
                    let mut after_op = after;
                    if let Some(bar_rest) = after_op.strip_prefix('|') {
                        if let Some(close) = bar_rest.find('|') {
                            let lbl = clean_mindmap_label(&bar_rest[..close]);
                            if !lbl.is_empty() {
                                label = Some(lbl);
                            }
                            after_op = &bar_rest[close + 1..];
                        }
                    }
                    if after_op.starts_with(char::is_whitespace) {
                        let lhs = s[..i].trim();
                        let rhs = after_op.trim();
                        if !lhs.is_empty() && !rhs.is_empty() {
                            return Some(CrossLink { lhs, op, label, rhs });
                        }
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn split_targets_preserving_shapes(raw: &str) -> Vec<&str> {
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
            '"' | '`' => quote = Some(ch),
            '\'' if idx == 0
                || prev_ch.is_some_and(|p| p.is_whitespace() || p == ',' || p == ';') =>
            {
                quote = Some(ch);
            }
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                let s = raw[start..idx].trim();
                if !s.is_empty() {
                    out.push(s);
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

pub(super) fn parse_mindmap(
    lines: &[&str],
    start_line_idx: usize,
    frontmatter_lines: &[String],
    opts: Option<&MermaidParseOptions>,
) -> Result<EditorialSection, String> {
    let mut b = GraphBuilder::new(Direction::LR);
    let mut color_by_depth = false;
    for fm in frontmatter_lines {
        let lower = fm.trim().to_ascii_lowercase();
        if lower.contains("colorby") && lower.contains("depth") {
            color_by_depth = true;
        }
        if let Some(rest) = fm.trim().strip_prefix("title:") {
            let t = strip_quotes(rest);
            if !t.is_empty() {
                b.title = Some(t);
            }
        }
    }

    let mut label_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut stack: Vec<(usize, String, Option<EditorialPhaseColor>)> = Vec::new();
    let mut branch_counter = 0usize;
    let mut last_node_id: Option<String> = None;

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
        if clean.starts_with("::icon(") {
            continue;
        }
        if let Some(cls_rest) = clean.strip_prefix(":::") {
            if let Some(ref lid) = last_node_id {
                if let Some(&ni) = b.node_idx.get(lid) {
                    let lower = cls_rest.to_ascii_lowercase();
                    if lower.contains("urgent") || lower.contains("focal") || lower.contains("danger") {
                        b.nodes[ni].tone = Some(EditorialTone::Focal);
                    } else if lower.contains("warn") {
                        b.nodes[ni].tone = Some(EditorialTone::Warn);
                    } else if lower.contains("closed") || lower.contains("done") || lower.contains("ok") {
                        b.nodes[ni].tone = Some(EditorialTone::Closed);
                    }
                }
            }
            continue;
        }

        let indent: usize = raw_line
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();

        while stack.last().is_some_and(|(si, _, _)| *si >= indent) {
            stack.pop();
        }

        // Graph Selector pointer syntax: indented `(existingId)` or `(#existingId)` adds link from parent without duplicating node
        if clean.starts_with('(')
            && clean.ends_with(')')
            && !clean.starts_with("((")
            && !stack.is_empty()
        {
            let inner = clean[1..clean.len() - 1].trim();
            let ptr = inner.strip_prefix('#').unwrap_or(inner).trim();
            if !ptr.is_empty() {
                let target_id = if b.node_idx.contains_key(ptr) {
                    ptr.to_string()
                } else if let Some(existing) = label_to_id.get(&ptr.to_ascii_lowercase()) {
                    existing.clone()
                } else {
                    let p = parse_mindmap_node_token(ptr, &mut b, &mut label_to_id);
                    p.id
                };
                if let Some((_, ref parent_id, _)) = stack.last() {
                    b.edges.push(EditorialEdge {
                        from: parent_id.clone(),
                        to: target_id.clone(),
                        dashed: Some(true),
                        cross_link: Some(true),
                        ..Default::default()
                    });
                    last_node_id = Some(target_id);
                    continue;
                }
            }
        }

        let (node_tok, cross) = if let Some(cl) = find_mindmap_cross_link(clean) {
            (cl.lhs, Some((cl.op, cl.label, cl.rhs)))
        } else {
            (clean, None)
        };

        let parsed = parse_mindmap_node_token(node_tok, &mut b, &mut label_to_id);
        let depth = stack.len();
        let node_color = if depth == 0 {
            if let Some(&ni) = b.node_idx.get(&parsed.id) {
                if b.nodes[ni].start.is_none() {
                    b.nodes[ni].start = Some(true);
                }
            }
            None
        } else if color_by_depth {
            Some(MINDMAP_PALETTE[(depth - 1) % MINDMAP_PALETTE.len()])
        } else if depth == 1 {
            let c = MINDMAP_PALETTE[branch_counter % MINDMAP_PALETTE.len()];
            branch_counter += 1;
            Some(c)
        } else {
            stack.last().and_then(|(_, _, pc)| *pc)
        };

        if let Some(&ni) = b.node_idx.get(&parsed.id) {
            if b.nodes[ni].phase_color.is_none() {
                b.nodes[ni].phase_color = node_color;
            }
            let _ = (&parsed.label, &parsed.shape, &parsed.tone);
        }

        if let Some((_, ref parent_id, _)) = stack.last() {
            if parent_id != &parsed.id {
                b.edges.push(EditorialEdge {
                    from: parent_id.clone(),
                    to: parsed.id.clone(),
                    ..Default::default()
                });
            }
        }

        if let Some((op, lbl, rhs)) = cross {
            let is_dashed = op == "-.->" || op == "<-.->";
            let is_thick = op == "==>" || op == "<==>";
            let is_bidi = op.starts_with('<');
            for target_tok in split_targets_preserving_shapes(rhs) {
                let target = parse_mindmap_node_token(target_tok, &mut b, &mut label_to_id);
                b.edges.push(EditorialEdge {
                    from: parsed.id.clone(),
                    to: target.id,
                    label: lbl.clone(),
                    dashed: Some(is_dashed),
                    thick: Some(is_thick),
                    bidirectional: if is_bidi { Some(true) } else { None },
                    cross_link: Some(true),
                    tone: if is_thick {
                        Some(EditorialTone::Link)
                    } else {
                        None
                    },
                    ..Default::default()
                });
            }
        }

        last_node_id = Some(parsed.id.clone());
        stack.push((indent, parsed.id, node_color));
    }

    let mut sec = b.build(opts)?;
    sec.diagram_kind = Some(EditorialDiagramKind::Mindmap);
    Ok(sec)
}
