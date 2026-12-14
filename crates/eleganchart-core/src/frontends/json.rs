use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::Value;

use crate::charts::{
    parse_json_heatmap_value, parse_json_radar_value, parse_json_treemap_funnel_value,
    parse_json_waterfall_value,
};
use crate::delta::{parse_json_delta_value};
use crate::document::DiagramDocument;
use crate::editorial::types::{
    Direction, EditorialCard, EditorialEdge, EditorialLedgerEntry, EditorialLegendItem,
    EditorialMetric, EditorialNode, EditorialPage, EditorialPhaseColor, EditorialSection,
    EditorialTone, LegendKind,
};
use crate::er::parse_json_er;
use crate::frontends::excalidraw_in::parse_excalidraw_value;
use crate::gantt::parse_json_gantt;
use crate::gitgraph::parse_json_gitgraph;
use crate::packet::parse_json_packet_value;
use crate::process::{
    parse_json_fishbone_value, parse_json_kanban_value, parse_json_loop_value,
    parse_json_security_matrix_value, parse_json_traceability_value,
};
use crate::quadrant::parse_json_quadrant;
use crate::sankey::parse_json_sankey;
use crate::sequence::parse_json_sequence;
use crate::swimlane::parse_json_swimlane_value;
use crate::systems::{
    parse_json_deployment, parse_json_event_model, parse_json_pert, parse_json_service_blueprint,
    parse_json_wardley,
};
use crate::timeline::{parse_json_layers, parse_json_timeline};
use crate::xychart::{parse_json_pie_value, parse_json_xychart_value};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSection {
    id: Option<String>,
    title: Option<String>,
    subtitle: Option<String>,
    direction: Option<String>,
    nodes: Vec<Value>,
    edges: Vec<EditorialEdge>,
    legend: Option<Vec<EditorialLegendItem>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPage {
    title: Option<String>,
    eyebrow: Option<String>,
    subtitle: Option<String>,
    metrics: Option<Vec<EditorialMetric>>,
    sections: Vec<RawSection>,
    cards_heading: Option<String>,
    cards_meta: Option<String>,
    cards: Option<Vec<EditorialCard>>,
    ledger_heading: Option<String>,
    ledger_meta: Option<String>,
    ledger: Option<Vec<EditorialLedgerEntry>>,
    notes_heading: Option<String>,
    notes: Option<Vec<String>>,
    transitions_heading: Option<String>,
    footer_left: Option<String>,
    footer_right: Option<String>,
}

fn phase_label_fallback(c: EditorialPhaseColor) -> &'static str {
    match c {
        EditorialPhaseColor::Tan => "Phase A",
        EditorialPhaseColor::Blue => "Phase B",
        EditorialPhaseColor::Teal => "Phase C",
        EditorialPhaseColor::Purple => "Phase D",
        EditorialPhaseColor::Yellow => "Phase E",
        EditorialPhaseColor::Orange => "Phase F",
        EditorialPhaseColor::Pink => "Phase G",
    }
}

fn legend_item(
    label: impl Into<String>, tone: EditorialTone, kind: Option<LegendKind>,
    phase_color: Option<EditorialPhaseColor>, thick: Option<bool>,
) -> EditorialLegendItem {
    EditorialLegendItem { label: label.into(), tone, kind, phase_color, dashed: None, dotted: None, thick }
}

pub fn infer_section_legend(section: &EditorialSection) -> Vec<EditorialLegendItem> {
    let mut legend = Vec::new();
    if section.nodes.iter().any(|n| n.start == Some(true)) {
        legend.push(legend_item("Initial state", EditorialTone::Default, Some(LegendKind::Start), None, None));
    }
    if section.nodes.iter().any(|n| n.end == Some(true)) {
        legend.push(legend_item("Terminal state", EditorialTone::Default, Some(LegendKind::End), None, None));
    }

    let mut seen_phases: Vec<EditorialPhaseColor> = Vec::new();
    let mut has_uncolored_default = false;
    for n in &section.nodes {
        let is_healthy = matches!(n.tone, None | Some(EditorialTone::Default) | Some(EditorialTone::Muted));
        if let Some(pc) = n.phase_color.filter(|_| is_healthy) {
            if !seen_phases.contains(&pc) {
                seen_phases.push(pc);
                let sub_label = n.sublabel.as_deref().filter(|s| !s.is_empty())
                    .or_else(|| n.sublabel_lines.as_ref().and_then(|v| v.first()).map(String::as_str));
                legend.push(legend_item(sub_label.unwrap_or_else(|| phase_label_fallback(pc)), EditorialTone::Default, None, Some(pc), None));
            }
        } else if is_healthy {
            has_uncolored_default = true;
        }
    }

    if has_uncolored_default
        || (seen_phases.is_empty() && section.nodes.iter().any(|n| matches!(n.tone, None | Some(EditorialTone::Default))))
    {
        legend.push(legend_item("State", EditorialTone::Default, None, None, None));
    }
    if section.edges.iter().any(|e| e.tone == Some(EditorialTone::Link)) {
        legend.push(legend_item("Highlighted path", EditorialTone::Link, Some(LegendKind::Edge), None, Some(true)));
    }
    for (tone, label) in [
        (EditorialTone::Warn, "Warning"),
        (EditorialTone::Focal, "Focal / error"),
        (EditorialTone::Closed, "Closed / verified"),
    ] {
        if section.nodes.iter().any(|n| n.tone == Some(tone)) {
            legend.push(legend_item(label, tone, None, None, None));
        }
    }
    legend
}

fn normalize_section(raw: RawSection, label: &str) -> Result<EditorialSection, String> {
    let mut nodes = Vec::with_capacity(raw.nodes.len());
    let mut node_ids = BTreeSet::new();

    for (idx, item) in raw.nodes.into_iter().enumerate() {
        let mut obj = match item {
            Value::Object(map) => map,
            _ => return Err(format!("{label}: nodes[{idx}] must be an object.")),
        };
        let id = obj.get("id").and_then(Value::as_str).filter(|s| !s.trim().is_empty())
            .ok_or_else(|| format!("{label}: nodes[{idx}].id must be a non-empty string."))?
            .to_string();
        if !obj.get("label").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty()) {
            obj.insert("label".into(), Value::String(id));
        }
        let node: EditorialNode = serde_json::from_value(Value::Object(obj))
            .map_err(|e| format!("{label}: invalid nodes[{idx}]: {e}"))?;
        node_ids.insert(node.id.clone());
        nodes.push(node);
    }

    for (idx, edge) in raw.edges.iter().enumerate() {
        if !node_ids.contains(&edge.from) || !node_ids.contains(&edge.to) {
            return Err(format!("{label}: edges[{idx}] ({} -> {}) references an undeclared node id.", edge.from, edge.to));
        }
    }

    let has_explicit_legend = raw.legend.is_some();
    let mut sec = EditorialSection {
        id: raw.id.filter(|s| !s.is_empty()).unwrap_or_else(|| "diagram".into()),
        title: raw.title,
        subtitle: raw.subtitle,
        direction: if raw.direction.as_deref() == Some("TD") { Direction::TD } else { Direction::LR },
        diagram_kind: None,
        nodes,
        edges: raw.edges,
        legend: raw.legend.unwrap_or_default(),
    };
    if !has_explicit_legend {
        sec.legend = infer_section_legend(&sec);
    }
    Ok(sec)
}

pub fn parse_json_input(raw: &str) -> Result<DiagramDocument, String> {
    let parsed: Value = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON input: {e}"))?;
    let obj = parsed.as_object().ok_or_else(|| {
        "JSON input must be an object describing either a section ({ nodes, edges }) or a page ({ sections, metrics, ... }).".to_string()
    })?;

    if obj.get("type").and_then(Value::as_str) == Some("excalidraw") && obj.get("elements").is_some() {
        return parse_excalidraw_value(&parsed);
    }

    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        match kind {
            "sequence" => return Ok(DiagramDocument::Sequence(parse_json_sequence(&parsed)?)),
            "er" | "class" => return Ok(DiagramDocument::Er(parse_json_er(&parsed)?)),
            "timeline" => return Ok(DiagramDocument::Timeline(parse_json_timeline(&parsed)?)),
            "layers" => return Ok(DiagramDocument::Layers(parse_json_layers(&parsed)?)),
            "gantt" => return Ok(DiagramDocument::Gantt(parse_json_gantt(&parsed)?)),
            "sankey" => return Ok(DiagramDocument::Sankey(parse_json_sankey(&parsed)?)),
            "quadrant" => return Ok(DiagramDocument::Quadrant(parse_json_quadrant(&parsed)?)),
            "gitgraph" | "gitGraph" => return Ok(DiagramDocument::GitGraph(parse_json_gitgraph(&parsed)?)),
            "delta" => return Ok(DiagramDocument::Delta(parse_json_delta_value(&parsed)?)),
            "swimlane" => return Ok(DiagramDocument::Swimlane(parse_json_swimlane_value(&parsed)?)),
            "packet" => return Ok(DiagramDocument::Packet(parse_json_packet_value(&parsed)?)),
            "xychart" => return Ok(DiagramDocument::XyChart(parse_json_xychart_value(&parsed)?)),
            "pie" => return Ok(DiagramDocument::Pie(parse_json_pie_value(&parsed)?)),
            "wardley" | "wardleymap" => return Ok(DiagramDocument::Wardley(parse_json_wardley(&parsed)?)),
            "eventmodel" | "event_model" | "eventmodeling" => return Ok(DiagramDocument::EventModel(parse_json_event_model(&parsed)?)),
            "deployment" => return Ok(DiagramDocument::Deployment(parse_json_deployment(&parsed)?)),
            "pert" | "schedulenetwork" | "schedule" => return Ok(DiagramDocument::Pert(parse_json_pert(&parsed)?)),
            "blueprint" | "serviceblueprint" | "service_blueprint" => return Ok(DiagramDocument::ServiceBlueprint(parse_json_service_blueprint(&parsed)?)),
            "fishbone" | "ishikawa" => return Ok(DiagramDocument::Fishbone(parse_json_fishbone_value(&parsed)?)),
            "traceability" => return Ok(DiagramDocument::Traceability(parse_json_traceability_value(&parsed)?)),
            "matrix" | "securitymatrix" | "rbac" | "rbacmatrix" => return Ok(DiagramDocument::SecurityMatrix(parse_json_security_matrix_value(&parsed)?)),
            "kanban" | "storymap" => return Ok(DiagramDocument::Kanban(parse_json_kanban_value(&parsed)?)),
            "loop" | "flywheel" => return Ok(DiagramDocument::Loop(parse_json_loop_value(&parsed)?)),
            "waterfall" => return Ok(DiagramDocument::Waterfall(parse_json_waterfall_value(&parsed)?)),
            "radar" | "radarchart" => return Ok(DiagramDocument::Radar(parse_json_radar_value(&parsed)?)),
            "heatmap" | "unitgrid" | "unit_grid" => return Ok(DiagramDocument::Heatmap(parse_json_heatmap_value(&parsed)?)),
            "treemap" | "funnel" | "pyramid" => return Ok(DiagramDocument::TreemapFunnel(parse_json_treemap_funnel_value(&parsed)?)),
            _ => {}
        }
    }

    if obj.get("sections").is_some_and(Value::is_array) {
        let p: RawPage = serde_json::from_value(parsed).map_err(|e| format!("JSON page input: {e}"))?;
        if p.sections.is_empty() {
            return Err("JSON page input: \"sections\" array must not be empty.".to_string());
        }
        let sections = p.sections.into_iter().enumerate()
            .map(|(i, s)| normalize_section(s, &format!("sections[{i}]")))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(DiagramDocument::Page(EditorialPage {
            title: p.title.filter(|s| !s.is_empty()).unwrap_or_else(|| "Diagram".into()),
            eyebrow: p.eyebrow.unwrap_or_else(|| "ELEGANCHART".into()),
            subtitle: p.subtitle.unwrap_or_default(),
            metrics: p.metrics.unwrap_or_default(),
            sections,
            cards_heading: p.cards_heading,
            cards_meta: p.cards_meta,
            cards: p.cards,
            ledger_heading: p.ledger_heading,
            ledger_meta: p.ledger_meta,
            ledger: p.ledger,
            notes_heading: p.notes_heading,
            notes: p.notes,
            transitions_heading: p.transitions_heading,
            footer_left: p.footer_left.unwrap_or_else(|| "Generated by eleganchart".into()),
            footer_right: p.footer_right.unwrap_or_else(|| "Offline self-contained".into()),
        }));
    }

    let raw_section: RawSection = serde_json::from_value(parsed).map_err(|e| format!("JSON diagram: {e}"))?;
    Ok(DiagramDocument::Section(normalize_section(raw_section, "JSON diagram")?))
}
