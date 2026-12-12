use std::collections::BTreeMap;

use crate::editorial::types::{
    Direction, EditorialEdge, EditorialLegendItem, EditorialNode, EditorialNodeShape,
    EditorialPhaseColor, EditorialSection, EditorialTone, LegendKind,
};

#[derive(Debug, Clone)]
pub enum ParsedMermaidDiagram {
    Graph(EditorialSection),
}

#[derive(Debug, Clone, Default)]
pub struct MermaidParseOptions {
    pub direction: Option<Direction>,
    pub title: Option<String>,
}

fn parse_phase_color(s: &str) -> Option<EditorialPhaseColor> {
    match s {
        "blue" => Some(EditorialPhaseColor::Blue),
        "teal" => Some(EditorialPhaseColor::Teal),
        "tan" => Some(EditorialPhaseColor::Tan),
        "purple" => Some(EditorialPhaseColor::Purple),
        "yellow" => Some(EditorialPhaseColor::Yellow),
        "orange" => Some(EditorialPhaseColor::Orange),
        "pink" => Some(EditorialPhaseColor::Pink),
        _ => None,
    }
}

fn phase_name(c: EditorialPhaseColor) -> &'static str {
    match c {
        EditorialPhaseColor::Blue => "Blue",
        EditorialPhaseColor::Teal => "Teal",
        EditorialPhaseColor::Tan => "Tan",
        EditorialPhaseColor::Purple => "Purple",
        EditorialPhaseColor::Yellow => "Yellow",
        EditorialPhaseColor::Orange => "Orange",
        EditorialPhaseColor::Pink => "Pink",
    }
}

fn parse_tone(s: &str) -> Option<EditorialTone> {
    match s {
        "default" => Some(EditorialTone::Default),
        "muted" => Some(EditorialTone::Muted),
        "focal" => Some(EditorialTone::Focal),
        "warn" => Some(EditorialTone::Warn),
        "link" => Some(EditorialTone::Link),
        "closed" => Some(EditorialTone::Closed),
        _ => None,
    }
}

fn parse_shape(s: &str) -> Option<EditorialNodeShape> {
    match s {
        "box" => Some(EditorialNodeShape::Box),
        "person" => Some(EditorialNodeShape::Person),
        "database" => Some(EditorialNodeShape::Database),
        "queue" => Some(EditorialNodeShape::Queue),
        "diamond" => Some(EditorialNodeShape::Diamond),
        "hexagon" => Some(EditorialNodeShape::Hexagon),
        "subroutine" => Some(EditorialNodeShape::Subroutine),
        "circle" => Some(EditorialNodeShape::Circle),
        "external" => Some(EditorialNodeShape::External),
        "plain" => Some(EditorialNodeShape::Plain),
        _ => None,
    }
}

fn is_id_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_id_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')
}

pub(super) fn is_valid_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty() && is_id_start(bytes[0]) && bytes[1..].iter().all(|&b| is_id_char(b))
}

pub(super) fn slugify_id(raw: &str) -> String {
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
        "node".to_string()
    } else if !is_id_start(out.as_bytes()[0]) {
        format!("n_{out}")
    } else {
        out
    }
}

pub(super) fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        return t[1..t.len() - 1].trim().to_string();
    }
    t.to_string()
}

fn split_comma_items(spec: &str) -> Vec<String> {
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
        if ch == ',' {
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

pub(super) fn strip_inline_comment(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    let mut i = 0;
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

pub(super) struct GraphBuilder {
    pub(super) nodes: Vec<EditorialNode>,
    pub(super) node_idx: BTreeMap<String, usize>,
    pub(super) edges: Vec<EditorialEdge>,
    pub(super) phase_labels: Vec<(EditorialPhaseColor, String)>,
    pub(super) title: Option<String>,
    pub(super) direction: Direction,
}

impl GraphBuilder {
    pub(super) fn new(direction: Direction) -> Self {
        Self {
            nodes: Vec::new(),
            node_idx: BTreeMap::new(),
            edges: Vec::new(),
            phase_labels: Vec::new(),
            title: None,
            direction,
        }
    }

    pub(super) fn ensure_node(&mut self, id: &str, zone: Option<&str>) -> usize {
        let key = id.trim();
        if let Some(&idx) = self.node_idx.get(key) {
            if let Some(z) = zone {
                if self.nodes[idx].zone.is_none() {
                    self.nodes[idx].zone = Some(z.to_string());
                }
            }
            return idx;
        }
        let idx = self.nodes.len();
        self.node_idx.insert(key.to_string(), idx);
        self.nodes.push(EditorialNode {
            id: key.to_string(),
            label: key.to_string(),
            zone: zone.map(str::to_string),
            ..Default::default()
        });
        idx
    }

    pub(super) fn apply_directive(&mut self, body: &str, line_no: usize) -> Result<(), String> {
        let Some(colon_pos) = body.find(':') else {
            return Ok(());
        };
        let key_part = body[..colon_pos].trim();
        if key_part.is_empty() || !key_part.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Ok(());
        }
        let val = body[colon_pos + 1..].trim();
        if val.is_empty() {
            return Ok(());
        }
        let key = key_part.to_ascii_lowercase();

        if key == "title" {
            self.title = Some(strip_quotes(val));
            return Ok(());
        }
        if key == "start" {
            for id in split_comma_items(val) {
                let idx = self.ensure_node(&id, None);
                self.nodes[idx].start = Some(true);
            }
            return Ok(());
        }
        if key == "end" || key == "terminal" {
            for id in split_comma_items(val) {
                let idx = self.ensure_node(&id, None);
                self.nodes[idx].end = Some(true);
            }
            return Ok(());
        }
        if key == "phase" {
            for item in split_comma_items(val) {
                let Some(eq) = item.find('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% phase directive \"{item}\" (expected id=color[:Label])."
                    ));
                };
                if eq == 0 {
                    return Err(format!(
                        "Line {line_no}: invalid %% phase directive \"{item}\" (expected id=color[:Label])."
                    ));
                }
                let id = item[..eq].trim();
                let rhs = item[eq + 1..].trim();
                let (color_raw, phase_label) = match rhs.find(':') {
                    Some(c) => (
                        rhs[..c].trim().to_ascii_lowercase(),
                        Some(strip_quotes(&rhs[c + 1..])),
                    ),
                    None => (rhs.to_ascii_lowercase(), None),
                };
                let color = parse_phase_color(&color_raw).ok_or_else(|| {
                    format!(
                        "Line {line_no}: unknown phase color \"{color_raw}\". Expected one of [blue, teal, tan, purple, yellow, orange, pink]."
                    )
                })?;
                let idx = self.ensure_node(id, None);
                self.nodes[idx].phase_color = Some(color);
                if let Some(pl) = phase_label.filter(|s| !s.is_empty()) {
                    if let Some((_, existing)) = self.phase_labels.iter_mut().find(|(c, _)| *c == color) {
                        *existing = pl.clone();
                    } else {
                        self.phase_labels.push((color, pl.clone()));
                    }
                    let has_sub = self.nodes[idx]
                        .sublabel
                        .as_deref()
                        .is_some_and(|s| !s.is_empty())
                        || self.nodes[idx]
                            .sublabel_lines
                            .as_ref()
                            .is_some_and(|v| !v.is_empty());
                    if !has_sub {
                        self.nodes[idx].sublabel = Some(pl);
                    }
                }
            }
            return Ok(());
        }
        if key == "tone" {
            for item in split_comma_items(val) {
                let Some(eq) = item.find('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% tone directive \"{item}\" (expected id=tone)."
                    ));
                };
                if eq == 0 {
                    return Err(format!(
                        "Line {line_no}: invalid %% tone directive \"{item}\" (expected id=tone)."
                    ));
                }
                let id = item[..eq].trim();
                let tone_raw = item[eq + 1..].trim().to_ascii_lowercase();
                let tone = parse_tone(&tone_raw).ok_or_else(|| {
                    format!(
                        "Line {line_no}: unknown tone \"{tone_raw}\". Expected one of [default, muted, focal, warn, link, closed]."
                    )
                })?;
                let idx = self.ensure_node(id, None);
                self.nodes[idx].tone = Some(tone);
            }
            return Ok(());
        }
        if key == "tag" {
            for item in split_comma_items(val) {
                let Some(eq) = item.find('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% tag directive \"{item}\" (expected id=TAG)."
                    ));
                };
                if eq == 0 {
                    return Err(format!(
                        "Line {line_no}: invalid %% tag directive \"{item}\" (expected id=TAG)."
                    ));
                }
                let id = item[..eq].trim();
                let tag = strip_quotes(&item[eq + 1..]);
                let idx = self.ensure_node(id, None);
                self.nodes[idx].tag = Some(tag);
            }
            return Ok(());
        }
        if key == "badge" || key == "badges" {
            for item in split_comma_items(val) {
                let Some(eq) = item.find('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% badge directive \"{item}\" (expected id=R1|R2)."
                    ));
                };
                if eq == 0 {
                    return Err(format!(
                        "Line {line_no}: invalid %% badge directive \"{item}\" (expected id=R1|R2)."
                    ));
                }
                let id = item[..eq].trim();
                let badges: Vec<String> = item[eq + 1..]
                    .split(['|', '+'])
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let idx = self.ensure_node(id, None);
                self.nodes[idx].badges = Some(badges);
            }
            return Ok(());
        }
        if key == "shape" {
            for item in split_comma_items(val) {
                let Some(eq) = item.find('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% shape directive \"{item}\" (expected id=shape)."
                    ));
                };
                if eq == 0 {
                    return Err(format!(
                        "Line {line_no}: invalid %% shape directive \"{item}\" (expected id=shape)."
                    ));
                }
                let id = item[..eq].trim();
                let shape_raw = item[eq + 1..].trim().to_ascii_lowercase();
                let shape = parse_shape(&shape_raw).ok_or_else(|| {
                    format!(
                        "Line {line_no}: unknown shape \"{shape_raw}\". Expected one of [box, person, database, queue, diamond, hexagon, subroutine, circle, external, plain]."
                    )
                })?;
                let idx = self.ensure_node(id, None);
                self.nodes[idx].shape = Some(shape);
            }
        }
        Ok(())
    }

    pub(super) fn build(self, opts: Option<&MermaidParseOptions>) -> Result<EditorialSection, String> {
        let dir = opts.and_then(|o| o.direction).unwrap_or(self.direction);
        let title = opts
            .and_then(|o| o.title.clone())
            .or(self.title);
        let nodes = self.nodes;
        if nodes.is_empty() {
            return Err("Mermaid diagram contains zero nodes.".to_string());
        }

        let mut legend: Vec<EditorialLegendItem> = Vec::new();
        if nodes.iter().any(|n| n.start == Some(true)) {
            legend.push(EditorialLegendItem {
                label: "Initial state".to_string(),
                tone: EditorialTone::Default,
                kind: Some(LegendKind::Start),
                phase_color: None,
                dashed: None,
                dotted: None,
                thick: None,
            });
        }
        if nodes.iter().any(|n| n.end == Some(true)) {
            legend.push(EditorialLegendItem {
                label: "Terminal state".to_string(),
                tone: EditorialTone::Default,
                kind: Some(LegendKind::End),
                phase_color: None,
                dashed: None,
                dotted: None,
                thick: None,
            });
        }

        let mut used_phases: Vec<EditorialPhaseColor> = Vec::new();
        let mut has_plain_state = false;
        for n in &nodes {
            let healthy = matches!(
                n.tone,
                None | Some(EditorialTone::Default) | Some(EditorialTone::Muted)
            );
            if let Some(pc) = n.phase_color.filter(|_| healthy) {
                if !used_phases.contains(&pc) {
                    used_phases.push(pc);
                    let lbl = self
                        .phase_labels
                        .iter()
                        .find(|(c, _)| *c == pc)
                        .map(|(_, l)| l.clone())
                        .or_else(|| n.sublabel.clone())
                        .unwrap_or_else(|| format!("{} phase", phase_name(pc)));
                    legend.push(EditorialLegendItem {
                        label: lbl,
                        tone: EditorialTone::Default,
                        kind: None,
                        phase_color: Some(pc),
                        dashed: None,
                        dotted: None,
                        thick: None,
                    });
                }
            } else if healthy {
                has_plain_state = true;
            }
        }
        if has_plain_state || used_phases.is_empty() {
            legend.push(EditorialLegendItem {
                label: "State".to_string(),
                tone: EditorialTone::Default,
                kind: None,
                phase_color: None,
                dashed: None,
                dotted: None,
                thick: None,
            });
        }
        if self
            .edges
            .iter()
            .any(|e| e.tone == Some(EditorialTone::Link))
        {
            legend.push(EditorialLegendItem {
                label: "Critical path".to_string(),
                tone: EditorialTone::Link,
                kind: Some(LegendKind::Edge),
                phase_color: None,
                dashed: None,
                dotted: None,
                thick: Some(true),
            });
        }
        if nodes.iter().any(|n| n.tone == Some(EditorialTone::Warn)) {
            legend.push(EditorialLegendItem {
                label: "Warning".to_string(),
                tone: EditorialTone::Warn,
                kind: None,
                phase_color: None,
                dashed: None,
                dotted: None,
                thick: None,
            });
        }
        if nodes.iter().any(|n| n.tone == Some(EditorialTone::Focal)) {
            legend.push(EditorialLegendItem {
                label: "Error / focal".to_string(),
                tone: EditorialTone::Focal,
                kind: None,
                phase_color: None,
                dashed: None,
                dotted: None,
                thick: None,
            });
        }
        if nodes.iter().any(|n| n.tone == Some(EditorialTone::Closed)) {
            legend.push(EditorialLegendItem {
                label: "Verified / closed".to_string(),
                tone: EditorialTone::Closed,
                kind: None,
                phase_color: None,
                dashed: None,
                dotted: None,
                thick: None,
            });
        }

        let subtitle = format!("{} nodes · {} edges · Mermaid", nodes.len(), self.edges.len());
        Ok(EditorialSection {
            id: "mermaid".to_string(),
            title,
            subtitle: Some(subtitle),
            direction: dir,
            diagram_kind: None,
            nodes,
            edges: self.edges,
            legend,
        })
    }
}

fn match_wrapped_shape<'a>(s: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || !is_id_start(bytes[0]) {
        return None;
    }
    let mut id_end = 1;
    while id_end < bytes.len() && is_id_char(bytes[id_end]) {
        id_end += 1;
    }
    let id = &s[..id_end];
    let rest = &s[id_end..];
    let inner = rest.strip_prefix(open)?.strip_suffix(close)?;
    if inner.is_empty() {
        return None;
    }
    Some((id, inner))
}

pub(super) fn parse_flow_node_token(
    raw_token: &str,
    builder: &mut GraphBuilder,
    zone: Option<&str>,
    line_no: usize,
) -> Result<String, String> {
    let t = raw_token.trim();
    if t.is_empty() {
        return Err(format!("Line {line_no}: empty node reference."));
    }

    let specs: &[(&str, &str, Option<EditorialNodeShape>)] = &[
        ("([", "])", Some(EditorialNodeShape::Queue)),
        ("((", "))", Some(EditorialNodeShape::Circle)),
        ("[[", "]]", Some(EditorialNodeShape::Subroutine)),
        ("[(", ")]", Some(EditorialNodeShape::Database)),
        ("{{", "}}", Some(EditorialNodeShape::Hexagon)),
        ("[", "]", None),
        ("(", ")", None),
        ("{", "}", Some(EditorialNodeShape::Diamond)),
    ];
    for &(open, close, shape) in specs {
        if let Some((id, inner)) = match_wrapped_shape(t, open, close) {
            let lbl = strip_quotes(inner);
            let idx = builder.ensure_node(id, zone);
            if !lbl.is_empty() {
                builder.nodes[idx].label = lbl;
            }
            if let Some(sh) = shape {
                if builder.nodes[idx].shape.is_none() {
                    builder.nodes[idx].shape = Some(sh);
                }
            }
            return Ok(id.to_string());
        }
    }
    if is_valid_id(t) {
        builder.ensure_node(t, zone);
        return Ok(t.to_string());
    }
    Err(format!(
        "Line {line_no}: unsupported flowchart node syntax \"{t}\"."
    ))
}

struct FlowStep {
    left: String,
    op: &'static str,
    label: Option<String>,
}

fn match_flow_op(s: &str, start: usize) -> Option<(usize, &'static str, Option<String>, usize)> {
    // s[start..] starts at whitespace
    let bytes = s.as_bytes();
    let mut p = start;
    if p >= bytes.len() || !bytes[p].is_ascii_whitespace() {
        return None;
    }
    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
        p += 1;
    }
    let rem = &s[p..];

    // 1) (<->|<-.->|<==>|-->|-.->|==>)(?:|([^|]+)|)?\s+
    for &(op, lit) in &[
        ("<-.->", "<-.->"),
        ("<==>", "<==>"),
        ("<-->", "<-->"),
        ("-.->", "-.->"),
        ("==>", "==>"),
        ("-->", "-->"),
    ] {
        if let Some(after_op) = rem.strip_prefix(lit) {
            let mut end_rel = lit.len();
            let mut label: Option<String> = None;
            if let Some(after_bar) = after_op.strip_prefix('|') {
                if let Some(close_bar) = after_bar.find('|') {
                    if close_bar > 0 {
                        label = Some(strip_quotes(&after_bar[..close_bar]));
                        end_rel += 1 + close_bar + 1;
                    } else {
                        return None;
                    }
                } else {
                    return None;
                }
            }
            let after_tok = &rem[end_rel..];
            let ws = after_tok
                .bytes()
                .take_while(|b| b.is_ascii_whitespace())
                .count();
            if ws > 0 {
                return Some((start, op, label, p + end_rel + ws));
            }
        }
    }

    // 2) --\s+([^>]+?)\s+-->\s+
    // 3) -\.\s+([^>]+?)\s+\.->\s+
    // 4) ==\s+([^>]+?)\s+==>\s+
    for &(prefix, suffix, op) in &[
        ("--", "-->", "-->"),
        ("-.", ".->", "-.->"),
        ("==", "==>", "==>"),
    ] {
        if let Some(after_pref) = rem.strip_prefix(prefix) {
            let ws1 = after_pref
                .bytes()
                .take_while(|b| b.is_ascii_whitespace())
                .count();
            if ws1 > 0 {
                let text_start = p + prefix.len() + ws1;
                let search = &s[text_start..];
                // find earliest `\s+<suffix>\s+` before any '>' outside suffix
                let mut i = 0;
                let sb = search.as_bytes();
                while i < sb.len() {
                    if sb[i] == b'>' {
                        break;
                    }
                    if sb[i].is_ascii_whitespace() {
                        let lbl_end = i;
                        while i < sb.len() && sb[i].is_ascii_whitespace() {
                            i += 1;
                        }
                        if i > lbl_end && search[i..].starts_with(suffix) {
                            let after_suf = &search[i + suffix.len()..];
                            let ws2 = after_suf
                                .bytes()
                                .take_while(|b| b.is_ascii_whitespace())
                                .count();
                            if ws2 > 0 && lbl_end > 0 {
                                let lbl = strip_quotes(&search[..lbl_end]);
                                let end_idx = text_start + i + suffix.len() + ws2;
                                return Some((start, op, Some(lbl), end_idx));
                            }
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
    }

    None
}

fn split_flow_edge_chain(
    line: &str,
    line_no: usize,
) -> Result<(Vec<FlowStep>, Option<String>), String> {
    let mut parts = Vec::new();
    let mut last_index = 0usize;
    let mut i = 0usize;
    let bytes = line.as_bytes();
    while i < bytes.len() {
        if bytes[i].is_ascii_whitespace() {
            if let Some((m_start, op, label, m_end)) = match_flow_op(line, i) {
                let left = line[last_index..m_start].trim().to_string();
                parts.push(FlowStep { left, op, label });
                last_index = m_end;
                i = m_end;
                continue;
            }
        }
        i += 1;
    }
    if parts.is_empty() {
        return Ok((parts, None));
    }
    let tail = line[last_index..].trim().to_string();
    if tail.is_empty() {
        return Err(format!(
            "Line {line_no}: trailing arrow with missing target node in \"{line}\"."
        ));
    }
    Ok((parts, Some(tail)))
}

fn parse_direction_stmt(s: &str) -> Option<Direction> {
    let mut parts = s.split_whitespace();
    let kw = parts.next()?;
    if !kw.eq_ignore_ascii_case("direction") {
        return None;
    }
    let d = parts.next()?.to_ascii_uppercase();
    if parts.next().is_some() {
        return None;
    }
    match d.as_str() {
        "TD" | "TB" => Some(Direction::TD),
        "LR" | "RL" => Some(Direction::LR),
        _ => None,
    }
}

fn parse_state_diagram(
    lines: &[&str],
    start_line_idx: usize,
    opts: Option<&MermaidParseOptions>,
) -> Result<EditorialSection, String> {
    let mut b = GraphBuilder::new(Direction::LR);
    let mut zone_stack: Vec<String> = Vec::new();

    for (offset, raw_line) in lines[start_line_idx..].iter().enumerate() {
        let line_no = start_line_idx + offset + 1;
        let raw = raw_line.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(rest) = raw.strip_prefix("%%") {
            b.apply_directive(rest.trim(), line_no)?;
            continue;
        }
        let comment_cut = strip_inline_comment(raw);
        if comment_cut.is_empty() {
            continue;
        }

        if comment_cut == "}" {
            if zone_stack.is_empty() {
                return Err(format!("Line {line_no}: unmatched closing brace \"}}\"."));
            }
            zone_stack.pop();
            continue;
        }

        if let Some(d) = parse_direction_stmt(comment_cut) {
            b.direction = d;
            continue;
        }

        let cur_zone = if zone_stack.is_empty() {
            None
        } else {
            Some(zone_stack.join(" / "))
        };

        // state "Label" as id {  OR  state <label> {
        if let Some(after_state) = comment_cut.strip_prefix("state") {
            if after_state.starts_with(char::is_whitespace) {
                let rest = after_state.trim_start();
                if let Some(before_brace) = rest.strip_suffix('{') {
                    let inner = before_brace.trim_end();
                    // Check `state "Label" as id`
                    if let Some(after_q) = inner.strip_prefix('"') {
                        if let Some(end_q) = after_q.find('"') {
                            let lbl = after_q[..end_q].trim();
                            let after_lbl = after_q[end_q + 1..].trim_start();
                            if let Some(after_as) = after_lbl.strip_prefix("as") {
                                if after_as.starts_with(char::is_whitespace)
                                    && is_valid_id(after_as.trim())
                                {
                                    zone_stack.push(lbl.to_string());
                                    continue;
                                }
                            }
                        }
                    }
                    if !inner.is_empty() {
                        zone_stack.push(strip_quotes(inner));
                        continue;
                    }
                }
            }
        }

        // state "Display Label" as id (case-insensitive state / as)
        if comment_cut.len() >= 6
            && comment_cut[..5].eq_ignore_ascii_case("state")
            && comment_cut.as_bytes()[5].is_ascii_whitespace()
        {
            let rest = comment_cut[5..].trim_start();
            // find `\s+as\s+<id>$` case-insensitively
            let bytes = rest.as_bytes();
            let mut matched_state_as = false;
            let mut i = 0;
            while i + 4 < bytes.len() {
                if bytes[i].is_ascii_whitespace() {
                    let ws1 = i;
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if i + 2 < bytes.len()
                        && rest[i..i + 2].eq_ignore_ascii_case("as")
                        && bytes[i + 2].is_ascii_whitespace()
                    {
                        let mut k = i + 2;
                        while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                            k += 1;
                        }
                        let id = &rest[k..];
                        let label_part = rest[..ws1].trim();
                        if !label_part.is_empty() && is_valid_id(id) {
                            let lbl = strip_quotes(label_part);
                            let idx = b.ensure_node(id, cur_zone.as_deref());
                            b.nodes[idx].label = lbl;
                            matched_state_as = true;
                            break;
                        }
                    }
                } else {
                    i += 1;
                }
            }
            if matched_state_as {
                continue;
            }
        }

        // Edge: u --> v [: label]   OR   u -.-> v [: label]   OR   u ==> v [: label]
        if let Some((from_tok, op, to_tok, lbl_raw)) = parse_state_edge(comment_cut) {
            let lbl = lbl_raw.map(strip_quotes);
            if from_tok == "[*]" && to_tok == "[*]" {
                return Err(format!("Line {line_no}: invalid transition \"[*] --> [*]\"."));
            }
            if from_tok == "[*]" {
                let idx = b.ensure_node(to_tok, cur_zone.as_deref());
                b.nodes[idx].start = Some(true);
                continue;
            }
            if to_tok == "[*]" {
                let idx = b.ensure_node(from_tok, cur_zone.as_deref());
                b.nodes[idx].end = Some(true);
                continue;
            }
            b.ensure_node(from_tok, cur_zone.as_deref());
            b.ensure_node(to_tok, cur_zone.as_deref());
            b.edges.push(EditorialEdge {
                from: from_tok.to_string(),
                to: to_tok.to_string(),
                label: lbl,
                dashed: if op == "-.->" { Some(true) } else { Some(false) },
                thick: if op == "==>" { Some(true) } else { Some(false) },
                tone: if op == "==>" {
                    Some(EditorialTone::Link)
                } else {
                    None
                },
                ..Default::default()
            });
            continue;
        }

        // State subtitle / description: id : subtitle
        if let Some(colon) = comment_cut.find(':') {
            let id = comment_cut[..colon].trim();
            let sub = comment_cut[colon + 1..].trim();
            if is_valid_id(id) && !sub.is_empty() {
                let idx = b.ensure_node(id, cur_zone.as_deref());
                let clean_sub = strip_quotes(sub);
                if !clean_sub.is_empty() {
                    b.nodes[idx]
                        .sublabel_lines
                        .get_or_insert_with(Vec::new)
                        .push(clean_sub);
                }
                continue;
            }
        }

        return Err(format!(
            "Line {line_no}: unsupported stateDiagram syntax \"{comment_cut}\". Check node IDs, arrows (-->, -.->, ==>), or %% directives."
        ));
    }

    if let Some(last) = zone_stack.last() {
        return Err(format!(
            "Unclosed state block \"{last}\" (missing \"}}\")."
        ));
    }
    b.build(opts)
}

fn parse_state_edge(s: &str) -> Option<(&str, &str, &str, Option<&str>)> {
    let bytes = s.as_bytes();
    let first_ws = bytes.iter().position(|b| b.is_ascii_whitespace())?;
    let from_tok = &s[..first_ws];
    if from_tok != "[*]" && !is_valid_id(from_tok) {
        return None;
    }
    let mut pos = first_ws;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let rem = &s[pos..];
    let (op, op_len) = if rem.starts_with("-.->") {
        ("-.->", 4)
    } else if rem.starts_with("==>") {
        ("==>", 3)
    } else if rem.starts_with("-->") {
        ("-->", 3)
    } else {
        return None;
    };
    pos += op_len;
    if pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
        return None;
    }
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let after_op = &s[pos..];
    let to_end = if after_op.starts_with("[*]") {
        3
    } else {
        let ab = after_op.as_bytes();
        if ab.is_empty() || !is_id_start(ab[0]) {
            return None;
        }
        let mut k = 1;
        while k < ab.len() && is_id_char(ab[k]) {
            k += 1;
        }
        k
    };
    let to_tok = &after_op[..to_end];
    let rest = after_op[to_end..].trim_start();
    if rest.is_empty() {
        return Some((from_tok, op, to_tok, None));
    }
    let lbl = rest.strip_prefix(':')?.trim();
    if lbl.is_empty() {
        return None;
    }
    Some((from_tok, op, to_tok, Some(lbl)))
}

fn split_top_level_amps(raw: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    for (idx, ch) in raw.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth = (depth - 1).max(0),
            '&' if depth == 0 => {
                let seg = raw[start..idx].trim();
                if !seg.is_empty() {
                    parts.push(seg);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn parse_flow_node_group(
    raw_group: &str,
    builder: &mut GraphBuilder,
    zone: Option<&str>,
    line_no: usize,
) -> Result<Vec<String>, String> {
    let items = split_top_level_amps(raw_group);
    if items.is_empty() {
        return Err(format!("Line {line_no}: empty node reference."));
    }
    let mut ids = Vec::with_capacity(items.len());
    for tok in items {
        ids.push(parse_flow_node_token(tok, builder, zone, line_no)?);
    }
    Ok(ids)
}

fn parse_flowchart(
    lines: &[&str],
    start_line_idx: usize,
    header_dir: Direction,
    opts: Option<&MermaidParseOptions>,
) -> Result<EditorialSection, String> {
    let mut b = GraphBuilder::new(header_dir);
    let mut zone_stack: Vec<String> = Vec::new();

    for (offset, raw_line) in lines[start_line_idx..].iter().enumerate() {
        let line_no = start_line_idx + offset + 1;
        let raw = raw_line.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(rest) = raw.strip_prefix("%%") {
            b.apply_directive(rest.trim(), line_no)?;
            continue;
        }
        let clean = strip_inline_comment(raw);
        if clean.is_empty() {
            continue;
        }

        if clean.eq_ignore_ascii_case("end") {
            if zone_stack.is_empty() {
                return Err(format!(
                    "Line {line_no}: unmatched \"end\" outside any subgraph."
                ));
            }
            zone_stack.pop();
            continue;
        }

        if clean.len() >= 9
            && clean[..8].eq_ignore_ascii_case("subgraph")
            && clean.as_bytes()[8].is_ascii_whitespace()
        {
            let rest = clean[8..].trim();
            // Check `id [Title]`
            let mut pushed = false;
            let rb = rest.as_bytes();
            if !rb.is_empty() && is_id_start(rb[0]) {
                let mut k = 1;
                while k < rb.len() && is_id_char(rb[k]) {
                    k += 1;
                }
                let after_id = rest[k..].trim_start();
                if let Some(inner) = after_id.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                    if !inner.is_empty() {
                        zone_stack.push(strip_quotes(inner));
                        pushed = true;
                    }
                }
            }
            if !pushed && !rest.is_empty() {
                zone_stack.push(strip_quotes(rest));
                pushed = true;
            }
            if pushed {
                continue;
            }
        }

        if let Some(d) = parse_direction_stmt(clean) {
            b.direction = d;
            continue;
        }

        let cur_zone = if zone_stack.is_empty() {
            None
        } else {
            Some(zone_stack.join(" / "))
        };

        let (chain, tail_opt) = split_flow_edge_chain(clean, line_no)?;
        if !chain.is_empty() {
            if let Some(tail) = tail_opt {
                let mut groups = Vec::with_capacity(chain.len() + 1);
                for step in &chain {
                    groups.push(parse_flow_node_group(
                        &step.left,
                        &mut b,
                        cur_zone.as_deref(),
                        line_no,
                    )?);
                }
                groups.push(parse_flow_node_group(
                    &tail,
                    &mut b,
                    cur_zone.as_deref(),
                    line_no,
                )?);
                for (k, step) in chain.iter().enumerate() {
                    let op = step.op;
                    let is_dashed = op == "-.->" || op == "<-.->";
                    let is_thick = op == "==>" || op == "<==>";
                    let is_bidi = op.starts_with('<');
                    for u in &groups[k] {
                        for v in &groups[k + 1] {
                            b.edges.push(EditorialEdge {
                                from: u.clone(),
                                to: v.clone(),
                                label: step.label.clone(),
                                dashed: Some(is_dashed),
                                thick: Some(is_thick),
                                bidirectional: if is_bidi { Some(true) } else { None },
                                tone: if is_thick {
                                    Some(EditorialTone::Link)
                                } else {
                                    None
                                },
                                ..Default::default()
                            });
                        }
                    }
                }
                continue;
            }
        }

        parse_flow_node_group(clean, &mut b, cur_zone.as_deref(), line_no)?;
    }

    if let Some(last) = zone_stack.last() {
        return Err(format!("Unclosed subgraph \"{last}\" (missing \"end\")."));
    }
    b.build(opts)
}

pub fn parse_mermaid_any(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<ParsedMermaidDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut header_idx: Option<usize> = None;
    let mut leading_directives: Vec<(String, usize)> = Vec::new();
    let mut frontmatter_lines: Vec<String> = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" && frontmatter_lines.is_empty() && leading_directives.is_empty() {
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                if lines[i].trim() == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                frontmatter_lines.push(lines[i].to_string());
                i += 1;
            }
            if !closed {
                return Err("Unclosed YAML frontmatter \"---\" block.".to_string());
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            leading_directives.push((rest.trim().to_string(), i + 1));
            i += 1;
            continue;
        }
        header_idx = Some(i);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err("Mermaid input is empty (expected stateDiagram-v2, flowchart LR|TD, mindmap, patternmap, sequenceDiagram, erDiagram, classDiagram, or timeline).".to_string());
    };

    let header = lines[h_idx].trim();
    let header_lower = header.to_ascii_lowercase();

    for &(family, kw) in &[
        ("sequenceDiagram", "sequencediagram"),
        ("erDiagram", "erdiagram"),
        ("classDiagram", "classdiagram"),
        ("timeline", "timeline"),
    ] {
        if header_lower == kw {
            return Err(format!(
                "Mermaid family \"{family}\" is scheduled for Milestone 2 in Rust."
            ));
        }
    }

    for future in ["gantt", "gitGraph", "journey", "pie", "quadrantChart", "sankey-beta"] {
        if header_lower.starts_with(&future.to_ascii_lowercase()) {
            return Err(format!(
                "Line {}: \"{future}\" is not yet supported. Supported headers: stateDiagram-v2, flowchart LR|TD, mindmap, patternmap, sequenceDiagram, erDiagram, classDiagram, timeline.",
                h_idx + 1
            ));
        }
    }

    let section = if header_lower == "statediagram" || header_lower == "statediagram-v2" {
        parse_state_diagram(&lines, h_idx + 1, opts)?
    } else if header_lower == "mindmap" {
        super::mindmap::parse_mindmap(&lines, h_idx + 1, &frontmatter_lines, opts)?
    } else if header_lower == "patternmap"
        || header_lower == "patternmap td"
        || header_lower == "patternmap tb"
        || header_lower == "patternmap lr"
        || header_lower == "patternmap rl"
    {
        let mut parts = header.split_whitespace();
        let _kw = parts.next();
        let dir = match parts.next().map(str::to_ascii_uppercase).as_deref() {
            Some("LR") | Some("RL") => Direction::LR,
            _ => Direction::TD,
        };
        super::patternmap::parse_patternmap(&lines, h_idx + 1, dir, opts)?
    } else {
        let mut parts = header.split_whitespace();
        let kw = parts.next().unwrap_or("");
        let dir_tok = parts.next();
        if (!kw.eq_ignore_ascii_case("flowchart") && !kw.eq_ignore_ascii_case("graph"))
            || parts.next().is_some()
        {
            return Err(format!(
                "Line {}: unsupported Mermaid header \"{header}\". Use stateDiagram-v2, flowchart LR|TD, mindmap, patternmap, sequenceDiagram, erDiagram, classDiagram, or timeline.",
                h_idx + 1
            ));
        }
        let dir = match dir_tok.map(str::to_ascii_uppercase).as_deref() {
            None => Direction::TD,
            Some("TD") | Some("TB") => Direction::TD,
            Some("LR") | Some("RL") => Direction::LR,
            Some(_) => {
                return Err(format!(
                    "Line {}: unsupported Mermaid header \"{header}\". Use stateDiagram-v2, flowchart LR|TD, mindmap, patternmap, sequenceDiagram, erDiagram, classDiagram, or timeline.",
                    h_idx + 1
                ));
            }
        };
        parse_flowchart(&lines, h_idx + 1, dir, opts)?
    };

    if !leading_directives.is_empty() {
        let saved_kind = section.diagram_kind;
        let mut replay = GraphBuilder::new(section.direction);
        replay.title = section.title;
        for (idx, n) in section.nodes.into_iter().enumerate() {
            replay.node_idx.insert(n.id.clone(), idx);
            replay.nodes.push(n);
        }
        replay.edges = section.edges;
        for (body, line_no) in leading_directives {
            replay.apply_directive(&body, line_no)?;
        }
        let mut built = replay.build(opts)?;
        built.diagram_kind = saved_kind;
        return Ok(ParsedMermaidDiagram::Graph(built));
    }

    Ok(ParsedMermaidDiagram::Graph(section))
}

pub fn parse_mermaid(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<EditorialSection, String> {
    match parse_mermaid_any(input, opts)? {
        ParsedMermaidDiagram::Graph(sec) => Ok(sec),
    }
}
