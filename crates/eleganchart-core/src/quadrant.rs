use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, rects_overlap, round4, text_width, wrap_text, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{EditorialPhaseColor, EditorialTone, Rect};
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc, HexPalette};
use crate::parse_util::{
    non_empty, slugify_ident, split_quoted_delims, strip_inline_comment, strip_quotes,
};
use crate::profiles::{
    resolve_render_options, LayoutDensity, RenderOptions, ResolvedRenderOptions,
};
use crate::svg_util::{next_svg_seq, push_svg_preamble, SvgHeaderSpec};

fn default_quadrant_kind() -> String {
    "quadrant".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct QuadrantLabels {
    #[serde(default)]
    pub q1: String,
    #[serde(default)]
    pub q2: String,
    #[serde(default)]
    pub q3: String,
    #[serde(default)]
    pub q4: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuadrantPoint {
    pub id: String,
    pub label: String,
    pub x: f64,
    pub y: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuadrantDiagram {
    #[serde(default = "default_quadrant_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub x_axis_low: String,
    pub x_axis_high: String,
    pub y_axis_low: String,
    pub y_axis_high: String,
    pub quadrants: QuadrantLabels,
    pub points: Vec<QuadrantPoint>,
}

fn slugify_quadrant_id(raw: &str) -> String {
    slugify_ident(raw, "quadrant", "q_")
}

fn unique_point_id(base: &str, used: &mut BTreeSet<String>) -> String {
    let slug = slugify_quadrant_id(base);
    if used.insert(slug.clone()) {
        return slug;
    }
    let mut idx = 2usize;
    loop {
        let cand = format!("{slug}_{idx}");
        if used.insert(cand.clone()) {
            return cand;
        }
        idx += 1;
    }
}

fn hex_to_style(raw: &str) -> (Option<EditorialTone>, Option<EditorialPhaseColor>) {
    let hex = raw.trim().trim_start_matches('#');
    let (r, g, b) = if hex.len() == 6 {
        let Ok(rv) = u8::from_str_radix(&hex[0..2], 16) else {
            return (None, None);
        };
        let Ok(gv) = u8::from_str_radix(&hex[2..4], 16) else {
            return (None, None);
        };
        let Ok(bv) = u8::from_str_radix(&hex[4..6], 16) else {
            return (None, None);
        };
        (rv as f64 / 255.0, gv as f64 / 255.0, bv as f64 / 255.0)
    } else if hex.len() == 3 {
        let Ok(rv) = u8::from_str_radix(&hex[0..1], 16) else {
            return (None, None);
        };
        let Ok(gv) = u8::from_str_radix(&hex[1..2], 16) else {
            return (None, None);
        };
        let Ok(bv) = u8::from_str_radix(&hex[2..3], 16) else {
            return (None, None);
        };
        ((rv * 17) as f64 / 255.0, (gv * 17) as f64 / 255.0, (bv * 17) as f64 / 255.0)
    } else {
        return (None, None);
    };

    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta < 0.08 {
        return (Some(EditorialTone::Muted), None);
    }
    let hue = if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };

    if !(15.0..340.0).contains(&hue) {
        (Some(EditorialTone::Focal), None)
    } else if hue < 38.0 {
        (None, Some(EditorialPhaseColor::Orange))
    } else if hue < 65.0 {
        (Some(EditorialTone::Warn), None)
    } else if hue < 168.0 {
        (Some(EditorialTone::Closed), None)
    } else if hue < 195.0 {
        (None, Some(EditorialPhaseColor::Teal))
    } else if hue < 245.0 {
        (Some(EditorialTone::Link), None)
    } else if hue < 295.0 {
        (None, Some(EditorialPhaseColor::Purple))
    } else {
        (None, Some(EditorialPhaseColor::Pink))
    }
}

fn split_axis_labels(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let Some((left, right)) = trimmed.split_once("-->") {
        return (strip_quotes(left), strip_quotes(right));
    }
    if let Some((left, right)) = trimmed.split_once("->") {
        return (strip_quotes(left), strip_quotes(right));
    }
    (strip_quotes(trimmed), String::new())
}

fn find_point_colon_bracket(line: &str) -> Option<(usize, usize)> {
    let mut quote: Option<char> = None;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            i += 1;
            continue;
        }
        if ch == ':' {
            let rest = &line[i + 1..];
            let trimmed_start = rest.trim_start();
            if trimmed_start.starts_with('[') {
                let ws_len = rest.len() - trimmed_start.len();
                return Some((i, i + 1 + ws_len));
            }
        }
        i += 1;
    }
    None
}

fn validate_unit_coord(v: f64, axis: &str, line_no: usize) -> Result<f64, String> {
    if !v.is_finite() {
        return Err(format!(
            "Line {line_no}: {axis} coordinate must be a finite number."
        ));
    }
    if !(0.0..=1.0).contains(&v) {
        return Err(format!(
            "Line {line_no}: {axis} coordinate {v} is outside [0.0, 1.0]."
        ));
    }
    Ok(v)
}

pub fn parse_mermaid_quadrant(input: &str) -> Result<QuadrantDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();

    let mut i = 0usize;
    let mut title: Option<String> = None;
    let mut subtitle: Option<String> = None;
    let mut explicit_id: Option<String> = None;
    let mut header_idx: Option<usize> = None;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" && header_idx.is_none() {
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                let fm = lines[i].trim();
                if fm == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                if let Some((k, v)) = fm.split_once(':') {
                    match k.trim().to_ascii_lowercase().as_str() {
                        "title" => {
                            let val = strip_quotes(v);
                            if !val.is_empty() {
                                title = Some(val);
                            }
                        }
                        "subtitle" => {
                            let val = strip_quotes(v);
                            if !val.is_empty() {
                                subtitle = Some(val);
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
            if !closed {
                return Err("Unclosed YAML frontmatter \"---\" block.".to_string());
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            let dir = rest.trim();
            if let Some(t) = dir.strip_prefix("title:").or_else(|| dir.strip_prefix("title ")) {
                let val = strip_quotes(t);
                if !val.is_empty() {
                    title = Some(val);
                }
            } else if let Some(s) = dir
                .strip_prefix("subtitle:")
                .or_else(|| dir.strip_prefix("subtitle "))
            {
                let val = strip_quotes(s);
                if !val.is_empty() {
                    subtitle = Some(val);
                }
            } else if let Some(id_val) = dir.strip_prefix("id:") {
                let val = strip_quotes(id_val);
                if !val.is_empty() {
                    explicit_id = Some(val);
                }
            }
            i += 1;
            continue;
        }
        header_idx = Some(i);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err("Empty Mermaid quadrantChart input.".to_string());
    };
    let header_clean = strip_inline_comment(lines[h_idx]).0.trim();
    if !header_clean.eq_ignore_ascii_case("quadrantchart") {
        return Err(format!(
            "Line {}: expected \"quadrantChart\" header, found \"{header_clean}\".",
            h_idx + 1
        ));
    }

    let mut x_axis_low = String::new();
    let mut x_axis_high = String::new();
    let mut y_axis_low = String::new();
    let mut y_axis_high = String::new();
    let mut quadrants = QuadrantLabels::default();
    let mut points: Vec<QuadrantPoint> = Vec::new();
    let mut used_ids: BTreeSet<String> = BTreeSet::new();
    let mut class_defs: BTreeMap<String, (Option<f64>, Option<EditorialTone>, Option<EditorialPhaseColor>)> =
        BTreeMap::new();

    for (offset, raw_line) in lines[h_idx + 1..].iter().enumerate() {
        let line_no = h_idx + 2 + offset;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            let dir = rest.trim();
            if let Some(t) = dir.strip_prefix("title:") {
                let val = strip_quotes(t);
                if !val.is_empty() {
                    title = Some(val);
                }
            } else if let Some(s) = dir.strip_prefix("subtitle:") {
                let val = strip_quotes(s);
                if !val.is_empty() {
                    subtitle = Some(val);
                }
            }
            continue;
        }

        let clean = strip_inline_comment(trimmed).0.trim();
        if clean.is_empty() {
            continue;
        }
        let lower = clean.to_ascii_lowercase();

        if lower == "title" || lower.starts_with("title ") || lower.starts_with("title\t") {
            let val = strip_quotes(&clean[5..]);
            if !val.is_empty() {
                title = Some(val);
            }
            continue;
        }
        if lower.starts_with("subtitle ") || lower.starts_with("subtitle\t") {
            let val = strip_quotes(&clean[8..]);
            if !val.is_empty() {
                subtitle = Some(val);
            }
            continue;
        }
        if lower.starts_with("x-axis ") || lower.starts_with("x-axis\t") {
            let (lo, hi) = split_axis_labels(&clean[6..]);
            x_axis_low = lo;
            x_axis_high = hi;
            continue;
        }
        if lower.starts_with("y-axis ") || lower.starts_with("y-axis\t") {
            let (lo, hi) = split_axis_labels(&clean[6..]);
            y_axis_low = lo;
            y_axis_high = hi;
            continue;
        }
        if lower.starts_with("quadrant-1 ") || lower.starts_with("quadrant-1\t") {
            quadrants.q1 = strip_quotes(&clean[10..]);
            continue;
        }
        if lower.starts_with("quadrant-2 ") || lower.starts_with("quadrant-2\t") {
            quadrants.q2 = strip_quotes(&clean[10..]);
            continue;
        }
        if lower.starts_with("quadrant-3 ") || lower.starts_with("quadrant-3\t") {
            quadrants.q3 = strip_quotes(&clean[10..]);
            continue;
        }
        if lower.starts_with("quadrant-4 ") || lower.starts_with("quadrant-4\t") {
            quadrants.q4 = strip_quotes(&clean[10..]);
            continue;
        }
        if lower.starts_with("classdef ") {
            let rest = clean[8..].trim();
            if let Some((cname, style_str)) = rest.split_once(char::is_whitespace) {
                let mut radius = None;
                let mut tone = None;
                let mut phase = None;
                for item in split_quoted_delims(style_str, &[',']) {
                    if let Some((k, v)) = item.split_once(':') {
                        match k.trim().to_ascii_lowercase().as_str() {
                            "radius" => {
                                if let Ok(r) = v.trim().parse::<f64>() {
                                    if r.is_finite() && r > 0.0 {
                                        radius = Some(r);
                                    }
                                }
                            }
                            "tone" => {
                                tone = EditorialTone::parse_alias(v);
                            }
                            "phase" => {
                                phase = EditorialPhaseColor::parse_alias(v);
                            }
                            "color" => {
                                let v = strip_quotes(v);
                                if let Some(t) = EditorialTone::parse_alias(&v) {
                                    tone = Some(t);
                                } else if let Some(p) = EditorialPhaseColor::parse_alias(&v) {
                                    phase = Some(p);
                                } else if v.starts_with('#') {
                                    let (ht, hp) = hex_to_style(&v);
                                    if ht.is_some() {
                                        tone = ht;
                                    }
                                    if hp.is_some() {
                                        phase = hp;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                class_defs.insert(cname.trim().to_string(), (radius, tone, phase));
            }
            continue;
        }

        if let Some((colon_idx, bracket_idx)) = find_point_colon_bracket(clean) {
            let raw_label = clean[..colon_idx].trim();
            let (label_part, class_name) = if let Some((lbl, cls)) = raw_label.rsplit_once(":::") {
                (lbl.trim(), Some(cls.trim()))
            } else {
                (raw_label, None)
            };
            let label = strip_quotes(label_part);
            if label.is_empty() {
                return Err(format!("Line {line_no}: quadrant point label cannot be empty."));
            }

            let after_bracket = &clean[bracket_idx + 1..];
            let Some(close_idx) = after_bracket.find(']') else {
                return Err(format!(
                    "Line {line_no}: unclosed coordinate bracket \"[\" in point \"{label}\"."
                ));
            };
            let coords_raw = &after_bracket[..close_idx];
            let parts: Vec<&str> = coords_raw.split(',').collect();
            if parts.len() != 2 {
                return Err(format!(
                    "Line {line_no}: point \"{label}\" must specify exactly [x, y] coordinates."
                ));
            }
            let x = parts[0].trim().parse::<f64>().map_err(|_| {
                format!(
                    "Line {line_no}: invalid x coordinate \"{}\" in point \"{label}\".",
                    parts[0].trim()
                )
            })?;
            let y = parts[1].trim().parse::<f64>().map_err(|_| {
                format!(
                    "Line {line_no}: invalid y coordinate \"{}\" in point \"{label}\".",
                    parts[1].trim()
                )
            })?;
            let x = validate_unit_coord(x, "x", line_no)?;
            let y = validate_unit_coord(y, "y", line_no)?;

            let mut radius: Option<f64> = None;
            let mut tone: Option<EditorialTone> = None;
            let mut phase_color: Option<EditorialPhaseColor> = None;
            let mut note: Option<String> = None;

            if let Some(cls) = class_name {
                if let Some((cr, ct, cp)) = class_defs.get(cls) {
                    radius = *cr;
                    tone = *ct;
                    phase_color = *cp;
                } else if let Some(t) = EditorialTone::parse_alias(cls) {
                    tone = Some(t);
                } else if let Some(p) = EditorialPhaseColor::parse_alias(cls) {
                    phase_color = Some(p);
                }
            }

            let tail = after_bracket[close_idx + 1..].trim().trim_start_matches(',');
            if !tail.is_empty() {
                for item in split_quoted_delims(tail, &[',']) {
                    let Some((k, v)) = item.split_once(':') else {
                        return Err(format!(
                            "Line {line_no}: invalid point attribute \"{item}\" in point \"{label}\"."
                        ));
                    };
                    let key = k.trim().to_ascii_lowercase();
                    let val = strip_quotes(v);
                    match key.as_str() {
                        "radius" => {
                            let r = val.parse::<f64>().map_err(|_| {
                                format!("Line {line_no}: invalid radius \"{val}\" in point \"{label}\".")
                            })?;
                            if !r.is_finite() || r <= 0.0 {
                                return Err(format!(
                                    "Line {line_no}: radius must be positive in point \"{label}\"."
                                ));
                            }
                            radius = Some(r);
                        }
                        "tone" => {
                            tone = Some(EditorialTone::parse_alias(&val).ok_or_else(|| {
                                format!("Line {line_no}: unknown tone \"{val}\" in point \"{label}\".")
                            })?);
                        }
                        "phase" | "phasecolor" | "phase_color" => {
                            phase_color = Some(EditorialPhaseColor::parse_alias(&val).ok_or_else(|| {
                                format!(
                                    "Line {line_no}: unknown phase color \"{val}\" in point \"{label}\"."
                                )
                            })?);
                        }
                        "color" => {
                            if let Some(t) = EditorialTone::parse_alias(&val) {
                                tone = Some(t);
                            } else if let Some(p) = EditorialPhaseColor::parse_alias(&val) {
                                phase_color = Some(p);
                            } else if val.starts_with('#') {
                                let (ht, hp) = hex_to_style(&val);
                                if ht.is_some() {
                                    tone = ht;
                                }
                                if hp.is_some() {
                                    phase_color = hp;
                                }
                            }
                        }
                        "note" => {
                            if !val.is_empty() {
                                note = Some(val);
                            }
                        }
                        "stroke-color" | "stroke-width" => {}
                        _ => {
                            return Err(format!(
                                "Line {line_no}: unsupported point attribute \"{key}\" in point \"{label}\"."
                            ));
                        }
                    }
                }
            }

            let id = unique_point_id(&label, &mut used_ids);
            points.push(QuadrantPoint {
                id,
                label,
                x,
                y,
                radius,
                tone,
                phase_color,
                note,
            });
            continue;
        }

        return Err(format!(
            "Line {line_no}: unsupported quadrantChart syntax \"{clean}\"."
        ));
    }

    let id = explicit_id
        .or_else(|| title.as_deref().map(slugify_quadrant_id))
        .unwrap_or_else(|| "quadrant".to_string());

    Ok(QuadrantDiagram {
        kind: default_quadrant_kind(),
        id,
        title,
        subtitle,
        x_axis_low,
        x_axis_high,
        y_axis_low,
        y_axis_high,
        quadrants,
        points,
    })
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawAxis {
    #[serde(alias = "min", alias = "start")]
    low: Option<String>,
    #[serde(alias = "max", alias = "end")]
    high: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawQuadrants {
    #[serde(alias = "quadrant1", alias = "quadrant-1", alias = "1")]
    q1: Option<String>,
    #[serde(alias = "quadrant2", alias = "quadrant-2", alias = "2")]
    q2: Option<String>,
    #[serde(alias = "quadrant3", alias = "quadrant-3", alias = "3")]
    q3: Option<String>,
    #[serde(alias = "quadrant4", alias = "quadrant-4", alias = "4")]
    q4: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawQuadrantPoint {
    #[serde(default)]
    id: Option<String>,
    #[serde(alias = "name")]
    label: String,
    x: f64,
    y: f64,
    #[serde(default)]
    radius: Option<f64>,
    #[serde(default)]
    tone: Option<String>,
    #[serde(default, alias = "phase_color")]
    phase_color: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawQuadrantDiagram {
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    subtitle: Option<String>,
    #[serde(default, alias = "x_axis_low")]
    x_axis_low: Option<String>,
    #[serde(default, alias = "x_axis_high")]
    x_axis_high: Option<String>,
    #[serde(default, alias = "y_axis_low")]
    y_axis_low: Option<String>,
    #[serde(default, alias = "y_axis_high")]
    y_axis_high: Option<String>,
    #[serde(default, alias = "x_axis")]
    x_axis: Option<RawAxis>,
    #[serde(default, alias = "y_axis")]
    y_axis: Option<RawAxis>,
    #[serde(default)]
    quadrants: RawQuadrants,
    points: Vec<RawQuadrantPoint>,
}

pub fn parse_json_quadrant(val: &Value) -> Result<QuadrantDiagram, String> {
    let raw = RawQuadrantDiagram::deserialize(val)
        .map_err(|e| format!("Invalid quadrant JSON: {e}"))?;
    if let Some(kind) = raw.kind.as_deref() {
        if kind != "quadrant" {
            return Err(format!(
                "Expected quadrant JSON with kind \"quadrant\", found \"{kind}\"."
            ));
        }
    }
    let title = non_empty(raw.title);
    let subtitle = non_empty(raw.subtitle);
    let id = non_empty(raw.id)
        .or_else(|| title.as_deref().map(slugify_quadrant_id))
        .unwrap_or_else(|| "quadrant".to_string());
    let resolve_axis = |flat: Option<String>, nested: Option<String>| {
        non_empty(flat).or_else(|| non_empty(nested)).unwrap_or_default()
    };
    let (xa_low, xa_high) = raw.x_axis.map_or((None, None), |a| (a.low, a.high));
    let (ya_low, ya_high) = raw.y_axis.map_or((None, None), |a| (a.low, a.high));
    let quadrants = QuadrantLabels {
        q1: non_empty(raw.quadrants.q1).unwrap_or_default(),
        q2: non_empty(raw.quadrants.q2).unwrap_or_default(),
        q3: non_empty(raw.quadrants.q3).unwrap_or_default(),
        q4: non_empty(raw.quadrants.q4).unwrap_or_default(),
    };

    let mut points = Vec::with_capacity(raw.points.len());
    let mut used_ids = BTreeSet::new();
    for (idx, pt) in raw.points.into_iter().enumerate() {
        let label = pt.label.trim().to_string();
        if label.is_empty() {
            return Err(format!("Quadrant JSON: points[{idx}] requires a non-empty \"label\"."));
        }
        if !pt.x.is_finite() || !(0.0..=1.0).contains(&pt.x) {
            return Err(format!(
                "Quadrant JSON: points[{idx}] (\"{label}\") x={} must be finite and in [0.0, 1.0].",
                pt.x
            ));
        }
        if !pt.y.is_finite() || !(0.0..=1.0).contains(&pt.y) {
            return Err(format!(
                "Quadrant JSON: points[{idx}] (\"{label}\") y={} must be finite and in [0.0, 1.0].",
                pt.y
            ));
        }
        if let Some(r) = pt.radius {
            if !r.is_finite() || r <= 0.0 {
                return Err(format!(
                    "Quadrant JSON: points[{idx}] (\"{label}\") radius must be positive."
                ));
            }
        }
        let tone = non_empty(pt.tone)
            .map(|s| EditorialTone::parse_alias(&s).ok_or_else(|| format!("Quadrant JSON: points[{idx}] unknown tone \"{s}\".")))
            .transpose()?;
        let phase_color = non_empty(pt.phase_color)
            .map(|s| EditorialPhaseColor::parse_alias(&s).ok_or_else(|| format!("Quadrant JSON: points[{idx}] unknown phaseColor \"{s}\".")))
            .transpose()?;
        let id = match non_empty(pt.id) {
            Some(explicit) => {
                if !used_ids.insert(explicit.clone()) {
                    return Err(format!("Quadrant JSON: duplicate point id \"{explicit}\"."));
                }
                explicit
            }
            None => unique_point_id(&label, &mut used_ids),
        };
        points.push(QuadrantPoint {
            id,
            label,
            x: pt.x,
            y: pt.y,
            radius: pt.radius,
            tone,
            phase_color,
            note: non_empty(pt.note),
        });
    }

    Ok(QuadrantDiagram {
        kind: default_quadrant_kind(),
        id,
        title,
        subtitle,
        x_axis_low: resolve_axis(raw.x_axis_low, xa_low),
        x_axis_high: resolve_axis(raw.x_axis_high, xa_high),
        y_axis_low: resolve_axis(raw.y_axis_low, ya_low),
        y_axis_high: resolve_axis(raw.y_axis_high, ya_high),
        quadrants,
        points,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuadrantId {
    Q1,
    Q2,
    Q3,
    Q4,
}

impl QuadrantId {
    fn from_coords(x: f64, y: f64) -> Self {
        match (x >= 0.5, y >= 0.5) {
            (true, true) => QuadrantId::Q1,
            (false, true) => QuadrantId::Q2,
            (false, false) => QuadrantId::Q3,
            (true, false) => QuadrantId::Q4,
        }
    }

    fn tag(self) -> &'static str {
        match self {
            QuadrantId::Q1 => "Q1",
            QuadrantId::Q2 => "Q2",
            QuadrantId::Q3 => "Q3",
            QuadrantId::Q4 => "Q4",
        }
    }

    fn default_tone(self) -> EditorialTone {
        match self {
            QuadrantId::Q1 => EditorialTone::Closed,
            QuadrantId::Q2 => EditorialTone::Link,
            QuadrantId::Q3 => EditorialTone::Muted,
            QuadrantId::Q4 => EditorialTone::Warn,
        }
    }
}

#[derive(Debug, Clone)]
struct QuadrantBadgeLayout {
    quad: QuadrantId,
    tag: &'static str,
    label: String,
    rect: Rect,
}

#[derive(Debug, Clone)]
struct LayoutPoint {
    raw: QuadrantPoint,
    cx: f64,
    cy: f64,
    r: f64,
    quad: QuadrantId,
    label_lines: Vec<String>,
    coord_text: String,
    label_rect: Rect,
    leader_start: Option<(f64, f64)>,
    leader_end: Option<(f64, f64)>,
}

#[derive(Debug, Clone)]
struct QuadrantLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle_lines: Vec<String>,
    plot_rect: Rect,
    inner_pad: f64,
    mid_x: f64,
    mid_y: f64,
    x_low_lines: Vec<String>,
    x_high_lines: Vec<String>,
    y_high_lines: Vec<String>,
    y_low_lines: Vec<String>,
    badges: Vec<QuadrantBadgeLayout>,
    points: Vec<LayoutPoint>,
}

impl QuadrantLayout {
    fn map_x(&self, x: f64) -> f64 {
        let inner_w = self.plot_rect.w - 2.0 * self.inner_pad;
        round4(self.plot_rect.x + self.inner_pad + x.clamp(0.0, 1.0) * inner_w)
    }

    fn map_y(&self, y: f64) -> f64 {
        let inner_h = self.plot_rect.h - 2.0 * self.inner_pad;
        round4(self.plot_rect.y + self.plot_rect.h - self.inner_pad - y.clamp(0.0, 1.0) * inner_h)
    }
}

fn validate_diagram_numbers(diagram: &QuadrantDiagram) -> Result<(), String> {
    for p in &diagram.points {
        if !p.x.is_finite() || !p.y.is_finite() {
            return Err(format!(
                "Point \"{}\" has non-finite coordinates ({}, {}).",
                p.label, p.x, p.y
            ));
        }
        if let Some(r) = p.radius {
            if !r.is_finite() || r <= 0.0 {
                return Err(format!(
                    "Point \"{}\" has invalid radius ({r}).",
                    p.label
                ));
            }
        }
    }
    Ok(())
}

fn nearest_point_on_rect(px: f64, py: f64, r: Rect) -> (f64, f64) {
    let nx = px.clamp(r.x, r.x + r.w);
    let ny = py.clamp(r.y, r.y + r.h);
    (round4(nx), round4(ny))
}

fn rect_overlap_area(a: Rect, b: Rect) -> f64 {
    let x_ov = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let y_ov = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if x_ov > 0.0 && y_ov > 0.0 {
        x_ov * y_ov
    } else {
        0.0
    }
}

fn layout_quadrant(
    diagram: &QuadrantDiagram,
    resolved: &ResolvedRenderOptions,
) -> Result<QuadrantLayout, String> {
    validate_diagram_numbers(diagram)?;

    let (base_pw, base_ph) = match resolved.density {
        LayoutDensity::Compact => (600.0, 460.0),
        LayoutDensity::Balanced => (680.0, 520.0),
        LayoutDensity::Spacious => (780.0, 600.0),
    };
    let inner_pad = 22.0;

    let title = diagram
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let subtitle_lines = diagram
        .subtitle
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| wrap_text(s, 84, 2))
        .unwrap_or_default();

    let header_h = match (&title, subtitle_lines.is_empty()) {
        (Some(_), false) => 56.0 + (subtitle_lines.len() as f64) * 16.0,
        (Some(_), true) => 52.0,
        (None, false) => 26.0 + (subtitle_lines.len() as f64) * 16.0,
        (None, true) => 16.0,
    };

    let x_low_lines = if diagram.x_axis_low.trim().is_empty() {
        Vec::new()
    } else {
        wrap_text(&diagram.x_axis_low, 22, 3)
    };
    let x_high_lines = if diagram.x_axis_high.trim().is_empty() {
        Vec::new()
    } else {
        wrap_text(&diagram.x_axis_high, 22, 3)
    };
    let y_high_lines = if diagram.y_axis_high.trim().is_empty() {
        Vec::new()
    } else {
        wrap_text(&diagram.y_axis_high, 32, 2)
    };
    let y_low_lines = if diagram.y_axis_low.trim().is_empty() {
        Vec::new()
    } else {
        wrap_text(&diagram.y_axis_low, 32, 2)
    };

    let max_line_w = |lines: &[String]| -> f64 {
        lines
            .iter()
            .map(|l| text_width(l, 11.0, false, 0.01))
            .fold(0.0_f64, f64::max)
    };
    let left_gutter = ceil4((max_line_w(&x_low_lines) + 46.0).max(60.0));
    let right_gutter = ceil4((max_line_w(&x_high_lines) + 42.0).max(52.0));
    let top_axis_h = if y_high_lines.is_empty() {
        26.0
    } else {
        26.0 + (y_high_lines.len() as f64) * 15.0
    };
    let bottom_axis_h = if y_low_lines.is_empty() {
        36.0
    } else {
        40.0 + (y_low_lines.len() as f64) * 15.0
    };

    let plot_x = left_gutter;
    let plot_y = header_h + top_axis_h;
    let plot_rect = Rect {
        x: plot_x,
        y: plot_y,
        w: base_pw,
        h: base_ph,
    };
    let svg_w = ceil4(plot_x + base_pw + right_gutter);
    let svg_h = ceil4(plot_y + base_ph + bottom_axis_h);
    let mid_x = round4(plot_x + base_pw / 2.0);
    let mid_y = round4(plot_y + base_ph / 2.0);

    // Quadrant corner badges
    let mut badges: Vec<QuadrantBadgeLayout> = Vec::new();
    let badge_specs = [
        (QuadrantId::Q1, diagram.quadrants.q1.trim()),
        (QuadrantId::Q2, diagram.quadrants.q2.trim()),
        (QuadrantId::Q3, diagram.quadrants.q3.trim()),
        (QuadrantId::Q4, diagram.quadrants.q4.trim()),
    ];
    for (quad, lbl) in badge_specs {
        if lbl.is_empty() {
            continue;
        }
        let tag = quad.tag();
        let tag_w = text_width(tag, 8.5, true, 0.06) + 10.0;
        let lbl_w = text_width(lbl, 10.5, false, 0.01);
        let bw = ceil4(tag_w + lbl_w + 20.0).min(base_pw * 0.44);
        let bh = 24.0;
        let pad = 10.0;
        let (bx, by) = match quad {
            QuadrantId::Q1 => (plot_x + base_pw - pad - bw, plot_y + pad),
            QuadrantId::Q2 => (plot_x + pad, plot_y + pad),
            QuadrantId::Q3 => (plot_x + pad, plot_y + base_ph - pad - bh),
            QuadrantId::Q4 => (plot_x + base_pw - pad - bw, plot_y + base_ph - pad - bh),
        };
        badges.push(QuadrantBadgeLayout {
            quad,
            tag,
            label: lbl.to_string(),
            rect: Rect {
                x: round4(bx),
                y: round4(by),
                w: bw,
                h: bh,
            },
        });
    }

    let badge_rects: Vec<Rect> = badges.iter().map(|b| b.rect).collect();

    // Build initial point geometry
    struct RawGeo {
        idx: usize,
        raw: QuadrantPoint,
        x_clamped: f64,
        y_clamped: f64,
        cx: f64,
        cy: f64,
        r: f64,
        quad: QuadrantId,
        dot_rect: Rect,
        label_lines: Vec<String>,
        coord_text: String,
        bw: f64,
        bh: f64,
    }

    let inner_w = base_pw - 2.0 * inner_pad;
    let inner_h = base_ph - 2.0 * inner_pad;
    let mut raw_geos: Vec<RawGeo> = Vec::with_capacity(diagram.points.len());

    for (idx, p) in diagram.points.iter().enumerate() {
        let xc = p.x.clamp(0.0, 1.0);
        let yc = p.y.clamp(0.0, 1.0);
        let cx = round4(plot_x + inner_pad + xc * inner_w);
        let cy = round4(plot_y + base_ph - inner_pad - yc * inner_h);
        let r = p.radius.unwrap_or(7.0).clamp(4.0, 22.0);
        let outer_r = r + 4.5;
        let dot_rect = Rect {
            x: round4(cx - outer_r),
            y: round4(cy - outer_r),
            w: round4(outer_r * 2.0),
            h: round4(outer_r * 2.0),
        };
        let label_lines = wrap_text(&p.label, 22, 2);
        let coord_text = format!("{:.2}, {:.2}", xc, yc);
        let title_w = label_lines
            .iter()
            .map(|l| text_width(l, 11.0, false, 0.0))
            .fold(0.0_f64, f64::max);
        let coord_w = text_width(&coord_text, 8.5, true, 0.02) + 8.0;
        let bw = ceil4(title_w.max(coord_w) + 16.0).max(72.0);
        let bh = ceil4(8.0 + (label_lines.len() as f64) * 14.0 + 16.0);
        raw_geos.push(RawGeo {
            idx,
            raw: p.clone(),
            x_clamped: xc,
            y_clamped: yc,
            cx,
            cy,
            r,
            quad: QuadrantId::from_coords(xc, yc),
            dot_rect,
            label_lines,
            coord_text,
            bw,
            bh,
        });
    }

    let dot_rects: Vec<Rect> = raw_geos.iter().map(|g| g.dot_rect).collect();

    // Sort placement order: dense clusters and corner-constrained points first
    let mut order: Vec<usize> = (0..raw_geos.len()).collect();
    order.sort_by(|&a, &b| {
        let ga = &raw_geos[a];
        let gb = &raw_geos[b];
        let neighbors_a = raw_geos
            .iter()
            .filter(|o| o.idx != ga.idx && (o.cx - ga.cx).hypot(o.cy - ga.cy) < 120.0)
            .count();
        let neighbors_b = raw_geos
            .iter()
            .filter(|o| o.idx != gb.idx && (o.cx - gb.cx).hypot(o.cy - gb.cy) < 120.0)
            .count();
        let edge_a = (ga.x_clamped - 0.5).abs().max((ga.y_clamped - 0.5).abs());
        let edge_b = (gb.x_clamped - 0.5).abs().max((gb.y_clamped - 0.5).abs());
        neighbors_b
            .cmp(&neighbors_a)
            .then_with(|| edge_b.partial_cmp(&edge_a).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| ga.idx.cmp(&gb.idx))
    });

    // Greedy 8-direction + radial ring label placement
    let mut placed_rects: Vec<Rect> = Vec::with_capacity(raw_geos.len());
    let mut placed_by_idx: Vec<Option<(Rect, Option<(f64, f64)>, Option<(f64, f64)>)>> =
        vec![None; raw_geos.len()];

    let plot_bounds = Rect {
        x: plot_x + 4.0,
        y: plot_y + 4.0,
        w: base_pw - 8.0,
        h: base_ph - 8.0,
    };
    let canvas_bounds = Rect {
        x: 8.0,
        y: plot_y + 2.0,
        w: svg_w - 16.0,
        h: svg_h - plot_y - 14.0,
    };

    let candidate_rect_at = |g: &RawGeo, angle_rad: f64, gap: f64| -> Rect {
        let mr = g.r + 4.5;
        let dx = angle_rad.cos();
        let dy = angle_rad.sin();
        let anchor_x = g.cx + dx * (mr + gap);
        let anchor_y = g.cy + dy * (mr + gap);
        // Align box edge smoothly according to octant direction
        let rx = if dx > 0.25 {
            anchor_x
        } else if dx < -0.25 {
            anchor_x - g.bw
        } else {
            anchor_x - g.bw * 0.5
        };
        let ry = if dy > 0.25 {
            anchor_y
        } else if dy < -0.25 {
            anchor_y - g.bh
        } else {
            anchor_y - g.bh * 0.5
        };
        Rect {
            x: round4(rx),
            y: round4(ry),
            w: g.bw,
            h: g.bh,
        }
    };

    let inside_bounds = |r: Rect, bounds: Rect| -> bool {
        r.x >= bounds.x
            && r.y >= bounds.y
            && r.x + r.w <= bounds.x + bounds.w
            && r.y + r.h <= bounds.y + bounds.h
    };

    let is_collision_free = |r: Rect, placed: &[Rect]| -> bool {
        !badge_rects.iter().any(|b| rects_overlap(r, *b, 4.0))
            && !dot_rects.iter().any(|d| rects_overlap(r, *d, 3.0))
            && !placed.iter().any(|p| rects_overlap(r, *p, 4.0))
    };

    // 8 compass angles (E, NE, N, NW, W, SW, S, SE) + 8 half-step angles for dense clusters
    let octants_deg: [f64; 8] = [0.0, -45.0, -90.0, -135.0, 180.0, 135.0, 90.0, 45.0];
    let sixteen_deg: [f64; 16] = [
        0.0, -45.0, -90.0, -135.0, 180.0, 135.0, 90.0, 45.0, -22.5, -67.5, -112.5, -157.5,
        157.5, 112.5, 67.5, 22.5,
    ];
    let gaps = [8.0, 15.0, 24.0, 35.0, 48.0, 63.0, 80.0, 100.0, 124.0];

    for &pt_idx in &order {
        let g = &raw_geos[pt_idx];
        let mut best: Option<(f64, Rect)> = None;

        for bounds in [plot_bounds, canvas_bounds] {
            for (ring_i, &gap) in gaps.iter().enumerate() {
                let angles: &[f64] = if ring_i < 2 {
                    &octants_deg
                } else {
                    &sixteen_deg
                };
                for (dir_i, &deg) in angles.iter().enumerate() {
                    let cand = candidate_rect_at(g, deg.to_radians(), gap);
                    if !inside_bounds(cand, bounds) || !is_collision_free(cand, &placed_rects) {
                        continue;
                    }
                    let lcx = cand.x + cand.w * 0.5;
                    let lcy = cand.y + cand.h * 0.5;
                    let dist = (lcx - g.cx).hypot(lcy - g.cy);
                    let crosses_x_axis = (cand.x < mid_x && cand.x + cand.w > mid_x)
                        || ((lcx >= mid_x) != (g.cx >= mid_x));
                    let crosses_y_axis = (cand.y < mid_y && cand.y + cand.h > mid_y)
                        || ((lcy >= mid_y) != (g.cy >= mid_y));
                    let axis_penalty = if crosses_x_axis { 28.0 } else { 0.0 }
                        + if crosses_y_axis { 28.0 } else { 0.0 };
                    let score = dist + axis_penalty + (dir_i as f64) * 1.5;
                    if best.as_ref().is_none_or(|(bs, _)| score < *bs) {
                        best = Some((score, cand));
                    }
                }
                if best.is_some() {
                    break;
                }
            }
            if best.is_some() {
                break;
            }
        }

        let chosen = match best {
            Some((_, r)) => r,
            None => {
                // Emergency minimum-overlap grid scan inside plot_bounds
                let mut fallback = candidate_rect_at(g, -45.0_f64.to_radians(), 10.0);
                let mut best_pen = f64::INFINITY;
                let step = 18.0;
                let mut sy = plot_bounds.y;
                while sy + g.bh <= plot_bounds.y + plot_bounds.h {
                    let mut sx = plot_bounds.x;
                    while sx + g.bw <= plot_bounds.x + plot_bounds.w {
                        let cand = Rect {
                            x: round4(sx),
                            y: round4(sy),
                            w: g.bw,
                            h: g.bh,
                        };
                        let mut ov = 0.0;
                        for b in &badge_rects {
                            ov += rect_overlap_area(cand, *b) * 50.0;
                        }
                        for d in &dot_rects {
                            ov += rect_overlap_area(cand, *d) * 50.0;
                        }
                        for p in &placed_rects {
                            ov += rect_overlap_area(cand, *p) * 100.0;
                        }
                        let dist = ((cand.x + cand.w * 0.5) - g.cx)
                            .hypot((cand.y + cand.h * 0.5) - g.cy);
                        let pen = ov + dist * 0.1;
                        if pen < best_pen {
                            best_pen = pen;
                            fallback = cand;
                        }
                        sx += step;
                    }
                    sy += step;
                }
                fallback
            }
        };

        placed_rects.push(chosen);
        let (lx, ly) = nearest_point_on_rect(g.cx, g.cy, chosen);
        let gap_dist = (lx - g.cx).hypot(ly - g.cy) - (g.r + 4.5);
        let (leader_start, leader_end) = if gap_dist > 10.0 {
            let dx = lx - g.cx;
            let dy = ly - g.cy;
            let len = dx.hypot(dy).max(1.0);
            let start_r = g.r + 4.5;
            (
                Some((
                    round4(g.cx + (dx / len) * start_r),
                    round4(g.cy + (dy / len) * start_r),
                )),
                Some((lx, ly)),
            )
        } else {
            (None, None)
        };
        placed_by_idx[pt_idx] = Some((chosen, leader_start, leader_end));
    }

    let mut points = Vec::with_capacity(raw_geos.len());
    for g in raw_geos {
        let (label_rect, leader_start, leader_end) = placed_by_idx[g.idx].unwrap();
        points.push(LayoutPoint {
            raw: g.raw,
            cx: g.cx,
            cy: g.cy,
            r: g.r,
            quad: g.quad,
            label_lines: g.label_lines,
            coord_text: g.coord_text,
            label_rect,
            leader_start,
            leader_end,
        });
    }

    Ok(QuadrantLayout {
        svg_w,
        svg_h,
        title,
        subtitle_lines,
        plot_rect,
        inner_pad,
        mid_x,
        mid_y,
        x_low_lines,
        x_high_lines,
        y_high_lines,
        y_low_lines,
        badges,
        points,
    })
}

fn point_css_palette(pt: &LayoutPoint) -> crate::editorial::types::PaletteEntry {
    if let Some(tone) = pt.raw.tone.filter(|t| *t != EditorialTone::Default) {
        return tone_palette(tone);
    }
    if let Some(pc) = pt.raw.phase_color {
        return phase_palette(pc);
    }
    tone_palette(pt.quad.default_tone())
}

fn render_quadrant_svg_inner(
    diagram: &QuadrantDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, QuadrantLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_quadrant(diagram, &resolved)?;

    let seq = next_svg_seq();
    let root_id = format!("quadrant-{}-{seq}", slugify_quadrant_id(&diagram.id));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");

    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let full_css = format!(
        "{base_css}\n#{root_id} .quad-point {{ cursor: pointer; transition: opacity 0.16s ease; }}\n\
         #{root_id} .quad-point:hover circle.quad-outer {{ stroke-opacity: 0.95; }}\n\
         #{root_id} .quad-label-card {{ transition: filter 0.16s ease; }}\n\
         #{root_id} .quad-point:hover .quad-label-card {{ filter: drop-shadow(0 3px 8px var(--sc-shadow)); }}"
    );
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
            title: layout.title.as_deref().unwrap_or("Quadrant matrix diagram"),
            desc: diagram
                .subtitle
                .as_deref()
                .unwrap_or("Editorial 2x2 quadrant matrix generated from structured IR."),
            css: &full_css,
        },
    );
    out.push(format!(
        "  <filter id=\"{root_id}-shadow\" x=\"-8%\" y=\"-10%\" width=\"116%\" height=\"124%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2\" flood-color=\"#000000\" flood-opacity=\"0.08\"/></filter>"
    ));
    out.push(format!(
        "  <marker id=\"{root_id}-axis-end\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-ink)\"/></marker>"
    ));
    out.push(format!(
        "  <marker id=\"{root_id}-axis-start\" markerWidth=\"8\" markerHeight=\"6\" refX=\"1.5\" refY=\"3\" orient=\"auto\"><polygon points=\"7.5 0.5, 0 3, 7.5 5.5, 5.7 3\" fill=\"var(--sc-ink)\"/></marker>"
    ));
    out.push("</defs>".to_string());

    // Outer paper backdrop
    out.push("<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>".to_string());

    // Header title & subtitle
    if let Some(ref t) = layout.title {
        out.push(format!(
            "<text x=\"24\" y=\"30\" fill=\"var(--sc-ink)\" font-size=\"16\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.01em\">{}</text>",
            esc_xml(t)
        ));
    }
    if !layout.subtitle_lines.is_empty() {
        let mut sy = if layout.title.is_some() { 48.0 } else { 26.0 };
        for line in &layout.subtitle_lines {
            out.push(format!(
                "<text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-weight=\"400\" font-family=\"{FONT_SANS}\">{}</text>",
                fmt_num(sy),
                esc_xml(line)
            ));
            sy += 15.0;
        }
    }

    let pr = layout.plot_rect;
    let half_w = round4(pr.w / 2.0);
    let half_h = round4(pr.h / 2.0);

    // 4 tinted quadrant panes (Q2 top-left, Q1 top-right, Q3 bottom-left, Q4 bottom-right)
    let panes = [
        (QuadrantId::Q2, pr.x, pr.y, half_w, half_h, "var(--sc-tone-link-fill)"),
        (QuadrantId::Q1, layout.mid_x, pr.y, half_w, half_h, "var(--sc-tone-closed-fill)"),
        (QuadrantId::Q3, pr.x, layout.mid_y, half_w, half_h, "var(--sc-tone-muted-fill)"),
        (QuadrantId::Q4, layout.mid_x, layout.mid_y, half_w, half_h, "var(--sc-tone-warn-fill)"),
    ];
    for (qid, px, py, pw, ph, fill) in panes {
        out.push(format!(
            "<rect class=\"quad-pane quad-{}\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{fill}\" fill-opacity=\"0.78\"/>",
            qid.tag().to_ascii_lowercase(),
            fmt_num(px),
            fmt_num(py),
            fmt_num(pw),
            fmt_num(ph),
        ));
    }

    // Outer plot frame
    out.push(format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"none\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1.2\"/>",
        fmt_num(pr.x),
        fmt_num(pr.y),
        fmt_num(pr.w),
        fmt_num(pr.h),
    ));

    // Precision dashed 25% / 50% / 75% cross-grid
    for &frac in &[0.25, 0.5, 0.75] {
        let gx = layout.map_x(frac);
        let gy = layout.map_y(frac);
        let dash = if (frac - 0.5).abs() < 1e-6 {
            "2,4"
        } else {
            "4,4"
        };
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1\" stroke-dasharray=\"{dash}\" opacity=\"0.85\"/>",
            fmt_num(gx),
            fmt_num(pr.y),
            fmt_num(gx),
            fmt_num(pr.y + pr.h),
        ));
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1\" stroke-dasharray=\"{dash}\" opacity=\"0.85\"/>",
            fmt_num(pr.x),
            fmt_num(gy),
            fmt_num(pr.x + pr.w),
            fmt_num(gy),
        ));
        // Subtle 25% / 75% percentage micro-ticks along bottom & left plot border
        if (frac - 0.5).abs() > 1e-6 {
            let pct = format!("{}%", (frac * 100.0).round() as i32);
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"8.5\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\">{pct}</text>",
                fmt_num(gx),
                fmt_num(pr.y + pr.h + 12.0),
            ));
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"8.5\" font-family=\"{FONT_MONO}\" text-anchor=\"end\" dominant-baseline=\"central\">{pct}</text>",
                fmt_num(pr.x - 6.0),
                fmt_num(gy),
            ));
        }
    }

    // Strong 0.5 crosshair axes with arrowheads
    out.push(format!(
        "<line class=\"quad-axis-x\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-ink)\" stroke-width=\"1.6\" stroke-opacity=\"0.78\" marker-start=\"url(#{root_id}-axis-start)\" marker-end=\"url(#{root_id}-axis-end)\"/>",
        fmt_num(pr.x - 6.0),
        fmt_num(layout.mid_y),
        fmt_num(pr.x + pr.w + 6.0),
        fmt_num(layout.mid_y),
    ));
    out.push(format!(
        "<line class=\"quad-axis-y\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-ink)\" stroke-width=\"1.6\" stroke-opacity=\"0.78\" marker-start=\"url(#{root_id}-axis-start)\" marker-end=\"url(#{root_id}-axis-end)\"/>",
        fmt_num(layout.mid_x),
        fmt_num(pr.y + pr.h + 6.0),
        fmt_num(layout.mid_x),
        fmt_num(pr.y - 6.0),
    ));

    // Origin 0.5 micro-dot
    out.push(format!(
        "<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-ink)\" stroke-width=\"1.4\"/>",
        fmt_num(layout.mid_x),
        fmt_num(layout.mid_y),
    ));

    // Axis end-labels
    let render_axis_lines = |out: &mut Vec<String>,
                             lines: &[String],
                             x: f64,
                             top_y: f64,
                             anchor: &str| {
        for (li, line) in lines.iter().enumerate() {
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"{anchor}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(x),
                fmt_num(top_y + (li as f64) * 14.0),
                esc_xml(line),
            ));
        }
    };

    if !layout.x_low_lines.is_empty() {
        let top_y = layout.mid_y - ((layout.x_low_lines.len() - 1) as f64) * 7.0;
        render_axis_lines(&mut out, &layout.x_low_lines, pr.x - 14.0, top_y, "end");
    }
    if !layout.x_high_lines.is_empty() {
        let top_y = layout.mid_y - ((layout.x_high_lines.len() - 1) as f64) * 7.0;
        render_axis_lines(&mut out, &layout.x_high_lines, pr.x + pr.w + 14.0, top_y, "start");
    }
    if !layout.y_high_lines.is_empty() {
        let start_y = pr.y - 16.0 - ((layout.y_high_lines.len() - 1) as f64) * 14.0;
        render_axis_lines(&mut out, &layout.y_high_lines, layout.mid_x, start_y, "middle");
    }
    if !layout.y_low_lines.is_empty() {
        let start_y = pr.y + pr.h + 22.0;
        render_axis_lines(&mut out, &layout.y_low_lines, layout.mid_x, start_y, "middle");
    }

    // Quadrant corner badge titles
    for b in &layout.badges {
        let pal = tone_palette(b.quad.default_tone());
        let tag_w = ceil4(text_width(b.tag, 8.5, true, 0.06) + 10.0);
        out.push(format!(
            "<g class=\"quad-badge\" data-quadrant=\"{}\">",
            b.tag
        ));
        out.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"var(--sc-pill-bg)\" fill-opacity=\"0.94\" stroke=\"{}\" stroke-width=\"1\"/>",
            fmt_num(b.rect.x),
            fmt_num(b.rect.y),
            fmt_num(b.rect.w),
            fmt_num(b.rect.h),
            pal.tag_stroke,
        ));
        out.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"4\" fill=\"{}\"/>",
            fmt_num(b.rect.x + 4.0),
            fmt_num(b.rect.y + 4.0),
            fmt_num(tag_w),
            pal.pill_fill,
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"8.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(b.rect.x + 4.0 + tag_w * 0.5),
            fmt_num(b.rect.y + 12.0),
            pal.text,
            b.tag,
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(b.rect.x + 10.0 + tag_w),
            fmt_num(b.rect.y + 12.0),
            esc_xml(&b.label),
        ));
        out.push("</g>".to_string());
    }

    // Data points + double-ring editorial markers + de-conflicted label cards with coordinate micro-pills
    for pt in &layout.points {
        let pal = point_css_palette(pt);
        let tip = match pt.raw.note.as_deref() {
            Some(n) if !n.is_empty() => {
                format!("{} ({}) — {}", pt.raw.label, pt.coord_text, n)
            }
            _ => format!("{} ({})", pt.raw.label, pt.coord_text),
        };
        out.push(format!(
            "<g class=\"quad-point\" data-id=\"{}\" data-quadrant=\"{}\">",
            esc_xml(&pt.raw.id),
            pt.quad.tag(),
        ));
        out.push(format!("  <title>{}</title>", esc_xml(&tip)));

        if let (Some((lx1, ly1)), Some((lx2, ly2))) = (pt.leader_start, pt.leader_end) {
            out.push(format!(
                "  <line class=\"quad-leader\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"2.5,2.5\" opacity=\"0.65\"/>",
                fmt_num(lx1),
                fmt_num(ly1),
                fmt_num(lx2),
                fmt_num(ly2),
                pal.stroke,
            ));
        }

        // Double-ring editorial marker
        out.push(format!(
            "  <circle class=\"quad-outer\" cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" fill-opacity=\"0.9\" stroke=\"{}\" stroke-width=\"1.4\" stroke-opacity=\"0.5\"/>",
            fmt_num(pt.cx),
            fmt_num(pt.cy),
            fmt_num(pt.r + 4.0),
            pal.fill,
            pal.stroke,
        ));
        out.push(format!(
            "  <circle class=\"quad-core\" cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"1.6\"/>",
            fmt_num(pt.cx),
            fmt_num(pt.cy),
            fmt_num(pt.r),
            pal.stroke,
        ));
        if pt.r >= 5.5 {
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"var(--sc-paper)\" opacity=\"0.88\"/>",
                fmt_num(pt.cx),
                fmt_num(pt.cy),
                fmt_num((pt.r * 0.32).max(1.6)),
            ));
        }

        // Floating label card + coordinate micro-pill
        let lr = pt.label_rect;
        out.push(format!(
            "  <rect class=\"quad-label-card\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"var(--sc-pill-bg)\" fill-opacity=\"0.95\" stroke=\"{}\" stroke-width=\"1\" filter=\"url(#{root_id}-shadow)\"/>",
            fmt_num(lr.x),
            fmt_num(lr.y),
            fmt_num(lr.w),
            fmt_num(lr.h),
            pal.tag_stroke,
        ));
        let mut ty = lr.y + 12.0;
        for line in &pt.label_lines {
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(lr.x + lr.w * 0.5),
                fmt_num(ty),
                esc_xml(line),
            ));
            ty += 14.0;
        }
        let pill_w = ceil4(text_width(&pt.coord_text, 8.5, true, 0.02) + 10.0);
        let pill_x = round4(lr.x + (lr.w - pill_w) * 0.5);
        let pill_y = round4(lr.y + lr.h - 17.5);
        out.push(format!(
            "  <rect class=\"quad-coord-pill\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"13.5\" rx=\"4\" fill=\"{}\"/>",
            fmt_num(pill_x),
            fmt_num(pill_y),
            fmt_num(pill_w),
            pal.pill_fill,
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"8.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(lr.x + lr.w * 0.5),
            fmt_num(pill_y + 6.75),
            pal.sub_text,
            esc_xml(&pt.coord_text),
        ));

        out.push("</g>".to_string());
    }

    out.push("</svg>".to_string());
    let built = BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    };
    Ok((built, layout))
}

pub fn render_quadrant_svg(
    diagram: &QuadrantDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_quadrant_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_quadrant_html(
    diagram: &QuadrantDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, layout) = render_quadrant_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Quadrant Matrix");
    let axis_desc = |low: &str, high: &str, fallback: &str| {
        if low.is_empty() && high.is_empty() {
            fallback.to_string()
        } else {
            format!("{low} → {high}")
        }
    };
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} · {}",
                axis_desc(&diagram.x_axis_low, &diagram.x_axis_high, "X"),
                axis_desc(&diagram.y_axis_low, &diagram.y_axis_high, "Y")
            )
        });
    let mut q_counts = [0usize; 4];
    for pt in &layout.points {
        q_counts[match pt.quad {
            QuadrantId::Q1 => 0,
            QuadrantId::Q2 => 1,
            QuadrantId::Q3 => 2,
            QuadrantId::Q4 => 3,
        }] += 1;
    }
    let quad_name = |q: QuadrantId| -> &str {
        let (raw, fallback) = match q {
            QuadrantId::Q1 => (&diagram.quadrants.q1, "Q1 (Top-Right)"),
            QuadrantId::Q2 => (&diagram.quadrants.q2, "Q2 (Top-Left)"),
            QuadrantId::Q3 => (&diagram.quadrants.q3, "Q3 (Bottom-Left)"),
            QuadrantId::Q4 => (&diagram.quadrants.q4, "Q4 (Bottom-Right)"),
        };
        let t = raw.trim();
        if t.is_empty() { fallback } else { t }
    };
    let metrics = vec![
        html_metric(
            "Total Points",
            diagram.points.len(),
            Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))),
            true,
        ),
        html_metric(format!("Q1 · {}", quad_name(QuadrantId::Q1)), q_counts[0], Some("x ≥ 0.5, y ≥ 0.5".to_string()), false),
        html_metric(format!("Q2 · {}", quad_name(QuadrantId::Q2)), q_counts[1], Some("x < 0.5, y ≥ 0.5".to_string()), false),
        html_metric(
            "Q3 / Q4",
            format!("{} / {}", q_counts[2], q_counts[3]),
            Some(format!("{} / {}", quad_name(QuadrantId::Q3), quad_name(QuadrantId::Q4))),
            false,
        ),
    ];
    let table_rows = layout
        .points
        .iter()
        .map(|pt| {
            vec![
                pt.raw.label.clone(),
                format!("{} · {}", pt.quad.tag(), quad_name(pt.quad)),
                pt.coord_text.clone(),
                pt.raw.note.clone().unwrap_or_else(|| "—".to_string()),
            ]
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · QUADRANT MATRIX",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} points · {}×{}",
                diagram.points.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Point coordinates & quadrant breakdown",
            table_headers: &["Point", "Quadrant", "Coordinates", "Notes"],
            table_rows: Some(table_rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

fn hex_for_point<'a>(pal: &'a HexPalette, pt: &LayoutPoint) -> (&'a str, &'a str, &'a str) {
    let ht = if let Some(tone) = pt.raw.tone.filter(|t| *t != EditorialTone::Default) {
        pal.tone(tone)
    } else if let Some(pc) = pt.raw.phase_color {
        pal.phase(pc)
    } else {
        pal.tone(pt.quad.default_tone())
    };
    (&ht.fill, &ht.stroke, &ht.text)
}

pub(crate) fn build_quadrant_excalidraw_doc(
    diagram: &QuadrantDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_quadrant(diagram, &resolved)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5155_4144_5241_4e54, pal.paper.clone());

    // 1. Paper backdrop
    doc.rect(
        "quad-paper",
        0.0,
        0.0,
        layout.svg_w,
        layout.svg_h,
        &pal.paper_border,
        &pal.paper,
    )
    .stroke_width(1.0);

    // 2. Title & subtitle
    if let Some(ref t) = layout.title {
        doc.text(
            "quad-title",
            24.0,
            18.0,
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
    if !layout.subtitle_lines.is_empty() {
        let sub_text = layout.subtitle_lines.join("\n");
        let sy = if layout.title.is_some() { 42.0 } else { 18.0 };
        doc.text(
            "quad-subtitle",
            24.0,
            sy,
            layout.svg_w - 48.0,
            (layout.subtitle_lines.len() as f64) * 16.0,
            sub_text,
            11.5,
            2,
            "left",
            "top",
            &pal.muted,
            None,
        );
    }

    // 3. Tinted quadrant panes
    let pr = layout.plot_rect;
    let hw = round4(pr.w / 2.0);
    let hh = round4(pr.h / 2.0);
    for (qid, px, py) in [
        (QuadrantId::Q2, pr.x, pr.y),
        (QuadrantId::Q1, layout.mid_x, pr.y),
        (QuadrantId::Q3, pr.x, layout.mid_y),
        (QuadrantId::Q4, layout.mid_x, layout.mid_y),
    ] {
        let ht = pal.tone(qid.default_tone());
        doc.rect(
            format!("quad-pane-{}", qid.tag().to_ascii_lowercase()),
            px,
            py,
            hw,
            hh,
            "transparent",
            &ht.fill,
        )
        .stroke_width(0.0)
        .opacity(85)
        .roundness(None);
    }

    // Plot outer frame
    doc.rect(
        "quad-frame",
        pr.x,
        pr.y,
        pr.w,
        pr.h,
        &pal.paper_border,
        "transparent",
    )
    .stroke_width(1.2);

    // 4. Dashed 25% / 50% / 75% grid lines
    for (gi, &frac) in [0.25, 0.5, 0.75].iter().enumerate() {
        let gx = layout.map_x(frac);
        let gy = layout.map_y(frac);
        doc.line(
            format!("quad-grid-v-{gi}"),
            gx,
            pr.y,
            gx,
            pr.y + pr.h,
            &pal.grid,
            1.0,
            "dashed",
        )
        .opacity(85);
        doc.line(
            format!("quad-grid-h-{gi}"),
            pr.x,
            gy,
            pr.x + pr.w,
            gy,
            &pal.grid,
            1.0,
            "dashed",
        )
        .opacity(85);
    }

    // 5. Crosshair 0.5 axes
    doc.arrow(
        "quad-axis-x",
        pr.x - 6.0,
        layout.mid_y,
        vec![[0.0, 0.0], [round4(pr.w + 12.0), 0.0]],
        &pal.ink,
        1.6,
        "solid",
    )
    .opacity(80)
    .roundness(None)
    .start_arrowhead(Some("arrow"))
    .elbowed(false);

    doc.arrow(
        "quad-axis-y",
        layout.mid_x,
        pr.y + pr.h + 6.0,
        vec![[0.0, 0.0], [0.0, round4(-(pr.h + 12.0))]],
        &pal.ink,
        1.6,
        "solid",
    )
    .opacity(80)
    .roundness(None)
    .start_arrowhead(Some("arrow"))
    .elbowed(false);

    // Axis end-labels
    for (id, lines, x, y_base, w, align, valign, y_from_h) in [
        ("quad-xlabel-low", &layout.x_low_lines, 8.0, layout.mid_y, (pr.x - 20.0).max(40.0), "right", "middle", -0.5),
        ("quad-xlabel-high", &layout.x_high_lines, pr.x + pr.w + 12.0, layout.mid_y, (layout.svg_w - (pr.x + pr.w + 20.0)).max(40.0), "left", "middle", -0.5),
        ("quad-ylabel-high", &layout.y_high_lines, layout.mid_x - 140.0, pr.y - 12.0, 280.0, "center", "bottom", -1.0),
        ("quad-ylabel-low", &layout.y_low_lines, layout.mid_x - 140.0, pr.y + pr.h + 14.0, 280.0, "center", "top", 0.0),
    ] {
        if !lines.is_empty() {
            let h = (lines.len() as f64) * 14.0;
            doc.text(id, x, y_base + h * y_from_h, w, h, lines.join("\n"), 11.0, 2, align, valign, &pal.ink, None);
        }
    }

    // 6. Quadrant corner badges
    for b in &layout.badges {
        let ht = pal.tone(b.quad.default_tone());
        let bid = format!("quad-badge-{}", b.tag.to_ascii_lowercase());
        let tid = format!("{bid}-txt");
        doc.rect(
            bid.clone(),
            b.rect.x,
            b.rect.y,
            b.rect.w,
            b.rect.h,
            &ht.stroke,
            &pal.pill_bg,
        )
        .stroke_width(1.0)
        .opacity(96)
        .bind_text(tid.clone());
        doc.text(
            tid,
            b.rect.x + 6.0,
            b.rect.y + 4.0,
            (b.rect.w - 12.0).max(20.0),
            16.0,
            format!("{} · {}", b.tag, b.label),
            10.5,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&bid),
        );
    }

    // 7. Data points, leader lines, and de-conflicted label cards
    for (pi, pt) in layout.points.iter().enumerate() {
        let (fill, stroke, _) = hex_for_point(&pal, pt);
        if let (Some((lx1, ly1)), Some((lx2, ly2))) = (pt.leader_start, pt.leader_end) {
            doc.line(
                format!("quad-leader-{pi}"),
                lx1,
                ly1,
                lx2,
                ly2,
                stroke,
                1.0,
                "dashed",
            )
            .opacity(70);
        }

        let outer_r = pt.r + 4.0;
        doc.ellipse(
            format!("quad-pt-halo-{pi}"),
            pt.cx - outer_r,
            pt.cy - outer_r,
            outer_r * 2.0,
            outer_r * 2.0,
            stroke,
            fill,
        )
        .stroke_width(1.4)
        .opacity(90)
        .roundness(None);
        doc.ellipse(
            format!("quad-pt-core-{pi}"),
            pt.cx - pt.r,
            pt.cy - pt.r,
            pt.r * 2.0,
            pt.r * 2.0,
            &pal.paper,
            stroke,
        )
        .stroke_width(1.6)
        .roundness(None);

        let lr = pt.label_rect;
        let card_id = format!("quad-lbl-{pi}");
        let txt_id = format!("quad-lbl-txt-{pi}");
        let card_text = format!("{}\n{}", pt.label_lines.join("\n"), pt.coord_text);
        doc.rect(
            card_id.clone(),
            lr.x,
            lr.y,
            lr.w,
            lr.h,
            &pal.pill_border,
            &pal.pill_bg,
        )
        .stroke_width(1.0)
        .opacity(96)
        .bind_text(txt_id.clone());
        doc.text(
            txt_id,
            lr.x + 6.0,
            lr.y + 4.0,
            (lr.w - 12.0).max(20.0),
            (lr.h - 8.0).max(16.0),
            card_text,
            10.5,
            2,
            "center",
            "middle",
            &pal.ink,
            Some(&card_id),
        );
    }

    Ok(doc)
}

pub fn render_quadrant_excalidraw(
    diagram: &QuadrantDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_quadrant_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPLEX_FIXTURE: &str = include_str!("../../../examples/complex/architecture-quadrant.mmd");

    fn assert_valid_svg(svg: &str) {
        assert!(svg.contains("<svg "), "missing <svg opening tag");
        assert!(svg.trim_end().ends_with("</svg>"), "missing </svg> closing tag");
        assert!(!svg.contains("NaN"), "SVG must not contain NaN");
        assert!(!svg.contains("Infinity"), "SVG must not contain Infinity");
    }

    fn assert_no_label_overlaps(layout: &QuadrantLayout) {
        for i in 0..layout.points.len() {
            let a = &layout.points[i];
            for j in (i + 1)..layout.points.len() {
                let b = &layout.points[j];
                assert!(
                    !rects_overlap(a.label_rect, b.label_rect, 0.0),
                    "Label overlap between \"{}\" ({:?}) and \"{}\" ({:?})",
                    a.raw.label,
                    a.label_rect,
                    b.raw.label,
                    b.label_rect
                );
            }
            for dot in &layout.points {
                let outer_r = dot.r + 4.5;
                let dot_rect = Rect {
                    x: round4(dot.cx - outer_r),
                    y: round4(dot.cy - outer_r),
                    w: round4(outer_r * 2.0),
                    h: round4(outer_r * 2.0),
                };
                assert!(
                    !rects_overlap(a.label_rect, dot_rect, 0.0),
                    "Label \"{}\" ({:?}) overlaps dot \"{}\" ({:?})",
                    a.raw.label,
                    a.label_rect,
                    dot.raw.label,
                    dot_rect
                );
            }
            for badge in &layout.badges {
                assert!(
                    !rects_overlap(a.label_rect, badge.rect, 0.0),
                    "Label \"{}\" ({:?}) overlaps quadrant badge {} ({:?})",
                    a.raw.label,
                    a.label_rect,
                    badge.tag,
                    badge.rect
                );
            }
        }
    }

    #[test]
    fn parses_complex_architecture_fixture() {
        let diag = parse_mermaid_quadrant(COMPLEX_FIXTURE).expect("fixture should parse");
        assert_eq!(diag.kind, "quadrant");
        assert_eq!(diag.points.len(), 12);
        assert_eq!(
            diag.title.as_deref(),
            Some("Platform Architecture Prioritization Matrix")
        );
        assert_eq!(diag.x_axis_low, "Low Implementation Effort");
        assert_eq!(diag.x_axis_high, "High Implementation Effort");
        assert_eq!(diag.y_axis_low, "Low Architecture Impact");
        assert_eq!(diag.y_axis_high, "High Architecture Impact");
        assert_eq!(diag.quadrants.q1, "Strategic Platform Bets");
        assert_eq!(diag.quadrants.q2, "Quick Wins & Leverage");
        assert_eq!(diag.quadrants.q3, "Incremental Hygiene");
        assert_eq!(diag.quadrants.q4, "Defer or Re-scope");
        assert_eq!(
            diag.points[0].note.as_deref(),
            Some("Standardize RPC error codes across services")
        );
    }

    #[test]
    fn enforces_non_overlapping_labels_on_clustered_and_boundary_points() {
        let diag = parse_mermaid_quadrant(COMPLEX_FIXTURE).expect("fixture should parse");
        for preset in ["executive", "c4", "neon", "slides"] {
            let opts = RenderOptions {
                preset: Some(preset.to_string()),
                ..Default::default()
            };
            let (built, layout) =
                render_quadrant_svg_inner(&diag, Some(&opts)).expect("render succeeds");
            assert_valid_svg(&built.svg);
            assert_no_label_overlaps(&layout);
        }
    }

    #[test]
    fn parses_json_quadrant_and_rejects_invalid_coordinates() {
        let val: Value = serde_json::from_str(
            r#"{
            "kind": "quadrant",
            "id": "delivery-matrix",
            "title": "Delivery Tradeoffs",
            "subtitle": "Latency vs Cost",
            "xAxisLow": "Low Cost",
            "xAxisHigh": "High Cost",
            "yAxisLow": "Low Speed",
            "yAxisHigh": "High Speed",
            "quadrants": {
                "q1": "Fast & Expensive",
                "q2": "Fast & Lean",
                "q3": "Slow & Lean",
                "q4": "Slow & Expensive"
            },
            "points": [
                { "id": "edge_cache", "label": "Edge Cache", "x": 0.22, "y": 0.88, "tone": "closed" },
                { "id": "gpu_mesh", "label": "GPU Mesh", "x": 0.85, "y": 0.91, "radius": 9.0, "phaseColor": "purple", "note": "High throughput" }
            ]
        }"#,
        )
        .unwrap();
        let diag = parse_json_quadrant(&val).expect("valid JSON quadrant");
        assert_eq!(diag.kind, "quadrant");
        assert_eq!(diag.id, "delivery-matrix");
        assert_eq!(diag.points.len(), 2);
        assert_eq!(diag.points[1].phase_color, Some(EditorialPhaseColor::Purple));

        let bad_coords: Value = serde_json::from_str(
            r#"{
            "kind": "quadrant",
            "points": [{ "label": "Out", "x": 1.25, "y": 0.5 }]
        }"#,
        )
        .unwrap();
        assert!(parse_json_quadrant(&bad_coords).is_err());

        let bad_kind: Value = serde_json::from_str(
            r#"{
            "kind": "sequence",
            "points": []
        }"#,
        )
        .unwrap();
        assert!(parse_json_quadrant(&bad_kind).is_err());
    }

    #[test]
    fn renders_light_and_dark_presets_with_scoped_ids() {
        let diag = parse_mermaid_quadrant(COMPLEX_FIXTURE).expect("fixture should parse");
        let svg_a = render_quadrant_svg(
            &diag,
            Some(&RenderOptions {
                preset: Some("executive".into()),
                ..Default::default()
            }),
        )
        .expect("executive preset");
        let svg_b = render_quadrant_svg(
            &diag,
            Some(&RenderOptions {
                preset: Some("c4".into()),
                ..Default::default()
            }),
        )
        .expect("c4 preset");
        let svg_c = render_quadrant_svg(
            &diag,
            Some(&RenderOptions {
                preset: Some("neon".into()),
                ..Default::default()
            }),
        )
        .expect("neon preset");
        let svg_d = render_quadrant_svg(
            &diag,
            Some(&RenderOptions {
                preset: Some("slides".into()),
                ..Default::default()
            }),
        )
        .expect("slides preset");

        for (built, expected_theme) in [
            (&svg_a, "data-theme=\"light\""),
            (&svg_b, "data-theme=\"light\""),
            (&svg_c, "data-theme=\"dark\""),
            (&svg_d, "data-theme=\"dark\""),
        ] {
            assert_valid_svg(&built.svg);
            assert!(
                built.svg.contains(expected_theme),
                "expected {expected_theme} in SVG"
            );
            assert!(built.svg.contains("Strategic Platform Bets"));
            assert!(built.svg.contains("Quick Wins &amp; Leverage"));
        }

        // Scoped IDs must be distinct across calls
        let id_of = |svg: &str| -> String {
            let start = svg.find("<svg id=\"").unwrap() + 9;
            let end = start + svg[start..].find('"').unwrap();
            svg[start..end].to_string()
        };
        assert_ne!(id_of(&svg_a.svg), id_of(&svg_b.svg));
    }

    #[test]
    fn renders_html_shell_and_valid_excalidraw_without_css_vars() {
        let diag = parse_mermaid_quadrant(COMPLEX_FIXTURE).expect("fixture should parse");
        let html = render_quadrant_html(
            &diag,
            Some(&RenderOptions {
                preset: Some("slides".into()),
                ..Default::default()
            }),
        )
        .expect("html render");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("data-theme=\"dark\""));
        assert!(html.contains("<svg "));
        assert!(html.contains("</svg>"));
        assert!(html.contains("Zero-Trust Mesh Rollout"));
        assert!(!html.contains("NaN"));
        assert!(!html.contains("Infinity"));

        for preset in ["executive", "c4", "neon", "slides"] {
            let ex_raw = render_quadrant_excalidraw(
                &diag,
                Some(&RenderOptions {
                    preset: Some(preset.into()),
                    ..Default::default()
                }),
            )
            .expect("excalidraw render");
            assert!(
                !ex_raw.contains("var(--"),
                "Excalidraw JSON must never contain CSS vars ({preset})"
            );
            assert!(!ex_raw.contains("NaN"));
            assert!(!ex_raw.contains("Infinity"));
            let parsed: Value = serde_json::from_str(&ex_raw).expect("valid JSON");
            assert_eq!(parsed.get("type").and_then(Value::as_str), Some("excalidraw"));
            assert_eq!(parsed.get("version").and_then(Value::as_i64), Some(2));
            let elems = parsed
                .get("elements")
                .and_then(Value::as_array)
                .expect("elements array");
            assert!(elems.len() > 30, "expected full matrix elements in Excalidraw");
        }
    }

    #[test]
    fn parses_mermaid_inline_hex_color_and_quotes() {
        let src = r#"
quadrantChart
  title "Q4 Focus: Core vs Edge"
  x-axis "Low Cost" --> "High Cost"
  y-axis "Low Risk" --> "High Risk"
  quadrant-1 "Watch Closely"
  "Gateway: v2": [0.72, 0.81] radius: 11, color: #dc2626, note: "Needs canary"
  Worker Pool: [0.20, 0.30] color: #059669
"#;
        let diag = parse_mermaid_quadrant(src).expect("should parse quoted labels and hex colors");
        assert_eq!(diag.title.as_deref(), Some("Q4 Focus: Core vs Edge"));
        assert_eq!(diag.points[0].label, "Gateway: v2");
        assert_eq!(diag.points[0].radius, Some(11.0));
        assert_eq!(diag.points[0].tone, Some(EditorialTone::Focal));
        assert_eq!(diag.points[1].tone, Some(EditorialTone::Closed));

        let bad = "quadrantChart\n  Oops: [1.5, 0.5]";
        assert!(parse_mermaid_quadrant(bad).is_err());
    }
}
