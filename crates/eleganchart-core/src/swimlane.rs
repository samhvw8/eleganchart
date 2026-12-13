use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, ortho_path, rects_overlap, round4, text_width, wrap_text, FONT_MONO,
    FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{
    Direction, EditorialPhaseColor, EditorialTone, PaletteEntry, Point, Rect,
};
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc, HexPalette};
use crate::frontends::MermaidParseOptions;
use crate::parse_util::{
    find_outside_brackets_and_quotes, parse_direction, slugify, split_trailing_colon_label,
    strip_inline_comment, strip_quotes,
};
use crate::profiles::{
    resolve_render_options, EdgeStyle, LayoutDensity, RenderOptions, ResolvedRenderOptions,
};
use crate::svg_util::{next_svg_seq, push_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT};

const DEFAULT_LANE_PHASES: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Yellow,
    EditorialPhaseColor::Pink,
];

fn default_swimlane_kind() -> String {
    "swimlane".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SwimlaneNodeShape {
    #[default]
    Box,
    Diamond,
    Circle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwimlaneNode {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub shape: SwimlaneNodeShape,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sublabel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Swimlane {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    pub nodes: Vec<SwimlaneNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwimlaneEdge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub dashed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SwimlaneDiagram {
    #[serde(default = "default_swimlane_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub direction: Direction,
    pub lanes: Vec<Swimlane>,
    pub edges: Vec<SwimlaneEdge>,
}

fn parse_lane_header(raw_after_lane: &str, idx: usize) -> Result<(String, String, Option<EditorialPhaseColor>), String> {
    let without_brace = raw_after_lane.trim().trim_end_matches('{').trim();
    if without_brace.is_empty() {
        return Err("Lane declaration must have a name or id.".to_string());
    }

    let mut rest = without_brace;
    let mut color: Option<EditorialPhaseColor> = None;
    if let Some(hash_idx) = rest.rfind('#') {
        let candidate = rest[hash_idx + 1..].trim();
        if let Some(pc) = EditorialPhaseColor::parse_alias(candidate) {
            color = Some(pc);
            rest = rest[..hash_idx].trim();
        }
    }

    if let Some(open) = rest.find('[') {
        if let Some(close) = rest.rfind(']') {
            if close > open {
                let id_part = rest[..open].trim();
                let label_part = strip_quotes(&rest[open + 1..close]);
                let id = if id_part.is_empty() {
                    slugify(&label_part, "swimlane")
                } else {
                    id_part.to_string()
                };
                let label = if label_part.is_empty() {
                    id.clone()
                } else {
                    label_part
                };
                return Ok((id, label, color));
            }
        }
    }

    let label = strip_quotes(rest);
    if label.is_empty() {
        return Ok((format!("lane_{idx}"), format!("Lane {}", idx + 1), color));
    }
    let id = slugify(&label, "swimlane");
    Ok((id, label, color))
}

fn parse_swimlane_node_token(raw: &str) -> Result<(String, String, SwimlaneNodeShape, bool), String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("Expected swimlane node identifier.".to_string());
    }

    let specs: &[(&str, &str, SwimlaneNodeShape)] = &[
        ("((", "))", SwimlaneNodeShape::Circle),
        ("{", "}", SwimlaneNodeShape::Diamond),
        ("[", "]", SwimlaneNodeShape::Box),
        ("(", ")", SwimlaneNodeShape::Box),
    ];

    for &(open, close, shape) in specs {
        if let Some(open_idx) = t.find(open) {
            let id = t[..open_idx].trim();
            if id.is_empty() {
                return Err(format!("Missing node id before \"{open}\" in \"{t}\"."));
            }
            let rest = &t[open_idx + open.len()..];
            if let Some(close_rel) = rest.rfind(close) {
                let inner = strip_quotes(rest[..close_rel].trim());
                let label = if inner.is_empty() {
                    id.to_string()
                } else {
                    inner
                };
                return Ok((id.to_string(), label, shape, true));
            }
        }
    }

    let id = t.split_whitespace().next().unwrap_or(t);
    Ok((id.to_string(), id.to_string(), SwimlaneNodeShape::Box, false))
}

fn split_swimlane_edge(line: &str) -> Option<(&str, &str, Option<String>, bool, Option<EditorialTone>)> {
    for &(tok, dashed, tone) in &[
        ("-.->", true, None),
        ("==>", false, Some(EditorialTone::Link)),
        ("-->", false, None),
    ] {
        if let Some(pos) = find_outside_brackets_and_quotes(line, tok) {
            let lhs = line[..pos].trim();
            let mut rhs = line[pos + tok.len()..].trim();
            let mut label: Option<String> = None;
            if rhs.starts_with('|') {
                if let Some(end_bar) = rhs[1..].find('|') {
                    let lbl = strip_quotes(&rhs[1..1 + end_bar]);
                    if !lbl.is_empty() {
                        label = Some(lbl);
                    }
                    rhs = rhs[2 + end_bar..].trim();
                }
            }
            let (rhs_node, colon_lbl) = split_trailing_colon_label(rhs);
            if label.is_none() {
                label = colon_lbl;
            }
            return Some((lhs, rhs_node, label, dashed, tone));
        }
    }
    None
}

pub fn parse_mermaid_swimlane(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<SwimlaneDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();

    let mut header_idx: Option<usize> = None;
    let mut title: Option<String> = None;
    let mut subtitle: Option<String> = None;

    for (idx, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(comment) = trimmed.strip_prefix("%%") {
            let c = comment.trim();
            if let Some(rest) = c.strip_prefix("title:") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = c.strip_prefix("subtitle:") {
                subtitle = Some(strip_quotes(rest));
            }
            continue;
        }
        header_idx = Some(idx);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err("Swimlane input is empty (expected `swimlane [LR|TD]`).".to_string());
    };

    let header = lines[h_idx].trim();
    let header_parts: Vec<&str> = header.split_whitespace().collect();
    let kw = header_parts.first().copied().unwrap_or("");
    if !kw.eq_ignore_ascii_case("swimlane") {
        return Err(format!(
            "Line {}: expected `swimlane` header, got \"{header}\".",
            h_idx + 1
        ));
    }
    let mut direction = header_parts
        .get(1)
        .and_then(|d| parse_direction(d))
        .unwrap_or(Direction::LR);

    let mut lanes: Vec<Swimlane> = Vec::new();
    let mut edges: Vec<SwimlaneEdge> = Vec::new();
    let mut node_to_lane: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut active_lane: Option<usize> = None;

    let upsert_node = |lanes: &mut Vec<Swimlane>,
                       node_to_lane: &mut BTreeMap<String, (usize, usize)>,
                       target_lane: usize,
                       id: String,
                       label: String,
                       shape: SwimlaneNodeShape,
                       explicit: bool| {
        if let Some(&(li, ni)) = node_to_lane.get(&id) {
            let n = &mut lanes[li].nodes[ni];
            if explicit {
                if !label.is_empty() {
                    n.label = label;
                }
                n.shape = shape;
            }
        } else {
            let ni = lanes[target_lane].nodes.len();
            lanes[target_lane].nodes.push(SwimlaneNode {
                id: id.clone(),
                label,
                shape,
                sublabel: None,
                tone: None,
                phase_color: None,
            });
            node_to_lane.insert(id, (target_lane, ni));
        }
    };

    for (idx, raw) in lines.iter().enumerate().skip(h_idx + 1) {
        let line_no = idx + 1;
        let (code, comment) = strip_inline_comment(raw);
        if let Some(c) = comment {
            if let Some(rest) = c.strip_prefix("title:") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = c.strip_prefix("subtitle:") {
                subtitle = Some(strip_quotes(rest));
            }
        }
        let trimmed = code.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();

        if active_lane.is_none() {
            if let Some(rest) = trimmed.strip_prefix("title ").or_else(|| trimmed.strip_prefix("title:")) {
                title = Some(strip_quotes(rest));
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("subtitle ").or_else(|| trimmed.strip_prefix("subtitle:")) {
                subtitle = Some(strip_quotes(rest));
                continue;
            }
            if lower.starts_with("direction ") {
                if let Some(d) = parse_direction(trimmed["direction ".len()..].trim()) {
                    direction = d;
                }
                continue;
            }
        }

        if lower.starts_with("lane ") {
            if active_lane.is_some() {
                return Err(format!("Line {line_no}: nested lane blocks are not supported."));
            }
            let after_kw = trimmed["lane ".len()..].trim();
            if !after_kw.ends_with('{') {
                return Err(format!(
                    "Line {line_no}: lane header must end with `{{` (e.g. `lane \"Customer\" {{`)."
                ));
            }
            let (lane_id, lane_label, color) = parse_lane_header(after_kw, lanes.len())?;
            let li = lanes.len();
            lanes.push(Swimlane {
                id: lane_id,
                label: lane_label,
                phase_color: color,
                nodes: Vec::new(),
            });
            active_lane = Some(li);
            continue;
        }

        if trimmed == "}" || lower == "end" {
            if active_lane.is_none() {
                return Err(format!("Line {line_no}: unexpected `{trimmed}` outside lane block."));
            }
            active_lane = None;
            continue;
        }

        // Edge statement (inside a lane or top-level)
        if let Some((lhs, rhs, label, dashed, tone)) = split_swimlane_edge(trimmed) {
            let (u_id, u_lbl, u_sh, u_exp) = parse_swimlane_node_token(lhs)?;
            let (v_id, v_lbl, v_sh, v_exp) = parse_swimlane_node_token(rhs)?;

            let fallback_lane = if let Some(li) = active_lane {
                li
            } else if !lanes.is_empty() {
                0
            } else {
                lanes.push(Swimlane {
                    id: "default".to_string(),
                    label: "Process".to_string(),
                    phase_color: None,
                    nodes: Vec::new(),
                });
                0
            };

            if !node_to_lane.contains_key(&u_id) || u_exp {
                let target = node_to_lane
                    .get(&u_id)
                    .map(|&(li, _)| li)
                    .unwrap_or(fallback_lane);
                upsert_node(&mut lanes, &mut node_to_lane, target, u_id.clone(), u_lbl, u_sh, u_exp);
            }
            if !node_to_lane.contains_key(&v_id) || v_exp {
                let target = node_to_lane
                    .get(&v_id)
                    .map(|&(li, _)| li)
                    .unwrap_or(fallback_lane);
                upsert_node(&mut lanes, &mut node_to_lane, target, v_id.clone(), v_lbl, v_sh, v_exp);
            }

            edges.push(SwimlaneEdge {
                from: u_id,
                to: v_id,
                label,
                dashed,
                tone,
            });
            continue;
        }

        // Node declaration inside a lane
        if let Some(li) = active_lane {
            let (id, label, shape, explicit) = parse_swimlane_node_token(trimmed)?;
            upsert_node(&mut lanes, &mut node_to_lane, li, id, label, shape, explicit);
        } else {
            return Err(format!(
                "Line {line_no}: unexpected statement \"{trimmed}\" outside lane block."
            ));
        }
    }

    if active_lane.is_some() {
        return Err("Unclosed `lane { ... }` block (missing `}`).".to_string());
    }
    if lanes.is_empty() || node_to_lane.is_empty() {
        return Err("Swimlane diagram must declare at least one lane and one node.".to_string());
    }

    if let Some(o) = opts {
        if let Some(d) = o.direction {
            direction = d;
        }
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("swimlane"), "swimlane");
    Ok(SwimlaneDiagram {
        kind: default_swimlane_kind(),
        id,
        title,
        subtitle,
        direction,
        lanes,
        edges,
    })
}

pub fn parse_json_swimlane_value(val: &Value) -> Result<SwimlaneDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Swimlane JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if kind != "swimlane" {
            return Err(format!("Expected kind=\"swimlane\", got \"{kind}\"."));
        }
    }

    let mut diag = SwimlaneDiagram::deserialize(val)
        .map_err(|e| format!("Invalid swimlane JSON: {e}"))?;
    if diag.lanes.is_empty() {
        return Err("Swimlane JSON must contain at least one lane.".to_string());
    }

    let mut node_ids: BTreeSet<String> = BTreeSet::new();
    for (li, lane) in diag.lanes.iter_mut().enumerate() {
        if lane.id.trim().is_empty() {
            lane.id = if lane.label.trim().is_empty() {
                format!("lane_{li}")
            } else {
                slugify(&lane.label, "swimlane")
            };
        }
        if lane.label.trim().is_empty() {
            lane.label = lane.id.clone();
        }
        for node in &mut lane.nodes {
            if node.id.trim().is_empty() {
                return Err(format!("Lane \"{}\" contains a node with an empty id.", lane.label));
            }
            if node.label.trim().is_empty() {
                node.label = node.id.clone();
            }
            if !node_ids.insert(node.id.clone()) {
                return Err(format!("Duplicate swimlane node id \"{}\".", node.id));
            }
        }
    }

    if node_ids.is_empty() {
        return Err("Swimlane JSON must contain at least one node.".to_string());
    }
    for (ei, e) in diag.edges.iter().enumerate() {
        if !node_ids.contains(&e.from) || !node_ids.contains(&e.to) {
            return Err(format!(
                "Swimlane edge[{ei}] ({} -> {}) references an undeclared node id.",
                e.from, e.to
            ));
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("swimlane"), "swimlane");
    }
    diag.kind = default_swimlane_kind();
    Ok(diag)
}

pub fn parse_json_swimlane(input: &str) -> Result<SwimlaneDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid swimlane JSON input: {e}"))?;
    parse_json_swimlane_value(&val)
}

#[derive(Debug, Clone)]
struct PlacedNode {
    raw: SwimlaneNode,
    lane_idx: usize,
    rank: usize,
    title_lines: Vec<String>,
    sub_lines: Vec<String>,
    rect: Rect,
}

#[derive(Debug, Clone)]
struct PlacedLane {
    idx: usize,
    raw_id: String,
    label: String,
    label_lines: Vec<String>,
    phase: EditorialPhaseColor,
    band_rect: Rect,
    header_rect: Rect,
    _node_count: usize,
}

#[derive(Debug, Clone)]
struct RoutedEdge {
    raw: SwimlaneEdge,
    pts: Vec<Point>,
    is_back: bool,
    label_rect: Option<Rect>,
    label_lines: Vec<String>,
}

struct SwimlaneLayout {
    svg_w: f64,
    svg_h: f64,
    direction: Direction,
    title: Option<String>,
    subtitle: Option<String>,
    lanes: Vec<PlacedLane>,
    nodes: Vec<PlacedNode>,
    edges: Vec<RoutedEdge>,
}

fn compute_topological_ranks(
    node_ids: &[String],
    edges: &[SwimlaneEdge],
) -> BTreeMap<String, usize> {
    let mut idx_of: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, id) in node_ids.iter().enumerate() {
        idx_of.insert(id.as_str(), i);
    }
    let n = node_ids.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in edges {
        if let (Some(&u), Some(&v)) = (idx_of.get(e.from.as_str()), idx_of.get(e.to.as_str())) {
            if u != v {
                adj[u].push(v);
            }
        }
    }

    // DFS to identify cycle-forming back edges so longest-path ranking is DAG-safe.
    let mut state: Vec<u8> = vec![0; n]; // 0=unvisited, 1=visiting, 2=done
    let mut back_edges: BTreeSet<(usize, usize)> = BTreeSet::new();

    fn dfs(
        u: usize,
        adj: &[Vec<usize>],
        state: &mut [u8],
        back_edges: &mut BTreeSet<(usize, usize)>,
    ) {
        state[u] = 1;
        for &v in &adj[u] {
            if state[v] == 1 {
                back_edges.insert((u, v));
            } else if state[v] == 0 {
                dfs(v, adj, state, back_edges);
            }
        }
        state[u] = 2;
    }

    for i in 0..n {
        if state[i] == 0 {
            dfs(i, &adj, &mut state, &mut back_edges);
        }
    }

    let mut indeg = vec![0usize; n];
    let mut dag_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for u in 0..n {
        for &v in &adj[u] {
            if !back_edges.contains(&(u, v)) {
                dag_adj[u].push(v);
                indeg[v] += 1;
            }
        }
    }

    let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut rank = vec![0usize; n];
    for i in 0..n {
        if indeg[i] == 0 {
            queue.push_back(i);
        }
    }
    while let Some(u) = queue.pop_front() {
        for &v in &dag_adj[u] {
            rank[v] = rank[v].max(rank[u] + 1);
            indeg[v] -= 1;
            if indeg[v] == 0 {
                queue.push_back(v);
            }
        }
    }

    node_ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.clone(), rank[i]))
        .collect()
}

fn measure_swimlane_node(node: &SwimlaneNode, density: LayoutDensity) -> (Vec<String>, Vec<String>, f64, f64) {
    let max_chars = match node.shape {
        SwimlaneNodeShape::Diamond => 16,
        SwimlaneNodeShape::Circle => 14,
        SwimlaneNodeShape::Box => 22,
    };
    let title_lines = wrap_text(&node.label, max_chars, 3);
    let sub_lines = node
        .sublabel
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| wrap_text(s, max_chars + 4, 2))
        .unwrap_or_default();

    let title_w = title_lines
        .iter()
        .map(|l| text_width(l, 12.0, false, 0.0))
        .fold(0.0_f64, f64::max);
    let sub_w = sub_lines
        .iter()
        .map(|l| text_width(l, 10.0, false, 0.0))
        .fold(0.0_f64, f64::max);
    let text_w = title_w.max(sub_w);
    let text_h = (title_lines.len() as f64) * 16.0
        + if sub_lines.is_empty() {
            0.0
        } else {
            4.0 + (sub_lines.len() as f64) * 13.0
        };

    let pad = match density {
        LayoutDensity::Compact => 12.0,
        LayoutDensity::Balanced => 16.0,
        LayoutDensity::Spacious => 22.0,
    };

    match node.shape {
        SwimlaneNodeShape::Box => {
            let w = ceil4((text_w + pad * 2.0).max(104.0)).min(216.0);
            let h = ceil4((text_h + pad * 1.4).max(48.0));
            (title_lines, sub_lines, w, h)
        }
        SwimlaneNodeShape::Diamond => {
            let w = ceil4((text_w * 1.48 + pad * 2.2).max(116.0)).min(228.0);
            let h = ceil4((text_h * 1.6 + pad * 1.8).max(72.0));
            (title_lines, sub_lines, w, h)
        }
        SwimlaneNodeShape::Circle => {
            let d = ceil4((text_w.max(text_h) + pad * 2.0).max(60.0)).min(128.0);
            (title_lines, sub_lines, d, d)
        }
    }
}

fn lane_phase(lane: &Swimlane, idx: usize) -> EditorialPhaseColor {
    lane.phase_color
        .unwrap_or(DEFAULT_LANE_PHASES[idx % DEFAULT_LANE_PHASES.len()])
}

fn layout_swimlane(
    diagram: &SwimlaneDiagram,
    resolved: &ResolvedRenderOptions,
) -> SwimlaneLayout {
    let mut all_ids: Vec<String> = Vec::new();
    for lane in &diagram.lanes {
        for n in &lane.nodes {
            all_ids.push(n.id.clone());
        }
    }
    let ranks = compute_topological_ranks(&all_ids, &diagram.edges);
    let max_rank = ranks.values().copied().max().unwrap_or(0);

    let (rank_gap, node_gap, band_pad) = match resolved.density {
        LayoutDensity::Compact => (48.0, 14.0, 18.0),
        LayoutDensity::Balanced => (64.0, 20.0, 24.0),
        LayoutDensity::Spacious => (84.0, 28.0, 30.0),
    };

    // Measure every node
    struct Measured {
        raw: SwimlaneNode,
        _lane_idx: usize,
        _rank: usize,
        title_lines: Vec<String>,
        sub_lines: Vec<String>,
        w: f64,
        h: f64,
    }
    let mut measured: Vec<Measured> = Vec::new();
    let mut cell_items: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (li, lane) in diagram.lanes.iter().enumerate() {
        for n in &lane.nodes {
            let rank = *ranks.get(&n.id).unwrap_or(&0);
            let (title_lines, sub_lines, w, h) = measure_swimlane_node(n, resolved.density);
            let idx = measured.len();
            measured.push(Measured {
                raw: n.clone(),
                _lane_idx: li,
                _rank: rank,
                title_lines,
                sub_lines,
                w,
                h,
            });
            cell_items.entry((li, rank)).or_default().push(idx);
        }
    }

    let outer_pad = 24.0;
    let has_title = diagram.title.as_deref().is_some_and(|s| !s.trim().is_empty());
    let has_sub = diagram.subtitle.as_deref().is_some_and(|s| !s.trim().is_empty());
    let top_offset = outer_pad
        + if has_title { 28.0 } else { 0.0 }
        + if has_sub { 20.0 } else { 0.0 }
        + if has_title || has_sub { 10.0 } else { 0.0 };

    let mut placed_lanes: Vec<PlacedLane> = Vec::with_capacity(diagram.lanes.len());
    let mut placed_nodes: Vec<PlacedNode> = vec![
        PlacedNode {
            raw: SwimlaneNode {
                id: String::new(),
                label: String::new(),
                shape: SwimlaneNodeShape::Box,
                sublabel: None,
                tone: None,
                phase_color: None,
            },
            lane_idx: 0,
            rank: 0,
            title_lines: Vec::new(),
            sub_lines: Vec::new(),
            rect: Rect::default(),
        };
        measured.len()
    ];

    let (svg_w, svg_h) = match diagram.direction {
        Direction::LR => {
            // Horizontal lanes stacked vertically; ranks flow left-to-right
            let mut rank_widths = vec![120.0_f64; max_rank + 1];
            for (&(_, r), idxs) in &cell_items {
                let w = idxs.iter().map(|&i| measured[i].w).fold(0.0_f64, f64::max);
                rank_widths[r] = rank_widths[r].max(w);
            }

            let lane_header_w = diagram
                .lanes
                .iter()
                .map(|l| {
                    let lines = wrap_text(&l.label, 14, 3);
                    let tw = lines
                        .iter()
                        .map(|s| text_width(s, 12.0, false, 0.0))
                        .fold(0.0_f64, f64::max);
                    ceil4((tw + 28.0).max(116.0))
                })
                .fold(116.0_f64, f64::max)
                .min(180.0);

            let content_x = outer_pad + lane_header_w + band_pad;
            let mut rank_x = vec![0.0_f64; max_rank + 1];
            let mut cx = content_x;
            for r in 0..=max_rank {
                rank_x[r] = cx;
                cx += rank_widths[r] + rank_gap;
            }
            let total_band_w = (cx - rank_gap + band_pad) - outer_pad;

            let mut cur_y = top_offset;
            for (li, lane) in diagram.lanes.iter().enumerate() {
                let mut max_stack_h = 64.0_f64;
                for r in 0..=max_rank {
                    if let Some(idxs) = cell_items.get(&(li, r)) {
                        let sum_h: f64 = idxs.iter().map(|&i| measured[i].h).sum();
                        let gaps = (idxs.len().saturating_sub(1) as f64) * node_gap;
                        max_stack_h = max_stack_h.max(sum_h + gaps);
                    }
                }
                let band_h = ceil4(max_stack_h + band_pad * 2.0);
                let header_rect = Rect {
                    x: outer_pad,
                    y: cur_y,
                    w: lane_header_w,
                    h: band_h,
                };
                let band_rect = Rect {
                    x: outer_pad,
                    y: cur_y,
                    w: total_band_w,
                    h: band_h,
                };
                placed_lanes.push(PlacedLane {
                    idx: li,
                    raw_id: lane.id.clone(),
                    label: lane.label.clone(),
                    label_lines: wrap_text(&lane.label, 14, 3),
                    phase: lane_phase(lane, li),
                    band_rect,
                    header_rect,
                    _node_count: lane.nodes.len(),
                });

                for r in 0..=max_rank {
                    if let Some(idxs) = cell_items.get(&(li, r)) {
                        let stack_h: f64 = idxs.iter().map(|&i| measured[i].h).sum::<f64>()
                            + (idxs.len().saturating_sub(1) as f64) * node_gap;
                        let mut ny = round4(cur_y + (band_h - stack_h) * 0.5);
                        for &mi in idxs {
                            let m = &measured[mi];
                            let nx = round4(rank_x[r] + (rank_widths[r] - m.w) * 0.5);
                            placed_nodes[mi] = PlacedNode {
                                raw: m.raw.clone(),
                                lane_idx: li,
                                rank: r,
                                title_lines: m.title_lines.clone(),
                                sub_lines: m.sub_lines.clone(),
                                rect: Rect {
                                    x: nx,
                                    y: ny,
                                    w: m.w,
                                    h: m.h,
                                },
                            };
                            ny = round4(ny + m.h + node_gap);
                        }
                    }
                }

                cur_y = round4(cur_y + band_h);
            }

            (
                ceil4(outer_pad * 2.0 + total_band_w).max(520.0),
                ceil4(cur_y + outer_pad),
            )
        }
        Direction::TD => {
            // Vertical lanes side-by-side; ranks flow top-to-bottom
            let mut rank_heights = vec![60.0_f64; max_rank + 1];
            for (&(_, r), idxs) in &cell_items {
                let h = idxs.iter().map(|&i| measured[i].h).fold(0.0_f64, f64::max);
                rank_heights[r] = rank_heights[r].max(h);
            }

            let lane_header_h = 44.0_f64;
            let content_y = top_offset + lane_header_h + band_pad;
            let mut rank_y = vec![0.0_f64; max_rank + 1];
            let mut cy = content_y;
            for r in 0..=max_rank {
                rank_y[r] = cy;
                cy += rank_heights[r] + rank_gap;
            }
            let total_band_h = (cy - rank_gap + band_pad) - top_offset;

            let mut cur_x = outer_pad;
            for (li, lane) in diagram.lanes.iter().enumerate() {
                let header_w = text_width(&lane.label, 12.0, false, 0.0) + 32.0;
                let mut max_stack_w = header_w.max(132.0);
                for r in 0..=max_rank {
                    if let Some(idxs) = cell_items.get(&(li, r)) {
                        let sum_w: f64 = idxs.iter().map(|&i| measured[i].w).sum();
                        let gaps = (idxs.len().saturating_sub(1) as f64) * node_gap;
                        max_stack_w = max_stack_w.max(sum_w + gaps);
                    }
                }
                let band_w = ceil4(max_stack_w + band_pad * 2.0);
                let header_rect = Rect {
                    x: cur_x,
                    y: top_offset,
                    w: band_w,
                    h: lane_header_h,
                };
                let band_rect = Rect {
                    x: cur_x,
                    y: top_offset,
                    w: band_w,
                    h: total_band_h,
                };
                placed_lanes.push(PlacedLane {
                    idx: li,
                    raw_id: lane.id.clone(),
                    label: lane.label.clone(),
                    label_lines: wrap_text(&lane.label, 20, 2),
                    phase: lane_phase(lane, li),
                    band_rect,
                    header_rect,
                    _node_count: lane.nodes.len(),
                });

                for r in 0..=max_rank {
                    if let Some(idxs) = cell_items.get(&(li, r)) {
                        let stack_w: f64 = idxs.iter().map(|&i| measured[i].w).sum::<f64>()
                            + (idxs.len().saturating_sub(1) as f64) * node_gap;
                        let mut nx = round4(cur_x + (band_w - stack_w) * 0.5);
                        for &mi in idxs {
                            let m = &measured[mi];
                            let ny = round4(rank_y[r] + (rank_heights[r] - m.h) * 0.5);
                            placed_nodes[mi] = PlacedNode {
                                raw: m.raw.clone(),
                                lane_idx: li,
                                rank: r,
                                title_lines: m.title_lines.clone(),
                                sub_lines: m.sub_lines.clone(),
                                rect: Rect {
                                    x: nx,
                                    y: ny,
                                    w: m.w,
                                    h: m.h,
                                },
                            };
                            nx = round4(nx + m.w + node_gap);
                        }
                    }
                }

                cur_x = round4(cur_x + band_w);
            }

            (
                ceil4(cur_x + outer_pad).max(520.0),
                ceil4(top_offset + total_band_h + outer_pad),
            )
        }
    };

    let mut node_by_id: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, n) in placed_nodes.iter().enumerate() {
        node_by_id.insert(n.raw.id.as_str(), i);
    }

    // Seed obstacle rects for collision-free edge label placement
    let mut obstacles: Vec<Rect> = Vec::with_capacity(placed_nodes.len() + placed_lanes.len());
    for n in &placed_nodes {
        obstacles.push(n.rect);
    }
    for l in &placed_lanes {
        obstacles.push(l.header_rect);
    }

    let mut routed_edges: Vec<RoutedEdge> = Vec::with_capacity(diagram.edges.len());
    for (ei, e) in diagram.edges.iter().enumerate() {
        let Some(&ui) = node_by_id.get(e.from.as_str()) else {
            continue;
        };
        let Some(&vi) = node_by_id.get(e.to.as_str()) else {
            continue;
        };
        let u = &placed_nodes[ui];
        let v = &placed_nodes[vi];
        let lane_spread = ((ei % 5) as f64 - 2.0) * 8.0;
        let is_back = v.rank <= u.rank && ui != vi;

        let pts: Vec<Point> = match diagram.direction {
            Direction::LR => {
                let ucx = u.rect.x + u.rect.w * 0.5;
                let ucy = u.rect.y + u.rect.h * 0.5;
                let vcx = v.rect.x + v.rect.w * 0.5;
                let vcy = v.rect.y + v.rect.h * 0.5;
                if ui == vi {
                    let sx = u.rect.x + u.rect.w * 0.72;
                    let sy = u.rect.y;
                    let ex = u.rect.x + u.rect.w * 0.28;
                    vec![
                        Point { x: sx, y: sy },
                        Point { x: sx, y: sy - 22.0 },
                        Point { x: ex, y: sy - 22.0 },
                        Point { x: ex, y: sy },
                    ]
                } else if is_back {
                    // Route cleanly across bottom/top corridor of source lane
                    let corridor_y = (u.rect.y + u.rect.h + 18.0 + (ei % 3) as f64 * 10.0)
                        .min(placed_lanes[u.lane_idx].band_rect.y + placed_lanes[u.lane_idx].band_rect.h - 8.0);
                    let sx = ucx;
                    let sy = u.rect.y + u.rect.h;
                    let ex = vcx;
                    let ey = v.rect.y + v.rect.h;
                    vec![
                        Point { x: sx, y: sy },
                        Point { x: sx, y: corridor_y },
                        Point { x: ex, y: corridor_y },
                        Point { x: ex, y: ey },
                    ]
                } else if u.lane_idx == v.lane_idx {
                    let sx = u.rect.x + u.rect.w;
                    let sy = ucy;
                    let ex = v.rect.x;
                    let ey = vcy;
                    if (sy - ey).abs() < 1.0 {
                        vec![Point { x: sx, y: sy }, Point { x: ex, y: ey }]
                    } else {
                        let mid_x = round4((sx + ex) * 0.5 + lane_spread * 0.5);
                        vec![
                            Point { x: sx, y: sy },
                            Point { x: mid_x, y: sy },
                            Point { x: mid_x, y: ey },
                            Point { x: ex, y: ey },
                        ]
                    }
                } else {
                    // Cross-lane forward edge: exit Right -> elbow -> enter Left (or Top/Bottom when same rank)
                    if u.rank == v.rank {
                        let going_down = v.lane_idx > u.lane_idx;
                        let sx = ucx;
                        let sy = if going_down { u.rect.y + u.rect.h } else { u.rect.y };
                        let ex = vcx;
                        let ey = if going_down { v.rect.y } else { v.rect.y + v.rect.h };
                        vec![Point { x: sx, y: sy }, Point { x: ex, y: ey }]
                    } else {
                        let sx = u.rect.x + u.rect.w;
                        let sy = ucy;
                        let ex = v.rect.x;
                        let ey = vcy;
                        let mid_x = round4(sx + (ex - sx) * 0.45 + lane_spread);
                        vec![
                            Point { x: sx, y: sy },
                            Point { x: mid_x, y: sy },
                            Point { x: mid_x, y: ey },
                            Point { x: ex, y: ey },
                        ]
                    }
                }
            }
            Direction::TD => {
                let ucx = u.rect.x + u.rect.w * 0.5;
                let ucy = u.rect.y + u.rect.h * 0.5;
                let vcx = v.rect.x + v.rect.w * 0.5;
                let vcy = v.rect.y + v.rect.h * 0.5;
                if ui == vi {
                    let sx = u.rect.x + u.rect.w;
                    let sy = u.rect.y + u.rect.h * 0.3;
                    let ey = u.rect.y + u.rect.h * 0.7;
                    vec![
                        Point { x: sx, y: sy },
                        Point { x: sx + 22.0, y: sy },
                        Point { x: sx + 22.0, y: ey },
                        Point { x: sx, y: ey },
                    ]
                } else if is_back {
                    let corridor_x = (u.rect.x + u.rect.w + 18.0 + (ei % 3) as f64 * 10.0)
                        .min(placed_lanes[u.lane_idx].band_rect.x + placed_lanes[u.lane_idx].band_rect.w - 8.0);
                    let sx = u.rect.x + u.rect.w;
                    let sy = ucy;
                    let ex = v.rect.x + v.rect.w;
                    let ey = vcy;
                    vec![
                        Point { x: sx, y: sy },
                        Point { x: corridor_x, y: sy },
                        Point { x: corridor_x, y: ey },
                        Point { x: ex, y: ey },
                    ]
                } else if u.lane_idx == v.lane_idx {
                    let sx = ucx;
                    let sy = u.rect.y + u.rect.h;
                    let ex = vcx;
                    let ey = v.rect.y;
                    if (sx - ex).abs() < 1.0 {
                        vec![Point { x: sx, y: sy }, Point { x: ex, y: ey }]
                    } else {
                        let mid_y = round4((sy + ey) * 0.5 + lane_spread * 0.5);
                        vec![
                            Point { x: sx, y: sy },
                            Point { x: sx, y: mid_y },
                            Point { x: ex, y: mid_y },
                            Point { x: ex, y: ey },
                        ]
                    }
                } else if u.rank == v.rank {
                    let going_right = v.lane_idx > u.lane_idx;
                    let sx = if going_right { u.rect.x + u.rect.w } else { u.rect.x };
                    let sy = ucy;
                    let ex = if going_right { v.rect.x } else { v.rect.x + v.rect.w };
                    let ey = vcy;
                    vec![Point { x: sx, y: sy }, Point { x: ex, y: ey }]
                } else {
                    let sx = ucx;
                    let sy = u.rect.y + u.rect.h;
                    let ex = vcx;
                    let ey = v.rect.y;
                    let mid_y = round4(sy + (ey - sy) * 0.45 + lane_spread);
                    vec![
                        Point { x: sx, y: sy },
                        Point { x: sx, y: mid_y },
                        Point { x: ex, y: mid_y },
                        Point { x: ex, y: ey },
                    ]
                }
            }
        };

        let (label_rect, label_lines) = if let Some(lbl) = e.label.as_deref().filter(|s| !s.trim().is_empty()) {
            let lines = wrap_text(lbl, 18, 2);
            let lw = lines
                .iter()
                .map(|l| text_width(l, 10.0, false, 0.0))
                .fold(0.0_f64, f64::max);
            let pw = ceil4(lw + 14.0).max(32.0);
            let ph = ceil4((lines.len() as f64) * 13.0 + 7.0);

            // Pick longest segment midpoint and scan offsets to avoid nodes & previous pills
            let mut best_seg = 0usize;
            let mut best_len = -1.0_f64;
            for si in 0..pts.len().saturating_sub(1) {
                let len = (pts[si + 1].x - pts[si].x).hypot(pts[si + 1].y - pts[si].y);
                if len > best_len {
                    best_len = len;
                    best_seg = si;
                }
            }
            let a = pts[best_seg];
            let b = pts[best_seg + 1];
            let mid_x = (a.x + b.x) * 0.5;
            let mid_y = (a.y + b.y) * 0.5;
            let horiz = (a.y - b.y).abs() < (a.x - b.x).abs();

            let mut chosen: Option<Rect> = None;
            for off in [0.0, -18.0, 18.0, -34.0, 34.0, -50.0, 50.0] {
                let (cx, cy) = if horiz {
                    (mid_x, mid_y + off)
                } else {
                    (mid_x + off, mid_y)
                };
                let cand = Rect {
                    x: round4((cx - pw * 0.5).clamp(8.0, svg_w - pw - 8.0)),
                    y: round4((cy - ph * 0.5).clamp(8.0, svg_h - ph - 8.0)),
                    w: pw,
                    h: ph,
                };
                if !obstacles.iter().any(|o| rects_overlap(cand, *o, 4.0)) {
                    chosen = Some(cand);
                    break;
                }
            }
            let rect = chosen.unwrap_or(Rect {
                x: round4((mid_x - pw * 0.5).clamp(8.0, svg_w - pw - 8.0)),
                y: round4((mid_y - ph * 0.5).clamp(8.0, svg_h - ph - 8.0)),
                w: pw,
                h: ph,
            });
            obstacles.push(rect);
            (Some(rect), lines)
        } else {
            (None, Vec::new())
        };

        routed_edges.push(RoutedEdge {
            raw: e.clone(),
            pts,
            is_back,
            label_rect,
            label_lines,
        });
    }

    SwimlaneLayout {
        svg_w,
        svg_h,
        direction: diagram.direction,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        lanes: placed_lanes,
        nodes: placed_nodes,
        edges: routed_edges,
    }
}

fn node_palette(node: &SwimlaneNode, lane_phase: EditorialPhaseColor) -> PaletteEntry {
    if let Some(tone) = node.tone.filter(|t| *t != EditorialTone::Default) {
        return tone_palette(tone);
    }
    if let Some(pc) = node.phase_color {
        return phase_palette(pc);
    }
    phase_palette(lane_phase)
}

fn render_swimlane_svg_inner(
    diagram: &SwimlaneDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, SwimlaneLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_swimlane(diagram, &resolved);
    let seq = next_svg_seq();
    let root_id = format!("swimlane-{}-{seq}", slugify(&diagram.id, "swimlane"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");

    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let mut out: Vec<String> = Vec::new();
    push_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: false,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: None,
            title: layout.title.as_deref().unwrap_or("Swimlane process diagram"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Cross-functional swimlane workflow diagram."),
            css: &base_css,
        },
    );
    out.push(format!(
        "  <filter id=\"{root_id}-shadow\" x=\"-8%\" y=\"-10%\" width=\"116%\" height=\"124%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2\" flood-color=\"#000000\" flood-opacity=\"0.07\"/></filter>"
    ));
    out.push(format!(
        "  <marker id=\"{root_id}-arrow\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-arrow)\"/></marker>"
    ));
    out.push(format!(
        "  <marker id=\"{root_id}-arrow-link\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-tone-link-stroke)\"/></marker>"
    ));
    out.push("</defs>".to_string());

    out.push(SVG_PAPER_RECT.to_string());

    if let Some(ref t) = layout.title {
        out.push(format!(
            "<text x=\"24\" y=\"30\" fill=\"var(--sc-ink)\" font-size=\"16\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.01em\">{}</text>",
            esc_xml(t)
        ));
    }
    if let Some(ref s) = layout.subtitle {
        let sy = if layout.title.is_some() { 48.0 } else { 28.0 };
        out.push(format!(
            "<text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(sy),
            esc_xml(s)
        ));
    }

    // 1. Swimlane bands & header strips
    for lane in &layout.lanes {
        let pal = phase_palette(lane.phase);
        let br = lane.band_rect;
        let hr = lane.header_rect;
        let band_opacity = if lane.idx % 2 == 0 { "0.52" } else { "0.24" };

        out.push(format!(
            "<g class=\"swimlane-band\" data-lane=\"{}\">",
            esc_xml(&lane.raw_id)
        ));
        out.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" fill-opacity=\"{band_opacity}\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_num(br.x),
            fmt_num(br.y),
            fmt_num(br.w),
            fmt_num(br.h),
            pal.fill
        ));
        out.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" fill-opacity=\"0.92\" stroke=\"{}\" stroke-width=\"1\"/>",
            fmt_num(hr.x),
            fmt_num(hr.y),
            fmt_num(hr.w),
            fmt_num(hr.h),
            pal.pill_fill,
            pal.tag_stroke
        ));

        match layout.direction {
            Direction::LR => {
                out.push(format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"4\" height=\"{}\" rx=\"2\" fill=\"{}\"/>",
                    fmt_num(hr.x + 2.0),
                    fmt_num(hr.y + 6.0),
                    fmt_num((hr.h - 12.0).max(8.0)),
                    pal.stroke
                ));
                let line_h = 15.0;
                let total_th = (lane.label_lines.len() as f64) * line_h;
                let mut ty = hr.y + (hr.h - total_th) * 0.5 + line_h * 0.5;
                for line in &lane.label_lines {
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"12\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(hr.x + hr.w * 0.5 + 2.0),
                        fmt_num(ty),
                        esc_xml(line)
                    ));
                    ty += line_h;
                }
            }
            Direction::TD => {
                out.push(format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"4\" rx=\"2\" fill=\"{}\"/>",
                    fmt_num(hr.x + 8.0),
                    fmt_num(hr.y + 2.0),
                    fmt_num((hr.w - 16.0).max(16.0)),
                    pal.stroke
                ));
                out.push(format!(
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"12\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(hr.x + hr.w * 0.5),
                    fmt_num(hr.y + hr.h * 0.5 + 2.0),
                    esc_xml(&lane.label)
                ));
            }
        }
        out.push("</g>".to_string());
    }

    // 2. Edges (underneath nodes, pills on top)
    let corner_r = match resolved.edge_style {
        EdgeStyle::Sharp => 0.0,
        EdgeStyle::Rounded | EdgeStyle::Curved => 8.0,
    };
    for re in &layout.edges {
        let d = ortho_path(&re.pts, corner_r);
        let is_link = re.raw.tone == Some(EditorialTone::Link);
        let stroke = if is_link {
            "var(--sc-tone-link-stroke)"
        } else {
            "var(--sc-edge)"
        };
        let marker = if is_link {
            format!("url(#{root_id}-arrow-link)")
        } else {
            format!("url(#{root_id}-arrow)")
        };
        let dash = if re.raw.dashed || re.is_back {
            " stroke-dasharray=\"5 3\""
        } else {
            ""
        };
        let sw = if is_link { "2.1" } else { "1.5" };
        out.push(format!(
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\">",
            esc_xml(&re.raw.from),
            esc_xml(&re.raw.to)
        ));
        out.push(format!(
            "  <path class=\"edge-stroke\" d=\"{d}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{sw}\"{dash} marker-end=\"{marker}\"/>"
        ));
        out.push("</g>".to_string());
    }

    // 3. Nodes
    for node in &layout.nodes {
        let l_phase = layout.lanes[node.lane_idx].phase;
        let pal = node_palette(&node.raw, l_phase);
        let r = node.rect;
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;

        out.push(format!(
            "<g class=\"node\" data-id=\"{}\" filter=\"url(#{root_id}-shadow)\">",
            esc_xml(&node.raw.id)
        ));
        match node.raw.shape {
            SwimlaneNodeShape::Box => {
                out.push(format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                    fmt_num(r.x),
                    fmt_num(r.y),
                    fmt_num(r.w),
                    fmt_num(r.h),
                    pal.fill,
                    pal.stroke
                ));
            }
            SwimlaneNodeShape::Diamond => {
                let pts = format!(
                    "{},{} {},{} {},{} {},{}",
                    fmt_num(cx),
                    fmt_num(r.y),
                    fmt_num(r.x + r.w),
                    fmt_num(cy),
                    fmt_num(cx),
                    fmt_num(r.y + r.h),
                    fmt_num(r.x),
                    fmt_num(cy),
                );
                out.push(format!(
                    "  <polygon points=\"{pts}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
                    pal.fill, pal.stroke
                ));
            }
            SwimlaneNodeShape::Circle => {
                let rad = (r.w.min(r.h)) * 0.5;
                out.push(format!(
                    "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.8\"/>",
                    fmt_num(cx),
                    fmt_num(cy),
                    fmt_num(rad),
                    pal.fill,
                    pal.stroke
                ));
            }
        }

        let total_th = (node.title_lines.len() as f64) * 15.0
            + if node.sub_lines.is_empty() {
                0.0
            } else {
                3.0 + (node.sub_lines.len() as f64) * 12.0
            };
        let mut ty = cy - total_th * 0.5 + 7.5;
        for line in &node.title_lines {
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"12\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(cx),
                fmt_num(ty),
                pal.text,
                esc_xml(line)
            ));
            ty += 15.0;
        }
        if !node.sub_lines.is_empty() {
            ty += 2.0;
            for line in &node.sub_lines {
                out.push(format!(
                    "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(cx),
                    fmt_num(ty),
                    pal.sub_text,
                    esc_xml(line)
                ));
                ty += 12.0;
            }
        }
        out.push("</g>".to_string());
    }

    // 4. Collision-free edge label pills on top
    for re in &layout.edges {
        if let Some(lr) = re.label_rect {
            out.push("<g class=\"edge-label\">".to_string());
            out.push(format!(
                "  <rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(lr.x),
                fmt_num(lr.y),
                fmt_num(lr.w),
                fmt_num(lr.h)
            ));
            let line_h = 13.0;
            let total_h = (re.label_lines.len() as f64) * line_h;
            let mut ty = lr.y + (lr.h - total_h) * 0.5 + line_h * 0.5;
            for line in &re.label_lines {
                out.push(format!(
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"10\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(lr.x + lr.w * 0.5),
                    fmt_num(ty),
                    esc_xml(line)
                ));
                ty += line_h;
            }
            out.push("</g>".to_string());
        }
    }

    out.push("</svg>".to_string());
    let built = BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    };
    Ok((built, layout))
}

pub fn render_swimlane_svg(
    diagram: &SwimlaneDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_swimlane_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_swimlane_html(
    diagram: &SwimlaneDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, layout) = render_swimlane_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Swimlane Workflow");
    let total_nodes: usize = diagram.lanes.iter().map(|l| l.nodes.len()).sum();
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} lanes · {} steps · {} handoffs",
                diagram.lanes.len(),
                total_nodes,
                diagram.edges.len()
            )
        });

    let cross_lane_count = diagram
        .edges
        .iter()
        .filter(|e| {
            let l1 = layout.nodes.iter().find(|n| n.raw.id == e.from).map(|n| n.lane_idx);
            let l2 = layout.nodes.iter().find(|n| n.raw.id == e.to).map(|n| n.lane_idx);
            l1 != l2
        })
        .count();

    let metrics = vec![
        html_metric("Lanes", diagram.lanes.len(), Some("Actors / teams".to_string()), false),
        html_metric("Steps", total_nodes, Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))), true),
        html_metric("Edges", diagram.edges.len(), Some(format!("{cross_lane_count} cross-lane handoffs")), false),
    ];

    let mut lane_of: BTreeMap<&str, &str> = BTreeMap::new();
    let mut name_of: BTreeMap<&str, &str> = BTreeMap::new();
    for lane in &diagram.lanes {
        for n in &lane.nodes {
            lane_of.insert(n.id.as_str(), lane.label.as_str());
            name_of.insert(n.id.as_str(), n.label.as_str());
        }
    }

    let table_rows: Vec<Vec<String>> = diagram
        .edges
        .iter()
        .map(|e| {
            let from_lbl = name_of.get(e.from.as_str()).copied().unwrap_or(&e.from);
            let to_lbl = name_of.get(e.to.as_str()).copied().unwrap_or(&e.to);
            let from_lane = lane_of.get(e.from.as_str()).copied().unwrap_or("—");
            let to_lane = lane_of.get(e.to.as_str()).copied().unwrap_or("—");
            vec![
                format!("{from_lbl} ({from_lane})"),
                e.label.clone().unwrap_or_else(|| "→".to_string()),
                format!("{to_lbl} ({to_lane})"),
                if from_lane == to_lane { "Same lane" } else { "Cross-lane" }.to_string(),
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · SWIMLANE WORKFLOW",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} lanes · {} nodes · {}×{}",
                diagram.lanes.len(),
                total_nodes,
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Cross-functional handoffs",
            table_headers: &["From", "Action", "To", "Scope"],
            table_rows: Some(table_rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

fn hex_for_node<'a>(pal: &'a HexPalette, node: &SwimlaneNode, lane_phase: EditorialPhaseColor) -> (&'a str, &'a str, &'a str) {
    let ht = if let Some(tone) = node.tone.filter(|t| *t != EditorialTone::Default) {
        pal.tone(tone)
    } else if let Some(pc) = node.phase_color {
        pal.phase(pc)
    } else {
        pal.phase(lane_phase)
    };
    (&ht.fill, &ht.stroke, &ht.text)
}

pub(crate) fn build_swimlane_excalidraw_doc(
    diagram: &SwimlaneDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_swimlane(diagram, &resolved);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5357_494d_4c41_4e45, pal.paper.clone());

    doc.rect(
        "swim-paper",
        0.0,
        0.0,
        layout.svg_w,
        layout.svg_h,
        &pal.paper_border,
        &pal.paper,
    )
    .stroke_width(1.0);

    if let Some(ref t) = layout.title {
        doc.text(
            "swim-title",
            24.0,
            16.0,
            layout.svg_w - 48.0,
            24.0,
            t.clone(),
            16.0,
            2,
            "left",
            "top",
            &pal.ink,
            None,
        );
    }

    for lane in &layout.lanes {
        let ht = pal.phase(lane.phase);
        let br = lane.band_rect;
        let hr = lane.header_rect;
        doc.rect(
            format!("lane-band-{}", lane.idx),
            br.x,
            br.y,
            br.w,
            br.h,
            &pal.zone_stroke,
            &ht.fill,
        )
        .stroke_width(1.0)
        .opacity(if lane.idx % 2 == 0 { 70 } else { 45 });

        let hid = format!("lane-hdr-{}", lane.idx);
        let tid = format!("lane-hdr-txt-{}", lane.idx);
        doc.rect(
            hid.clone(),
            hr.x,
            hr.y,
            hr.w,
            hr.h,
            &ht.stroke,
            &ht.pill_fill,
        )
        .stroke_width(1.2)
        .bind_text(tid.clone());
        doc.text(
            tid,
            hr.x + 6.0,
            hr.y + 6.0,
            (hr.w - 12.0).max(20.0),
            (hr.h - 12.0).max(16.0),
            lane.label_lines.join("\n"),
            12.0,
            2,
            "center",
            "middle",
            &pal.ink,
            Some(&hid),
        );
    }

    for (ni, node) in layout.nodes.iter().enumerate() {
        let l_phase = layout.lanes[node.lane_idx].phase;
        let (fill, stroke, text_col) = hex_for_node(&pal, &node.raw, l_phase);
        let r = node.rect;
        let sid = format!("swim-node-{ni}");
        let tid = format!("swim-node-txt-{ni}");
        let full_text = if node.sub_lines.is_empty() {
            node.title_lines.join("\n")
        } else {
            format!("{}\n{}", node.title_lines.join("\n"), node.sub_lines.join("\n"))
        };

        match node.raw.shape {
            SwimlaneNodeShape::Box => {
                doc.rect(sid.clone(), r.x, r.y, r.w, r.h, stroke, fill)
                    .stroke_width(1.5)
                    .bind_text(tid.clone());
            }
            SwimlaneNodeShape::Diamond => {
                doc.diamond(sid.clone(), r.x, r.y, r.w, r.h, stroke, fill)
                    .stroke_width(1.5)
                    .bind_text(tid.clone());
            }
            SwimlaneNodeShape::Circle => {
                doc.ellipse(sid.clone(), r.x, r.y, r.w, r.h, stroke, fill)
                    .stroke_width(1.6)
                    .bind_text(tid.clone());
            }
        }
        doc.text(
            tid,
            r.x + 6.0,
            r.y + 4.0,
            (r.w - 12.0).max(20.0),
            (r.h - 8.0).max(16.0),
            full_text,
            11.5,
            2,
            "center",
            "middle",
            text_col,
            Some(&sid),
        );
    }

    for (ei, re) in layout.edges.iter().enumerate() {
        if re.pts.len() < 2 {
            continue;
        }
        let p0 = re.pts[0];
        let rel_pts: Vec<[f64; 2]> = re
            .pts
            .iter()
            .map(|p| [round4(p.x - p0.x), round4(p.y - p0.y)])
            .collect();
        let style = if re.raw.dashed || re.is_back { "dashed" } else { "solid" };
        let stroke = if re.raw.tone == Some(EditorialTone::Link) {
            &pal.tone_link.stroke
        } else {
            &pal.edge
        };
        doc.arrow(
            format!("swim-edge-{ei}"),
            p0.x,
            p0.y,
            rel_pts,
            stroke,
            1.5,
            style,
        )
        .elbowed(true);

        if let Some(lr) = re.label_rect {
            let pid = format!("swim-pill-{ei}");
            let ptid = format!("swim-pill-txt-{ei}");
            doc.rect(pid.clone(), lr.x, lr.y, lr.w, lr.h, &pal.pill_border, &pal.pill_bg)
                .stroke_width(1.0)
                .bind_text(ptid.clone());
            doc.text(
                ptid,
                lr.x + 4.0,
                lr.y + 2.0,
                (lr.w - 8.0).max(16.0),
                (lr.h - 4.0).max(12.0),
                re.label_lines.join("\n"),
                10.0,
                2,
                "center",
                "middle",
                &pal.pill_text,
                Some(&pid),
            );
        }
    }

    Ok(doc)
}

pub fn render_swimlane_excalidraw(
    diagram: &SwimlaneDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_swimlane_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER_FIXTURE: &str = r#"
swimlane LR
  title Order Fulfillment Flow
  lane "Customer" {
    start((Place Order))
    confirm[Receive Receipt]
  }
  lane "Checkout API" {
    validate[Validate Cart]
    charge{Payment OK?}
  }
  lane "Fulfillment" {
    pick[Pick & Pack]
    ship[Dispatch Carrier]
    refund[Notify Failure]
  }
  start --> validate : submit
  validate --> charge : authorize
  charge --> pick : approved
  charge -.-> refund : declined
  pick --> ship : manifest
  ship --> confirm : tracking
"#;

    #[test]
    fn parses_mermaid_swimlane_with_shapes_and_cross_lane_edges() {
        let diag = parse_mermaid_swimlane(ORDER_FIXTURE, None).expect("swimlane should parse");
        assert_eq!(diag.direction, Direction::LR);
        assert_eq!(diag.title.as_deref(), Some("Order Fulfillment Flow"));
        assert_eq!(diag.lanes.len(), 3);
        assert_eq!(diag.lanes[0].nodes[0].shape, SwimlaneNodeShape::Circle);
        assert_eq!(diag.lanes[1].nodes[1].shape, SwimlaneNodeShape::Diamond);
        assert_eq!(diag.edges.len(), 6);
        assert!(diag.edges[3].dashed);
    }

    #[test]
    fn parses_json_swimlane_and_validates_edges() {
        let json = r#"{
          "kind": "swimlane",
          "id": "deploy",
          "title": "Release Pipeline",
          "direction": "TD",
          "lanes": [
            { "id": "dev", "label": "Developer", "nodes": [{ "id": "pr", "label": "Open PR" }] },
            { "id": "ci", "label": "CI Runner", "nodes": [{ "id": "test", "label": "Run Tests", "shape": "diamond" }] }
          ],
          "edges": [
            { "from": "pr", "to": "test", "label": "webhook" }
          ]
        }"#;
        let diag = parse_json_swimlane(json).expect("json swimlane should parse");
        assert_eq!(diag.direction, Direction::TD);
        assert_eq!(diag.lanes[1].nodes[0].shape, SwimlaneNodeShape::Diamond);

        let bad = r#"{
          "kind": "swimlane",
          "lanes": [{ "id": "a", "label": "A", "nodes": [{ "id": "n1", "label": "N1" }] }],
          "edges": [{ "from": "n1", "to": "missing" }]
        }"#;
        assert!(parse_json_swimlane(bad).is_err());
    }

    #[test]
    fn renders_swimlane_svg_html_and_excalidraw_without_pill_node_overlap() {
        let diag = parse_mermaid_swimlane(ORDER_FIXTURE, None).expect("parse ok");
        let (built, layout) = render_swimlane_svg_inner(&diag, None).expect("svg ok");
        assert!(built.svg.contains("<svg "));
        assert!(built.svg.contains("Order Fulfillment Flow"));
        assert!(!built.svg.contains("NaN"));

        for re in &layout.edges {
            if let Some(lr) = re.label_rect {
                for node in &layout.nodes {
                    assert!(
                        !rects_overlap(lr, node.rect, 0.0),
                        "edge pill overlapped node {}",
                        node.raw.id
                    );
                }
            }
        }

        let html = render_swimlane_html(&diag, None).expect("html ok");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · SWIMLANE WORKFLOW"));

        let ex = render_swimlane_excalidraw(&diag, None).expect("excalidraw ok");
        assert!(!ex.contains("var(--"));
        assert!(!ex.contains("NaN"));
        let v: Value = serde_json::from_str(&ex).unwrap();
        assert_eq!(v["type"], "excalidraw");
    }

    #[test]
    fn parses_example_order_swimlane_fixture() {
        let raw = include_str!("../../../examples/families/order-swimlane.mmd");
        let diag = parse_mermaid_swimlane(raw, None).expect("order-swimlane.mmd must parse");
        assert_eq!(diag.lanes.len(), 4);
        let svg = render_swimlane_svg(&diag, None).expect("svg ok");
        assert!(svg.svg.contains("Order Checkout"));
    }
}
