use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::fmt_num;
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::{
    build_editorial_excalidraw_doc, render_editorial_excalidraw, render_editorial_svg,
};
use crate::editorial::types::{
    Direction, EditorialEdge, EditorialLegendItem, EditorialNode, EditorialNodeShape,
    EditorialPhaseColor, EditorialSection, EditorialTone, LegendKind,
};
use crate::frontends::MermaidParseOptions;
use crate::parse_util::{
    find_outside_brackets_and_quotes, parse_direction, slugify, split_trailing_colon_label,
    strip_inline_comment, strip_quotes,
};
use crate::profiles::RenderOptions;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DeltaStatus {
    Added,
    Removed,
    Changed,
    #[default]
    Unchanged,
}

impl DeltaStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            DeltaStatus::Added => "added",
            DeltaStatus::Removed => "removed",
            DeltaStatus::Changed => "changed",
            DeltaStatus::Unchanged => "unchanged",
        }
    }

    pub fn badge(self) -> Option<&'static str> {
        match self {
            DeltaStatus::Added => Some("+ ADDED"),
            DeltaStatus::Removed => Some("- REMOVED"),
            DeltaStatus::Changed => Some("~ CHANGED"),
            DeltaStatus::Unchanged => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeltaDiagram {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub direction: Direction,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
    pub edges: Vec<EditorialEdge>,
    pub section: EditorialSection,
}

#[derive(Debug, Clone)]
struct DeltaNodeSpec {
    node: EditorialNode,
    status: DeltaStatus,
}

#[derive(Debug, Clone)]
struct DeltaEdgeSpec {
    edge: EditorialEdge,
    status: Option<DeltaStatus>,
}

fn parse_delta_status(raw: &str) -> Option<DeltaStatus> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "added" | "add" | "new" | "+" => Some(DeltaStatus::Added),
        "removed" | "remove" | "deleted" | "delete" | "del" | "-" => Some(DeltaStatus::Removed),
        "changed" | "change" | "modified" | "mod" | "updated" | "~" => Some(DeltaStatus::Changed),
        "unchanged" | "same" | "keep" | "kept" | "=" => Some(DeltaStatus::Unchanged),
        _ => None,
    }
}

fn apply_status_to_node(node: &mut EditorialNode, status: DeltaStatus) {
    match status {
        DeltaStatus::Added => {
            node.phase_color = Some(EditorialPhaseColor::Teal);
            node.tone = None;
            node.dashed = None;
            attach_delta_badge(node, "+ ADDED");
        }
        DeltaStatus::Removed => {
            node.tone = Some(EditorialTone::Focal);
            node.phase_color = None;
            node.dashed = Some(true);
            attach_delta_badge(node, "- REMOVED");
        }
        DeltaStatus::Changed => {
            node.phase_color = Some(EditorialPhaseColor::Orange);
            node.tone = None;
            node.dashed = None;
            attach_delta_badge(node, "~ CHANGED");
        }
        DeltaStatus::Unchanged => {
            if node.tone.is_none() {
                node.tone = Some(EditorialTone::Muted);
            }
        }
    }
}

fn attach_delta_badge(node: &mut EditorialNode, badge: &str) {
    if node.tag.as_deref().is_none_or(|t| t.trim().is_empty()) {
        node.tag = Some(badge.to_string());
    } else if node.tag.as_deref() != Some(badge) {
        let badges = node.badges.get_or_insert_with(Vec::new);
        if !badges.iter().any(|b| b == badge) {
            badges.push(badge.to_string());
        }
    }
}

fn apply_status_to_edge(edge: &mut EditorialEdge, status: DeltaStatus) {
    match status {
        DeltaStatus::Added => {
            edge.tone = Some(EditorialTone::Closed);
            edge.thick = Some(true);
        }
        DeltaStatus::Removed => {
            edge.tone = Some(EditorialTone::Focal);
            edge.dashed = Some(true);
        }
        DeltaStatus::Changed => {
            edge.tone = Some(EditorialTone::Warn);
            edge.thick = Some(true);
        }
        DeltaStatus::Unchanged => {}
    }
}

fn build_delta_legend(
    has_added: bool,
    has_removed: bool,
    has_changed: bool,
    has_unchanged: bool,
) -> Vec<EditorialLegendItem> {
    let mut legend = Vec::new();
    if has_added {
        legend.push(EditorialLegendItem {
            label: "+ Added".to_string(),
            tone: EditorialTone::Default,
            kind: Some(LegendKind::Swatch),
            phase_color: Some(EditorialPhaseColor::Teal),
            dashed: None,
            dotted: None,
            thick: None,
        });
    }
    if has_removed {
        legend.push(EditorialLegendItem {
            label: "- Removed".to_string(),
            tone: EditorialTone::Focal,
            kind: Some(LegendKind::Swatch),
            phase_color: None,
            dashed: Some(true),
            dotted: None,
            thick: None,
        });
    }
    if has_changed {
        legend.push(EditorialLegendItem {
            label: "~ Changed".to_string(),
            tone: EditorialTone::Default,
            kind: Some(LegendKind::Swatch),
            phase_color: Some(EditorialPhaseColor::Orange),
            dashed: None,
            dotted: None,
            thick: None,
        });
    }
    if has_unchanged {
        legend.push(EditorialLegendItem {
            label: "Unchanged".to_string(),
            tone: EditorialTone::Muted,
            kind: Some(LegendKind::Swatch),
            phase_color: None,
            dashed: None,
            dotted: None,
            thick: None,
        });
    }
    legend
}

fn finalize_delta_diagram(
    id: String,
    title: Option<String>,
    subtitle: Option<String>,
    direction: Direction,
    mut node_specs: Vec<DeltaNodeSpec>,
    mut edge_specs: Vec<DeltaEdgeSpec>,
) -> Result<DeltaDiagram, String> {
    if node_specs.is_empty() {
        return Err("Delta diagram must contain at least one node.".to_string());
    }

    let mut status_by_id: BTreeMap<String, DeltaStatus> = BTreeMap::new();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut changed = Vec::new();
    let mut has_unchanged = false;

    for ns in &mut node_specs {
        apply_status_to_node(&mut ns.node, ns.status);
        status_by_id.insert(ns.node.id.clone(), ns.status);
        match ns.status {
            DeltaStatus::Added => added.push(ns.node.id.clone()),
            DeltaStatus::Removed => removed.push(ns.node.id.clone()),
            DeltaStatus::Changed => changed.push(ns.node.id.clone()),
            DeltaStatus::Unchanged => has_unchanged = true,
        }
    }

    let mut edges = Vec::with_capacity(edge_specs.len());
    for es in &mut edge_specs {
        if !status_by_id.contains_key(&es.edge.from) || !status_by_id.contains_key(&es.edge.to) {
            return Err(format!(
                "Delta edge {} -> {} references an undeclared node id.",
                es.edge.from, es.edge.to
            ));
        }
        let inferred = es.status.unwrap_or_else(|| {
            let fs = status_by_id.get(&es.edge.from).copied().unwrap_or_default();
            let ts = status_by_id.get(&es.edge.to).copied().unwrap_or_default();
            if fs == DeltaStatus::Removed || ts == DeltaStatus::Removed {
                DeltaStatus::Removed
            } else if fs == DeltaStatus::Added || ts == DeltaStatus::Added {
                DeltaStatus::Added
            } else {
                DeltaStatus::Unchanged
            }
        });
        apply_status_to_edge(&mut es.edge, inferred);
        edges.push(es.edge.clone());
    }

    let nodes: Vec<EditorialNode> = node_specs.into_iter().map(|ns| ns.node).collect();
    let legend = build_delta_legend(
        !added.is_empty(),
        !removed.is_empty(),
        !changed.is_empty(),
        has_unchanged,
    );

    let section = EditorialSection {
        id,
        title: title.clone(),
        subtitle: subtitle.clone(),
        direction,
        diagram_kind: None,
        nodes,
        edges: edges.clone(),
        legend,
    };

    Ok(DeltaDiagram {
        title,
        subtitle,
        direction,
        added,
        removed,
        changed,
        edges,
        section,
    })
}

fn parse_node_token(raw: &str) -> Result<(String, String, Option<EditorialNodeShape>), String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err("Expected node identifier.".to_string());
    }
    // Check shape delimiters: [(...)], ([...]), [[...]], ((...)), {...}, [...], (...)
    let delimiters: &[(&str, &str, EditorialNodeShape)] = &[
        ("[(", ")]", EditorialNodeShape::Database),
        ("([", "])", EditorialNodeShape::Queue),
        ("[[", "]]", EditorialNodeShape::Subroutine),
        ("((", "))", EditorialNodeShape::Circle),
        ("{", "}", EditorialNodeShape::Diamond),
        ("[", "]", EditorialNodeShape::Box),
        ("(", ")", EditorialNodeShape::Box),
    ];
    for &(open, close, shape) in delimiters {
        if let Some(open_idx) = t.find(open) {
            let id = t[..open_idx].trim();
            if id.is_empty() {
                return Err(format!("Missing node id before \"{open}\" in \"{t}\"."));
            }
            let rest = &t[open_idx + open.len()..];
            if let Some(end_rel) = rest.rfind(close) {
                let inner = strip_quotes(rest[..end_rel].trim());
                let label = if inner.is_empty() {
                    id.to_string()
                } else {
                    inner
                };
                return Ok((id.to_string(), label, Some(shape)));
            }
        }
    }

    // Also support `id "Label"` or `id : Label`
    if let Some(colon_idx) = t.find(':') {
        let id = t[..colon_idx].trim();
        let label = strip_quotes(t[colon_idx + 1..].trim());
        if !id.is_empty() && !id.contains(char::is_whitespace) {
            return Ok((
                id.to_string(),
                if label.is_empty() { id.to_string() } else { label },
                None,
            ));
        }
    }

    let parts: Vec<&str> = t.splitn(2, char::is_whitespace).collect();
    if parts.len() == 2 && (parts[1].trim_start().starts_with('"') || parts[1].trim_start().starts_with('\'')) {
        let id = parts[0].trim();
        let label = strip_quotes(parts[1]);
        return Ok((
            id.to_string(),
            if label.is_empty() { id.to_string() } else { label },
            None,
        ));
    }

    let id = t.split_whitespace().next().unwrap_or(t);
    Ok((id.to_string(), id.to_string(), None))
}

#[derive(Default)]
struct MermaidDeltaBuilder {
    title: Option<String>,
    subtitle: Option<String>,
    direction: Direction,
    nodes: Vec<DeltaNodeSpec>,
    node_idx: BTreeMap<String, usize>,
    edges: Vec<DeltaEdgeSpec>,
    diff_overrides: BTreeMap<String, DeltaStatus>,
    edge_diff_overrides: BTreeMap<(String, String), DeltaStatus>,
    zone_stack: Vec<String>,
}

impl MermaidDeltaBuilder {
    fn current_zone(&self) -> Option<String> {
        if self.zone_stack.is_empty() {
            None
        } else {
            Some(self.zone_stack.join(" / "))
        }
    }

    fn ensure_node(
        &mut self,
        id: &str,
        label: Option<String>,
        shape: Option<EditorialNodeShape>,
        status: Option<DeltaStatus>,
        explicit_decl: bool,
    ) {
        let zone = self.current_zone();
        if let Some(&idx) = self.node_idx.get(id) {
            let entry = &mut self.nodes[idx];
            if let Some(lbl) = label {
                if !lbl.is_empty() && (explicit_decl || entry.node.label == entry.node.id) {
                    entry.node.label = lbl;
                }
            }
            if let Some(sh) = shape {
                entry.node.shape = Some(sh);
            }
            if explicit_decl && entry.node.zone.is_none() {
                entry.node.zone = zone;
            }
            if let Some(st) = status {
                entry.status = st;
            }
        } else {
            let idx = self.nodes.len();
            let node = EditorialNode {
                id: id.to_string(),
                label: label.filter(|s| !s.is_empty()).unwrap_or_else(|| id.to_string()),
                shape,
                zone: if explicit_decl { zone } else { None },
                ..Default::default()
            };
            self.node_idx.insert(id.to_string(), idx);
            self.nodes.push(DeltaNodeSpec {
                node,
                status: status.unwrap_or(DeltaStatus::Unchanged),
            });
        }
    }

    fn apply_diff_directive(&mut self, body: &str, line_no: usize) -> Result<(), String> {
        for raw_item in body.split([',', ';']) {
            let item = raw_item.trim();
            if item.is_empty() {
                continue;
            }
            let Some((lhs, rhs)) = item.split_once('=') else {
                return Err(format!(
                    "Line {line_no}: invalid diff entry \"{item}\" (expected id=added|removed|changed|unchanged)."
                ));
            };
            let status = parse_delta_status(rhs).ok_or_else(|| {
                format!(
                    "Line {line_no}: unknown delta status \"{}\" (use added, removed, changed, unchanged).",
                    rhs.trim()
                )
            })?;
            let target = lhs.trim();
            if let Some((from, to)) = target.split_once("->") {
                self.edge_diff_overrides
                    .insert((from.trim().to_string(), to.trim().to_string()), status);
            } else {
                self.diff_overrides.insert(target.to_string(), status);
            }
        }
        Ok(())
    }
}

fn split_edge_line(line: &str) -> Option<(&str, &str, Option<String>, bool, bool, bool)> {
    // Supported arrows:
    //   -.-> , -.text.-> , ==> , == text ==> , <--> , --> , -- text -->
    // Plus `|label|` after arrow and `: label` at end.
    let arrows: &[(&str, bool, bool, bool)] = &[
        ("<-->", false, false, true),
        ("-.->", true, false, false),
        ("==>", false, true, false),
        ("-->", false, false, false),
        ("---", false, false, false),
    ];

    for &(tok, dashed, thick, bidir) in arrows {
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
            let (rhs_node, trailing_lbl) = split_trailing_colon_label(rhs);
            if label.is_none() {
                label = trailing_lbl;
            }
            return Some((lhs, rhs_node, label, dashed, thick, bidir));
        }
    }

    // Check `-- text -->` or `-. text .->` or `== text ==>`
    for &(start_tok, end_tok, dashed, thick) in &[
        ("-.", ".->", true, false),
        ("==", "==>", false, true),
        ("--", "-->", false, false),
    ] {
        if let Some(s_pos) = find_outside_brackets_and_quotes(line, start_tok) {
            let after = &line[s_pos + start_tok.len()..];
            if let Some(e_rel) = after.find(end_tok) {
                let lhs = line[..s_pos].trim();
                let mid = strip_quotes(after[..e_rel].trim());
                let rhs = after[e_rel + end_tok.len()..].trim();
                if !lhs.is_empty() && !rhs.is_empty() {
                    let lbl = if mid.is_empty() { None } else { Some(mid) };
                    return Some((lhs, rhs, lbl, dashed, thick, false));
                }
            }
        }
    }

    None
}

pub fn parse_mermaid_delta(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<DeltaDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut builder = MermaidDeltaBuilder::default();

    let mut header_idx: Option<usize> = None;
    for (idx, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(comment) = trimmed.strip_prefix("%%") {
            let c = comment.trim();
            if let Some(rest) = c.strip_prefix("diff:") {
                builder.apply_diff_directive(rest, idx + 1)?;
            } else if let Some(rest) = c.strip_prefix("title:") {
                builder.title = Some(strip_quotes(rest));
            } else if let Some(rest) = c.strip_prefix("subtitle:") {
                builder.subtitle = Some(strip_quotes(rest));
            }
            continue;
        }
        header_idx = Some(idx);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err("Delta diagram input is empty (expected deltaDiagram or flowchart).".to_string());
    };

    let header = lines[h_idx].trim();
    let header_parts: Vec<&str> = header.split_whitespace().collect();
    let kw = header_parts.first().copied().unwrap_or("");
    let kw_lower = kw.to_ascii_lowercase();

    let is_delta_header = matches!(kw_lower.as_str(), "deltadiagram" | "delta");
    let is_flowchart_header = matches!(kw_lower.as_str(), "flowchart" | "graph");
    if !is_delta_header && !is_flowchart_header {
        return Err(format!(
            "Line {}: expected deltaDiagram or flowchart header, got \"{header}\".",
            h_idx + 1
        ));
    }

    if let Some(dir_tok) = header_parts.get(1) {
        if let Some(d) = parse_direction(dir_tok) {
            builder.direction = d;
        }
    }

    for (idx, raw) in lines.iter().enumerate().skip(h_idx + 1) {
        let line_no = idx + 1;
        let (code_part, comment_part) = strip_inline_comment(raw);
        if let Some(comment) = comment_part {
            if let Some(rest) = comment.strip_prefix("diff:") {
                builder.apply_diff_directive(rest, line_no)?;
            } else if let Some(rest) = comment.strip_prefix("title:") {
                builder.title = Some(strip_quotes(rest));
            } else if let Some(rest) = comment.strip_prefix("subtitle:") {
                builder.subtitle = Some(strip_quotes(rest));
            }
        }

        let trimmed = code_part.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }

        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = trimmed.strip_prefix("title ").or_else(|| trimmed.strip_prefix("title:")) {
            builder.title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("subtitle ").or_else(|| trimmed.strip_prefix("subtitle:")) {
            builder.subtitle = Some(strip_quotes(rest));
            continue;
        }
        if lower.starts_with("direction ") {
            if let Some(d) = parse_direction(trimmed["direction ".len()..].trim()) {
                builder.direction = d;
            }
            continue;
        }
        if lower.starts_with("subgraph ") || lower == "subgraph" {
            let rest = trimmed["subgraph".len()..].trim();
            let zone_name = if let Some(open) = rest.find('[') {
                if let Some(close) = rest.rfind(']') {
                    strip_quotes(&rest[open + 1..close])
                } else {
                    strip_quotes(rest)
                }
            } else {
                strip_quotes(rest)
            };
            let zone_name = if zone_name.is_empty() {
                format!("Group {}", builder.zone_stack.len() + 1)
            } else {
                zone_name
            };
            builder.zone_stack.push(zone_name);
            continue;
        }
        if lower == "end" {
            if builder.zone_stack.pop().is_none() {
                return Err(format!("Line {line_no}: unexpected \"end\" outside subgraph."));
            }
            continue;
        }
        if lower.starts_with("classdef ")
            || lower.starts_with("class ")
            || lower.starts_with("style ")
            || lower.starts_with("linkstyle ")
        {
            continue;
        }

        // Check deltaDiagram status keywords: `added ...`, `removed ...`, `changed ...`, `unchanged ...`
        let mut matched_kw: Option<(DeltaStatus, &str)> = None;
        if is_delta_header {
            for &(prefix, st) in &[
                ("added ", DeltaStatus::Added),
                ("removed ", DeltaStatus::Removed),
                ("changed ", DeltaStatus::Changed),
                ("unchanged ", DeltaStatus::Unchanged),
            ] {
                if lower.starts_with(prefix) {
                    matched_kw = Some((st, trimmed[prefix.len()..].trim()));
                    break;
                }
            }
        }

        if let Some((status, rest)) = matched_kw {
            if let Some((lhs, rhs, label, dashed, thick, bidir)) = split_edge_line(rest) {
                let (u_id, u_lbl, u_sh) = parse_node_token(lhs)?;
                let (v_id, v_lbl, v_sh) = parse_node_token(rhs)?;
                builder.ensure_node(&u_id, Some(u_lbl), u_sh, None, false);
                builder.ensure_node(&v_id, Some(v_lbl), v_sh, None, false);
                builder.edges.push(DeltaEdgeSpec {
                    edge: EditorialEdge {
                        from: u_id,
                        to: v_id,
                        label,
                        dashed: dashed.then_some(true),
                        thick: thick.then_some(true),
                        bidirectional: bidir.then_some(true),
                        ..Default::default()
                    },
                    status: Some(status),
                });
            } else {
                let (id, lbl, sh) = parse_node_token(rest)?;
                builder.ensure_node(&id, Some(lbl), sh, Some(status), true);
            }
            continue;
        }

        // Edge line
        if let Some((lhs, rhs, label, dashed, thick, bidir)) = split_edge_line(trimmed) {
            let (u_id, u_lbl, u_sh) = parse_node_token(lhs)?;
            let (v_id, v_lbl, v_sh) = parse_node_token(rhs)?;
            builder.ensure_node(&u_id, Some(u_lbl), u_sh, None, false);
            builder.ensure_node(&v_id, Some(v_lbl), v_sh, None, false);
            builder.edges.push(DeltaEdgeSpec {
                edge: EditorialEdge {
                    from: u_id,
                    to: v_id,
                    label,
                    dashed: dashed.then_some(true),
                    thick: thick.then_some(true),
                    bidirectional: bidir.then_some(true),
                    ..Default::default()
                },
                status: None,
            });
            continue;
        }

        // Standalone node declaration
        let (id, lbl, sh) = parse_node_token(trimmed)?;
        builder.ensure_node(&id, Some(lbl), sh, None, true);
    }

    if let Some(unclosed) = builder.zone_stack.last() {
        return Err(format!("Unclosed subgraph \"{unclosed}\" (missing \"end\")."));
    }

    for (id, st) in builder.diff_overrides {
        if let Some(&idx) = builder.node_idx.get(&id) {
            builder.nodes[idx].status = st;
        } else {
            return Err(format!(
                "Diff directive references unknown node id \"{id}\"."
            ));
        }
    }
    for es in &mut builder.edges {
        if let Some(&st) = builder
            .edge_diff_overrides
            .get(&(es.edge.from.clone(), es.edge.to.clone()))
        {
            es.status = Some(st);
        }
    }

    if let Some(o) = opts {
        if let Some(d) = o.direction {
            builder.direction = d;
        }
        if let Some(ref t) = o.title {
            builder.title = Some(t.clone());
        }
    }

    let id = slugify(builder.title.as_deref().unwrap_or("architecture-delta"), "delta");
    finalize_delta_diagram(
        id,
        builder.title,
        builder.subtitle,
        builder.direction,
        builder.nodes,
        builder.edges,
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDeltaNode {
    id: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    sublabel: Option<String>,
    #[serde(default)]
    sublabel_lines: Option<Vec<String>>,
    #[serde(default)]
    tag: Option<String>,
    #[serde(default)]
    badges: Option<Vec<String>>,
    #[serde(default)]
    shape: Option<EditorialNodeShape>,
    #[serde(default)]
    zone: Option<String>,
    #[serde(default)]
    detail: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

impl RawDeltaNode {
    fn into_editorial_node(self) -> Result<(EditorialNode, DeltaStatus), String> {
        let id = self.id.trim().to_string();
        if id.is_empty() {
            return Err("Delta node id must not be empty.".to_string());
        }
        let status = match self.status.as_deref() {
            Some(s) => parse_delta_status(s).ok_or_else(|| {
                format!("Invalid delta node status \"{s}\" on node \"{id}\".")
            })?,
            None => DeltaStatus::Unchanged,
        };
        let label = self
            .label
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| id.clone());
        Ok((
            EditorialNode {
                id,
                label,
                sublabel: self.sublabel,
                sublabel_lines: self.sublabel_lines,
                tag: self.tag,
                badges: self.badges,
                shape: self.shape,
                zone: self.zone,
                detail: self.detail,
                ..Default::default()
            },
            status,
        ))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDeltaEdge {
    from: String,
    to: String,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    dashed: Option<bool>,
    #[serde(default)]
    dotted: Option<bool>,
    #[serde(default)]
    thick: Option<bool>,
    #[serde(default)]
    bidirectional: Option<bool>,
    #[serde(default)]
    status: Option<String>,
}

impl RawDeltaEdge {
    fn into_edge_spec(self) -> Result<DeltaEdgeSpec, String> {
        let status = match self.status.as_deref() {
            Some(s) => Some(
                parse_delta_status(s)
                    .ok_or_else(|| format!("Invalid delta edge status \"{s}\"."))?,
            ),
            None => None,
        };
        Ok(DeltaEdgeSpec {
            edge: EditorialEdge {
                from: self.from,
                to: self.to,
                label: self.label,
                dashed: self.dashed,
                dotted: self.dotted,
                thick: self.thick,
                bidirectional: self.bidirectional,
                ..Default::default()
            },
            status,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSnapshot {
    #[serde(default)]
    nodes: Vec<RawDeltaNode>,
    #[serde(default)]
    edges: Vec<RawDeltaEdge>,
}

fn nodes_differ(a: &EditorialNode, b: &EditorialNode) -> bool {
    a.label != b.label
        || a.sublabel != b.sublabel
        || a.sublabel_lines != b.sublabel_lines
        || a.zone != b.zone
        || a.shape != b.shape
        || a.detail != b.detail
        || a.tag != b.tag
}

fn edges_differ(a: &EditorialEdge, b: &EditorialEdge) -> bool {
    a.label != b.label
        || a.dashed != b.dashed
        || a.dotted != b.dotted
        || a.thick != b.thick
        || a.bidirectional != b.bidirectional
}

fn compute_structural_diff(
    before: RawSnapshot,
    after: RawSnapshot,
) -> Result<(Vec<DeltaNodeSpec>, Vec<DeltaEdgeSpec>), String> {
    let mut before_nodes: BTreeMap<String, EditorialNode> = BTreeMap::new();
    let mut before_node_order: Vec<String> = Vec::with_capacity(before.nodes.len());
    for raw in before.nodes {
        let (node, _) = raw.into_editorial_node()?;
        before_node_order.push(node.id.clone());
        before_nodes.insert(node.id.clone(), node);
    }

    let mut seen_after: BTreeSet<String> = BTreeSet::new();
    let mut node_specs: Vec<DeltaNodeSpec> = Vec::new();
    for raw in after.nodes {
        let (mut node, _) = raw.into_editorial_node()?;
        seen_after.insert(node.id.clone());
        let status = match before_nodes.get(&node.id) {
            None => DeltaStatus::Added,
            Some(prev) => {
                if nodes_differ(prev, &node) {
                    if prev.label != node.label && node.sublabel.is_none() {
                        node.sublabel = Some(format!("was: {}", prev.label));
                    }
                    DeltaStatus::Changed
                } else {
                    DeltaStatus::Unchanged
                }
            }
        };
        node_specs.push(DeltaNodeSpec { node, status });
    }
    for id in before_node_order {
        if !seen_after.contains(&id) {
            if let Some(prev) = before_nodes.remove(&id) {
                node_specs.push(DeltaNodeSpec {
                    node: prev,
                    status: DeltaStatus::Removed,
                });
            }
        }
    }

    let mut before_edges: BTreeMap<(String, String, usize), EditorialEdge> = BTreeMap::new();
    let mut before_edge_order: Vec<(String, String, usize)> = Vec::new();
    let mut before_counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for raw in before.edges {
        let spec = raw.into_edge_spec()?;
        let pair = (spec.edge.from.clone(), spec.edge.to.clone());
        let occ = before_counts.entry(pair.clone()).or_insert(0);
        let key = (pair.0, pair.1, *occ);
        *occ += 1;
        before_edge_order.push(key.clone());
        before_edges.insert(key, spec.edge);
    }

    let mut seen_after_edges: BTreeSet<(String, String, usize)> = BTreeSet::new();
    let mut after_counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut edge_specs: Vec<DeltaEdgeSpec> = Vec::new();
    for raw in after.edges {
        let spec = raw.into_edge_spec()?;
        let pair = (spec.edge.from.clone(), spec.edge.to.clone());
        let occ = after_counts.entry(pair.clone()).or_insert(0);
        let key = (pair.0, pair.1, *occ);
        *occ += 1;
        seen_after_edges.insert(key.clone());
        let status = match before_edges.get(&key) {
            None => DeltaStatus::Added,
            Some(prev) => {
                if edges_differ(prev, &spec.edge) {
                    DeltaStatus::Changed
                } else {
                    DeltaStatus::Unchanged
                }
            }
        };
        edge_specs.push(DeltaEdgeSpec {
            edge: spec.edge,
            status: Some(status),
        });
    }
    for key in before_edge_order {
        if !seen_after_edges.contains(&key) {
            if let Some(prev) = before_edges.remove(&key) {
                edge_specs.push(DeltaEdgeSpec {
                    edge: prev,
                    status: Some(DeltaStatus::Removed),
                });
            }
        }
    }

    Ok((node_specs, edge_specs))
}

pub fn parse_json_delta_value(val: &Value) -> Result<DeltaDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Delta JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !matches!(kind, "delta" | "diff" | "architecture-delta") {
            return Err(format!("Expected kind=\"delta\", got \"{kind}\"."));
        }
    }

    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    let subtitle = obj
        .get("subtitle")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    let direction = obj
        .get("direction")
        .and_then(Value::as_str)
        .and_then(parse_direction)
        .unwrap_or(Direction::LR);
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| slugify(title.as_deref().unwrap_or("architecture-delta"), "delta"));

    let (node_specs, edge_specs) = if obj.contains_key("before") || obj.contains_key("after") {
        let before_val = obj
            .get("before")
            .ok_or_else(|| "Delta JSON with \"after\" must also provide \"before\".".to_string())?;
        let after_val = obj
            .get("after")
            .ok_or_else(|| "Delta JSON with \"before\" must also provide \"after\".".to_string())?;
        let before = RawSnapshot::deserialize(before_val)
            .map_err(|e| format!("Invalid delta \"before\" snapshot: {e}"))?;
        let after = RawSnapshot::deserialize(after_val)
            .map_err(|e| format!("Invalid delta \"after\" snapshot: {e}"))?;
        compute_structural_diff(before, after)?
    } else {
        let raw_nodes: Vec<RawDeltaNode> = match obj.get("nodes") {
            Some(v) => Vec::<RawDeltaNode>::deserialize(v)
                .map_err(|e| format!("Invalid delta \"nodes\" array: {e}"))?,
            None => return Err("Delta JSON must contain \"nodes\" or \"before\"/\"after\".".to_string()),
        };
        let raw_edges: Vec<RawDeltaEdge> = match obj.get("edges") {
            Some(v) => Vec::<RawDeltaEdge>::deserialize(v)
                .map_err(|e| format!("Invalid delta \"edges\" array: {e}"))?,
            None => Vec::new(),
        };
        let mut nodes = Vec::with_capacity(raw_nodes.len());
        for rn in raw_nodes {
            let (node, status) = rn.into_editorial_node()?;
            nodes.push(DeltaNodeSpec { node, status });
        }
        let mut edges = Vec::with_capacity(raw_edges.len());
        for re in raw_edges {
            edges.push(re.into_edge_spec()?);
        }
        (nodes, edges)
    };

    finalize_delta_diagram(id, title, subtitle, direction, node_specs, edge_specs)
}

pub fn parse_json_delta(input: &str) -> Result<DeltaDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid delta JSON input: {e}"))?;
    parse_json_delta_value(&val)
}

pub fn render_delta_svg(
    diagram: &DeltaDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let slug = if diagram.section.id.is_empty() {
        "delta"
    } else {
        &diagram.section.id
    };
    render_editorial_svg(std::slice::from_ref(&diagram.section), slug, options)
}

pub(crate) fn build_delta_excalidraw_doc(
    diagram: &DeltaDiagram,
    options: Option<&RenderOptions>,
) -> Result<crate::excalidraw::ExcalidrawDoc, String> {
    let slug = if diagram.section.id.is_empty() {
        "delta"
    } else {
        &diagram.section.id
    };
    build_editorial_excalidraw_doc(std::slice::from_ref(&diagram.section), slug, options)
}

pub fn render_delta_excalidraw(
    diagram: &DeltaDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let slug = if diagram.section.id.is_empty() {
        "delta"
    } else {
        &diagram.section.id
    };
    render_editorial_excalidraw(std::slice::from_ref(&diagram.section), slug, options)
}

pub fn render_delta_html(
    diagram: &DeltaDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_delta_svg(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Architecture Delta");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "+{} added · -{} removed · ~{} changed",
                diagram.added.len(),
                diagram.removed.len(),
                diagram.changed.len()
            )
        });

    let added_set: BTreeSet<&str> = diagram.added.iter().map(String::as_str).collect();
    let removed_set: BTreeSet<&str> = diagram.removed.iter().map(String::as_str).collect();
    let changed_set: BTreeSet<&str> = diagram.changed.iter().map(String::as_str).collect();
    let unchanged_count = diagram
        .section
        .nodes
        .len()
        .saturating_sub(added_set.len() + removed_set.len() + changed_set.len());

    let metrics = vec![
        html_metric("Added", diagram.added.len(), Some("New components".to_string()), false),
        html_metric("Removed", diagram.removed.len(), Some("Retired components".to_string()), !diagram.removed.is_empty()),
        html_metric("Changed", diagram.changed.len(), Some("Modified components".to_string()), false),
        html_metric(
            "Total Nodes",
            diagram.section.nodes.len(),
            Some(format!("{unchanged_count} unchanged · {} edges", diagram.edges.len())),
            true,
        ),
    ];

    let table_rows: Vec<Vec<String>> = diagram
        .section
        .nodes
        .iter()
        .map(|n| {
            let status = if added_set.contains(n.id.as_str()) {
                "+ Added"
            } else if removed_set.contains(n.id.as_str()) {
                "- Removed"
            } else if changed_set.contains(n.id.as_str()) {
                "~ Changed"
            } else {
                "Unchanged"
            };
            vec![
                n.label.clone(),
                status.to_string(),
                n.zone.clone().unwrap_or_else(|| "—".to_string()),
                n.sublabel
                    .clone()
                    .or_else(|| n.detail.clone())
                    .unwrap_or_else(|| "—".to_string()),
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · ARCHITECTURE DELTA",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} nodes · {} edges · {}×{}",
                diagram.section.nodes.len(),
                diagram.edges.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Component delta inventory",
            table_headers: &["Component", "Delta Status", "Zone", "Notes"],
            table_rows: Some(table_rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const DELTA_JSON_FIXTURE: &str = r#"{
      "kind": "delta",
      "title": "Payments Platform v2 Migration",
      "direction": "LR",
      "before": {
        "nodes": [
          { "id": "gw", "label": "API Gateway", "zone": "Edge" },
          { "id": "mono", "label": "Legacy Billing", "zone": "Core" },
          { "id": "pg", "label": "Primary Postgres", "zone": "Data" }
        ],
        "edges": [
          { "from": "gw", "to": "mono", "label": "REST" },
          { "from": "mono", "to": "pg", "label": "SQL" }
        ]
      },
      "after": {
        "nodes": [
          { "id": "gw", "label": "API Gateway v2", "zone": "Edge" },
          { "id": "ledger", "label": "Ledger Service", "zone": "Core" },
          { "id": "kafka", "label": "Event Bus", "zone": "Async" },
          { "id": "pg", "label": "Primary Postgres", "zone": "Data" }
        ],
        "edges": [
          { "from": "gw", "to": "ledger", "label": "gRPC" },
          { "from": "ledger", "to": "pg", "label": "SQL" },
          { "from": "ledger", "to": "kafka", "label": "Events" }
        ]
      }
    }"#;

    #[test]
    fn parses_mermaid_delta_diagram_syntax() {
        let src = r#"
deltaDiagram LR
  title Checkout Evolution
  subgraph Edge
    gw[API Gateway]
  end
  subgraph Core
    added ledger[Ledger Service]
    removed legacy_pay[Legacy Checkout]
    changed auth[Auth Service]
  end
  gw --> ledger : gRPC
  gw -.-> legacy_pay : deprecated
  ledger --> auth : verify
"#;
        let diag = parse_mermaid_delta(src, None).expect("deltaDiagram should parse");
        assert_eq!(diag.title.as_deref(), Some("Checkout Evolution"));
        assert_eq!(diag.direction, Direction::LR);
        assert_eq!(diag.added, vec!["ledger"]);
        assert_eq!(diag.removed, vec!["legacy_pay"]);
        assert_eq!(diag.changed, vec!["auth"]);
        assert_eq!(diag.edges.len(), 3);

        let ledger = diag.section.nodes.iter().find(|n| n.id == "ledger").unwrap();
        assert_eq!(ledger.phase_color, Some(EditorialPhaseColor::Teal));
        assert_eq!(ledger.tag.as_deref(), Some("+ ADDED"));

        let legacy = diag.section.nodes.iter().find(|n| n.id == "legacy_pay").unwrap();
        assert_eq!(legacy.tone, Some(EditorialTone::Focal));
        assert_eq!(legacy.dashed, Some(true));
        assert_eq!(legacy.tag.as_deref(), Some("- REMOVED"));
    }

    #[test]
    fn parses_flowchart_with_diff_directives() {
        let src = r#"
flowchart TD
  %% title: Auth Upgrade
  %% diff: cache=added, session_db=removed, token_svc=changed
  gw[Gateway] --> token_svc[Token Service]
  token_svc --> cache[(Redis Cache)]
  token_svc -.-> session_db[(Old Session DB)]
"#;
        let diag = parse_mermaid_delta(src, None).expect("flowchart with diff should parse");
        assert_eq!(diag.direction, Direction::TD);
        assert_eq!(diag.title.as_deref(), Some("Auth Upgrade"));
        assert_eq!(diag.added, vec!["cache"]);
        assert_eq!(diag.removed, vec!["session_db"]);
        assert_eq!(diag.changed, vec!["token_svc"]);
    }

    #[test]
    fn computes_structural_diff_from_before_and_after_json() {
        let diag = parse_json_delta(DELTA_JSON_FIXTURE).expect("structural JSON diff should parse");
        assert_eq!(diag.added, vec!["ledger", "kafka"]);
        assert_eq!(diag.removed, vec!["mono"]);
        assert_eq!(diag.changed, vec!["gw"]);
        assert_eq!(diag.section.nodes.len(), 5);
        assert!(!diag.section.legend.is_empty());
    }

    #[test]
    fn renders_delta_svg_html_and_excalidraw() {
        let diag = parse_json_delta(DELTA_JSON_FIXTURE).expect("fixture should parse");
        let svg = render_delta_svg(&diag, None).expect("svg render");
        assert!(svg.svg.contains("<svg "));
        assert!(svg.svg.contains("+ ADDED"));
        assert!(svg.svg.contains("- REMOVED"));
        assert!(!svg.svg.contains("NaN"));

        let html = render_delta_html(&diag, None).expect("html render");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · ARCHITECTURE DELTA"));
        assert!(html.contains("Ledger Service"));

        let ex = render_delta_excalidraw(&diag, None).expect("excalidraw render");
        assert!(!ex.contains("var(--"));
        assert!(!ex.contains("NaN"));
        let parsed: Value = serde_json::from_str(&ex).unwrap();
        assert_eq!(parsed["type"], "excalidraw");
        assert_eq!(parsed["version"], 2);
    }

    #[test]
    fn parses_example_payments_delta_fixture() {
        let raw = include_str!("../../../examples/families/payments-delta.json");
        let diag = parse_json_delta(raw).expect("payments-delta.json must parse");
        assert!(diag.added.contains(&"ledger_svc".to_string()));
        assert!(diag.removed.contains(&"legacy_bill".to_string()));
        assert!(diag.changed.contains(&"edge_gw".to_string()));
        let svg = render_delta_svg(&diag, None).expect("svg ok");
        assert!(svg.svg.contains("Payments Platform v2 Migration"));
    }
}
