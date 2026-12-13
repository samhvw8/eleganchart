use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::document::DiagramDocument;
use crate::editorial::types::{
    Direction, EditorialEdge, EditorialNode, EditorialNodeShape, EditorialSection,
};
use crate::frontends::json::infer_section_legend;
use crate::parse_util::split_label_and_sublabel;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawBinding {
    element_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawElement {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default)]
    width: f64,
    #[serde(default)]
    height: f64,
    #[serde(default)]
    stroke_style: Option<String>,
    #[serde(default)]
    stroke_width: Option<f64>,
    #[serde(default)]
    opacity: Option<u8>,
    #[serde(default)]
    is_deleted: bool,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    container_id: Option<String>,
    #[serde(default)]
    points: Option<Vec<[f64; 2]>>,
    #[serde(default)]
    start_binding: Option<RawBinding>,
    #[serde(default)]
    end_binding: Option<RawBinding>,
    #[serde(default)]
    start_arrowhead: Option<String>,
    #[serde(default)]
    end_arrowhead: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawExcalidrawFile {
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    elements: Vec<RawElement>,
}

impl RawElement {
    fn center(&self) -> (f64, f64) {
        (self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    fn contains_point(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }

    fn dist_to_box(&self, px: f64, py: f64) -> f64 {
        let dx = if px < self.x {
            self.x - px
        } else if px > self.x + self.width {
            px - (self.x + self.width)
        } else {
            0.0
        };
        let dy = if py < self.y {
            self.y - py
        } else if py > self.y + self.height {
            py - (self.y + self.height)
        } else {
            0.0
        };
        (dx * dx + dy * dy).sqrt()
    }

    fn area(&self) -> f64 {
        self.width.max(0.0) * self.height.max(0.0)
    }
}

fn dist_point_to_segment(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let vx = bx - ax;
    let vy = by - ay;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 1e-9 {
        return ((px - ax).powi(2) + (py - ay).powi(2)).sqrt();
    }
    let t = (((px - ax) * vx + (py - ay) * vy) / len_sq).clamp(0.0, 1.0);
    let proj_x = ax + t * vx;
    let proj_y = ay + t * vy;
    ((px - proj_x).powi(2) + (py - proj_y).powi(2)).sqrt()
}

fn linear_abs_points(el: &RawElement) -> Vec<[f64; 2]> {
    match &el.points {
        Some(pts) if pts.len() >= 2 => pts
            .iter()
            .map(|&[dx, dy]| [el.x + dx, el.y + dy])
            .collect(),
        _ => vec![[el.x, el.y], [el.x + el.width, el.y + el.height]],
    }
}

fn dist_point_to_polyline(px: f64, py: f64, pts: &[[f64; 2]]) -> f64 {
    if pts.len() < 2 {
        return f64::MAX;
    }
    let mut best = f64::MAX;
    for win in pts.windows(2) {
        let d = dist_point_to_segment(px, py, win[0][0], win[0][1], win[1][0], win[1][1]);
        if d < best {
            best = d;
        }
    }
    best
}

/// Parse an Excalidraw v2 JSON file into a `DiagramDocument::Section`.
pub fn parse_excalidraw(input: &str) -> Result<DiagramDocument, String> {
    let parsed: RawExcalidrawFile =
        serde_json::from_str(input).map_err(|e| format!("Invalid Excalidraw JSON: {e}"))?;
    parse_excalidraw_file(parsed)
}

pub(crate) fn parse_excalidraw_value(val: &serde_json::Value) -> Result<DiagramDocument, String> {
    let parsed = RawExcalidrawFile::deserialize(val)
        .map_err(|e| format!("Invalid Excalidraw JSON: {e}"))?;
    parse_excalidraw_file(parsed)
}

fn parse_excalidraw_file(parsed: RawExcalidrawFile) -> Result<DiagramDocument, String> {

    if let Some(ref k) = parsed.kind {
        if k != "excalidraw" {
            return Err(format!(
                "Expected Excalidraw type \"excalidraw\", found \"{k}\"."
            ));
        }
    }

    let active: Vec<RawElement> = parsed
        .elements
        .into_iter()
        .filter(|el| !el.is_deleted)
        .collect();

    if active.is_empty() {
        return Err("Excalidraw document contains zero active elements.".to_string());
    }

    let texts: Vec<&RawElement> = active.iter().filter(|e| e.kind == "text").collect();
    let linears: Vec<&RawElement> = active
        .iter()
        .filter(|e| e.kind == "arrow" || e.kind == "line")
        .collect();
    let shapes: Vec<&RawElement> = active
        .iter()
        .filter(|e| matches!(e.kind.as_str(), "rectangle" | "diamond" | "ellipse"))
        .collect();

    if shapes.is_empty() {
        return Err("Excalidraw document contains zero geometric shapes.".to_string());
    }

    let mut bound_to_shape: BTreeSet<&str> = BTreeSet::new();
    for lin in &linears {
        if let Some(id) = lin.start_binding.as_ref().and_then(|b| b.element_id.as_deref()) {
            bound_to_shape.insert(id);
        }
        if let Some(id) = lin.end_binding.as_ref().and_then(|b| b.element_id.as_deref()) {
            bound_to_shape.insert(id);
        }
    }

    let mut text_by_container: BTreeMap<&str, Vec<&RawElement>> = BTreeMap::new();
    for txt in &texts {
        if let Some(cid) = txt.container_id.as_deref() {
            text_by_container.entry(cid).or_default().push(txt);
        }
    }

    // 1. Detect tiny start-dot ellipses (no bound text)
    let mut start_dot_ids: BTreeSet<&str> = BTreeSet::new();
    for sh in &shapes {
        if sh.kind == "ellipse"
            && sh.width <= 18.0
            && sh.height <= 18.0
            && !text_by_container.contains_key(sh.id.as_str())
        {
            start_dot_ids.insert(sh.id.as_str());
        }
    }

    // 2. Detect zone containers (rectangles enclosing multiple inner shapes, or dashed/translucent enclosing >= 1)
    let non_tiny_shapes: Vec<&RawElement> = shapes
        .iter()
        .copied()
        .filter(|s| !start_dot_ids.contains(s.id.as_str()))
        .collect();

    let mut zone_ids: BTreeSet<&str> = BTreeSet::new();
    for sh in &non_tiny_shapes {
        if sh.kind != "rectangle" || bound_to_shape.contains(sh.id.as_str()) {
            continue;
        }
        let enclosed_count = non_tiny_shapes
            .iter()
            .filter(|other| {
                other.id != sh.id
                    && other.area() < sh.area()
                    && sh.contains_point(other.center().0, other.center().1)
            })
            .count();
        let is_dashed_frame = sh.stroke_style.as_deref() == Some("dashed")
            || sh.opacity.is_some_and(|op| op < 100);
        if enclosed_count >= 2 || (enclosed_count >= 1 && is_dashed_frame) {
            zone_ids.insert(sh.id.as_str());
        }
    }

    // 3. Detect edge pill label boxes (small unbound rectangles sitting on arrows)
    let arrow_polylines: Vec<(&str, Vec<[f64; 2]>)> = linears
        .iter()
        .map(|l| (l.id.as_str(), linear_abs_points(l)))
        .collect();

    let mut pill_ids: BTreeSet<&str> = BTreeSet::new();
    let mut pill_label_for_arrow: BTreeMap<&str, String> = BTreeMap::new();
    let mut consumed_texts: BTreeSet<&str> = BTreeSet::new();

    for sh in &non_tiny_shapes {
        if sh.kind != "rectangle"
            || zone_ids.contains(sh.id.as_str())
            || bound_to_shape.contains(sh.id.as_str())
        {
            continue;
        }
        let has_bound_txt = text_by_container.contains_key(sh.id.as_str());
        let is_small_pill = sh.height <= 48.0 && sh.width <= 260.0;
        let is_named_pill = sh.id.contains("-pill-");
        if !(has_bound_txt && (is_small_pill || is_named_pill)) {
            continue;
        }
        let (cx, cy) = sh.center();
        let mut best_arrow: Option<(&str, f64)> = None;
        for (aid, pts) in &arrow_polylines {
            let d = dist_point_to_polyline(cx, cy, pts);
            let threshold = (sh.width.max(sh.height) * 0.5) + 18.0;
            if d <= threshold && best_arrow.is_none_or(|(_, bd)| d < bd) {
                best_arrow = Some((aid, d));
            }
        }
        if let Some((aid, _)) = best_arrow {
            pill_ids.insert(sh.id.as_str());
            if let Some(txts) = text_by_container.get(sh.id.as_str()) {
                let joined: String = txts
                    .iter()
                    .filter_map(|t| t.text.as_deref())
                    .collect::<Vec<_>>()
                    .join(" ");
                let clean = joined.split_whitespace().collect::<Vec<_>>().join(" ");
                if !clean.is_empty() {
                    pill_label_for_arrow.entry(aid).or_insert(clean);
                }
                for t in txts {
                    consumed_texts.insert(t.id.as_str());
                }
            }
        }
    }

    // 4. Collect kept node shapes
    let kept_shapes: Vec<&RawElement> = non_tiny_shapes
        .iter()
        .copied()
        .filter(|s| !zone_ids.contains(s.id.as_str()) && !pill_ids.contains(s.id.as_str()))
        .collect();

    if kept_shapes.is_empty() {
        return Err("Excalidraw document contains zero node shapes.".to_string());
    }

    // 5. Resolve zone labels
    let mut zones: Vec<(&RawElement, String)> = Vec::new();
    for sh in &non_tiny_shapes {
        if !zone_ids.contains(sh.id.as_str()) {
            continue;
        }
        let mut label = String::new();
        if let Some(txts) = text_by_container.get(sh.id.as_str()) {
            label = txts
                .iter()
                .filter_map(|t| t.text.as_deref())
                .collect::<Vec<_>>()
                .join(" ")
                .trim()
                .to_string();
            for t in txts {
                consumed_texts.insert(t.id.as_str());
            }
        }
        if label.is_empty() {
            // Look for unbound text inside top portion of zone and outside any kept node shape
            let candidate = texts.iter().copied().find(|t| {
                if consumed_texts.contains(t.id.as_str()) || t.container_id.is_some() {
                    return false;
                }
                let (tcx, tcy) = t.center();
                sh.contains_point(tcx, tcy)
                    && tcy <= sh.y + 44.0
                    && !kept_shapes.iter().any(|ks| ks.contains_point(tcx, tcy))
            });
            if let Some(txt) = candidate {
                label = txt.text.as_deref().unwrap_or("").trim().to_string();
                consumed_texts.insert(txt.id.as_str());
            }
        }
        if label.is_empty() {
            label = sh.id.clone();
        }
        zones.push((sh, label));
    }
    // Sort zones outer-to-inner (largest area first)
    zones.sort_by(|a, b| b.0.area().total_cmp(&a.0.area()));

    // 6. Build EditorialNodes
    let mut node_map: BTreeMap<&str, usize> = BTreeMap::new();
    let mut nodes: Vec<EditorialNode> = Vec::with_capacity(kept_shapes.len());
    let mut node_boxes: Vec<&RawElement> = Vec::with_capacity(kept_shapes.len());

    for sh in &kept_shapes {
        let mut raw_text = String::new();
        if let Some(txts) = text_by_container.get(sh.id.as_str()) {
            raw_text = txts
                .iter()
                .filter_map(|t| t.text.as_deref())
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_string();
            for t in txts {
                consumed_texts.insert(t.id.as_str());
            }
        }
        if raw_text.is_empty() {
            let inside: Vec<&RawElement> = texts
                .iter()
                .copied()
                .filter(|t| {
                    !consumed_texts.contains(t.id.as_str())
                        && t.container_id.is_none()
                        && sh.contains_point(t.center().0, t.center().1)
                })
                .collect();
            if !inside.is_empty() {
                raw_text = inside
                    .iter()
                    .filter_map(|t| t.text.as_deref())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .trim()
                    .to_string();
                for t in inside {
                    consumed_texts.insert(t.id.as_str());
                }
            }
        }

        let (lbl, sublabel, sublabel_lines) = split_label_and_sublabel(&raw_text);
        let label = if lbl.is_empty() { sh.id.clone() } else { lbl };

        let shape = match sh.kind.as_str() {
            "diamond" => Some(EditorialNodeShape::Diamond),
            "ellipse" => Some(EditorialNodeShape::Circle),
            _ => Some(EditorialNodeShape::Box),
        };
        let dashed = (sh.stroke_style.as_deref() == Some("dashed")).then_some(true);
        let dotted = (sh.stroke_style.as_deref() == Some("dotted")).then_some(true);

        let (cx, cy) = sh.center();
        let node_zones: Vec<String> = zones
            .iter()
            .filter(|(zrect, _)| zrect.contains_point(cx, cy))
            .map(|(_, zlbl)| zlbl.clone())
            .collect();
        let zone = (!node_zones.is_empty()).then(|| node_zones.join(" / "));

        let idx = nodes.len();
        node_map.insert(sh.id.as_str(), idx);
        node_boxes.push(sh);
        nodes.push(EditorialNode {
            id: sh.id.clone(),
            label,
            sublabel,
            sublabel_lines,
            shape,
            dashed,
            dotted,
            zone,
            ..Default::default()
        });
    }

    // 7. Build EditorialEdges + detect start-dot arrows
    let mut edges: Vec<EditorialEdge> = Vec::new();
    let mut sum_dx = 0.0_f64;
    let mut sum_dy = 0.0_f64;

    let find_nearest_node = |px: f64, py: f64| -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (ni, nbox) in node_boxes.iter().enumerate() {
            let d = nbox.dist_to_box(px, py);
            if d <= 60.0 && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((ni, d));
            }
        }
        best.map(|(ni, _)| ni)
    };

    for lin in &linears {
        let pts = linear_abs_points(lin);
        let p_start = pts[0];
        let p_end = pts[pts.len() - 1];

        let start_eid = lin.start_binding.as_ref().and_then(|b| b.element_id.as_deref());
        let end_eid = lin.end_binding.as_ref().and_then(|b| b.element_id.as_deref());

        // Check if this arrow connects a tiny start-dot to a node
        let from_is_dot = start_eid.is_some_and(|id| start_dot_ids.contains(id))
            || (start_eid.is_none()
                && shapes.iter().any(|s| {
                    start_dot_ids.contains(s.id.as_str()) && s.dist_to_box(p_start[0], p_start[1]) <= 12.0
                }));
        if from_is_dot {
            if let Some(target_idx) = end_eid
                .and_then(|id| node_map.get(id).copied())
                .or_else(|| find_nearest_node(p_end[0], p_end[1]))
            {
                nodes[target_idx].start = Some(true);
            }
            continue;
        }

        let from_idx = start_eid
            .and_then(|id| node_map.get(id).copied())
            .or_else(|| find_nearest_node(p_start[0], p_start[1]));
        let to_idx = end_eid
            .and_then(|id| node_map.get(id).copied())
            .or_else(|| find_nearest_node(p_end[0], p_end[1]));

        let (Some(fi), Some(ti)) = (from_idx, to_idx) else {
            continue;
        };

        let mut edge_label: Option<String> = None;
        if let Some(txts) = text_by_container.get(lin.id.as_str()) {
            let joined = txts
                .iter()
                .filter_map(|t| t.text.as_deref())
                .collect::<Vec<_>>()
                .join(" ")
                .trim()
                .to_string();
            if !joined.is_empty() {
                edge_label = Some(joined);
            }
            for t in txts {
                consumed_texts.insert(t.id.as_str());
            }
        }
        if edge_label.is_none() {
            if let Some(pill_lbl) = pill_label_for_arrow.get(lin.id.as_str()) {
                edge_label = Some(pill_lbl.clone());
            }
        }
        if edge_label.is_none() {
            let mid = pts[pts.len() / 2];
            let near_txt = texts.iter().copied().find(|t| {
                !consumed_texts.contains(t.id.as_str())
                    && t.container_id.is_none()
                    && ((t.center().0 - mid[0]).hypot(t.center().1 - mid[1]) <= 36.0)
            });
            if let Some(txt) = near_txt {
                let s = txt.text.as_deref().unwrap_or("").trim().to_string();
                if !s.is_empty() {
                    edge_label = Some(s);
                }
                consumed_texts.insert(txt.id.as_str());
            }
        }

        let (fc, tc) = (node_boxes[fi].center(), node_boxes[ti].center());
        sum_dx += (tc.0 - fc.0).abs();
        sum_dy += (tc.1 - fc.1).abs();

        let dashed = (lin.stroke_style.as_deref() == Some("dashed")).then_some(true);
        let dotted = (lin.stroke_style.as_deref() == Some("dotted")).then_some(true);
        let thick = lin.stroke_width.is_some_and(|w| w >= 2.0).then_some(true);
        let bidirectional =
            (lin.start_arrowhead.is_some() && lin.end_arrowhead.is_some()).then_some(true);

        edges.push(EditorialEdge {
            from: nodes[fi].id.clone(),
            to: nodes[ti].id.clone(),
            label: edge_label,
            dashed,
            dotted,
            thick,
            bidirectional,
            ..Default::default()
        });
    }

    let direction = if sum_dy > sum_dx * 1.15 {
        Direction::TD
    } else {
        Direction::LR
    };

    let mut sec = EditorialSection {
        id: "excalidraw".to_string(),
        title: None,
        subtitle: None,
        direction,
        diagram_kind: None,
        nodes,
        edges,
        legend: Vec::new(),
    };
    sec.legend = infer_section_legend(&sec);

    Ok(DiagramDocument::Section(sec))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editorial::types::EditorialTone;
    use crate::editorial::{render_editorial_excalidraw, render_editorial_svg};

    #[test]
    fn round_trips_editorial_section_through_excalidraw_and_svg() {
        let sec = EditorialSection {
            id: "roundtrip".to_string(),
            title: Some("Pipeline Roundtrip".to_string()),
            subtitle: None,
            direction: Direction::LR,
            diagram_kind: None,
            nodes: vec![
                EditorialNode {
                    id: "ingest".to_string(),
                    label: "Ingest".to_string(),
                    shape: Some(EditorialNodeShape::Box),
                    start: Some(true),
                    zone: Some("Edge".to_string()),
                    ..Default::default()
                },
                EditorialNode {
                    id: "validate".to_string(),
                    label: "Valid?".to_string(),
                    shape: Some(EditorialNodeShape::Diamond),
                    zone: Some("Core / Gate".to_string()),
                    ..Default::default()
                },
                EditorialNode {
                    id: "store".to_string(),
                    label: "Archive".to_string(),
                    shape: Some(EditorialNodeShape::Circle),
                    tone: Some(EditorialTone::Closed),
                    zone: Some("Core / Gate".to_string()),
                    ..Default::default()
                },
            ],
            edges: vec![
                EditorialEdge {
                    from: "ingest".to_string(),
                    to: "validate".to_string(),
                    label: Some("parse".to_string()),
                    ..Default::default()
                },
                EditorialEdge {
                    from: "validate".to_string(),
                    to: "store".to_string(),
                    label: Some("commit".to_string()),
                    dashed: Some(true),
                    ..Default::default()
                },
            ],
            legend: Vec::new(),
        };

        let excalidraw_json =
            render_editorial_excalidraw(std::slice::from_ref(&sec), "rt", None)
                .expect("export excalidraw");
        let parsed_doc = parse_excalidraw(&excalidraw_json).expect("parse excalidraw");
        let DiagramDocument::Section(parsed_sec) = &parsed_doc else {
            panic!("expected Section");
        };

        assert_eq!(parsed_sec.nodes.len(), 3);
        assert_eq!(parsed_sec.edges.len(), 2);

        let ingest = parsed_sec.nodes.iter().find(|n| n.label == "Ingest").unwrap();
        assert_eq!(ingest.start, Some(true));
        assert_eq!(ingest.zone.as_deref(), Some("Edge"));

        let validate = parsed_sec.nodes.iter().find(|n| n.label == "Valid?").unwrap();
        assert_eq!(validate.shape, Some(EditorialNodeShape::Diamond));
        assert_eq!(validate.zone.as_deref(), Some("Core / Gate"));

        let store = parsed_sec.nodes.iter().find(|n| n.label == "Archive").unwrap();
        assert_eq!(store.shape, Some(EditorialNodeShape::Circle));

        assert!(parsed_sec
            .edges
            .iter()
            .any(|e| e.label.as_deref() == Some("parse")));
        assert!(parsed_sec
            .edges
            .iter()
            .any(|e| e.label.as_deref() == Some("commit") && e.dashed == Some(true)));

        let svg = render_editorial_svg(std::slice::from_ref(parsed_sec), "rt-out", None)
            .expect("render svg");
        assert!(svg.svg.contains("<svg"));
        assert!(svg.svg.contains("Ingest"));
        assert!(svg.svg.contains("Archive"));
    }

    #[test]
    fn parses_handcrafted_excalidraw_with_geometric_fallback() {
        let json = r#"{
            "type": "excalidraw",
            "version": 2,
            "elements": [
                { "id": "z1", "type": "rectangle", "x": 10, "y": 10, "width": 460, "height": 200, "strokeStyle": "dashed", "opacity": 70 },
                { "id": "zt", "type": "text", "x": 22, "y": 18, "width": 80, "height": 18, "text": "Backend", "containerId": null },
                { "id": "n1", "type": "rectangle", "x": 30, "y": 60, "width": 120, "height": 60 },
                { "id": "t1", "type": "text", "x": 45, "y": 80, "width": 90, "height": 20, "text": "Worker", "containerId": null },
                { "id": "n2", "type": "diamond", "x": 280, "y": 60, "width": 120, "height": 80 },
                { "id": "t2", "type": "text", "x": 305, "y": 90, "width": 70, "height": 20, "text": "Retry?", "containerId": "n2" },
                { "id": "a1", "type": "arrow", "x": 152, "y": 90, "width": 124, "height": 0, "points": [[0, 0], [124, 0]], "strokeStyle": "dotted", "endArrowhead": "arrow" },
                { "id": "del", "type": "rectangle", "x": 0, "y": 0, "width": 50, "height": 50, "isDeleted": true }
            ]
        }"#;

        let doc = parse_excalidraw(json).expect("parse handcrafted");
        let DiagramDocument::Section(sec) = &doc else {
            panic!("expected Section");
        };
        assert_eq!(sec.nodes.len(), 2);
        assert_eq!(sec.edges.len(), 1);
        assert_eq!(sec.nodes[0].label, "Worker");
        assert_eq!(sec.nodes[0].zone.as_deref(), Some("Backend"));
        assert_eq!(sec.nodes[1].shape, Some(EditorialNodeShape::Diamond));
        assert_eq!(sec.edges[0].dotted, Some(true));
    }

    #[test]
    fn rejects_invalid_excalidraw() {
        assert!(parse_excalidraw("{}").is_err());
        assert!(parse_excalidraw(r#"{"type":"other","elements":[]}"#).is_err());
    }
}
