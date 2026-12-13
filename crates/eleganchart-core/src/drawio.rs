use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::editorial::geometry::esc_xml;
use crate::excalidraw::{ExcalidrawDoc, ExcalidrawElement, ExcalidrawExtra};

#[derive(Debug, Clone)]
struct BoundLabel {
    text: String,
    font_color: String,
    font_size: f64,
    align: String,
    vertical_align: String,
}

fn fmt_coord(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let rounded = (v * 100.0).round() / 100.0;
    if (rounded - rounded.round()).abs() < 1e-6 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn sanitize_color(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains("var(--") {
        return fallback.to_string();
    }
    if trimmed.eq_ignore_ascii_case("transparent") || trimmed.eq_ignore_ascii_case("none") {
        return "none".to_string();
    }
    trimmed.to_string()
}

fn esc_drawio_html_label(raw: &str) -> String {
    esc_xml(raw).replace('\r', "").replace('\n', "&lt;br&gt;")
}

fn map_align(raw: &str, default: &str) -> String {
    match raw.trim() {
        "left" => "left".to_string(),
        "right" => "right".to_string(),
        "center" => "center".to_string(),
        _ => default.to_string(),
    }
}

fn map_vertical_align(raw: &str, default: &str) -> String {
    match raw.trim() {
        "top" => "top".to_string(),
        "bottom" => "bottom".to_string(),
        "middle" => "middle".to_string(),
        _ => default.to_string(),
    }
}

fn map_arrowhead(raw: Option<&str>) -> &'static str {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("none") => "none",
        Some("dot") | Some("circle") | Some("circle_outline") => "oval",
        Some("diamond") | Some("diamond_outline") => "diamond",
        Some("bar") => "dash",
        _ => "classic",
    }
}

fn push_stroke_style(style: &mut String, elem: &ExcalidrawElement) {
    let stroke = sanitize_color(&elem.stroke_color, "#475569");
    let sw = if elem.stroke_width.is_finite() && elem.stroke_width > 0.0 {
        elem.stroke_width
    } else {
        1.5
    };
    let _ = write!(style, "strokeColor={stroke};strokeWidth={};", fmt_coord(sw));
    match elem.stroke_style.trim().to_ascii_lowercase().as_str() {
        "dashed" => style.push_str("dashed=1;dashPattern=8 8;"),
        "dotted" => style.push_str("dashed=1;dashPattern=1 3;"),
        _ => {}
    }
    if elem.opacity < 100 {
        let _ = write!(style, "opacity={};", elem.opacity);
    }
}

fn push_font_style(style: &mut String, label: &BoundLabel) {
    let fs = if label.font_size.is_finite() && label.font_size > 0.0 {
        label.font_size
    } else {
        12.0
    };
    let _ = write!(
        style,
        "fontColor={};fontSize={};align={};verticalAlign={};",
        label.font_color,
        fmt_coord(fs),
        label.align,
        label.vertical_align
    );
}

fn build_cell_id_map(elements: &[&ExcalidrawElement]) -> BTreeMap<String, String> {
    let mut used: BTreeSet<String> = ["0".to_string(), "1".to_string()].into_iter().collect();
    let mut map = BTreeMap::new();
    for (idx, el) in elements.iter().enumerate() {
        let base = if el.id.trim().is_empty() || el.id == "0" || el.id == "1" {
            format!("el_{idx}_{}", el.id)
        } else {
            el.id.clone()
        };
        let mut candidate = base.clone();
        let mut n = 1usize;
        while used.contains(&candidate) {
            candidate = format!("{base}_{n}");
            n += 1;
        }
        used.insert(candidate.clone());
        map.insert(el.id.clone(), candidate);
    }
    map
}

/// Convert an Excalidraw v2 JSON string into Draw.io (`.drawio`) XML.
pub fn render_drawio_from_excalidraw_json(
    excalidraw_json: &str,
    title: &str,
) -> Result<String, String> {
    let doc = ExcalidrawDoc::from_json(excalidraw_json)?;
    render_drawio_from_doc(&doc, title)
}

/// Convert an in-memory `ExcalidrawDoc` directly into Draw.io (`.drawio`) XML.
pub fn render_drawio_from_doc(
    excalidraw: &ExcalidrawDoc,
    title: &str,
) -> Result<String, String> {
    let active: Vec<&ExcalidrawElement> = excalidraw
        .elements()
        .iter()
        .filter(|el| !el.is_deleted)
        .collect();

    let active_containers: BTreeSet<&str> = active
        .iter()
        .filter(|el| el.kind != "text")
        .map(|el| el.id.as_str())
        .collect();

    // Group bound text labels by their containerId so shapes/edges carry inner labels directly.
    let mut bound_labels: BTreeMap<&str, BoundLabel> = BTreeMap::new();
    let mut bound_text_ids: BTreeSet<&str> = BTreeSet::new();

    for el in &active {
        let ExcalidrawExtra::Text(ref t) = el.extra else {
            continue;
        };
        let Some(cid) = t.container_id.as_deref() else {
            continue;
        };
        if !active_containers.contains(cid) {
            continue;
        }
        bound_text_ids.insert(el.id.as_str());
        let raw_text = if !t.text.is_empty() {
            t.text.as_str()
        } else {
            t.original_text.as_str()
        };
        let text = raw_text.trim_end_matches('\n');
        let font_color = sanitize_color(&el.stroke_color, "#0f172a");
        let font_size = if t.font_size > 0.0 { t.font_size } else { 12.0 };
        let align = map_align(&t.text_align, "center");
        let vertical_align = map_vertical_align(&t.vertical_align, "middle");

        bound_labels
            .entry(cid)
            .and_modify(|existing| {
                if !text.is_empty() {
                    if !existing.text.is_empty() {
                        existing.text.push('\n');
                    }
                    existing.text.push_str(text);
                }
            })
            .or_insert(BoundLabel {
                text: text.to_string(),
                font_color,
                font_size,
                align,
                vertical_align,
            });
    }

    let emitted: Vec<&ExcalidrawElement> = active
        .iter()
        .copied()
        .filter(|el| !bound_text_ids.contains(el.id.as_str()))
        .collect();

    let id_map = build_cell_id_map(&emitted);
    let vertex_ids: BTreeSet<&str> = emitted
        .iter()
        .filter(|el| matches!(el.kind.as_str(), "rectangle" | "diamond" | "ellipse" | "text"))
        .map(|el| el.id.as_str())
        .collect();

    let bg_color = match sanitize_color(excalidraw.background(), "#ffffff").as_str() {
        "none" => "#ffffff".to_string(),
        other => other.to_string(),
    };

    let mut max_x = 800.0_f64;
    let mut max_y = 600.0_f64;
    for el in &emitted {
        if el.x.is_finite() && el.width.is_finite() {
            max_x = max_x.max(el.x + el.width + 40.0);
        }
        if el.y.is_finite() && el.height.is_finite() {
            max_y = max_y.max(el.y + el.height + 40.0);
        }
    }

    let diagram_name = if title.trim().is_empty() {
        "Eleganchart Diagram"
    } else {
        title.trim()
    };

    let mut out = String::with_capacity(emitted.len() * 256 + 512);
    let _ = writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
    let _ = writeln!(out, "<mxfile host=\"eleganchart\">");
    let _ = writeln!(
        out,
        "  <diagram id=\"eleganchart\" name=\"{}\">",
        esc_xml(diagram_name)
    );
    let _ = writeln!(
        out,
        "    <mxGraphModel dx=\"1000\" dy=\"1000\" grid=\"1\" gridSize=\"10\" guides=\"1\" tooltips=\"1\" connect=\"1\" arrows=\"1\" fold=\"1\" page=\"1\" pageScale=\"1\" pageWidth=\"{}\" pageHeight=\"{}\" background=\"{}\" math=\"0\" shadow=\"0\">",
        fmt_coord(max_x),
        fmt_coord(max_y),
        esc_xml(&bg_color)
    );
    let _ = writeln!(out, "      <root>");
    let _ = writeln!(out, "        <mxCell id=\"0\"/>");
    let _ = writeln!(out, "        <mxCell id=\"1\" parent=\"0\"/>");

    for el in &emitted {
        let cell_id = &id_map[&el.id];
        match el.kind.as_str() {
            "rectangle" | "diamond" | "ellipse" => {
                let mut style = match el.kind.as_str() {
                    "rectangle" => {
                        let rounded = if el.roundness.is_some() { 1 } else { 0 };
                        format!("rounded={rounded};whiteSpace=wrap;html=1;")
                    }
                    "diamond" => "rhombus;whiteSpace=wrap;html=1;".to_string(),
                    _ => "ellipse;whiteSpace=wrap;html=1;".to_string(),
                };
                let fill = sanitize_color(&el.background_color, "none");
                let _ = write!(style, "fillColor={fill};");
                push_stroke_style(&mut style, el);

                let value_attr = if let Some(lbl) = bound_labels.get(el.id.as_str()) {
                    push_font_style(&mut style, lbl);
                    esc_drawio_html_label(&lbl.text)
                } else {
                    String::new()
                };

                let _ = writeln!(
                    out,
                    "        <mxCell id=\"{}\" value=\"{}\" style=\"{}\" vertex=\"1\" parent=\"1\">",
                    esc_xml(cell_id),
                    value_attr,
                    esc_xml(&style)
                );
                let _ = writeln!(
                    out,
                    "          <mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>",
                    fmt_coord(el.x),
                    fmt_coord(el.y),
                    fmt_coord(el.width.max(1.0)),
                    fmt_coord(el.height.max(1.0))
                );
                let _ = writeln!(out, "        </mxCell>");
            }
            "text" => {
                let ExcalidrawExtra::Text(ref t) = el.extra else {
                    continue;
                };
                let text = if !t.text.is_empty() {
                    t.text.as_str()
                } else {
                    t.original_text.as_str()
                };
                let lbl = BoundLabel {
                    text: text.to_string(),
                    font_color: sanitize_color(&el.stroke_color, "#0f172a"),
                    font_size: if t.font_size > 0.0 { t.font_size } else { 12.0 },
                    align: map_align(&t.text_align, "left"),
                    vertical_align: map_vertical_align(&t.vertical_align, "top"),
                };
                let mut style = "text;html=1;strokeColor=none;fillColor=none;whiteSpace=wrap;".to_string();
                push_font_style(&mut style, &lbl);
                if el.opacity < 100 {
                    let _ = write!(style, "opacity={};", el.opacity);
                }
                let _ = writeln!(
                    out,
                    "        <mxCell id=\"{}\" value=\"{}\" style=\"{}\" vertex=\"1\" parent=\"1\">",
                    esc_xml(cell_id),
                    esc_drawio_html_label(&lbl.text),
                    esc_xml(&style)
                );
                let _ = writeln!(
                    out,
                    "          <mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>",
                    fmt_coord(el.x),
                    fmt_coord(el.y),
                    fmt_coord(el.width.max(1.0)),
                    fmt_coord(el.height.max(1.0))
                );
                let _ = writeln!(out, "        </mxCell>");
            }
            "arrow" | "line" => {
                let ExcalidrawExtra::Linear(ref l) = el.extra else {
                    continue;
                };
                let edge_style = if l.elbowed == Some(true) {
                    "orthogonalEdgeStyle"
                } else {
                    "none"
                };
                let rounded = if el.roundness.is_some() { 1 } else { 0 };
                let start_arrow = map_arrowhead(l.start_arrowhead.as_deref());
                let end_arrow = map_arrowhead(l.end_arrowhead.as_deref());

                let mut style = format!(
                    "edgeStyle={edge_style};rounded={rounded};orthogonalLoop=1;jettySize=auto;html=1;"
                );
                push_stroke_style(&mut style, el);
                let _ = write!(style, "startArrow={start_arrow};endArrow={end_arrow};");
                if start_arrow != "none" {
                    style.push_str("startFill=1;");
                }
                if end_arrow != "none" {
                    style.push_str("endFill=1;");
                }

                let value_attr = if let Some(lbl) = bound_labels.get(el.id.as_str()) {
                    push_font_style(&mut style, lbl);
                    let _ = write!(style, "labelBackgroundColor={bg_color};");
                    esc_drawio_html_label(&lbl.text)
                } else {
                    String::new()
                };

                let source_attr = l
                    .start_binding
                    .as_ref()
                    .filter(|b| vertex_ids.contains(b.element_id.as_str()))
                    .and_then(|b| id_map.get(&b.element_id))
                    .map(|id| format!(" source=\"{}\"", esc_xml(id)))
                    .unwrap_or_default();
                let target_attr = l
                    .end_binding
                    .as_ref()
                    .filter(|b| vertex_ids.contains(b.element_id.as_str()))
                    .and_then(|b| id_map.get(&b.element_id))
                    .map(|id| format!(" target=\"{}\"", esc_xml(id)))
                    .unwrap_or_default();

                let _ = writeln!(
                    out,
                    "        <mxCell id=\"{}\" value=\"{}\" style=\"{}\" edge=\"1\" parent=\"1\"{source_attr}{target_attr}>",
                    esc_xml(cell_id),
                    value_attr,
                    esc_xml(&style)
                );

                let abs_points: Vec<[f64; 2]> = if !l.points.is_empty() {
                    l.points.iter().map(|&[dx, dy]| [el.x + dx, el.y + dy]).collect()
                } else {
                    vec![[el.x, el.y], [el.x + el.width, el.y + el.height]]
                };

                let has_source = !source_attr.is_empty();
                let has_target = !target_attr.is_empty();
                let has_inner_points = abs_points.len() > 2;

                if !has_source || !has_target || has_inner_points {
                    let _ = writeln!(
                        out,
                        "          <mxGeometry relative=\"1\" as=\"geometry\">"
                    );
                    if !has_source {
                        if let Some(&[sx, sy]) = abs_points.first() {
                            let _ = writeln!(
                                out,
                                "            <mxPoint x=\"{}\" y=\"{}\" as=\"sourcePoint\"/>",
                                fmt_coord(sx),
                                fmt_coord(sy)
                            );
                        }
                    }
                    if !has_target {
                        if let Some(&[tx, ty]) = abs_points.last() {
                            let _ = writeln!(
                                out,
                                "            <mxPoint x=\"{}\" y=\"{}\" as=\"targetPoint\"/>",
                                fmt_coord(tx),
                                fmt_coord(ty)
                            );
                        }
                    }
                    if has_inner_points {
                        let _ = writeln!(out, "            <Array as=\"points\">");
                        for &[px, py] in &abs_points[1..abs_points.len() - 1] {
                            let _ = writeln!(
                                out,
                                "              <mxPoint x=\"{}\" y=\"{}\"/>",
                                fmt_coord(px),
                                fmt_coord(py)
                            );
                        }
                        let _ = writeln!(out, "            </Array>");
                    }
                    let _ = writeln!(out, "          </mxGeometry>");
                } else {
                    let _ = writeln!(
                        out,
                        "          <mxGeometry relative=\"1\" as=\"geometry\"/>"
                    );
                }

                let _ = writeln!(out, "        </mxCell>");
            }
            _ => {}
        }
    }

    let _ = writeln!(out, "      </root>");
    let _ = writeln!(out, "    </mxGraphModel>");
    let _ = writeln!(out, "  </diagram>");
    let _ = writeln!(out, "</mxfile>");

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::excalidraw::ExcalidrawDoc;

    #[test]
    fn drawio_preserves_background_bound_labels_shapes_and_arrows() {
        let mut doc = ExcalidrawDoc::new(42, "#0f172a");
        doc.rect("n1", 20.0, 40.0, 140.0, 56.0, "#60a5fa", "#172542")
            .stroke_style("dashed")
            .bind_text("t1");
        doc.text(
            "t1",
            28.0,
            52.0,
            124.0,
            32.0,
            "Gateway\nIngress",
            13.0,
            2,
            "center",
            "middle",
            "#f1f5f9",
            Some("n1"),
        );
        doc.diamond("n2", 240.0, 32.0, 110.0, 72.0, "#fbbf24", "#2d1f0d")
            .roundness(None)
            .bind_text("t2");
        doc.text(
            "t2",
            252.0,
            54.0,
            86.0,
            28.0,
            "Valid?",
            12.0,
            2,
            "center",
            "middle",
            "#fde68a",
            Some("n2"),
        );
        doc.ellipse("n3", 420.0, 40.0, 96.0, 56.0, "#34d399", "#0d2b22")
            .stroke_style("dotted");
        doc.text(
            "note",
            20.0,
            130.0,
            200.0,
            20.0,
            "Standalone note",
            11.0,
            2,
            "left",
            "top",
            "#94a3b8",
            None,
        );
        doc.arrow(
            "e1",
            160.0,
            68.0,
            vec![[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [80.0, 0.0]],
            "#94a3b8",
            2.0,
            "solid",
        )
        .start_binding(Some("n1".into()), 4.0)
        .end_binding(Some("n2".into()), 4.0)
        .bind_text("et1");
        doc.text(
            "et1",
            180.0,
            50.0,
            40.0,
            16.0,
            "check",
            10.0,
            3,
            "center",
            "middle",
            "#e2e8f0",
            Some("e1"),
        );

        let ex_json = doc.to_json().unwrap();
        let xml = render_drawio_from_excalidraw_json(&ex_json, "Auth & Flow <v1>").unwrap();

        assert!(xml.contains("<mxfile host=\"eleganchart\">"));
        assert!(xml.contains("<diagram id=\"eleganchart\" name=\"Auth &amp; Flow &lt;v1&gt;\">"));
        assert!(xml.contains("background=\"#0f172a\""));
        assert!(xml.contains("<mxCell id=\"0\"/>"));
        assert!(xml.contains("<mxCell id=\"1\" parent=\"0\"/>"));
        // Bound labels merged into parent cells and skipped as standalone cells
        assert!(xml.contains("id=\"n1\" value=\"Gateway&lt;br&gt;Ingress\""));
        assert!(!xml.contains("id=\"t1\""));
        assert!(!xml.contains("id=\"t2\""));
        assert!(!xml.contains("id=\"et1\""));
        // Shape styles
        assert!(xml.contains("rounded=1;whiteSpace=wrap;html=1;fillColor=#172542;strokeColor=#60a5fa;"));
        assert!(xml.contains("dashed=1;dashPattern=8 8;"));
        assert!(xml.contains("rhombus;whiteSpace=wrap;html=1;"));
        assert!(xml.contains("ellipse;whiteSpace=wrap;html=1;"));
        assert!(xml.contains("dashed=1;dashPattern=1 3;"));
        // Standalone text
        assert!(xml.contains("id=\"note\" value=\"Standalone note\" style=\"text;html=1;strokeColor=none;fillColor=none;"));
        // Arrow with orthogonal style, classic arrowhead, binding, edge label, and inner points
        assert!(xml.contains("id=\"e1\" value=\"check\""));
        assert!(xml.contains("source=\"n1\" target=\"n2\""));
        assert!(xml.contains("edgeStyle=orthogonalEdgeStyle;"));
        assert!(xml.contains("startArrow=none;endArrow=classic;"));
        assert!(xml.contains("<Array as=\"points\">"));
        assert!(xml.contains("<mxPoint x=\"200\" y=\"68\"/>"));
        assert!(xml.contains("</mxfile>"));
        assert!(!xml.contains("var(--"));
    }

    #[test]
    fn drawio_handles_unbound_line_and_rejects_bad_json() {
        let mut doc = ExcalidrawDoc::new(7, "#f8fafc");
        doc.rect("0", 12.0, 12.0, 80.0, 40.0, "#475569", "#ffffff")
            .roundness(None);
        doc.line("1", 12.0, 72.0, 124.0, 72.0, "#64748b", 1.0, "solid");
        let xml = render_drawio_from_excalidraw_json(&doc.to_json().unwrap(), "").unwrap();

        assert!(xml.contains("rounded=0;whiteSpace=wrap;html=1;"));
        assert!(xml.contains("startArrow=none;endArrow=none;"));
        assert!(xml.contains("<mxPoint x=\"12\" y=\"72\" as=\"sourcePoint\"/>"));
        assert!(xml.contains("<mxPoint x=\"124\" y=\"72\" as=\"targetPoint\"/>"));
        assert!(!xml.contains("var(--"));

        assert!(render_drawio_from_excalidraw_json("{not json", "bad").is_err());
    }
}
