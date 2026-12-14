use std::collections::BTreeMap;

use crate::charts::{
    parse_mermaid_funnel, parse_mermaid_heatmap, parse_mermaid_radar, parse_mermaid_treemap,
    parse_mermaid_unitgrid, parse_mermaid_waterfall,
};
use crate::delta::parse_mermaid_delta;
use crate::document::DiagramDocument;
use crate::editorial::types::{
    Direction, EditorialEdge, EditorialLegendItem, EditorialNode, EditorialNodeShape,
    EditorialPhaseColor, EditorialSection, EditorialTone, LegendKind,
};
use crate::er::{parse_mermaid_class, parse_mermaid_er};
use crate::gantt::parse_mermaid_gantt;
use crate::gitgraph::parse_mermaid_gitgraph;
use crate::packet::parse_mermaid_packet;
use crate::process::{
    parse_mermaid_fishbone, parse_mermaid_kanban, parse_mermaid_loop,
    parse_mermaid_security_matrix, parse_mermaid_traceability,
};
use crate::quadrant::parse_mermaid_quadrant;
use crate::sankey::parse_mermaid_sankey;
use crate::sequence::parse_mermaid_sequence;
use crate::swimlane::parse_mermaid_swimlane;
use crate::systems::{
    parse_mermaid_deployment, parse_mermaid_event_model, parse_mermaid_pert,
    parse_mermaid_service_blueprint, parse_mermaid_wardley,
};
use crate::timeline::parse_mermaid_timeline;
use crate::parse_util::{
    parse_direction_stmt, slugify_ident, split_quoted_delims, split_top_level_delims, strip_quotes,
    strip_ws_inline_comment,
};
use crate::xychart::{parse_mermaid_pie, parse_mermaid_xychart};

#[derive(Debug, Clone, Default)]
pub struct MermaidParseOptions {
    pub direction: Option<Direction>,
    pub title: Option<String>,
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
    slugify_ident(raw, "node", "n_")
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
            for id in split_quoted_delims(val, &[',']) {
                let idx = self.ensure_node(&id, None);
                self.nodes[idx].start = Some(true);
            }
            return Ok(());
        }
        if key == "end" || key == "terminal" {
            for id in split_quoted_delims(val, &[',']) {
                let idx = self.ensure_node(&id, None);
                self.nodes[idx].end = Some(true);
            }
            return Ok(());
        }
        if key == "phase" {
            for item in split_quoted_delims(val, &[',']) {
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
                let color = EditorialPhaseColor::parse(&color_raw).ok_or_else(|| {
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
            for item in split_quoted_delims(val, &[',']) {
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
                let tone = EditorialTone::parse(&tone_raw).ok_or_else(|| {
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
            for item in split_quoted_delims(val, &[',']) {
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
            for item in split_quoted_delims(val, &[',']) {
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
            for item in split_quoted_delims(val, &[',']) {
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
                        .unwrap_or_else(|| format!("{} phase", pc.title_str()));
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
        let comment_cut = strip_ws_inline_comment(raw);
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

fn parse_flow_node_group(
    raw_group: &str,
    builder: &mut GraphBuilder,
    zone: Option<&str>,
    line_no: usize,
) -> Result<Vec<String>, String> {
    let items = split_top_level_delims(raw_group, &['&'], false, false);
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
        let clean = strip_ws_inline_comment(raw);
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
) -> Result<DiagramDocument, String> {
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

    if header_lower == "sequencediagram" {
        let mut diag = parse_mermaid_sequence(input)?;
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::Sequence(diag));
    }
    if header_lower == "erdiagram" {
        let mut diag = parse_mermaid_er(input)?;
        if let Some(d) = opts.and_then(|o| o.direction) {
            diag.direction = Some(d);
        }
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::Er(diag));
    }
    if header_lower == "classdiagram" {
        let mut diag = parse_mermaid_class(input)?;
        if let Some(d) = opts.and_then(|o| o.direction) {
            diag.direction = Some(d);
        }
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::Er(diag));
    }
    if header_lower == "timeline" {
        let mut diag = parse_mermaid_timeline(input)?;
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::Timeline(diag));
    }

    if header_lower == "gantt" {
        let mut diag = parse_mermaid_gantt(input)?;
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::Gantt(diag));
    }
    if header_lower == "sankey-beta" || header_lower == "sankey" {
        let mut diag = parse_mermaid_sankey(input)?;
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::Sankey(diag));
    }
    if header_lower == "quadrantchart" {
        let mut diag = parse_mermaid_quadrant(input)?;
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::Quadrant(diag));
    }
    if header_lower == "gitgraph" || header_lower.starts_with("gitgraph ") || header_lower.starts_with("gitgraph:") {
        let mut diag = parse_mermaid_gitgraph(input)?;
        if let Some(d) = opts.and_then(|o| o.direction) {
            diag.direction = d;
        }
        if let Some(t) = opts.and_then(|o| o.title.as_ref()) {
            diag.title = Some(t.clone());
        }
        return Ok(DiagramDocument::GitGraph(diag));
    }

    if header_lower == "deltadiagram"
        || header_lower.starts_with("deltadiagram ")
        || ((header_lower.starts_with("flowchart") || header_lower.starts_with("graph"))
            && lines
                .iter()
                .any(|l| l.trim_start().to_ascii_lowercase().starts_with("%% diff:")))
    {
        return Ok(DiagramDocument::Delta(parse_mermaid_delta(input, opts)?));
    }
    if header_lower == "swimlane" || header_lower.starts_with("swimlane ") {
        return Ok(DiagramDocument::Swimlane(parse_mermaid_swimlane(input, opts)?));
    }
    if header_lower == "packet-beta"
        || header_lower == "packet"
        || header_lower.starts_with("packet-beta ")
        || header_lower.starts_with("packet ")
    {
        return Ok(DiagramDocument::Packet(parse_mermaid_packet(input, opts)?));
    }
    if header_lower == "xychart-beta"
        || header_lower == "xychart"
        || header_lower.starts_with("xychart-beta ")
        || header_lower.starts_with("xychart ")
    {
        return Ok(DiagramDocument::XyChart(parse_mermaid_xychart(input, opts)?));
    }
    if header_lower == "pie" || header_lower.starts_with("pie ") || header_lower.starts_with("pie:") {
        return Ok(DiagramDocument::Pie(parse_mermaid_pie(input, opts)?));
    }
    if header_lower == "wardleymap"
        || header_lower == "wardley"
        || header_lower.starts_with("wardleymap ")
        || header_lower.starts_with("wardley ")
    {
        return Ok(DiagramDocument::Wardley(parse_mermaid_wardley(input, opts)?));
    }
    if header_lower == "eventmodel"
        || header_lower == "eventmodeling"
        || header_lower.starts_with("eventmodel ")
        || header_lower.starts_with("eventmodeling ")
    {
        return Ok(DiagramDocument::EventModel(parse_mermaid_event_model(input, opts)?));
    }
    if header_lower == "deployment"
        || header_lower == "deploymentdiagram"
        || header_lower.starts_with("deployment ")
        || header_lower.starts_with("deploymentdiagram ")
    {
        return Ok(DiagramDocument::Deployment(parse_mermaid_deployment(input, opts)?));
    }
    if header_lower == "pert"
        || header_lower == "schedulenetwork"
        || header_lower.starts_with("pert ")
        || header_lower.starts_with("schedulenetwork ")
    {
        return Ok(DiagramDocument::Pert(parse_mermaid_pert(input, opts)?));
    }
    if header_lower == "serviceblueprint" || header_lower.starts_with("serviceblueprint ") {
        return Ok(DiagramDocument::ServiceBlueprint(parse_mermaid_service_blueprint(input, opts)?));
    }
    if header_lower == "fishbone"
        || header_lower == "ishikawa"
        || header_lower.starts_with("fishbone ")
        || header_lower.starts_with("ishikawa ")
    {
        return Ok(DiagramDocument::Fishbone(parse_mermaid_fishbone(input, opts)?));
    }
    if header_lower == "traceability" || header_lower.starts_with("traceability ") {
        return Ok(DiagramDocument::Traceability(parse_mermaid_traceability(input, opts)?));
    }
    if header_lower == "securitymatrix"
        || header_lower == "rbacmatrix"
        || header_lower.starts_with("securitymatrix ")
        || header_lower.starts_with("rbacmatrix ")
    {
        return Ok(DiagramDocument::SecurityMatrix(parse_mermaid_security_matrix(input, opts)?));
    }
    if header_lower == "kanban"
        || header_lower == "storymap"
        || header_lower.starts_with("kanban ")
        || header_lower.starts_with("storymap ")
    {
        return Ok(DiagramDocument::Kanban(parse_mermaid_kanban(input, opts)?));
    }
    if header_lower == "loop"
        || header_lower == "flywheel"
        || header_lower.starts_with("loop ")
        || header_lower.starts_with("flywheel ")
    {
        return Ok(DiagramDocument::Loop(parse_mermaid_loop(input, opts)?));
    }
    if header_lower == "waterfall" || header_lower.starts_with("waterfall ") {
        return Ok(DiagramDocument::Waterfall(parse_mermaid_waterfall(input, opts)?));
    }
    if header_lower == "radar"
        || header_lower == "radarchart"
        || header_lower.starts_with("radar ")
        || header_lower.starts_with("radarchart ")
    {
        return Ok(DiagramDocument::Radar(parse_mermaid_radar(input, opts)?));
    }
    if header_lower == "heatmap" || header_lower.starts_with("heatmap ") {
        return Ok(DiagramDocument::Heatmap(parse_mermaid_heatmap(input, opts)?));
    }
    if header_lower == "unitgrid" || header_lower.starts_with("unitgrid ") {
        return Ok(DiagramDocument::Heatmap(parse_mermaid_unitgrid(input, opts)?));
    }
    if header_lower == "treemap" || header_lower.starts_with("treemap ") {
        return Ok(DiagramDocument::TreemapFunnel(parse_mermaid_treemap(input, opts)?));
    }
    if header_lower == "funnel"
        || header_lower == "pyramid"
        || header_lower.starts_with("funnel ")
        || header_lower.starts_with("pyramid ")
    {
        return Ok(DiagramDocument::TreemapFunnel(parse_mermaid_funnel(input, opts)?));
    }

    for future in ["journey"] {
        if header_lower.starts_with(&future.to_ascii_lowercase()) {
            return Err(format!(
                "Line {}: \"{future}\" is not yet supported. Supported headers: stateDiagram-v2, flowchart LR|TD, mindmap, patternmap, sequenceDiagram, erDiagram, classDiagram, timeline, gantt, sankey-beta, quadrantChart, gitGraph, deltaDiagram, swimlane, packet-beta, xychart-beta, pie.",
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
        return Ok(DiagramDocument::Section(built));
    }

    Ok(DiagramDocument::Section(section))
}

pub fn parse_mermaid(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<EditorialSection, String> {
    match parse_mermaid_any(input, opts)? {
        DiagramDocument::Section(sec) => Ok(sec),
        other => Err(format!(
            "Expected graph/flowchart/stateDiagram-v2, got {} (use parse_mermaid_any).",
            other.family_name()
        )),
    }
}
