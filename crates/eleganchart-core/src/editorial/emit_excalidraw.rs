use std::collections::BTreeMap;

use crate::excalidraw::{
    resolve_hex_palette, ExcalidrawBoundRef, ExcalidrawDoc, HexPalette,
};
use crate::profiles::{EdgeStyle, ThemeMode};

use super::emit_svg::FinalizedSection;
use super::geometry::round4;
use super::types::{
    Direction, EdgeKind, EditorialNode, EditorialNodeShape, EditorialTone,
};

fn node_colors<'a>(pal: &'a HexPalette, node: &EditorialNode) -> (&'a str, &'a str, &'a str) {
    let t = pal.resolve_tone_or_phase(node.tone, node.phase_color);
    (&t.fill, &t.stroke, &t.text)
}

pub fn emit_sections_excalidraw(sections: &[FinalizedSection<'_>]) -> String {
    emit_sections_excalidraw_doc(sections)
        .to_json()
        .expect("valid Excalidraw JSON serialization")
}

pub(crate) fn emit_sections_excalidraw_doc(sections: &[FinalizedSection<'_>]) -> ExcalidrawDoc {
    let pal = match sections.first() {
        Some(f) => resolve_hex_palette(f.theme, f.profile),
        None => resolve_hex_palette(ThemeMode::Light, None),
    };
    let mut doc = ExcalidrawDoc::new(0x454c_4547_414e_4348, pal.paper.clone());
    let mut y_offset = 0.0_f64;

    for (sec_idx, fin) in sections.iter().enumerate() {
        let prefix = format!("sec{sec_idx}");
        if sec_idx > 0 {
            y_offset += 24.0;
        }
        if fin.is_empty {
            y_offset += fin.svg_h;
            continue;
        }

        // 1. Zone & stage frames + top-left title labels
        for (zi, z) in fin.zone_frames.iter().enumerate() {
            let z_id = format!("{prefix}-zone-{zi}");
            let z_stroke_w = if z.depth == 0 { 1.25 } else { 1.0 };
            doc.rect(
                z_id,
                z.rect.x,
                z.rect.y + y_offset,
                z.rect.w,
                z.rect.h,
                &pal.zone_stroke,
                &pal.zone_fill,
            )
            .stroke_width(z_stroke_w)
            .stroke_style("dashed")
            .opacity(70);
            if !z.title.is_empty() {
                let text_id = format!("{prefix}-zone-lbl-{zi}");
                let lbl_w = ((z.title.len() as f64) * 7.5).max(60.0).min(z.rect.w - 20.0);
                doc.text(
                    text_id,
                    z.rect.x + 12.0,
                    z.rect.y + y_offset + 8.0,
                    lbl_w,
                    16.0,
                    z.title.clone(),
                    11.0,
                    3,
                    "left",
                    "top",
                    &pal.muted,
                    None,
                );
            }
        }

        // Pre-compute node element IDs and collect bound arrows per node
        let mut node_elem_id: BTreeMap<&str, String> = BTreeMap::new();
        let mut node_rank: BTreeMap<&str, usize> = BTreeMap::new();
        let mut node_bound: BTreeMap<&str, Vec<ExcalidrawBoundRef>> = BTreeMap::new();

        for (ni, n) in fin.all_nodes.iter().enumerate() {
            let eid = format!("{prefix}-node-{ni}");
            node_elem_id.insert(n.raw.id.as_str(), eid);
            node_rank.insert(n.raw.id.as_str(), n.rank);
            node_bound.insert(
                n.raw.id.as_str(),
                vec![ExcalidrawBoundRef {
                    id: format!("{prefix}-node-txt-{ni}"),
                    kind: "text".to_string(),
                }],
            );
        }

        let mut arrow_ids: Vec<String> = Vec::with_capacity(fin.routes.len());
        for (ri, r) in fin.routes.iter().enumerate() {
            let aid = format!("{prefix}-edge-{ri}");
            if node_elem_id.contains_key(r.ce.u_id.as_str()) {
                node_bound
                    .entry(r.ce.u_id.as_str())
                    .or_default()
                    .push(ExcalidrawBoundRef {
                        id: aid.clone(),
                        kind: "arrow".to_string(),
                    });
            }
            if r.ce.u_id != r.ce.v_id && node_elem_id.contains_key(r.ce.v_id.as_str()) {
                node_bound
                    .entry(r.ce.v_id.as_str())
                    .or_default()
                    .push(ExcalidrawBoundRef {
                        id: aid.clone(),
                        kind: "arrow".to_string(),
                    });
            }
            arrow_ids.push(aid);
        }

        // 2. Nodes + bound centered text
        for (ni, n) in fin.all_nodes.iter().enumerate() {
            let nid = n.raw.id.as_str();
            let eid = node_elem_id[nid].clone();
            let tid = format!("{prefix}-node-txt-{ni}");
            let (bg, stroke, fg) = node_colors(&pal, &n.raw);
            let shape = n.raw.shape.unwrap_or_default();
            let is_plain = shape == EditorialNodeShape::Plain;
            let (node_stroke, node_bg) = if is_plain {
                ("transparent", "transparent")
            } else {
                (stroke, bg)
            };
            let stroke_style = if n.raw.dotted == Some(true) {
                "dotted"
            } else if n.raw.dashed == Some(true) || shape == EditorialNodeShape::External {
                "dashed"
            } else {
                "solid"
            };
            let tone = n.raw.tone.unwrap_or(EditorialTone::Default);
            let stroke_w = if is_plain {
                0.0
            } else if matches!(
                tone,
                EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link
            ) {
                2.0
            } else {
                1.4
            };
            let bound = node_bound.remove(nid).unwrap_or_default();
            let ny = n.y + y_offset;
            let el = match shape {
                EditorialNodeShape::Diamond => doc.diamond(eid.clone(), n.x, ny, n.w, n.h, node_stroke, node_bg),
                EditorialNodeShape::Circle => doc.ellipse(eid.clone(), n.x, ny, n.w, n.h, node_stroke, node_bg),
                _ => doc.rect(eid.clone(), n.x, ny, n.w, n.h, node_stroke, node_bg),
            };
            el.stroke_width(stroke_w)
                .stroke_style(stroke_style)
                .bound(bound);

            let mut lines: Vec<String> = n.title_lines.clone();
            for sub in &n.sub_lines {
                if !sub.is_empty() {
                    lines.push(sub.clone());
                }
            }
            let body_text = lines.join("\n");
            let text_h = (lines.len() as f64) * 16.5;
            let text_w = (n.w - 16.0).max(24.0);
            doc.text(
                tid,
                n.x + (n.w - text_w) / 2.0,
                ny + (n.h - text_h) / 2.0,
                text_w,
                text_h,
                body_text,
                13.0,
                2,
                "center",
                "middle",
                fg,
                Some(&eid),
            );

            // Start indicator dot + arrow
            if n.raw.start == Some(true) {
                let pt = fin.start_pc.get(ni).copied().flatten();
                let (dot_cx, dot_cy, ax2, ay2) = if fin.dir == Direction::LR {
                    let sy = pt.map(|p| p.y + fin.shift_y).unwrap_or(n.cy);
                    let tx = pt.map(|p| p.x + fin.shift_x).unwrap_or(n.x);
                    (n.x - 28.0, sy, tx - 1.0, sy)
                } else {
                    let sx = pt.map(|p| p.x + fin.shift_x).unwrap_or(n.cx);
                    let ty = pt.map(|p| p.y + fin.shift_y).unwrap_or(n.y);
                    (sx, n.y - 24.0, sx, ty - 1.0)
                };
                let dot_id = format!("{prefix}-start-dot-{ni}");
                let start_aid = format!("{prefix}-start-arr-{ni}");
                doc.ellipse(
                    dot_id,
                    dot_cx - 5.0,
                    dot_cy + y_offset - 5.0,
                    10.0,
                    10.0,
                    &pal.start_fill,
                    &pal.start_fill,
                );
                let (dx, dy) = if fin.dir == Direction::LR {
                    (ax2 - (dot_cx + 6.0), 0.0)
                } else {
                    (0.0, ay2 - (dot_cy + 6.0))
                };
                let (sx0, sy0) = if fin.dir == Direction::LR {
                    (dot_cx + 6.0, dot_cy + y_offset)
                } else {
                    (dot_cx, dot_cy + 6.0 + y_offset)
                };
                doc.arrow(
                    start_aid,
                    sx0,
                    sy0,
                    vec![[0.0, 0.0], [round4(dx), round4(dy)]],
                    &pal.edge,
                    1.5,
                    "solid",
                )
                .end_binding(Some(eid), 1.0);
            }
        }

        // 3. Arrows + collision-free pill label boxes
        for (ri, r) in fin.routes.iter().enumerate() {
            if r.pts.len() < 2 {
                continue;
            }
            let aid = arrow_ids[ri].clone();
            let tone = r.ce.edge.tone.unwrap_or(EditorialTone::Muted);
            let u_rank = node_rank.get(r.ce.u_id.as_str()).copied().unwrap_or(0);
            let v_rank = node_rank.get(r.ce.v_id.as_str()).copied().unwrap_or(0);
            let is_back = v_rank < u_rank && tone == EditorialTone::Muted;
            let stroke = match tone {
                EditorialTone::Focal => &pal.tone_focal.stroke,
                EditorialTone::Link => &pal.tone_link.stroke,
                EditorialTone::Warn => &pal.tone_warn.stroke,
                _ if r.ce.bus_color_idx.is_some() => &pal.bus[r.ce.bus_color_idx.unwrap() % 6],
                _ if is_back => &pal.edge_back,
                _ => &pal.edge,
            };
            let stroke_style = if r.ce.edge.dotted == Some(true) {
                "dotted"
            } else if r.ce.edge.dashed == Some(true) || is_back {
                "dashed"
            } else {
                "solid"
            };
            let stroke_w = if r.ce.edge.thick == Some(true) {
                2.2
            } else if tone == EditorialTone::Focal {
                1.7
            } else {
                1.5
            };

            let p0 = r.pts[0];
            let rel_pts: Vec<[f64; 2]> = r
                .pts
                .iter()
                .map(|p| [round4(p.x - p0.x), round4(p.y - p0.y)])
                .collect();
            let is_curved = fin.edge_style == EdgeStyle::Curved && r.ce.kind != EdgeKind::SelfLoop;
            let roundness = if fin.edge_style == EdgeStyle::Sharp {
                None
            } else {
                Some(2)
            };
            let start_id = node_elem_id.get(r.ce.u_id.as_str()).cloned();
            let end_id = node_elem_id.get(r.ce.v_id.as_str()).cloned();
            let start_head = if r.ce.edge.bidirectional == Some(true) {
                Some("arrow")
            } else {
                None
            };

            doc.arrow(aid, p0.x, p0.y + y_offset, rel_pts, stroke, stroke_w, stroke_style)
                .roundness(roundness)
                .start_binding(start_id, 1.0)
                .end_binding(end_id, 1.0)
                .start_arrowhead(start_head)
                .elbowed(!is_curved);

            if let Some(ref lb) = r.label_box {
                let lbl_text = if let Some(ref pl) = r.ce.pill_lines {
                    pl.join("\n")
                } else if let Some(ref sl) = r.ce.short_label {
                    sl.clone()
                } else {
                    r.ce.label_text.clone().unwrap_or_default()
                };
                if !lbl_text.is_empty() {
                    let pid = format!("{prefix}-pill-{ri}");
                    let ptid = format!("{prefix}-pill-txt-{ri}");
                    doc.rect(
                        pid.clone(),
                        lb.x,
                        lb.y + y_offset,
                        lb.w,
                        lb.h,
                        &pal.pill_border,
                        &pal.pill_bg,
                    )
                    .stroke_width(1.0)
                    .bind_text(ptid.clone());

                    let line_cnt = lbl_text.lines().count().max(1) as f64;
                    let th = line_cnt * 13.5;
                    let tw = (lb.w - 8.0).max(16.0);
                    doc.text(
                        ptid,
                        lb.x + (lb.w - tw) / 2.0,
                        lb.y + y_offset + (lb.h - th) / 2.0,
                        tw,
                        th,
                        lbl_text,
                        10.5,
                        2,
                        "center",
                        "middle",
                        &pal.pill_text,
                        Some(&pid),
                    );
                }
            }
        }

        y_offset += fin.svg_h;
    }

    doc
}
