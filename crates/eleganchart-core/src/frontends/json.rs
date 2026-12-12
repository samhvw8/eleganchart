use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::editorial::types::{
    Direction, EditorialCard, EditorialEdge, EditorialLedgerEntry, EditorialLegendItem,
    EditorialMetric, EditorialNode, EditorialPage, EditorialPhaseColor, EditorialSection,
    EditorialTone, LegendKind,
};

#[derive(Debug, Clone)]
pub enum ParsedJsonInput {
    Section(EditorialSection),
    Page(EditorialPage),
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

pub fn infer_section_legend(section: &EditorialSection) -> Vec<EditorialLegendItem> {
    let mut legend = Vec::new();
    if section.nodes.iter().any(|n| n.start == Some(true)) {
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
    if section.nodes.iter().any(|n| n.end == Some(true)) {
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

    let mut seen_phases: Vec<EditorialPhaseColor> = Vec::new();
    let mut has_uncolored_default = false;
    for n in &section.nodes {
        let is_healthy = matches!(
            n.tone,
            None | Some(EditorialTone::Default) | Some(EditorialTone::Muted)
        );
        if let Some(pc) = n.phase_color.filter(|_| is_healthy) {
            if !seen_phases.contains(&pc) {
                seen_phases.push(pc);
                let sub_label = n
                    .sublabel
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        n.sublabel_lines
                            .as_ref()
                            .and_then(|v| v.first())
                            .map(String::as_str)
                    });
                legend.push(EditorialLegendItem {
                    label: sub_label
                        .map(str::to_string)
                        .unwrap_or_else(|| phase_label_fallback(pc).to_string()),
                    tone: EditorialTone::Default,
                    kind: None,
                    phase_color: Some(pc),
                    dashed: None,
                    dotted: None,
                    thick: None,
                });
            }
        } else if is_healthy {
            has_uncolored_default = true;
        }
    }

    if has_uncolored_default
        || (seen_phases.is_empty()
            && section
                .nodes
                .iter()
                .any(|n| matches!(n.tone, None | Some(EditorialTone::Default))))
    {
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
    if section
        .edges
        .iter()
        .any(|e| e.tone == Some(EditorialTone::Link))
    {
        legend.push(EditorialLegendItem {
            label: "Highlighted path".to_string(),
            tone: EditorialTone::Link,
            kind: Some(LegendKind::Edge),
            phase_color: None,
            dashed: None,
            dotted: None,
            thick: Some(true),
        });
    }
    if section
        .nodes
        .iter()
        .any(|n| n.tone == Some(EditorialTone::Warn))
    {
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
    if section
        .nodes
        .iter()
        .any(|n| n.tone == Some(EditorialTone::Focal))
    {
        legend.push(EditorialLegendItem {
            label: "Focal / error".to_string(),
            tone: EditorialTone::Focal,
            kind: None,
            phase_color: None,
            dashed: None,
            dotted: None,
            thick: None,
        });
    }
    if section
        .nodes
        .iter()
        .any(|n| n.tone == Some(EditorialTone::Closed))
    {
        legend.push(EditorialLegendItem {
            label: "Closed / verified".to_string(),
            tone: EditorialTone::Closed,
            kind: None,
            phase_color: None,
            dashed: None,
            dotted: None,
            thick: None,
        });
    }
    legend
}

fn normalize_section(raw: &Map<String, Value>, label: &str) -> Result<EditorialSection, String> {
    let raw_nodes = raw
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{label}: expected a \"nodes\" array."))?;
    let raw_edges = raw
        .get("edges")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{label}: expected an \"edges\" array."))?;

    let mut nodes: Vec<EditorialNode> = Vec::with_capacity(raw_nodes.len());
    let mut node_ids: BTreeSet<String> = BTreeSet::new();

    for (idx, item) in raw_nodes.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("{label}: nodes[{idx}] must be an object."))?;
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| format!("{label}: nodes[{idx}].id must be a non-empty string."))?;
        let mut normalized_obj = obj.clone();
        let effective_label = obj
            .get("label")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(id)
            .to_string();
        normalized_obj.insert("label".to_string(), Value::String(effective_label));
        let node: EditorialNode = serde_json::from_value(Value::Object(normalized_obj))
            .map_err(|e| format!("{label}: invalid nodes[{idx}]: {e}"))?;
        node_ids.insert(node.id.clone());
        nodes.push(node);
    }

    let mut edges: Vec<EditorialEdge> = Vec::with_capacity(raw_edges.len());
    for (idx, item) in raw_edges.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("{label}: edges[{idx}] must be an object."))?;
        let from = obj.get("from").and_then(Value::as_str).ok_or_else(|| {
            format!("{label}: edges[{idx}] must have string \"from\" and \"to\".")
        })?;
        let to = obj.get("to").and_then(Value::as_str).ok_or_else(|| {
            format!("{label}: edges[{idx}] must have string \"from\" and \"to\".")
        })?;
        if !node_ids.contains(from) || !node_ids.contains(to) {
            return Err(format!(
                "{label}: edges[{idx}] ({from} -> {to}) references an undeclared node id."
            ));
        }
        let edge: EditorialEdge = serde_json::from_value(Value::Object(obj.clone()))
            .map_err(|e| format!("{label}: invalid edges[{idx}]: {e}"))?;
        edges.push(edge);
    }

    let dir = match raw.get("direction").and_then(Value::as_str) {
        Some("TD") => Direction::TD,
        _ => Direction::LR,
    };
    let id = raw
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("diagram")
        .to_string();
    let title = raw
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string);
    let subtitle = raw
        .get("subtitle")
        .and_then(Value::as_str)
        .map(str::to_string);

    let explicit_legend = raw.get("legend").and_then(Value::as_array);
    let legend = match explicit_legend {
        Some(arr) => serde_json::from_value::<Vec<EditorialLegendItem>>(Value::Array(arr.clone()))
            .map_err(|e| format!("{label}: invalid legend: {e}"))?,
        None => Vec::new(),
    };

    let mut sec = EditorialSection {
        id,
        title,
        subtitle,
        direction: dir,
        diagram_kind: None,
        nodes,
        edges,
        legend,
    };
    if explicit_legend.is_none() {
        sec.legend = infer_section_legend(&sec);
    }
    Ok(sec)
}

pub fn parse_json_input(raw: &str) -> Result<ParsedJsonInput, String> {
    let parsed: Value =
        serde_json::from_str(raw).map_err(|e| format!("Invalid JSON input: {e}"))?;
    let obj = parsed.as_object().ok_or_else(|| {
        "JSON input must be an object describing either a section ({ nodes, edges }) or a page ({ sections, metrics, ... }).".to_string()
    })?;

    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if matches!(
            kind,
            "sequence" | "er" | "class" | "timeline" | "layers"
        ) {
            return Err(format!(
                "Diagram kind \"{kind}\" is scheduled for Milestone 2 in Rust."
            ));
        }
    }

    if let Some(Value::Array(raw_sections)) = obj.get("sections") {
        if raw_sections.is_empty() {
            return Err("JSON page input: \"sections\" array must not be empty.".to_string());
        }
        let mut sections = Vec::with_capacity(raw_sections.len());
        for (i, s) in raw_sections.iter().enumerate() {
            let s_obj = s
                .as_object()
                .ok_or_else(|| format!("JSON page input: sections[{i}] must be an object."))?;
            sections.push(normalize_section(s_obj, &format!("sections[{i}]"))?);
        }

        let metrics: Vec<EditorialMetric> = match obj.get("metrics") {
            Some(Value::Array(arr)) => serde_json::from_value(Value::Array(arr.clone()))
                .map_err(|e| format!("JSON page input: invalid metrics: {e}"))?,
            _ => Vec::new(),
        };
        let cards: Option<Vec<EditorialCard>> = match obj.get("cards") {
            Some(Value::Array(arr)) => Some(
                serde_json::from_value(Value::Array(arr.clone()))
                    .map_err(|e| format!("JSON page input: invalid cards: {e}"))?,
            ),
            _ => None,
        };
        let ledger: Option<Vec<EditorialLedgerEntry>> = match obj.get("ledger") {
            Some(Value::Array(arr)) => Some(
                serde_json::from_value(Value::Array(arr.clone()))
                    .map_err(|e| format!("JSON page input: invalid ledger: {e}"))?,
            ),
            _ => None,
        };
        let notes: Option<Vec<String>> = match obj.get("notes") {
            Some(Value::Array(arr)) => Some(
                serde_json::from_value(Value::Array(arr.clone()))
                    .map_err(|e| format!("JSON page input: invalid notes: {e}"))?,
            ),
            _ => None,
        };

        let page = EditorialPage {
            title: obj
                .get("title")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or("Diagram")
                .to_string(),
            eyebrow: obj
                .get("eyebrow")
                .and_then(Value::as_str)
                .unwrap_or("ELEGANCHART")
                .to_string(),
            subtitle: obj
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            metrics,
            sections,
            cards_heading: obj
                .get("cardsHeading")
                .and_then(Value::as_str)
                .map(str::to_string),
            cards_meta: obj
                .get("cardsMeta")
                .and_then(Value::as_str)
                .map(str::to_string),
            cards,
            ledger_heading: obj
                .get("ledgerHeading")
                .and_then(Value::as_str)
                .map(str::to_string),
            ledger_meta: obj
                .get("ledgerMeta")
                .and_then(Value::as_str)
                .map(str::to_string),
            ledger,
            notes_heading: obj
                .get("notesHeading")
                .and_then(Value::as_str)
                .map(str::to_string),
            notes,
            transitions_heading: obj
                .get("transitionsHeading")
                .and_then(Value::as_str)
                .map(str::to_string),
            footer_left: obj
                .get("footerLeft")
                .and_then(Value::as_str)
                .unwrap_or("Generated by eleganchart")
                .to_string(),
            footer_right: obj
                .get("footerRight")
                .and_then(Value::as_str)
                .unwrap_or("Offline self-contained")
                .to_string(),
        };
        return Ok(ParsedJsonInput::Page(page));
    }

    Ok(ParsedJsonInput::Section(normalize_section(
        obj,
        "JSON diagram",
    )?))
}
