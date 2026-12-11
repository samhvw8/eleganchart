use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::profiles::{EdgeStyle, ThemeMode, ThemeProfile, ThemeTokens};

use super::emit_svg::FinalizedSection;
use super::geometry::round4;
use super::types::{
    Direction, EdgeKind, EditorialNode, EditorialNodeShape, EditorialPhaseColor, EditorialTone,
};

struct HexPalette {
    paper: String,
    ink: String,
    muted: String,
    edge: String,
    edge_back: String,
    pill_bg: String,
    pill_border: String,
    pill_text: String,
    zone_fill: String,
    zone_stroke: String,
    start_fill: String,
    bus: [String; 6],
    tone_default: (String, String, String),
    tone_muted: (String, String, String),
    tone_focal: (String, String, String),
    tone_warn: (String, String, String),
    tone_link: (String, String, String),
    tone_closed: (String, String, String),
    phases: BTreeMap<EditorialPhaseColor, (String, String, String)>,
}

fn apply_tokens(pal: &mut HexPalette, t: Option<&ThemeTokens>) {
    let Some(t) = t else {
        return;
    };
    if let Some(ref v) = t.paper {
        pal.paper = v.clone();
    }
    if let Some(ref v) = t.ink {
        pal.ink = v.clone();
        pal.start_fill = v.clone();
        pal.tone_default.2 = v.clone();
        pal.tone_muted.2 = v.clone();
    }
    if let Some(ref v) = t.muted {
        pal.muted = v.clone();
    }
    if let Some(ref v) = t.edge {
        pal.edge = v.clone();
    }
    if let Some(ref v) = t.edge_back {
        pal.edge_back = v.clone();
    }
    if let Some(ref v) = t.accent {
        pal.tone_focal.1 = v.clone();
        pal.tone_focal.2 = v.clone();
    }
    if let Some(ref v) = t.accent_tint {
        pal.tone_focal.0 = v.clone();
    }
    if let Some(ref v) = t.link {
        pal.tone_link.1 = v.clone();
        pal.tone_link.2 = v.clone();
    }
    if let Some(ref v) = t.pill_bg {
        pal.pill_bg = v.clone();
    }
    if let Some(ref v) = t.pill_border {
        pal.pill_border = v.clone();
    }
    if let Some(ref v) = t.pill_text {
        pal.pill_text = v.clone();
    }
}

fn resolve_hex_palette(theme: ThemeMode, profile: Option<&ThemeProfile>) -> HexPalette {
    let dark = theme == ThemeMode::Dark;
    let mut phases = BTreeMap::new();
    if dark {
        phases.insert(
            EditorialPhaseColor::Tan,
            ("#27201a".into(), "#d4a373".into(), "#f1f5f9".into()),
        );
        phases.insert(
            EditorialPhaseColor::Blue,
            ("#172542".into(), "#60a5fa".into(), "#f1f5f9".into()),
        );
        phases.insert(
            EditorialPhaseColor::Teal,
            ("#102a27".into(), "#2dd4bf".into(), "#f1f5f9".into()),
        );
        phases.insert(
            EditorialPhaseColor::Purple,
            ("#23193d".into(), "#a78bfa".into(), "#f1f5f9".into()),
        );
        phases.insert(
            EditorialPhaseColor::Yellow,
            ("#2b240c".into(), "#facc15".into(), "#f1f5f9".into()),
        );
        phases.insert(
            EditorialPhaseColor::Orange,
            ("#2f1a0d".into(), "#fb923c".into(), "#f1f5f9".into()),
        );
        phases.insert(
            EditorialPhaseColor::Pink,
            ("#301627".into(), "#f472b6".into(), "#f1f5f9".into()),
        );
    } else {
        phases.insert(
            EditorialPhaseColor::Tan,
            ("#fdfaf5".into(), "#b08968".into(), "#0f172a".into()),
        );
        phases.insert(
            EditorialPhaseColor::Blue,
            ("#f3f8ff".into(), "#3b82f6".into(), "#0f172a".into()),
        );
        phases.insert(
            EditorialPhaseColor::Teal,
            ("#f0fdf9".into(), "#0f766e".into(), "#0f172a".into()),
        );
        phases.insert(
            EditorialPhaseColor::Purple,
            ("#f7f5ff".into(), "#7c3aed".into(), "#0f172a".into()),
        );
        phases.insert(
            EditorialPhaseColor::Yellow,
            ("#fefce8".into(), "#ca8a04".into(), "#0f172a".into()),
        );
        phases.insert(
            EditorialPhaseColor::Orange,
            ("#fff7ed".into(), "#ea580c".into(), "#0f172a".into()),
        );
        phases.insert(
            EditorialPhaseColor::Pink,
            ("#fdf2f8".into(), "#db2777".into(), "#0f172a".into()),
        );
    }

    let mut pal = if dark {
        HexPalette {
            paper: "#0f172a".into(),
            ink: "#f1f5f9".into(),
            muted: "#94a3b8".into(),
            edge: "#94a3b8".into(),
            edge_back: "#7c8ba1".into(),
            pill_bg: "#1e293b".into(),
            pill_border: "#475569".into(),
            pill_text: "#e2e8f0".into(),
            zone_fill: "#162033".into(),
            zone_stroke: "#475569".into(),
            start_fill: "#f8fafc".into(),
            bus: [
                "#60a5fa".into(),
                "#2dd4bf".into(),
                "#a78bfa".into(),
                "#fb923c".into(),
                "#f472b6".into(),
                "#34d399".into(),
            ],
            tone_default: ("#1e293b".into(), "#64748b".into(), "#f1f5f9".into()),
            tone_muted: ("#1e293b".into(), "#64748b".into(), "#f1f5f9".into()),
            tone_focal: ("#351419".into(), "#f87171".into(), "#fecaca".into()),
            tone_warn: ("#2d1f0d".into(), "#fbbf24".into(), "#fde68a".into()),
            tone_link: ("#172554".into(), "#60a5fa".into(), "#bfdbfe".into()),
            tone_closed: ("#0d2b22".into(), "#34d399".into(), "#a7f3d0".into()),
            phases,
        }
    } else {
        HexPalette {
            paper: "#f8fafc".into(),
            ink: "#0f172a".into(),
            muted: "#475569".into(),
            edge: "#64748b".into(),
            edge_back: "#94a3b8".into(),
            pill_bg: "#ffffff".into(),
            pill_border: "#cbd5e1".into(),
            pill_text: "#334155".into(),
            zone_fill: "#f1f5f9".into(),
            zone_stroke: "#94a3b8".into(),
            start_fill: "#0f172a".into(),
            bus: [
                "#2563eb".into(),
                "#0d9488".into(),
                "#7c3aed".into(),
                "#c2410c".into(),
                "#be185d".into(),
                "#047857".into(),
            ],
            tone_default: ("#ffffff".into(), "#475569".into(), "#0f172a".into()),
            tone_muted: ("#f8fafc".into(), "#64748b".into(), "#0f172a".into()),
            tone_focal: ("#fef2f2".into(), "#dc2626".into(), "#b91c1c".into()),
            tone_warn: ("#fffbeb".into(), "#d97706".into(), "#b45309".into()),
            tone_link: ("#eff6ff".into(), "#2563eb".into(), "#1d4ed8".into()),
            tone_closed: ("#ecfdf5".into(), "#059669".into(), "#047857".into()),
            phases,
        }
    };

    if let Some(p) = profile {
        let tok = if dark {
            p.dark.as_ref()
        } else {
            p.light.as_ref()
        };
        apply_tokens(&mut pal, tok);
        if p.name == "paper-mono" {
            let ink = if dark { "#f4f4f5" } else { "#18181b" };
            let mid = if dark { "#d4d4d8" } else { "#3f3f46" };
            let fill = if dark { "#18181b" } else { "#ffffff" };
            let alt = if dark { "#202024" } else { "#fafafa" };
            let pill = if dark { "#27272a" } else { "#f4f4f5" };
            pal.bus = [
                ink.into(),
                mid.into(),
                "#71717a".into(),
                ink.into(),
                mid.into(),
                "#71717a".into(),
            ];
            pal.tone_warn = (pill.into(), ink.into(), ink.into());
            pal.tone_closed = (fill.into(), mid.into(), mid.into());
            for (i, pc) in [
                EditorialPhaseColor::Tan,
                EditorialPhaseColor::Blue,
                EditorialPhaseColor::Teal,
                EditorialPhaseColor::Purple,
                EditorialPhaseColor::Yellow,
                EditorialPhaseColor::Orange,
                EditorialPhaseColor::Pink,
            ]
            .into_iter()
            .enumerate()
            {
                let stroke = if i % 2 == 0 { ink } else { mid };
                let p_fill = if i % 2 == 0 { fill } else { alt };
                pal.phases
                    .insert(pc, (p_fill.into(), stroke.into(), pal.ink.clone()));
            }
        }
    }
    pal
}

fn node_colors<'a>(pal: &'a HexPalette, node: &EditorialNode) -> (&'a str, &'a str, &'a str) {
    match node.tone {
        Some(EditorialTone::Focal) => (
            &pal.tone_focal.0,
            &pal.tone_focal.1,
            &pal.tone_focal.2,
        ),
        Some(EditorialTone::Warn) => (&pal.tone_warn.0, &pal.tone_warn.1, &pal.tone_warn.2),
        Some(EditorialTone::Link) => (&pal.tone_link.0, &pal.tone_link.1, &pal.tone_link.2),
        Some(EditorialTone::Closed) => (
            &pal.tone_closed.0,
            &pal.tone_closed.1,
            &pal.tone_closed.2,
        ),
        _ => {
            if let Some(pc) = node.phase_color {
                if let Some((f, s, t)) = pal.phases.get(&pc) {
                    return (f.as_str(), s.as_str(), t.as_str());
                }
            }
            if node.tone == Some(EditorialTone::Muted) {
                (&pal.tone_muted.0, &pal.tone_muted.1, &pal.tone_muted.2)
            } else {
                (
                    &pal.tone_default.0,
                    &pal.tone_default.1,
                    &pal.tone_default.2,
                )
            }
        }
    }
}

struct SeedGen(u64);

impl SeedGen {
    fn next_seed(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 32) & 0x7fff_ffff).max(1)
    }
}

fn base_element(
    id: String,
    kind: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    stroke_color: &str,
    bg_color: &str,
    stroke_width: f64,
    stroke_style: &str,
    opacity: u8,
    roundness: Value,
    bound_elements: Value,
    sg: &mut SeedGen,
) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert("id".into(), json!(id));
    m.insert("type".into(), json!(kind));
    m.insert("x".into(), json!(round4(x)));
    m.insert("y".into(), json!(round4(y)));
    m.insert("width".into(), json!(round4(width.max(1.0))));
    m.insert("height".into(), json!(round4(height.max(1.0))));
    m.insert("angle".into(), json!(0));
    m.insert("strokeColor".into(), json!(stroke_color));
    m.insert("backgroundColor".into(), json!(bg_color));
    m.insert("fillStyle".into(), json!("solid"));
    m.insert("strokeWidth".into(), json!(stroke_width));
    m.insert("strokeStyle".into(), json!(stroke_style));
    m.insert("roughness".into(), json!(0));
    m.insert("opacity".into(), json!(opacity));
    m.insert("groupIds".into(), json!([]));
    m.insert("frameId".into(), Value::Null);
    m.insert("roundness".into(), roundness);
    m.insert("seed".into(), json!(sg.next_seed()));
    m.insert("version".into(), json!(1));
    m.insert("versionNonce".into(), json!(sg.next_seed()));
    m.insert("isDeleted".into(), json!(false));
    m.insert("boundElements".into(), bound_elements);
    m.insert("updated".into(), json!(1700000000000_i64));
    m.insert("link".into(), Value::Null);
    m.insert("locked".into(), json!(false));
    m
}

fn make_text_element(
    id: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    text: String,
    font_size: f64,
    font_family: u8,
    text_align: &str,
    vertical_align: &str,
    color: &str,
    container_id: Option<&str>,
    sg: &mut SeedGen,
) -> Value {
    let mut m = base_element(
        id,
        "text",
        x,
        y,
        width,
        height,
        color,
        "transparent",
        1.0,
        "solid",
        100,
        Value::Null,
        Value::Null,
        sg,
    );
    m.insert("text".into(), json!(text));
    m.insert("fontSize".into(), json!(font_size));
    m.insert("fontFamily".into(), json!(font_family));
    m.insert("textAlign".into(), json!(text_align));
    m.insert("verticalAlign".into(), json!(vertical_align));
    m.insert(
        "containerId".into(),
        container_id.map(|c| json!(c)).unwrap_or(Value::Null),
    );
    m.insert("originalText".into(), json!(text));
    m.insert("autoResize".into(), json!(true));
    m.insert("lineHeight".into(), json!(1.25));
    Value::Object(m)
}

pub fn emit_sections_excalidraw(sections: &[FinalizedSection<'_>]) -> String {
    let first = sections.first();
    let pal = match first {
        Some(f) => resolve_hex_palette(f.theme, f.profile),
        None => resolve_hex_palette(ThemeMode::Light, None),
    };
    let mut sg = SeedGen(0x454c_4547_414e_4348);
    let mut elements: Vec<Value> = Vec::new();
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
            let rect_map = base_element(
                z_id,
                "rectangle",
                z.rect.x,
                z.rect.y + y_offset,
                z.rect.w,
                z.rect.h,
                &pal.zone_stroke,
                &pal.zone_fill,
                z_stroke_w,
                "dashed",
                70,
                json!({ "type": 3 }),
                json!([]),
                &mut sg,
            );
            elements.push(Value::Object(rect_map));
            if !z.title.is_empty() {
                let text_id = format!("{prefix}-zone-lbl-{zi}");
                let lbl_w = ((z.title.len() as f64) * 7.5).max(60.0).min(z.rect.w - 20.0);
                elements.push(make_text_element(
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
                    &mut sg,
                ));
            }
        }

        // Pre-compute node element IDs and collect bound arrows per node
        let mut node_elem_id: BTreeMap<&str, String> = BTreeMap::new();
        let mut node_rank: BTreeMap<&str, usize> = BTreeMap::new();
        let mut node_bound: BTreeMap<&str, Vec<Value>> = BTreeMap::new();

        for (ni, n) in fin.all_nodes.iter().enumerate() {
            let eid = format!("{prefix}-node-{ni}");
            node_elem_id.insert(n.raw.id.as_str(), eid);
            node_rank.insert(n.raw.id.as_str(), n.rank);
            let tid = format!("{prefix}-node-txt-{ni}");
            node_bound.insert(n.raw.id.as_str(), vec![json!({ "id": tid, "type": "text" })]);
        }

        let mut arrow_ids: Vec<String> = Vec::with_capacity(fin.routes.len());
        for (ri, r) in fin.routes.iter().enumerate() {
            let aid = format!("{prefix}-edge-{ri}");
            if node_elem_id.contains_key(r.ce.u_id.as_str()) {
                node_bound
                    .entry(r.ce.u_id.as_str())
                    .or_default()
                    .push(json!({ "id": aid, "type": "arrow" }));
            }
            if r.ce.u_id != r.ce.v_id && node_elem_id.contains_key(r.ce.v_id.as_str()) {
                node_bound
                    .entry(r.ce.v_id.as_str())
                    .or_default()
                    .push(json!({ "id": aid, "type": "arrow" }));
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
            let (kind, roundness) = match shape {
                EditorialNodeShape::Diamond => ("diamond", json!({ "type": 2 })),
                EditorialNodeShape::Circle => ("ellipse", json!({ "type": 2 })),
                _ => ("rectangle", json!({ "type": 3 })),
            };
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
            let node_map = base_element(
                eid.clone(),
                kind,
                n.x,
                n.y + y_offset,
                n.w,
                n.h,
                node_stroke,
                node_bg,
                stroke_w,
                stroke_style,
                100,
                roundness,
                Value::Array(bound),
                &mut sg,
            );
            elements.push(Value::Object(node_map));

            let mut lines: Vec<String> = n.title_lines.clone();
            for sub in &n.sub_lines {
                if !sub.is_empty() {
                    lines.push(sub.clone());
                }
            }
            let body_text = lines.join("\n");
            let text_h = (lines.len() as f64) * 16.5;
            let text_w = (n.w - 16.0).max(24.0);
            elements.push(make_text_element(
                tid,
                n.x + (n.w - text_w) / 2.0,
                n.y + y_offset + (n.h - text_h) / 2.0,
                text_w,
                text_h,
                body_text,
                13.0,
                2,
                "center",
                "middle",
                fg,
                Some(&eid),
                &mut sg,
            ));

            // Start indicator dot + arrow
            if n.raw.start == Some(true) {
                let pt = fin.port_coord.get(&format!("start:{}", n.raw.id));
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
                elements.push(Value::Object(base_element(
                    dot_id,
                    "ellipse",
                    dot_cx - 5.0,
                    dot_cy + y_offset - 5.0,
                    10.0,
                    10.0,
                    &pal.start_fill,
                    &pal.start_fill,
                    1.5,
                    "solid",
                    100,
                    json!({ "type": 2 }),
                    json!([]),
                    &mut sg,
                )));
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
                let mut am = base_element(
                    start_aid,
                    "arrow",
                    sx0,
                    sy0,
                    dx.abs().max(1.0),
                    dy.abs().max(1.0),
                    &pal.edge,
                    "transparent",
                    1.5,
                    "solid",
                    100,
                    json!({ "type": 2 }),
                    json!([]),
                    &mut sg,
                );
                am.insert("points".into(), json!([[0.0, 0.0], [round4(dx), round4(dy)]]));
                am.insert("lastCommittedPoint".into(), Value::Null);
                am.insert("startBinding".into(), Value::Null);
                am.insert(
                    "endBinding".into(),
                    json!({ "elementId": eid, "focus": 0.0, "gap": 1.0 }),
                );
                am.insert("startArrowhead".into(), Value::Null);
                am.insert("endArrowhead".into(), json!("arrow"));
                am.insert("elbowed".into(), json!(true));
                elements.push(Value::Object(am));
            }
        }

        // 3. Arrows + collision-free pill label boxes
        for (ri, r) in fin.routes.iter().enumerate() {
            if r.pts.len() < 2 {
                continue;
            }
            let aid = arrow_ids[ri].clone();
            let tone = r.edge.tone.unwrap_or(EditorialTone::Muted);
            let u_rank = node_rank.get(r.ce.u_id.as_str()).copied().unwrap_or(0);
            let v_rank = node_rank.get(r.ce.v_id.as_str()).copied().unwrap_or(0);
            let is_back = v_rank < u_rank && tone == EditorialTone::Muted;
            let stroke = match tone {
                EditorialTone::Focal => &pal.tone_focal.1,
                EditorialTone::Link => &pal.tone_link.1,
                EditorialTone::Warn => &pal.tone_warn.1,
                _ if r.ce.bus_color_idx.is_some() => &pal.bus[r.ce.bus_color_idx.unwrap() % 6],
                _ if is_back => &pal.edge_back,
                _ => &pal.edge,
            };
            let stroke_style = if r.edge.dotted == Some(true) {
                "dotted"
            } else if r.edge.dashed == Some(true) || is_back {
                "dashed"
            } else {
                "solid"
            };
            let stroke_w = if r.edge.thick == Some(true) {
                2.2
            } else if tone == EditorialTone::Focal {
                1.7
            } else {
                1.5
            };

            let p0 = r.pts[0];
            let mut min_dx = 0.0_f64;
            let mut max_dx = 0.0_f64;
            let mut min_dy = 0.0_f64;
            let mut max_dy = 0.0_f64;
            let rel_pts: Vec<[f64; 2]> = r
                .pts
                .iter()
                .map(|p| {
                    let dx = round4(p.x - p0.x);
                    let dy = round4(p.y - p0.y);
                    min_dx = min_dx.min(dx);
                    max_dx = max_dx.max(dx);
                    min_dy = min_dy.min(dy);
                    max_dy = max_dy.max(dy);
                    [dx, dy]
                })
                .collect();

            let is_curved = fin.edge_style == EdgeStyle::Curved && r.ce.kind != EdgeKind::SelfLoop;
            let roundness = if fin.edge_style == EdgeStyle::Sharp {
                Value::Null
            } else {
                json!({ "type": 2 })
            };
            let start_binding = node_elem_id
                .get(r.ce.u_id.as_str())
                .map(|uid| json!({ "elementId": uid, "focus": 0.0, "gap": 1.0 }))
                .unwrap_or(Value::Null);
            let end_binding = node_elem_id
                .get(r.ce.v_id.as_str())
                .map(|vid| json!({ "elementId": vid, "focus": 0.0, "gap": 1.0 }))
                .unwrap_or(Value::Null);

            let mut am = base_element(
                aid,
                "arrow",
                p0.x,
                p0.y + y_offset,
                (max_dx - min_dx).max(1.0),
                (max_dy - min_dy).max(1.0),
                stroke,
                "transparent",
                stroke_w,
                stroke_style,
                100,
                roundness,
                json!([]),
                &mut sg,
            );
            am.insert("points".into(), json!(rel_pts));
            am.insert("lastCommittedPoint".into(), Value::Null);
            am.insert("startBinding".into(), start_binding);
            am.insert("endBinding".into(), end_binding);
            let start_head = if r.edge.bidirectional == Some(true) {
                json!("arrow")
            } else {
                Value::Null
            };
            am.insert("startArrowhead".into(), start_head);
            am.insert("endArrowhead".into(), json!("arrow"));
            am.insert("elbowed".into(), json!(!is_curved));
            elements.push(Value::Object(am));

            if let Some(ref lb) = r.label_box {
                let lbl_text = if let Some(ref pl) = r.pill_lines {
                    pl.join("\n")
                } else if let Some(ref sl) = r.short_label {
                    sl.clone()
                } else {
                    r.label_text.clone().unwrap_or_default()
                };
                if !lbl_text.is_empty() {
                    let pid = format!("{prefix}-pill-{ri}");
                    let ptid = format!("{prefix}-pill-txt-{ri}");
                    let pill_map = base_element(
                        pid.clone(),
                        "rectangle",
                        lb.x,
                        lb.y + y_offset,
                        lb.w,
                        lb.h,
                        &pal.pill_border,
                        &pal.pill_bg,
                        1.0,
                        "solid",
                        100,
                        json!({ "type": 3 }),
                        json!([{ "id": ptid, "type": "text" }]),
                        &mut sg,
                    );
                    elements.push(Value::Object(pill_map));

                    let line_cnt = lbl_text.lines().count().max(1) as f64;
                    let th = line_cnt * 13.5;
                    let tw = (lb.w - 8.0).max(16.0);
                    elements.push(make_text_element(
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
                        &mut sg,
                    ));
                }
            }
        }

        y_offset += fin.svg_h;
    }

    let doc = json!({
        "type": "excalidraw",
        "version": 2,
        "source": "eleganchart",
        "elements": elements,
        "appState": {
            "gridSize": 20,
            "viewBackgroundColor": pal.paper
        },
        "files": {}
    });
    serde_json::to_string_pretty(&doc).expect("valid Excalidraw JSON serialization")
}
