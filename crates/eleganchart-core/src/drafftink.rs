use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::excalidraw::{
    ExcalidrawBinding, ExcalidrawDoc, ExcalidrawElement, ExcalidrawExtra, ExcalidrawRoundness,
};

const ZINDEX_DIGITS: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const MAX_ID_LEN: usize = 64;
const MAX_GROUP_DEPTH: usize = 16;
const MAX_COORD: f64 = 1.0e9;
const MAX_STROKE_WIDTH: f64 = 1000.0;
const MAX_FONT_SIZE: f64 = 10_000.0;
const MAX_CORNER_RADIUS: f64 = 1.0e6;
const MAX_NAME_CHARS: usize = 256;

#[derive(Debug, Clone, Serialize)]
struct DrafftinkDocument {
    format: &'static str,
    version: u32,
    name: String,
    background: String,
    elements: Vec<DrafftinkElement>,
}

#[derive(Debug, Clone, Serialize)]
struct DrafftinkElement {
    id: String,
    kind: DrafftinkKind,
    transform: DrafftinkTransform,
    style: DrafftinkStyle,
    index: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    group_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct DrafftinkTransform {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Debug, Clone, Serialize)]
struct DrafftinkStyle {
    stroke_color: String,
    stroke_width: f64,
    stroke_style: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    fill_color: Option<String>,
    fill_pattern: &'static str,
    sloppiness: &'static str,
    opacity: f64,
    corner_radius: f64,
    seed: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum DrafftinkKind {
    Rectangle,
    Diamond,
    Ellipse,
    Line(DrafftinkLinearData),
    Arrow(DrafftinkLinearData),
    Text(DrafftinkTextData),
}

#[derive(Debug, Clone, Serialize)]
struct DrafftinkLinearData {
    points: Vec<[f64; 2]>,
    path: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_binding: Option<DrafftinkBinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_binding: Option<DrafftinkBinding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_head: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_head: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    head_size: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
struct DrafftinkBinding {
    target: String,
    mode: &'static str,
    fixed_point: [f64; 2],
}

#[derive(Debug, Clone, Serialize)]
struct DrafftinkTextData {
    content: String,
    font: DrafftinkTextStyle,
    #[serde(skip_serializing_if = "is_true")]
    auto_resize: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    container_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    label_position: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
struct DrafftinkTextStyle {
    family: &'static str,
    size: f64,
    weight: &'static str,
    align: &'static str,
    vertical_align: &'static str,
    line_height: f64,
    inline_math: &'static str,
}

fn is_true(v: &bool) -> bool {
    *v
}

fn doc_hash_prefix(doc: &ExcalidrawDoc, name: Option<&str>) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed_bytes = |bytes: &[u8]| {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
        h ^= 0xfe;
        h = h.wrapping_mul(0x1000_0000_01b3);
    };
    feed_bytes(doc.background().as_bytes());
    for el in doc.elements() {
        feed_bytes(el.id.as_bytes());
        feed_bytes(el.kind.as_bytes());
        feed_bytes(&el.x.to_bits().to_le_bytes());
        feed_bytes(&el.y.to_bits().to_le_bytes());
        feed_bytes(&el.width.to_bits().to_le_bytes());
        feed_bytes(&el.height.to_bits().to_le_bytes());
        feed_bytes(el.stroke_color.as_bytes());
        feed_bytes(el.background_color.as_bytes());
        if let ExcalidrawExtra::Text(ref t) = el.extra {
            feed_bytes(t.text.as_bytes());
            feed_bytes(t.original_text.as_bytes());
        }
    }
    if let Some(n) = name {
        feed_bytes(n.as_bytes());
    }
    let folded = ((h ^ (h >> 32)) as u32).max(1);
    format!("d{folded:08x}_")
}

fn estimate_plex_line_width(content: &str, font_size: f64) -> f64 {
    let max_chars = content
        .split('\n')
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0);
    ((max_chars as f64) * font_size * 0.66 + 12.0).max(16.0)
}

fn clean_zero(v: f64) -> f64 {
    if !v.is_finite() || v == 0.0 {
        0.0
    } else {
        v
    }
}

fn clamp_finite(v: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        clean_zero(v.clamp(min, max))
    } else {
        fallback
    }
}

fn sanitize_doc_name(raw: Option<&str>) -> String {
    let Some(s) = raw else {
        return "Untitled".to_string();
    };
    let cleaned: String = s
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_color(raw: &str, fallback: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t.contains("var(--") {
        return fallback.to_string();
    }
    if t.eq_ignore_ascii_case("transparent") || t.eq_ignore_ascii_case("none") {
        return "transparent".to_string();
    }
    if let Some(hex) = t.strip_prefix('#') {
        let valid_hex = hex.bytes().all(|b| b.is_ascii_hexdigit());
        if valid_hex {
            let lower = hex.to_ascii_lowercase();
            let b = lower.as_bytes();
            return match b.len() {
                3 => format!(
                    "#{}{}{}{}{}{}",
                    char::from(b[0]),
                    char::from(b[0]),
                    char::from(b[1]),
                    char::from(b[1]),
                    char::from(b[2]),
                    char::from(b[2])
                ),
                4 => format!(
                    "#{}{}{}{}{}{}{}{}",
                    char::from(b[0]),
                    char::from(b[0]),
                    char::from(b[1]),
                    char::from(b[1]),
                    char::from(b[2]),
                    char::from(b[2]),
                    char::from(b[3]),
                    char::from(b[3])
                ),
                6 | 8 => format!("#{lower}"),
                _ => fallback.to_string(),
            };
        }
    }
    fallback.to_string()
}

fn sanitize_id_base(raw: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(MAX_ID_LEN));
    for c in raw.chars() {
        if out.len() >= MAX_ID_LEN {
            break;
        }
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

fn alloc_unique_id(base: &str, used: &mut BTreeSet<String>) -> String {
    let base_trimmed = &base[..base.len().min(MAX_ID_LEN)];
    if used.insert(base_trimmed.to_string()) {
        return base_trimmed.to_string();
    }
    let mut suffix_num = 2usize;
    loop {
        let suffix = format!("_{suffix_num}");
        let prefix_max = MAX_ID_LEN.saturating_sub(suffix.len());
        let mut candidate = String::with_capacity(MAX_ID_LEN);
        candidate.push_str(&base[..base.len().min(prefix_max)]);
        candidate.push_str(&suffix);
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix_num += 1;
    }
}

fn next_zindex(current: &str) -> String {
    let bytes = current.as_bytes();
    let (head, digs) = (bytes[0], &bytes[1..]);
    let mut out_digs = digs.to_vec();
    let mut carry = true;
    for d in out_digs.iter_mut().rev() {
        if !carry {
            break;
        }
        let pos = ZINDEX_DIGITS.iter().position(|c| *c == *d).unwrap_or(0) + 1;
        if pos == ZINDEX_DIGITS.len() {
            *d = b'0';
        } else {
            *d = ZINDEX_DIGITS[pos];
            carry = false;
        }
    }
    let mut new_head = head;
    if carry {
        if head < b'z' {
            new_head = head + 1;
            out_digs.push(b'0');
        } else {
            // Practically unreachable (~62^27 keys)
            return format!("{current}1");
        }
    }
    let mut buf = Vec::with_capacity(1 + out_digs.len());
    buf.push(new_head);
    buf.extend(out_digs);
    String::from_utf8(buf).unwrap_or_else(|_| "a0".to_string())
}

fn map_stroke_style(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "dashed" => "dashed",
        "dotted" => "dotted",
        _ => "solid",
    }
}

fn map_fill_pattern(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "hachure" => "hachure",
        "zigzag" => "zigzag",
        "cross-hatch" | "cross_hatch" => "cross_hatch",
        "dots" => "dots",
        "dashed" => "dashed",
        "zigzag-line" | "zigzag_line" => "zigzag_line",
        _ => "solid",
    }
}

fn map_sloppiness(roughness: i32) -> &'static str {
    match roughness {
        ..=0 => "architect",
        1 => "artist",
        2 => "cartoonist",
        _ => "drunk",
    }
}

fn map_arrowhead(raw: Option<&str>) -> Option<&'static str> {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("none") => None,
        Some("arrow") => Some("arrow"),
        Some("bar") => Some("bar"),
        Some("dot") | Some("circle") => Some("circle"),
        Some("circle_outline") => Some("circle_outline"),
        Some("triangle") => Some("triangle"),
        Some("triangle_outline") => Some("triangle_outline"),
        Some("diamond") => Some("diamond"),
        Some("diamond_outline") => Some("diamond_outline"),
        Some("crowfoot_one") | Some("cardinality_one") => Some("cardinality_one"),
        Some("crowfoot_many") | Some("cardinality_many") => Some("cardinality_many"),
        Some("crowfoot_one_or_many") | Some("cardinality_one_or_many") => {
            Some("cardinality_one_or_many")
        }
        Some("cardinality_exactly_one") => Some("cardinality_exactly_one"),
        Some("cardinality_zero_or_one") => Some("cardinality_zero_or_one"),
        Some("cardinality_zero_or_many") => Some("cardinality_zero_or_many"),
        _ => Some("arrow"),
    }
}

fn map_font_family(font_family: u8) -> (&'static str, &'static str) {
    match font_family {
        1 | 5 | 8 => ("gelpen", "regular"),
        7 => ("plex_sans", "heavy"),
        _ => ("plex_sans", "regular"),
    }
}

fn map_align(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "center" => "center",
        "right" => "right",
        _ => "left",
    }
}

fn map_vertical_align(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "middle" => "middle",
        "bottom" => "bottom",
        _ => "top",
    }
}

fn compute_corner_radius(el: &ExcalidrawElement, w: f64, h: f64) -> f64 {
    let Some(ExcalidrawRoundness { kind, value }) = el.roundness else {
        return 0.0;
    };
    let val = value.filter(|v| v.is_finite() && *v >= 0.0);
    let r = match el.kind.as_str() {
        "rectangle" | "diamond" => {
            let short = w.min(h).max(0.0);
            match kind {
                1 | 2 => (short * 0.25).min(32.0),
                3 => (short * 0.25).min(val.unwrap_or(10.0)),
                _ => 0.0,
            }
        }
        "line" | "arrow" => 8.0,
        _ => 0.0,
    };
    clamp_finite(r, 0.0, MAX_CORNER_RADIUS, 0.0)
}

fn is_bindable_kind(kind: &str) -> bool {
    matches!(kind, "rectangle" | "diamond" | "ellipse" | "text")
}

fn is_label_container_kind(kind: &str) -> bool {
    matches!(kind, "rectangle" | "diamond" | "ellipse" | "arrow")
}

fn build_binding(
    binding: Option<&ExcalidrawBinding>,
    endpoint_world: [f64; 2],
    self_id: &str,
    id_map: &BTreeMap<String, String>,
    targets: &BTreeMap<String, (&str, [f64; 4])>,
) -> Option<DrafftinkBinding> {
    let b = binding?;
    let &(raw_kind, rect) = targets.get(b.element_id.as_str())?;
    if !is_bindable_kind(raw_kind) {
        return None;
    }
    let mapped_target = id_map.get(&b.element_id)?;
    if mapped_target == self_id {
        return None;
    }
    let [tx, ty, tw, th] = rect;
    let rx = if tw > 1e-6 {
        ((endpoint_world[0] - tx) / tw).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let ry = if th > 1e-6 {
        ((endpoint_world[1] - ty) / th).clamp(0.0, 1.0)
    } else {
        0.5
    };
    Some(DrafftinkBinding {
        target: mapped_target.clone(),
        mode: "orbit",
        fixed_point: [clean_zero(rx), clean_zero(ry)],
    })
}

fn sanitize_groups(elements: &mut [DrafftinkElement]) {
    // 1. Deduplicate group_ids per element and cap depth at MAX_GROUP_DEPTH.
    for el in elements.iter_mut() {
        let mut seen = BTreeSet::new();
        el.group_ids.retain(|g| seen.insert(g.clone()));
        if el.group_ids.len() > MAX_GROUP_DEPTH {
            el.group_ids.truncate(MAX_GROUP_DEPTH);
        }
    }

    // 2. Iteratively drop singletons (< 2 live members) and groups with mismatched outer stacks.
    loop {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut stacks: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut invalid: BTreeSet<String> = BTreeSet::new();

        for el in elements.iter() {
            for (idx, g) in el.group_ids.iter().enumerate() {
                *counts.entry(g.clone()).or_insert(0) += 1;
                let outer = el.group_ids[idx + 1..].to_vec();
                match stacks.get(g) {
                    Some(prev) if prev != &outer => {
                        invalid.insert(g.clone());
                    }
                    None => {
                        stacks.insert(g.clone(), outer);
                    }
                    _ => {}
                }
            }
        }
        for (g, c) in &counts {
            if *c < 2 {
                invalid.insert(g.clone());
            }
        }
        if invalid.is_empty() {
            break;
        }
        for el in elements.iter_mut() {
            el.group_ids.retain(|g| !invalid.contains(g));
        }
    }
}

/// Convert an Excalidraw v2 JSON string into a native Drafft.ink (`.drafftink` v1) JSON document.
pub fn render_drafftink_from_excalidraw_json(
    excalidraw_json: &str,
    name: Option<&str>,
) -> Result<String, String> {
    let doc = ExcalidrawDoc::from_json(excalidraw_json)?;
    render_drafftink_from_doc(&doc, name)
}

/// Convert an in-memory `ExcalidrawDoc` directly into a native Drafft.ink (`.drafftink` v1) JSON document.
pub fn render_drafftink_from_doc(
    excalidraw: &ExcalidrawDoc,
    name: Option<&str>,
) -> Result<String, String> {
    let active: Vec<&ExcalidrawElement> = excalidraw
        .elements()
        .iter()
        .filter(|el| !el.is_deleted)
        .collect();

    let doc_prefix = doc_hash_prefix(excalidraw, name);

    let mut used_ids: BTreeSet<String> = BTreeSet::new();
    let mut id_map: BTreeMap<String, String> = BTreeMap::new();
    for (idx, el) in active.iter().enumerate() {
        let base = sanitize_id_base(&format!("{doc_prefix}{}", el.id), &format!("{doc_prefix}el_{idx}"));
        let mapped = alloc_unique_id(&base, &mut used_ids);
        id_map.insert(el.id.clone(), mapped);
    }

    let mut group_id_map: BTreeMap<String, String> = BTreeMap::new();
    let mut used_group_ids: BTreeSet<String> = BTreeSet::new();
    for el in &active {
        for raw_g in &el.group_ids {
            if !group_id_map.contains_key(raw_g) {
                let idx = group_id_map.len();
                let base = sanitize_id_base(&format!("{doc_prefix}{raw_g}"), &format!("{doc_prefix}grp_{idx}"));
                let mapped = alloc_unique_id(&base, &mut used_group_ids);
                group_id_map.insert(raw_g.clone(), mapped);
            }
        }
    }

    // Index original order, element kinds, and transforms for arrow bindings & container validation.
    let mut target_info: BTreeMap<String, (usize, &str, [f64; 4])> = BTreeMap::new();
    for (orig_idx, el) in active.iter().enumerate() {
        let tx = clamp_finite(el.x, -MAX_COORD, MAX_COORD, 0.0);
        let ty = clamp_finite(el.y, -MAX_COORD, MAX_COORD, 0.0);
        let tw = clamp_finite(el.width, 0.0, MAX_COORD, 0.0);
        let th = clamp_finite(el.height, 0.0, MAX_COORD, 0.0);
        target_info.insert(el.id.clone(), (orig_idx, el.kind.as_str(), [tx, ty, tw, th]));
    }

    let mut target_rects: BTreeMap<String, (&str, [f64; 4])> = BTreeMap::new();
    for (k, &(_, kind, rect)) in &target_info {
        target_rects.insert(k.clone(), (kind, rect));
    }

    let mut entries: Vec<(usize, Option<(usize, String)>, DrafftinkElement)> =
        Vec::with_capacity(active.len());
    let mut extra_pair_groups: BTreeMap<String, String> = BTreeMap::new();
    let mut claimed_containers: BTreeSet<String> = BTreeSet::new();

    for (orig_idx, el) in active.iter().enumerate() {
        let mapped_id = id_map
            .get(&el.id)
            .cloned()
            .unwrap_or_else(|| "el".to_string());
        let mut group_ids: Vec<String> = el
            .group_ids
            .iter()
            .filter_map(|g| group_id_map.get(g).cloned())
            .collect();

        let mut early_bound_target: Option<(usize, String)> = None;

        let (transform, kind, corner_radius) = match el.kind.as_str() {
            "rectangle" | "diamond" | "ellipse" => {
                let x = clamp_finite(el.x, -MAX_COORD, MAX_COORD, 0.0);
                let y = clamp_finite(el.y, -MAX_COORD, MAX_COORD, 0.0);
                let w = clamp_finite(el.width, 0.0, MAX_COORD, 1.0);
                let h = clamp_finite(el.height, 0.0, MAX_COORD, 1.0);
                let cr = if el.kind == "ellipse" {
                    0.0
                } else {
                    compute_corner_radius(el, w, h)
                };
                let dk = match el.kind.as_str() {
                    "diamond" => DrafftinkKind::Diamond,
                    "ellipse" => DrafftinkKind::Ellipse,
                    _ => DrafftinkKind::Rectangle,
                };
                (DrafftinkTransform { x, y, w, h }, dk, cr)
            }
            "line" | "arrow" => {
                let linear_props = match &el.extra {
                    ExcalidrawExtra::Linear(l) => l,
                    _ => continue,
                };
                let raw_pts: Vec<[f64; 2]> = if linear_props.points.len() >= 2 {
                    linear_props
                        .points
                        .iter()
                        .map(|[px, py]| [clean_zero(*px), clean_zero(*py)])
                        .collect()
                } else {
                    vec![
                        [0.0, 0.0],
                        [
                            clamp_finite(el.width, 0.0, MAX_COORD, 1.0),
                            clamp_finite(el.height, 0.0, MAX_COORD, 0.0),
                        ],
                    ]
                };
                let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
                let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
                for &[px, py] in &raw_pts {
                    if px.is_finite() && py.is_finite() {
                        min_x = min_x.min(px);
                        min_y = min_y.min(py);
                        max_x = max_x.max(px);
                        max_y = max_y.max(py);
                    }
                }
                if !min_x.is_finite() {
                    min_x = 0.0;
                    min_y = 0.0;
                    max_x = 1.0;
                    max_y = 0.0;
                }
                let origin_x = clamp_finite(el.x + min_x, -MAX_COORD, MAX_COORD, 0.0);
                let origin_y = clamp_finite(el.y + min_y, -MAX_COORD, MAX_COORD, 0.0);
                let w = clamp_finite(max_x - min_x, 0.0, MAX_COORD, 0.0);
                let h = clamp_finite(max_y - min_y, 0.0, MAX_COORD, 0.0);
                let norm_pts: Vec<[f64; 2]> = raw_pts
                    .iter()
                    .map(|[px, py]| [clean_zero(px - min_x), clean_zero(py - min_y)])
                    .collect();
                let first = norm_pts[0];
                let last = norm_pts[norm_pts.len() - 1];
                let start_world = [origin_x + first[0], origin_y + first[1]];
                let end_world = [origin_x + last[0], origin_y + last[1]];

                let path = if linear_props.elbowed == Some(true) {
                    "elbow"
                } else if el.roundness.is_some() {
                    "round"
                } else {
                    "sharp"
                };

                let start_head = map_arrowhead(linear_props.start_arrowhead.as_deref());
                let end_head = map_arrowhead(linear_props.end_arrowhead.as_deref());
                let head_size = if start_head.is_some() || end_head.is_some() {
                    Some(11.0)
                } else {
                    None
                };

                let start_binding = build_binding(
                    linear_props.start_binding.as_ref(),
                    start_world,
                    &mapped_id,
                    &id_map,
                    &target_rects,
                );
                let end_binding = build_binding(
                    linear_props.end_binding.as_ref(),
                    end_world,
                    &mapped_id,
                    &id_map,
                    &target_rects,
                );

                let linear = DrafftinkLinearData {
                    points: norm_pts,
                    path,
                    start_binding,
                    end_binding,
                    start_head,
                    end_head,
                    head_size,
                };
                let dk = if el.kind == "arrow" {
                    DrafftinkKind::Arrow(linear)
                } else {
                    DrafftinkKind::Line(linear)
                };
                let cr = compute_corner_radius(el, w, h);
                (DrafftinkTransform { x: origin_x, y: origin_y, w, h }, dk, cr)
            }
            "text" => {
                let text_props = match &el.extra {
                    ExcalidrawExtra::Text(t) => t,
                    _ => continue,
                };
                let mut x = clamp_finite(el.x, -MAX_COORD, MAX_COORD, 0.0);
                let mut y = clamp_finite(el.y, -MAX_COORD, MAX_COORD, 0.0);
                let old_w = clamp_finite(el.width, 0.0, MAX_COORD, 1.0);
                let old_h = clamp_finite(el.height, 0.0, MAX_COORD, 1.0);
                let mut w = old_w;
                let content = if !text_props.original_text.is_empty() {
                    text_props.original_text.clone()
                } else {
                    text_props.text.clone()
                };
                let (family, weight) = map_font_family(text_props.font_family);
                let raw_size = if text_props.font_size > 0.0 {
                    text_props.font_size
                } else {
                    14.0
                };
                let size = clamp_finite(raw_size, 1.0, MAX_FONT_SIZE, 14.0);
                let line_height = clamp_finite(text_props.line_height, 0.5, 10.0, 1.25);
                let align = map_align(&text_props.text_align);
                let vertical_align = map_vertical_align(&text_props.vertical_align);

                let line_count = content.split('\n').count().max(1) as f64;
                let block_h = clean_zero((line_count * size * line_height).max(size));
                let est_w = estimate_plex_line_width(&content, size);

                let mut resolved_container: Option<String> = None;
                let mut label_position: Option<f64> = None;
                let mut shape_box: Option<(&str, [f64; 4])> = None;

                if let Some(raw_cid) = text_props.container_id.as_deref() {
                    if let Some(&(c_orig_idx, raw_ckind, crect)) = target_info.get(raw_cid) {
                        if is_label_container_kind(raw_ckind) {
                            if let Some(mapped_cid) = id_map.get(raw_cid) {
                                if mapped_cid != &mapped_id
                                    && claimed_containers.insert(mapped_cid.clone())
                                {
                                    if orig_idx < c_orig_idx {
                                        early_bound_target =
                                            Some((c_orig_idx, mapped_cid.clone()));
                                    }
                                    if matches!(raw_ckind, "rectangle" | "diamond" | "ellipse") {
                                        shape_box = Some((raw_ckind, crect));
                                        // Detach container_id for all shape containers so Drafft.ink centers/sizes labels without box-offset shifts or wrapping, and pair via group_ids.
                                        let pair_gid = extra_pair_groups
                                            .entry(mapped_cid.clone())
                                            .or_insert_with(|| {
                                                let gbase = sanitize_id_base(
                                                    &format!("{doc_prefix}pair_{mapped_cid}"),
                                                    &format!("{doc_prefix}pair"),
                                                );
                                                alloc_unique_id(&gbase, &mut used_group_ids)
                                            })
                                            .clone();
                                        if !group_ids.contains(&pair_gid) {
                                            group_ids.insert(0, pair_gid);
                                        }
                                    } else if raw_ckind == "arrow" {
                                        resolved_container = Some(mapped_cid.clone());
                                        label_position = Some(0.5);
                                    }
                                }
                            }
                        }
                    }
                }

                w = w.max(est_w);

                if let Some((_, [cx, _, cw, _])) = shape_box {
                    if align == "center" {
                        x = clamp_finite(cx + (cw - w) / 2.0, -MAX_COORD, MAX_COORD, x);
                    } else if align == "right" && w > old_w {
                        x = clamp_finite(x - (w - old_w), -MAX_COORD, MAX_COORD, x);
                    }
                } else if w > old_w {
                    if align == "center" {
                        x = clamp_finite(x - (w - old_w) / 2.0, -MAX_COORD, MAX_COORD, x);
                    } else if align == "right" {
                        x = clamp_finite(x - (w - old_w), -MAX_COORD, MAX_COORD, x);
                    }
                }

                let (ref_y, ref_h) = match shape_box {
                    Some((_, [_, cy, _, ch])) if vertical_align != "top" => (cy, ch),
                    _ => (y, old_h),
                };
                let h = match vertical_align {
                    "middle" => {
                        y = clamp_finite(ref_y + (ref_h - block_h) / 2.0, -MAX_COORD, MAX_COORD, y);
                        block_h
                    }
                    "bottom" => {
                        y = clamp_finite(
                            ref_y + (ref_h - block_h).max(0.0),
                            -MAX_COORD,
                            MAX_COORD,
                            y,
                        );
                        block_h
                    }
                    _ => old_h.max(block_h),
                };

                // Fixed width (`auto_resize = false`) lets Drafft.ink center/right-align across `w`,
                // while `w >= est_w` keeps single lines unwrapped.
                let auto_resize = align == "left";

                let text_data = DrafftinkTextData {
                    content,
                    font: DrafftinkTextStyle {
                        family,
                        size,
                        weight,
                        align,
                        vertical_align,
                        line_height,
                        inline_math: "off",
                    },
                    auto_resize,
                    container_id: resolved_container,
                    label_position,
                };
                (
                    DrafftinkTransform { x, y, w, h },
                    DrafftinkKind::Text(text_data),
                    0.0,
                )
            }
            _ => continue,
        };

        let fill_normalized = normalize_color(&el.background_color, "transparent");
        let fill_color = if fill_normalized == "transparent" {
            None
        } else {
            Some(fill_normalized)
        };
        let stroke_color = normalize_color(&el.stroke_color, "#0f172a");
        let stroke_width = clamp_finite(el.stroke_width, 0.0, MAX_STROKE_WIDTH, 1.5);
        let opacity = clamp_finite(f64::from(el.opacity) / 100.0, 0.0, 1.0, 1.0);
        let seed = (el.seed & u64::from(u32::MAX)) as u32;

        let out_el = DrafftinkElement {
            id: mapped_id,
            kind,
            transform,
            style: DrafftinkStyle {
                stroke_color,
                stroke_width,
                stroke_style: map_stroke_style(&el.stroke_style),
                fill_color,
                fill_pattern: map_fill_pattern(&el.fill_style),
                sloppiness: map_sloppiness(el.roughness),
                opacity,
                corner_radius,
                seed,
            },
            index: String::new(),
            group_ids,
        };

        entries.push((orig_idx, early_bound_target, out_el));
    }

    // Attach shared pair groups to detached shape owners (copying shape outer groups to match GroupStack).
    if !extra_pair_groups.is_empty() {
        let mut owner_groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (_, _, el) in &mut entries {
            if let Some(pair_gid) = extra_pair_groups.get(&el.id) {
                if !el.group_ids.contains(pair_gid) {
                    el.group_ids.insert(0, pair_gid.clone());
                }
                owner_groups.insert(pair_gid.clone(), el.group_ids.clone());
            }
        }
        for (_, _, el) in &mut entries {
            if matches!(el.kind, DrafftinkKind::Text(_)) {
                if let Some(first_g) = el.group_ids.first() {
                    if let Some(full_stack) = owner_groups.get(first_g) {
                        el.group_ids = full_stack.clone();
                    }
                }
            }
        }
    }

    // Preserve original relative z-order when labels already sit above their containers;
    // only relocate labels that originally appeared earlier than their container.
    let mut relocated_by_container: BTreeMap<String, Vec<DrafftinkElement>> = BTreeMap::new();
    let mut elements: Vec<DrafftinkElement> = Vec::with_capacity(entries.len());
    for (_, early_target, el) in &entries {
        if let Some((_, ref cid)) = early_target {
            relocated_by_container
                .entry(cid.clone())
                .or_default()
                .push(el.clone());
        }
    }
    for (_, early_target, el) in entries {
        if early_target.is_some() {
            continue;
        }
        let el_id = el.id.clone();
        elements.push(el);
        if let Some(moved) = relocated_by_container.remove(&el_id) {
            elements.extend(moved);
        }
    }
    for (_, mut leftovers) in relocated_by_container {
        for el in &mut leftovers {
            if let DrafftinkKind::Text(ref mut t) = el.kind {
                t.container_id = None;
                t.label_position = None;
            }
        }
        elements.extend(leftovers);
    }

    sanitize_groups(&mut elements);

    let mut cur_z = "a0".to_string();
    for (idx, el) in elements.iter_mut().enumerate() {
        if idx > 0 {
            cur_z = next_zindex(&cur_z);
        }
        el.index = cur_z.clone();
    }

    let bg = normalize_color(excalidraw.background(), "#ffffff");

    let doc = DrafftinkDocument {
        format: "drafftink",
        version: 1,
        name: sanitize_doc_name(name),
        background: bg,
        elements,
    };

    serde_json::to_string_pretty(&doc)
        .map_err(|e| format!("Failed serializing Drafft.ink JSON: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{parse_auto_document, DiagramDocument, OutputFormat};
    use crate::frontends::MermaidParseOptions;
    use crate::profiles::RenderOptions;
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictDoc {
        format: String,
        version: u32,
        name: String,
        background: String,
        elements: Vec<StrictElement>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictElement {
        id: String,
        kind: StrictKind,
        transform: StrictTransform,
        style: StrictStyle,
        index: String,
        #[serde(default)]
        group_ids: Vec<String>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictTransform {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictStyle {
        stroke_color: String,
        stroke_width: f64,
        stroke_style: String,
        #[serde(default)]
        fill_color: Option<String>,
        fill_pattern: String,
        sloppiness: String,
        opacity: f64,
        corner_radius: f64,
        seed: u32,
    }

    #[derive(Debug, Deserialize)]
    #[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
    enum StrictKind {
        Rectangle,
        Diamond,
        Ellipse,
        Line(StrictLinear),
        Arrow(StrictLinear),
        Text(StrictText),
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictLinear {
        points: Vec<[f64; 2]>,
        path: String,
        #[serde(default)]
        start_binding: Option<StrictBinding>,
        #[serde(default)]
        end_binding: Option<StrictBinding>,
        #[serde(default)]
        start_head: Option<String>,
        #[serde(default)]
        end_head: Option<String>,
        #[serde(default)]
        head_size: Option<f64>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictBinding {
        target: String,
        mode: String,
        fixed_point: [f64; 2],
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictText {
        content: String,
        font: StrictFont,
        #[serde(default = "default_true")]
        auto_resize: bool,
        #[serde(default)]
        container_id: Option<String>,
        #[serde(default)]
        label_position: Option<f64>,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct StrictFont {
        family: String,
        size: f64,
        weight: String,
        align: String,
        vertical_align: String,
        line_height: f64,
        inline_math: String,
    }

    fn default_true() -> bool {
        true
    }

    fn is_valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }

    fn is_valid_color(c: &str) -> bool {
        if c == "transparent" {
            return true;
        }
        let Some(hex) = c.strip_prefix('#') else {
            return false;
        };
        matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    }

    fn assert_valid_drafftink_doc(json_str: &str) -> StrictDoc {
        assert!(!json_str.contains("var(--"), "unresolved CSS custom property in drafftink JSON");
        let doc: StrictDoc = serde_json::from_str(json_str).expect("strict drafftink schema mismatch");
        assert_eq!(doc.format, "drafftink");
        assert_eq!(doc.version, 1);
        assert!(!doc.name.is_empty() && doc.name.chars().count() <= 256);
        assert!(is_valid_color(&doc.background), "bad background: {}", doc.background);

        let mut seen_ids = BTreeSet::new();
        let mut id_pos: BTreeMap<&str, (usize, &StrictKind)> = BTreeMap::new();
        let mut prev_z = String::new();
        for (idx, el) in doc.elements.iter().enumerate() {
            assert!(is_valid_id(&el.id), "bad element id: {}", el.id);
            assert!(seen_ids.insert(el.id.as_str()), "duplicate id: {}", el.id);
            assert!(!el.index.is_empty() && el.index.bytes().all(|b| b.is_ascii_alphanumeric()));
            let head = el.index.as_bytes()[0];
            assert!(head.is_ascii_lowercase(), "unexpected zindex head: {}", el.index);
            let int_len = usize::from(head - b'a') + 2;
            assert_eq!(el.index.len(), int_len, "bad integer zindex len: {}", el.index);
            if idx > 0 {
                assert!(el.index > prev_z, "non-increasing zindex: {} <= {}", el.index, prev_z);
            }
            prev_z = el.index.clone();
            assert!(el.transform.x.is_finite() && el.transform.x.abs() <= MAX_COORD);
            assert!(el.transform.y.is_finite() && el.transform.y.abs() <= MAX_COORD);
            assert!(el.transform.w.is_finite() && (0.0..=MAX_COORD).contains(&el.transform.w));
            assert!(el.transform.h.is_finite() && (0.0..=MAX_COORD).contains(&el.transform.h));
            assert!(is_valid_color(&el.style.stroke_color));
            if let Some(fc) = &el.style.fill_color {
                assert!(is_valid_color(fc));
            }
            assert!((0.0..=MAX_STROKE_WIDTH).contains(&el.style.stroke_width));
            assert!(matches!(el.style.stroke_style.as_str(), "solid" | "dashed" | "dotted"));
            assert!(matches!(
                el.style.fill_pattern.as_str(),
                "solid" | "hachure" | "zigzag" | "cross_hatch" | "dots" | "dashed" | "zigzag_line"
            ));
            assert!(matches!(
                el.style.sloppiness.as_str(),
                "architect" | "artist" | "cartoonist" | "drunk"
            ));
            assert!((0.0..=1.0).contains(&el.style.opacity));
            assert!((0.0..=MAX_CORNER_RADIUS).contains(&el.style.corner_radius));
            let _ = el.style.seed;
            assert!(el.group_ids.len() <= MAX_GROUP_DEPTH);
            id_pos.insert(el.id.as_str(), (idx, &el.kind));
        }

        let mut label_containers = BTreeSet::new();
        let mut group_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for (idx, el) in doc.elements.iter().enumerate() {
            for g in &el.group_ids {
                assert!(is_valid_id(g));
                *group_counts.entry(g.as_str()).or_insert(0) += 1;
            }
            match &el.kind {
                StrictKind::Line(lin) | StrictKind::Arrow(lin) => {
                    assert!(lin.points.len() >= 2);
                    let (mut min_x, mut min_y, mut max_x, mut max_y) =
                        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
                    for &[px, py] in &lin.points {
                        assert!(px.is_finite() && py.is_finite());
                        min_x = min_x.min(px);
                        min_y = min_y.min(py);
                        max_x = max_x.max(px);
                        max_y = max_y.max(py);
                    }
                    assert!(min_x.abs() <= 1e-4, "points min_x={min_x}");
                    assert!(min_y.abs() <= 1e-4, "points min_y={min_y}");
                    let pw = max_x - min_x;
                    let ph = max_y - min_y;
                    assert!((el.transform.w - pw).abs() <= 1e-4, "w={} pw={pw}", el.transform.w);
                    assert!((el.transform.h - ph).abs() <= 1e-4, "h={} ph={ph}", el.transform.h);
                    assert!(matches!(lin.path.as_str(), "sharp" | "round" | "elbow" | "auto_route"));
                    for h in lin.start_head.iter().chain(lin.end_head.iter()) {
                        assert!(!h.is_empty());
                    }
                    for b in lin.start_binding.iter().chain(lin.end_binding.iter()) {
                        assert_ne!(b.target, el.id);
                        let &(_, target_kind) = id_pos.get(b.target.as_str()).expect("binding target exists");
                        assert!(matches!(
                            target_kind,
                            StrictKind::Rectangle | StrictKind::Diamond | StrictKind::Ellipse | StrictKind::Text(_)
                        ));
                        assert!(b.mode == "orbit" || b.mode == "inside");
                        assert!((0.0..=1.0).contains(&b.fixed_point[0]));
                        assert!((0.0..=1.0).contains(&b.fixed_point[1]));
                    }
                }
                StrictKind::Text(t) => {
                    assert!(t.content.chars().count() <= 1_000_000);
                    assert!(matches!(t.font.family.as_str(), "gelpen" | "noto_sans" | "gelpen_serif" | "vanilla_extract" | "plex_sans"));
                    assert!(matches!(t.font.weight.as_str(), "light" | "regular" | "heavy"));
                    assert!(matches!(t.font.align.as_str(), "left" | "center" | "right"));
                    assert!(matches!(t.font.vertical_align.as_str(), "top" | "middle" | "bottom"));
                    assert!(matches!(t.font.inline_math.as_str(), "auto" | "off"));
                    let _ = (t.auto_resize, t.label_position);
                    assert!(t.font.size > 0.0 && t.font.size <= MAX_FONT_SIZE);
                    assert!(t.font.line_height > 0.0 && t.font.line_height <= 10.0);
                    if let Some(cid) = &t.container_id {
                        assert_ne!(cid, &el.id);
                        assert!(label_containers.insert(cid.as_str()), "two labels on {cid}");
                        let &(cidx, ckind) = id_pos.get(cid.as_str()).expect("container exists");
                        assert!(idx > cidx, "label {idx} sits below container {cidx}");
                        assert!(matches!(
                            ckind,
                            StrictKind::Rectangle | StrictKind::Diamond | StrictKind::Ellipse | StrictKind::Arrow(_)
                        ));
                    }
                }
                _ => {}
            }
        }
        for (g, count) in group_counts {
            assert!(count >= 2, "singleton group {g}");
        }
        doc
    }

    #[test]
    fn converts_all_15_diagram_families_valid_under_strict_drafftink_schema() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let fixtures = [
            ("examples/checkout.mmd", None),
            ("examples/extreme/c4-fintech-mega.mmd", Some("circuit")),
            ("examples/mindmap-architecture.mmd", None),
            ("examples/complex/payment-3ds-sequence.mmd", None),
            ("examples/complex/saas-billing-er.mmd", None),
            ("examples/shapes-class.mmd", None),
            ("examples/complex/platform-roadmap-timeline.mmd", None),
            ("examples/complex/cloud-platform-layers.json", None),
            ("examples/complex/release-gantt.mmd", None),
            ("examples/complex/traffic-funnel-sankey.mmd", None),
            ("examples/complex/architecture-quadrant.mmd", None),
            ("examples/complex/release-gitgraph.mmd", None),
            ("examples/families/payments-delta.json", None),
            ("examples/families/order-swimlane.mmd", None),
            ("examples/families/tcp-header-packet.mmd", None),
            ("examples/families/revenue-xychart.mmd", None),
            ("examples/families/traffic-pie.mmd", None),
        ];

        for (rel, preset) in fixtures {
            let input = std::fs::read_to_string(root.join(rel)).unwrap();
            let doc: DiagramDocument =
                parse_auto_document(&input, MermaidParseOptions::default()).unwrap();
            let opts = preset.map(|p| RenderOptions {
                preset: Some(p.to_string()),
                ..Default::default()
            });
            let out = doc
                .render(OutputFormat::Drafftink, opts.as_ref(), Some(rel))
                .expect(rel);
            let parsed = assert_valid_drafftink_doc(&out);
            assert!(!parsed.elements.is_empty(), "{rel} produced 0 elements");
        }
    }

    #[test]
    fn normalizes_negative_points_zindex_collisions_and_double_labels() {
        let raw_exc = r##"{
            "type": "excalidraw",
            "version": 2,
            "appState": { "viewBackgroundColor": "#123" },
            "elements": [
                { "id": "lbl-early", "type": "text", "x": 10, "y": 10, "width": 50, "height": 20, "strokeColor": "#abc", "backgroundColor": "transparent", "text": "Box $10", "containerId": "box/1", "groupIds": ["g-solo"] },
                { "id": "lbl-second", "type": "text", "x": 10, "y": 30, "width": 50, "height": 18, "strokeColor": "#000", "backgroundColor": "transparent", "text": "Second label", "containerId": "box/1" },
                { "id": "box/1", "type": "rectangle", "x": 100, "y": 100, "width": 120, "height": 60, "strokeColor": "#112233", "backgroundColor": "#fafafa", "roundness": { "type": 3 }, "groupIds": ["g-solo", "g-pair"] },
                { "id": "neg-arr", "type": "arrow", "x": 220, "y": 130, "width": 80, "height": 1, "strokeColor": "#333", "backgroundColor": "transparent", "points": [[0, 0], [-40, -20], [50, -20]], "elbowed": true, "endArrowhead": "arrow", "startBinding": { "elementId": "box/1" }, "groupIds": ["g-pair"] }
            ]
        }"##;

        let out = render_drafftink_from_excalidraw_json(raw_exc, Some("  Test\nDoc  ")).unwrap();
        let doc = assert_valid_drafftink_doc(&out);
        assert_eq!(doc.name, "TestDoc");
        assert_eq!(doc.background, "#112233");
        let arr = doc
            .elements
            .iter()
            .find(|e| e.id.ends_with("neg-arr"))
            .expect("neg-arr present");
        assert_eq!(arr.transform.x, 180.0);
        assert_eq!(arr.transform.y, 110.0);
        assert_eq!(arr.transform.w, 90.0);
        assert_eq!(arr.transform.h, 20.0);
        assert!(arr.group_ids.len() == 1 && arr.group_ids[0].ends_with("g-pair"));
        if let StrictKind::Arrow(lin) = &arr.kind {
            assert_eq!(lin.points, vec![[40.0, 20.0], [0.0, 0.0], [90.0, 0.0]]);
            assert_eq!(lin.path, "elbow");
            assert_eq!(lin.head_size, Some(11.0));
        } else {
            panic!("expected arrow");
        }
    }

    #[test]
    fn enforces_er_layering_swimlane_centering_light_palette_and_disjoint_doc_ids() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();

        // 1. Dark preset exported as Drafft.ink emits light-space palette so Drafft.ink dark mode inverts once cleanly.
        let fintech_src = std::fs::read_to_string(root.join("examples/extreme/c4-fintech-mega.mmd")).unwrap();
        let fintech_doc = parse_auto_document(&fintech_src, MermaidParseOptions::default()).unwrap();
        let dark_opts = RenderOptions {
            preset: Some("circuit".to_string()),
            ..Default::default()
        };
        let fintech_dark_df = fintech_doc
            .render(OutputFormat::Drafftink, Some(&dark_opts), None)
            .unwrap();
        let fintech_parsed = assert_valid_drafftink_doc(&fintech_dark_df);
        assert_eq!(fintech_parsed.background, "#f4f7fb");

        // 1b. Light c4 mega detaches all shape container_ids, uses !auto_resize on centered text, and pairs & centers rect/pill labels.
        let light_opts = RenderOptions {
            preset: Some("c4".to_string()),
            ..Default::default()
        };
        let fintech_light_df = fintech_doc
            .render(OutputFormat::Drafftink, Some(&light_opts), None)
            .unwrap();
        let fintech_light = assert_valid_drafftink_doc(&fintech_light_df);
        for el in &fintech_light.elements {
            if let StrictKind::Text(t) = &el.kind {
                assert_eq!(t.container_id, None, "shape labels should be detached in {}", el.id);
                if t.font.align == "center" {
                    assert!(!t.auto_resize, "centered text {} must have auto_resize = false", el.id);
                }
            }
        }
        for (shape_suffix, txt_suffix, desc) in [
            ("sec0-node-0", "sec0-node-txt-0", "Retail Customer"),
            ("sec0-pill-23", "sec0-pill-txt-23", "Chargeback webhook"),
        ] {
            let s_idx = fintech_light
                .elements
                .iter()
                .position(|e| e.id.ends_with(shape_suffix))
                .expect(desc);
            let t_idx = fintech_light
                .elements
                .iter()
                .position(|e| e.id.ends_with(txt_suffix))
                .expect(desc);
            let s = &fintech_light.elements[s_idx];
            let t = &fintech_light.elements[t_idx];
            assert!(t_idx > s_idx, "{desc}: text z-index must be above shape");
            assert!(!s.group_ids.is_empty() && s.group_ids == t.group_ids, "{desc}: shared pair group_ids missing");
            let s_cx = s.transform.x + s.transform.w / 2.0;
            let t_cx = t.transform.x + t.transform.w / 2.0;
            let s_cy = s.transform.y + s.transform.h / 2.0;
            let t_cy = t.transform.y + t.transform.h / 2.0;
            assert!((s_cx - t_cx).abs() < 1.0, "{desc} x off-center: s_cx={s_cx} t_cx={t_cx}");
            assert!((s_cy - t_cy).abs() < 1.0, "{desc} y off-center: s_cy={s_cy} t_cy={t_cy}");
        }

        // 2. ER headers sit strictly below their title texts and card bodies start below header bars.
        let er_src = std::fs::read_to_string(root.join("examples/extreme/enterprise-erp-er.mmd")).unwrap();
        let er_doc = parse_auto_document(&er_src, MermaidParseOptions::default()).unwrap();
        let er_df = er_doc.render(OutputFormat::Drafftink, None, None).unwrap();
        let er_parsed = assert_valid_drafftink_doc(&er_df);
        let hdr_idx = er_parsed
            .elements
            .iter()
            .position(|e| e.id.ends_with("er-node-hdr-0"))
            .unwrap();
        let hdr_txt_idx = er_parsed
            .elements
            .iter()
            .position(|e| e.id.ends_with("er-node-hdr-txt-0"))
            .unwrap();
        let body_txt_idx = er_parsed
            .elements
            .iter()
            .position(|e| e.id.ends_with("er-node-txt-0"))
            .unwrap();
        assert!(hdr_txt_idx > hdr_idx, "ER header text must render above header rect");
        assert!(body_txt_idx > hdr_idx, "ER body text must render above header rect");
        let hdr = &er_parsed.elements[hdr_idx];
        let body_txt = &er_parsed.elements[body_txt_idx];
        assert!(body_txt.transform.y >= hdr.transform.y + hdr.transform.h, "ER body text overlaps header");

        // 3. Swimlane circle "Shipped" text stays vertically centered and detached from narrow ellipse wrapping.
        let swim_src = std::fs::read_to_string(root.join("examples/families/order-swimlane.mmd")).unwrap();
        let swim_doc = parse_auto_document(&swim_src, MermaidParseOptions::default()).unwrap();
        let swim_df = swim_doc.render(OutputFormat::Drafftink, None, None).unwrap();
        let swim_parsed = assert_valid_drafftink_doc(&swim_df);
        let circle = swim_parsed
            .elements
            .iter()
            .find(|e| e.id.ends_with("swim-node-8"))
            .unwrap();
        let shipped = swim_parsed
            .elements
            .iter()
            .find(|e| e.id.ends_with("swim-node-txt-8"))
            .unwrap();
        let c_cy = circle.transform.y + circle.transform.h / 2.0;
        let t_cy = shipped.transform.y + shipped.transform.h / 2.0;
        assert!((c_cy - t_cy).abs() < 2.0, "Shipped not vertically centered: c_cy={c_cy} t_cy={t_cy}");
        if let StrictKind::Text(t) = &shipped.kind {
            assert_eq!(t.container_id, None, "narrow circle label should be unbound so it never wraps");
            assert!(!t.auto_resize, "centered detached label uses fixed-width box so align=center centers across w");
        } else {
            panic!("expected text");
        }
        assert!(!circle.group_ids.is_empty() && circle.group_ids == shipped.group_ids);

        // 4. Two distinct documents produce disjoint IDs (zero cross-tab fragment cache collision).
        let er_ids: BTreeSet<&str> = er_parsed.elements.iter().map(|e| e.id.as_str()).collect();
        let swim_ids: BTreeSet<&str> = swim_parsed.elements.iter().map(|e| e.id.as_str()).collect();
        assert!(er_ids.is_disjoint(&swim_ids));
    }
}
