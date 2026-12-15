use std::f64::consts::{FRAC_PI_2, PI};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, round4, text_width, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style};
use crate::editorial::types::EditorialPhaseColor;
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc, HexPalette};
use crate::frontends::MermaidParseOptions;
use crate::parse_util::{slugify, strip_inline_comment, strip_quotes};
use crate::profiles::{
    resolve_render_options, LayoutDensity, RenderOptions, ThemeMode, SERIES_PALETTE_DARK,
    SERIES_PALETTE_LIGHT,
};
use crate::svg_util::{next_svg_seq, push_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT};

struct SeriesSvgPaint {
    stroke: String,
    fill_attr: String,
}

fn series_svg_paint(explicit_phase: Option<EditorialPhaseColor>, idx: usize) -> SeriesSvgPaint {
    if let Some(pc) = explicit_phase {
        let pal = phase_palette(pc);
        return SeriesSvgPaint {
            stroke: pal.stroke.to_string(),
            fill_attr: format!("fill=\"{}\"", pal.pill_fill),
        };
    }
    if idx == 0 {
        return SeriesSvgPaint {
            stroke: "var(--sc-accent)".to_string(),
            fill_attr: "fill=\"var(--sc-tone-focal-fill)\"".to_string(),
        };
    }
    let slot = ((idx - 1) % SERIES_PALETTE_LIGHT.len()) + 1;
    let var = format!("var(--sc-series-{slot})");
    SeriesSvgPaint {
        fill_attr: format!("fill=\"{var}\" fill-opacity=\"0.22\""),
        stroke: var,
    }
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ))
}

fn blend_hex(fg: &str, bg: &str, alpha: f64) -> String {
    match (parse_hex_rgb(fg), parse_hex_rgb(bg)) {
        (Some((fr, fg_c, fb)), Some((br, bg_c, bb))) => {
            let mix = |f: u8, b: u8| -> u8 {
                ((f as f64) * alpha + (b as f64) * (1.0 - alpha))
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            format!("#{:02x}{:02x}{:02x}", mix(fr, br), mix(fg_c, bg_c), mix(fb, bb))
        }
        _ => bg.to_string(),
    }
}

fn series_hex_paint(
    explicit_phase: Option<EditorialPhaseColor>,
    idx: usize,
    theme: ThemeMode,
    pal: &HexPalette,
) -> (String, String) {
    if let Some(pc) = explicit_phase {
        let ht = pal.phase(pc);
        return (ht.stroke.clone(), ht.pill_fill.clone());
    }
    if idx == 0 {
        return (pal.tone_focal.stroke.clone(), pal.tone_focal.fill.clone());
    }
    let palette = if theme == ThemeMode::Dark {
        &SERIES_PALETTE_DARK
    } else {
        &SERIES_PALETTE_LIGHT
    };
    let stroke = palette[(idx - 1) % palette.len()];
    (stroke.to_string(), blend_hex(stroke, &pal.paper, 0.22))
}

fn default_xychart_kind() -> String {
    "xychart".to_string()
}

fn default_pie_kind() -> String {
    "pie".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum XySeriesKind {
    #[default]
    Bar,
    Line,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XySeries {
    pub kind: XySeriesKind,
    pub label: String,
    pub values: Vec<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XyChartDiagram {
    #[serde(default = "default_xychart_kind")]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_axis_label: Option<String>,
    #[serde(default)]
    pub x_categories: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_range: Option<(f64, f64)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_axis_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_range: Option<(f64, f64)>,
    pub series: Vec<XySeries>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PieSlice {
    pub label: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PieChartDiagram {
    #[serde(default = "default_pie_kind")]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub show_data: bool,
    pub slices: Vec<PieSlice>,
}

fn parse_bracket_list(raw: &str) -> Result<Vec<String>, String> {
    let t = raw.trim();
    if !t.starts_with('[') || !t.ends_with(']') {
        return Err(format!("Expected bracket list `[...]`, got \"{t}\"."));
    }
    let inner = t[1..t.len() - 1].trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in inner.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                cur.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == ',' {
            let item = cur.trim().to_string();
            if !item.is_empty() {
                items.push(item);
            }
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    let tail = cur.trim().to_string();
    if !tail.is_empty() {
        items.push(tail);
    }
    Ok(items)
}

fn parse_number_list(raw: &str, line_no: usize) -> Result<Vec<f64>, String> {
    let items = parse_bracket_list(raw)?;
    if items.is_empty() {
        return Err(format!("Line {line_no}: series data list must not be empty."));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let v: f64 = item.trim().parse().map_err(|_| {
            format!("Line {line_no}: invalid numeric value \"{item}\".")
        })?;
        if !v.is_finite() {
            return Err(format!("Line {line_no}: numeric value must be finite."));
        }
        out.push(v);
    }
    Ok(out)
}

fn split_leading_quoted(s: &str) -> (Option<String>, &str) {
    let t = s.trim();
    if t.starts_with('"') || t.starts_with('\'') {
        let q = t.chars().next().unwrap();
        if let Some(end_q) = t[1..].find(q) {
            let lbl = t[1..1 + end_q].trim().to_string();
            let rest = t[2 + end_q..].trim();
            return (Some(lbl), rest);
        }
    }
    (None, t)
}

fn parse_axis_spec(rest: &str, line_no: usize) -> Result<(Option<String>, Vec<String>, Option<(f64, f64)>), String> {
    let (label, tail) = split_leading_quoted(rest);
    if tail.is_empty() {
        return Ok((label, Vec::new(), None));
    }
    if tail.starts_with('[') {
        let cats = parse_bracket_list(tail)?;
        return Ok((label, cats, None));
    }
    if let Some((a_str, b_str)) = tail.split_once("-->") {
        let lo: f64 = a_str.trim().parse().map_err(|_| {
            format!("Line {line_no}: invalid axis range start \"{}\".", a_str.trim())
        })?;
        let hi: f64 = b_str.trim().parse().map_err(|_| {
            format!("Line {line_no}: invalid axis range end \"{}\".", b_str.trim())
        })?;
        if !lo.is_finite() || !hi.is_finite() || lo >= hi {
            return Err(format!(
                "Line {line_no}: axis range must be finite with min < max ({lo} --> {hi})."
            ));
        }
        return Ok((label, Vec::new(), Some((lo, hi))));
    }
    // Unquoted axis label without range/categories
    if label.is_none() {
        return Ok((Some(strip_quotes(tail)), Vec::new(), None));
    }
    Err(format!("Line {line_no}: unrecognized axis specification \"{tail}\"."))
}

pub fn parse_mermaid_xychart(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<XyChartDiagram, String> {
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
        return Err("XY chart input is empty (expected `xychart-beta` or `xychart`).".to_string());
    };
    let header = lines[h_idx].trim();
    let kw = header.split_whitespace().next().unwrap_or("");
    if !matches!(kw.to_ascii_lowercase().as_str(), "xychart-beta" | "xychart") {
        return Err(format!(
            "Line {}: expected `xychart-beta` or `xychart`, got \"{header}\".",
            h_idx + 1
        ));
    }

    let mut x_axis_label: Option<String> = None;
    let mut x_categories: Vec<String> = Vec::new();
    let mut x_range: Option<(f64, f64)> = None;
    let mut y_axis_label: Option<String> = None;
    let mut y_range: Option<(f64, f64)> = None;
    let mut series: Vec<XySeries> = Vec::new();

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
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = trimmed.strip_prefix("title ").or_else(|| trimmed.strip_prefix("title:")) {
            title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("subtitle ").or_else(|| trimmed.strip_prefix("subtitle:")) {
            subtitle = Some(strip_quotes(rest));
            continue;
        }
        if lower.starts_with("x-axis ") {
            let (lbl, cats, rng) = parse_axis_spec(trimmed["x-axis ".len()..].trim(), line_no)?;
            if lbl.is_some() {
                x_axis_label = lbl;
            }
            if !cats.is_empty() {
                x_categories = cats;
            }
            if rng.is_some() {
                x_range = rng;
            }
            continue;
        }
        if lower.starts_with("y-axis ") {
            let (lbl, _cats, rng) = parse_axis_spec(trimmed["y-axis ".len()..].trim(), line_no)?;
            if lbl.is_some() {
                y_axis_label = lbl;
            }
            if rng.is_some() {
                y_range = rng;
            }
            continue;
        }
        if lower.starts_with("bar ") || lower.starts_with("line ") {
            let is_bar = lower.starts_with("bar ");
            let rest = if is_bar {
                trimmed["bar ".len()..].trim()
            } else {
                trimmed["line ".len()..].trim()
            };
            let (lbl_opt, list_part) = split_leading_quoted(rest);
            let values = parse_number_list(list_part, line_no)?;
            let label = lbl_opt.unwrap_or_else(|| {
                if is_bar {
                    format!("Bar {}", series.iter().filter(|s| s.kind == XySeriesKind::Bar).count() + 1)
                } else {
                    format!("Line {}", series.iter().filter(|s| s.kind == XySeriesKind::Line).count() + 1)
                }
            });
            series.push(XySeries {
                kind: if is_bar { XySeriesKind::Bar } else { XySeriesKind::Line },
                label,
                values,
                phase_color: None,
            });
            continue;
        }
        return Err(format!(
            "Line {line_no}: unrecognized xychart directive \"{trimmed}\"."
        ));
    }

    if series.is_empty() {
        return Err("XY chart must contain at least one `bar` or `line` series.".to_string());
    }

    let max_len = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    if x_categories.is_empty() {
        if let Some((lo, hi)) = x_range {
            if max_len > 1 {
                let step = (hi - lo) / ((max_len - 1) as f64);
                for i in 0..max_len {
                    x_categories.push(fmt_num(lo + (i as f64) * step).to_string());
                }
            } else if max_len == 1 {
                x_categories.push(fmt_num(lo).to_string());
            }
        } else {
            for i in 1..=max_len {
                x_categories.push(i.to_string());
            }
        }
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("xychart"), "xychart");
    Ok(XyChartDiagram {
        kind: default_xychart_kind(),
        id,
        title,
        subtitle,
        x_axis_label,
        x_categories,
        x_range,
        y_axis_label,
        y_range,
        series,
    })
}

pub fn parse_json_xychart_value(val: &Value) -> Result<XyChartDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "XY chart JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !matches!(kind, "xychart" | "xy") {
            return Err(format!("Expected kind=\"xychart\", got \"{kind}\"."));
        }
    }
    let mut diag = XyChartDiagram::deserialize(val)
        .map_err(|e| format!("Invalid xychart JSON: {e}"))?;
    if diag.series.is_empty() {
        return Err("XY chart JSON must contain at least one series.".to_string());
    }
    for (i, s) in diag.series.iter().enumerate() {
        if s.values.is_empty() || s.values.iter().any(|v| !v.is_finite()) {
            return Err(format!(
                "XY chart series[{i}] \"{}\" must contain finite values.",
                s.label
            ));
        }
    }
    if diag.x_categories.is_empty() {
        let max_len = diag.series.iter().map(|s| s.values.len()).max().unwrap_or(0);
        diag.x_categories = (1..=max_len).map(|i| i.to_string()).collect();
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("xychart"), "xychart");
    }
    diag.kind = default_xychart_kind();
    Ok(diag)
}

pub fn parse_json_xychart(input: &str) -> Result<XyChartDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid xychart JSON input: {e}"))?;
    parse_json_xychart_value(&val)
}

pub fn parse_mermaid_pie(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<PieChartDiagram, String> {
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
        return Err("Pie chart input is empty (expected `pie`).".to_string());
    };
    let header = lines[h_idx].trim();
    let header_lower = header.to_ascii_lowercase();
    if header_lower != "pie" && !header_lower.starts_with("pie ") {
        return Err(format!(
            "Line {}: expected `pie` header, got \"{header}\".",
            h_idx + 1
        ));
    }

    let mut show_data = header_lower.contains("showdata");
    if let Some(t_pos) = header_lower.find("title ") {
        let t = strip_quotes(&header[t_pos + "title ".len()..]);
        if !t.is_empty() {
            title = Some(t);
        }
    }

    let mut slices: Vec<PieSlice> = Vec::new();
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
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower == "showdata" {
            show_data = true;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("title ").or_else(|| trimmed.strip_prefix("title:")) {
            title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("subtitle ").or_else(|| trimmed.strip_prefix("subtitle:")) {
            subtitle = Some(strip_quotes(rest));
            continue;
        }

        let Some((lbl_raw, val_raw)) = trimmed.rsplit_once(':') else {
            return Err(format!(
                "Line {line_no}: expected `\"Label\" : value`, got \"{trimmed}\"."
            ));
        };
        let label = strip_quotes(lbl_raw);
        if label.is_empty() {
            return Err(format!("Line {line_no}: pie slice label must not be empty."));
        }
        let val: f64 = val_raw.trim().parse().map_err(|_| {
            format!("Line {line_no}: invalid pie slice value \"{}\".", val_raw.trim())
        })?;
        if !val.is_finite() || val < 0.0 {
            return Err(format!(
                "Line {line_no}: pie slice value must be finite and non-negative, got {val}."
            ));
        }
        slices.push(PieSlice {
            label,
            value: val,
            phase_color: None,
        });
    }

    if slices.is_empty() {
        return Err("Pie chart must contain at least one slice.".to_string());
    }
    let total: f64 = slices.iter().map(|s| s.value).sum();
    if total <= 0.0 {
        return Err("Pie chart slice values must sum to a positive number.".to_string());
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("pie-chart"), "pie-chart");
    Ok(PieChartDiagram {
        kind: default_pie_kind(),
        id,
        title,
        subtitle,
        show_data,
        slices,
    })
}

pub fn parse_json_pie_value(val: &Value) -> Result<PieChartDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Pie chart JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if kind != "pie" {
            return Err(format!("Expected kind=\"pie\", got \"{kind}\"."));
        }
    }
    let mut diag = PieChartDiagram::deserialize(val)
        .map_err(|e| format!("Invalid pie JSON: {e}"))?;
    if diag.slices.is_empty() {
        return Err("Pie JSON must contain at least one slice.".to_string());
    }
    let mut sum = 0.0;
    for (i, s) in diag.slices.iter().enumerate() {
        if s.label.trim().is_empty() || !s.value.is_finite() || s.value < 0.0 {
            return Err(format!("Invalid pie slice[{i}] \"{}\".", s.label));
        }
        sum += s.value;
    }
    if sum <= 0.0 {
        return Err("Pie JSON slice values must sum to > 0.".to_string());
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("pie-chart"), "pie-chart");
    }
    diag.kind = default_pie_kind();
    Ok(diag)
}

pub fn parse_json_pie(input: &str) -> Result<PieChartDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid pie JSON input: {e}"))?;
    parse_json_pie_value(&val)
}

fn nice_y_ticks(y_range: Option<(f64, f64)>, series: &[XySeries]) -> (f64, f64, Vec<f64>) {
    let (raw_min, raw_max) = if let Some((lo, hi)) = y_range {
        (lo, hi)
    } else {
        let mut min_v = f64::INFINITY;
        let mut max_v = f64::NEG_INFINITY;
        for s in series {
            for &v in &s.values {
                min_v = min_v.min(v);
                max_v = max_v.max(v);
            }
        }
        if !min_v.is_finite() || !max_v.is_finite() {
            (0.0, 100.0)
        } else {
            let lo = if min_v >= 0.0 { 0.0 } else { min_v };
            let hi = if max_v <= 0.0 { 0.0 } else { max_v };
            if (hi - lo).abs() < 1e-9 {
                (lo, lo + 10.0)
            } else {
                (lo, hi)
            }
        }
    };

    let span = (raw_max - raw_min).abs().max(1e-6);
    let rough_step = span / 5.0;
    let mag = 10.0_f64.powf(rough_step.log10().floor());
    let norm = rough_step / mag;
    let nice_norm = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    let step = nice_norm * mag;

    let y_min = if y_range.is_some() {
        raw_min
    } else {
        (raw_min / step).floor() * step
    };
    let y_max = if y_range.is_some() {
        raw_max
    } else {
        (raw_max / step).ceil() * step
    };

    let mut ticks = Vec::new();
    if y_range.is_some() {
        for i in 0..=5 {
            ticks.push(y_min + (y_max - y_min) * (i as f64) / 5.0);
        }
    } else {
        let count = (((y_max - y_min) / step).round() as usize).clamp(2, 10);
        for i in 0..=count {
            ticks.push(y_min + (i as f64) * step);
        }
    }
    (y_min, y_max, ticks)
}

struct XyLayout {
    svg_w: f64,
    svg_h: f64,
    plot_x: f64,
    plot_y: f64,
    plot_w: f64,
    plot_h: f64,
    y_min: f64,
    y_max: f64,
    y_ticks: Vec<f64>,
    zero_y: f64,
    cat_count: usize,
    slot_w: f64,
}

fn layout_xychart(diagram: &XyChartDiagram, density: LayoutDensity) -> XyLayout {
    let cat_count = diagram
        .x_categories
        .len()
        .max(diagram.series.iter().map(|s| s.values.len()).max().unwrap_or(1))
        .max(1);
    let (y_min, y_max, y_ticks) = nice_y_ticks(diagram.y_range, &diagram.series);

    let max_ytick_w = y_ticks
        .iter()
        .map(|&v| text_width(&fmt_num(v).to_string(), 10.5, true, 0.0))
        .fold(28.0_f64, f64::max);
    let has_y_label = diagram.y_axis_label.as_deref().is_some_and(|s| !s.trim().is_empty());
    let has_x_label = diagram.x_axis_label.as_deref().is_some_and(|s| !s.trim().is_empty());
    let has_title = diagram.title.as_deref().is_some_and(|s| !s.trim().is_empty());
    let has_sub = diagram.subtitle.as_deref().is_some_and(|s| !s.trim().is_empty());

    let slot_w = match density {
        LayoutDensity::Compact => 58.0,
        LayoutDensity::Balanced => 72.0,
        LayoutDensity::Spacious => 88.0,
    };
    let plot_x = ceil4(max_ytick_w + if has_y_label { 46.0 } else { 24.0 }).max(64.0);
    let plot_y = 28.0
        + if has_title { 26.0 } else { 0.0 }
        + if has_sub { 18.0 } else { 0.0 }
        + 34.0; // legend row
    let plot_w = ceil4((cat_count as f64) * slot_w).max(360.0);
    let plot_h = match density {
        LayoutDensity::Compact => 220.0,
        LayoutDensity::Balanced => 260.0,
        LayoutDensity::Spacious => 310.0,
    };

    let map_y = |v: f64| -> f64 {
        let span = (y_max - y_min).max(1e-6);
        let frac = ((v - y_min) / span).clamp(0.0, 1.0);
        round4(plot_y + plot_h - frac * plot_h)
    };
    let zero_y = map_y(0.0_f64.clamp(y_min, y_max));

    let svg_w = ceil4(plot_x + plot_w + 32.0).max(520.0);
    let svg_h = ceil4(plot_y + plot_h + 48.0 + if has_x_label { 22.0 } else { 0.0 });

    XyLayout {
        svg_w,
        svg_h,
        plot_x,
        plot_y,
        plot_w,
        plot_h,
        y_min,
        y_max,
        y_ticks,
        zero_y,
        cat_count,
        slot_w: plot_w / (cat_count as f64),
    }
}

fn render_xychart_svg_inner(
    diagram: &XyChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, XyLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_xychart(diagram, resolved.density);
    let seq = next_svg_seq();
    let root_id = format!("xychart-{}-{seq}", slugify(&diagram.id, "xychart"));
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
            title: diagram.title.as_deref().unwrap_or("XY Chart"),
            desc: diagram.subtitle.as_deref().unwrap_or("Bar and line chart."),
            css: &base_css,
        },
    );
    out.push("</defs>".to_string());

    out.push(SVG_PAPER_RECT.to_string());

    if let Some(ref t) = diagram.title {
        out.push(format!(
            "<text x=\"24\" y=\"28\" fill=\"var(--sc-ink)\" font-size=\"16\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.01em\">{}</text>",
            esc_xml(t)
        ));
    }
    if let Some(ref s) = diagram.subtitle {
        let sy = if diagram.title.is_some() { 46.0 } else { 28.0 };
        out.push(format!(
            "<text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(sy),
            esc_xml(s)
        ));
    }

    // Legend row above plot
    let legend_y = layout.plot_y - 16.0;
    let mut lx = layout.plot_x + layout.plot_w;
    for (si, s) in diagram.series.iter().enumerate().rev() {
        let paint = series_svg_paint(s.phase_color, si);
        let lbl_w = text_width(&s.label, 10.5, false, 0.0);
        let item_w = lbl_w + 26.0;
        lx -= item_w;
        if s.kind == XySeriesKind::Bar {
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"11\" height=\"11\" rx=\"2.5\" {} stroke=\"{}\" stroke-width=\"1.2\"/>",
                fmt_num(lx),
                fmt_num(legend_y - 5.5),
                paint.fill_attr,
                paint.stroke
            ));
        } else {
            out.push(format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"2.4\"/>",
                fmt_num(lx),
                fmt_num(legend_y),
                fmt_num(lx + 14.0),
                fmt_num(legend_y),
                paint.stroke
            ));
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"3.2\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"1.2\"/>",
                fmt_num(lx + 7.0),
                fmt_num(legend_y),
                paint.stroke
            ));
        }
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(lx + 18.0),
            fmt_num(legend_y),
            esc_xml(&s.label)
        ));
        lx -= 14.0;
    }

    // Grid lines & Y-axis ticks
    let span = (layout.y_max - layout.y_min).max(1e-6);
    let map_y = |v: f64| -> f64 {
        let frac = ((v - layout.y_min) / span).clamp(0.0, 1.0);
        round4(layout.plot_y + layout.plot_h - frac * layout.plot_h)
    };
    for &tick in &layout.y_ticks {
        let gy = map_y(tick);
        let is_zero = tick.abs() < 1e-6;
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"{}\"{}/>",
            fmt_num(layout.plot_x),
            fmt_num(gy),
            fmt_num(layout.plot_x + layout.plot_w),
            fmt_num(gy),
            if is_zero { "1.3" } else { "0.9" },
            if is_zero { "" } else { " stroke-dasharray=\"3 3\"" }
        ));
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_MONO}\" text-anchor=\"end\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.plot_x - 8.0),
            fmt_num(gy),
            fmt_num(tick)
        ));
    }

    // Axes
    out.push(format!(
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-ink)\" stroke-opacity=\"0.45\" stroke-width=\"1.2\"/>",
        fmt_num(layout.plot_x),
        fmt_num(layout.plot_y),
        fmt_num(layout.plot_x),
        fmt_num(layout.plot_y + layout.plot_h)
    ));
    out.push(format!(
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-ink)\" stroke-opacity=\"0.55\" stroke-width=\"1.3\"/>",
        fmt_num(layout.plot_x),
        fmt_num(layout.zero_y),
        fmt_num(layout.plot_x + layout.plot_w),
        fmt_num(layout.zero_y)
    ));

    if let Some(ref ylbl) = diagram.y_axis_label {
        let cy = layout.plot_y + layout.plot_h * 0.5;
        out.push(format!(
            "<text x=\"16\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" transform=\"rotate(-90 16 {})\">{}</text>",
            fmt_num(cy),
            fmt_num(cy),
            esc_xml(ylbl)
        ));
    }
    if let Some(ref xlbl) = diagram.x_axis_label {
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
            fmt_num(layout.plot_x + layout.plot_w * 0.5),
            fmt_num(layout.svg_h - 14.0),
            esc_xml(xlbl)
        ));
    }

    // X category labels
    for (ci, cat) in diagram.x_categories.iter().enumerate() {
        let cx = round4(layout.plot_x + (ci as f64 + 0.5) * layout.slot_w);
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
            fmt_num(cx),
            fmt_num(layout.plot_y + layout.plot_h + 18.0),
            esc_xml(cat)
        ));
    }

    // Grouped bar series
    let bar_indices: Vec<usize> = diagram
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == XySeriesKind::Bar)
        .map(|(i, _)| i)
        .collect();
    let bar_count = bar_indices.len().max(1);
    let group_w = (layout.slot_w * 0.68).min(96.0);
    let bar_gap = if bar_count > 1 { 4.0 } else { 0.0 };
    let bar_w = ((group_w - bar_gap * (bar_count.saturating_sub(1) as f64)) / (bar_count as f64)).max(8.0);

    for (bi, &si) in bar_indices.iter().enumerate() {
        let s = &diagram.series[si];
        let paint = series_svg_paint(s.phase_color, si);
        out.push(format!("<g class=\"xy-bar-series\" data-series=\"{}\">", esc_xml(&s.label)));
        for (ci, &val) in s.values.iter().enumerate() {
            if ci >= layout.cat_count {
                break;
            }
            let slot_cx = layout.plot_x + (ci as f64 + 0.5) * layout.slot_w;
            let bx = round4(slot_cx - group_w * 0.5 + (bi as f64) * (bar_w + bar_gap));
            let vy = map_y(val);
            let (by, bh) = if val >= 0.0 {
                (vy, (layout.zero_y - vy).max(1.5))
            } else {
                (layout.zero_y, (vy - layout.zero_y).max(1.5))
            };
            out.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" {} stroke=\"{}\" stroke-width=\"1.4\"><title>{}: {}</title></rect>",
                fmt_num(bx),
                fmt_num(by),
                fmt_num(bar_w),
                fmt_num(bh),
                paint.fill_attr,
                paint.stroke,
                esc_xml(&s.label),
                fmt_num(val)
            ));
        }
        out.push("</g>".to_string());
    }

    // Line series on top of bars
    for (si, s) in diagram.series.iter().enumerate() {
        if s.kind != XySeriesKind::Line {
            continue;
        }
        let paint = series_svg_paint(s.phase_color, si);
        let pts: Vec<(f64, f64, f64)> = s
            .values
            .iter()
            .take(layout.cat_count)
            .enumerate()
            .map(|(ci, &val)| {
                let x = round4(layout.plot_x + (ci as f64 + 0.5) * layout.slot_w);
                let y = map_y(val);
                (x, y, val)
            })
            .collect();
        if pts.is_empty() {
            continue;
        }
        out.push(format!("<g class=\"xy-line-series\" data-series=\"{}\">", esc_xml(&s.label)));
        if pts.len() >= 2 {
            let mut d = format!("M {} {}", fmt_num(pts[0].0), fmt_num(pts[0].1));
            for &(x, y, _) in &pts[1..] {
                d.push_str(&format!(" L {} {}", fmt_num(x), fmt_num(y)));
            }
            out.push(format!(
                "  <path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                paint.stroke
            ));
        }
        for &(x, y, val) in &pts {
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"4.2\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"1.8\"><title>{}: {}</title></circle>",
                fmt_num(x),
                fmt_num(y),
                paint.stroke,
                esc_xml(&s.label),
                fmt_num(val)
            ));
        }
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

pub fn render_xychart_svg(
    diagram: &XyChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_xychart_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_xychart_html(
    diagram: &XyChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, _) = render_xychart_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("XY Chart");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} series · {} categories",
                diagram.series.len(),
                diagram.x_categories.len()
            )
        });

    let metrics = vec![
        html_metric("Series", diagram.series.len(), Some("Bar / Line series".to_string()), false),
        html_metric("Categories", diagram.x_categories.len(), Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))), true),
    ];

    let mut headers = vec!["Category".to_string()];
    for s in &diagram.series {
        headers.push(s.label.clone());
    }
    let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();
    let rows: Vec<Vec<String>> = diagram
        .x_categories
        .iter()
        .enumerate()
        .map(|(ci, cat)| {
            let mut row = vec![cat.clone()];
            for s in &diagram.series {
                row.push(
                    s.values
                        .get(ci)
                        .map(|&v| fmt_num(v).to_string())
                        .unwrap_or_else(|| "—".to_string()),
                );
            }
            row
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · XY CHART",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} series · {}×{}",
                diagram.series.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Series data table",
            table_headers: &header_refs,
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

pub(crate) fn build_xychart_excalidraw_doc(
    diagram: &XyChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_xychart(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5859_4348_4152_5431, pal.paper.clone());

    doc.rect("xy-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);

    if let Some(ref t) = diagram.title {
        doc.text("xy-title", 24.0, 16.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    let span = (layout.y_max - layout.y_min).max(1e-6);
    let map_y = |v: f64| -> f64 {
        let frac = ((v - layout.y_min) / span).clamp(0.0, 1.0);
        round4(layout.plot_y + layout.plot_h - frac * layout.plot_h)
    };

    for (ti, &tick) in layout.y_ticks.iter().enumerate() {
        let gy = map_y(tick);
        doc.line(
            format!("xy-grid-{ti}"),
            layout.plot_x,
            gy,
            layout.plot_x + layout.plot_w,
            gy,
            &pal.grid,
            1.0,
            "dashed",
        );
        doc.text(
            format!("xy-ytick-{ti}"),
            8.0,
            gy - 8.0,
            layout.plot_x - 16.0,
            16.0,
            fmt_num(tick).to_string(),
            10.0,
            3,
            "right",
            "middle",
            &pal.muted,
            None,
        );
    }

    // Axes
    doc.line("xy-axis-y", layout.plot_x, layout.plot_y, layout.plot_x, layout.plot_y + layout.plot_h, &pal.ink, 1.4, "solid");
    doc.line("xy-axis-x", layout.plot_x, layout.zero_y, layout.plot_x + layout.plot_w, layout.zero_y, &pal.ink, 1.4, "solid");

    for (ci, cat) in diagram.x_categories.iter().enumerate() {
        let cx = round4(layout.plot_x + (ci as f64 + 0.5) * layout.slot_w);
        doc.text(
            format!("xy-xcat-{ci}"),
            cx - layout.slot_w * 0.45,
            layout.plot_y + layout.plot_h + 10.0,
            layout.slot_w * 0.9,
            16.0,
            cat.clone(),
            10.5,
            2,
            "center",
            "top",
            &pal.ink,
            None,
        );
    }

    let bar_indices: Vec<usize> = diagram
        .series
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == XySeriesKind::Bar)
        .map(|(i, _)| i)
        .collect();
    let bar_count = bar_indices.len().max(1);
    let group_w = (layout.slot_w * 0.68).min(96.0);
    let bar_gap = if bar_count > 1 { 4.0 } else { 0.0 };
    let bar_w = ((group_w - bar_gap * (bar_count.saturating_sub(1) as f64)) / (bar_count as f64)).max(8.0);

    for (bi, &si) in bar_indices.iter().enumerate() {
        let s = &diagram.series[si];
        let (stroke, fill) = series_hex_paint(s.phase_color, si, resolved.theme, &pal);
        for (ci, &val) in s.values.iter().take(layout.cat_count).enumerate() {
            let slot_cx = layout.plot_x + (ci as f64 + 0.5) * layout.slot_w;
            let bx = round4(slot_cx - group_w * 0.5 + (bi as f64) * (bar_w + bar_gap));
            let vy = map_y(val);
            let (by, bh) = if val >= 0.0 {
                (vy, (layout.zero_y - vy).max(2.0))
            } else {
                (layout.zero_y, (vy - layout.zero_y).max(2.0))
            };
            doc.rect(
                format!("xy-bar-{si}-{ci}"),
                bx,
                by,
                bar_w,
                bh,
                &stroke,
                &fill,
            )
            .stroke_width(1.4);
        }
    }

    for (si, s) in diagram.series.iter().enumerate() {
        if s.kind != XySeriesKind::Line {
            continue;
        }
        let (stroke, _) = series_hex_paint(s.phase_color, si, resolved.theme, &pal);
        let pts: Vec<(f64, f64)> = s
            .values
            .iter()
            .take(layout.cat_count)
            .enumerate()
            .map(|(ci, &val)| {
                (
                    round4(layout.plot_x + (ci as f64 + 0.5) * layout.slot_w),
                    map_y(val),
                )
            })
            .collect();
        if pts.len() >= 2 {
            let p0 = pts[0];
            let rel: Vec<[f64; 2]> = pts.iter().map(|&(x, y)| [round4(x - p0.0), round4(y - p0.1)]).collect();
            doc.polyline(format!("xy-line-{si}"), p0.0, p0.1, rel, &stroke, 2.4, "solid");
        }
        for (ci, &(x, y)) in pts.iter().enumerate() {
            doc.ellipse(
                format!("xy-dot-{si}-{ci}"),
                x - 4.0,
                y - 4.0,
                8.0,
                8.0,
                &pal.paper,
                &stroke,
            )
            .stroke_width(1.4);
        }
    }

    Ok(doc)
}

pub fn render_xychart_excalidraw(
    diagram: &XyChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_xychart_excalidraw_doc(diagram, options)?.to_json()
}

struct PieWedge {
    label: String,
    value: f64,
    pct: f64,
    start_angle: f64,
    end_angle: f64,
    phase: Option<EditorialPhaseColor>,
    index: usize,
}

struct PieLayout {
    svg_w: f64,
    svg_h: f64,
    cx: f64,
    cy: f64,
    outer_r: f64,
    inner_r: f64,
    legend_x: f64,
    legend_y: f64,
    total: f64,
    wedges: Vec<PieWedge>,
}

fn layout_pie(diagram: &PieChartDiagram, density: LayoutDensity) -> PieLayout {
    let total: f64 = diagram.slices.iter().map(|s| s.value).sum::<f64>().max(1e-9);
    let has_title = diagram.title.as_deref().is_some_and(|s| !s.trim().is_empty());
    let has_sub = diagram.subtitle.as_deref().is_some_and(|s| !s.trim().is_empty());

    let outer_r = match density {
        LayoutDensity::Compact => 96.0,
        LayoutDensity::Balanced => 116.0,
        LayoutDensity::Spacious => 136.0,
    };
    let inner_r = round4(outer_r * 0.46);
    let top_pad = 24.0 + if has_title { 28.0 } else { 0.0 } + if has_sub { 18.0 } else { 0.0 };
    let cx = 36.0 + outer_r;
    let legend_row_h = 26.0;
    let legend_h = (diagram.slices.len() as f64) * legend_row_h;
    let body_h = (outer_r * 2.0).max(legend_h);
    let cy = round4(top_pad + body_h * 0.5);

    let max_lbl_w = diagram
        .slices
        .iter()
        .map(|s| {
            let txt = if diagram.show_data {
                format!("{} — {} (100.0%)", s.label, fmt_num(s.value))
            } else {
                format!("{} (100.0%)", s.label)
            };
            text_width(&txt, 11.5, false, 0.0)
        })
        .fold(140.0_f64, f64::max);

    let legend_x = cx + outer_r + 36.0;
    let legend_y = round4(cy - legend_h * 0.5);
    let svg_w = ceil4(legend_x + max_lbl_w + 40.0).max(520.0);
    let svg_h = ceil4(top_pad + body_h + 28.0);

    let mut wedges = Vec::with_capacity(diagram.slices.len());
    let mut angle = -FRAC_PI_2;
    for (i, s) in diagram.slices.iter().enumerate() {
        let frac = s.value / total;
        let span = frac * 2.0 * PI;
        let end_angle = angle + span;
        wedges.push(PieWedge {
            label: s.label.clone(),
            value: s.value,
            pct: frac * 100.0,
            start_angle: angle,
            end_angle,
            phase: s.phase_color,
            index: i,
        });
        angle = end_angle;
    }

    PieLayout {
        svg_w,
        svg_h,
        cx,
        cy,
        outer_r,
        inner_r,
        legend_x,
        legend_y,
        total,
        wedges,
    }
}

fn render_pie_svg_inner(
    diagram: &PieChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, PieLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_pie(diagram, resolved.density);
    let seq = next_svg_seq();
    let root_id = format!("pie-{}-{seq}", slugify(&diagram.id, "pie"));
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
            title: diagram.title.as_deref().unwrap_or("Pie Chart"),
            desc: diagram
                .subtitle
                .as_deref()
                .unwrap_or("Proportional share pie chart."),
            css: &base_css,
        },
    );
    out.push("</defs>".to_string());

    out.push(SVG_PAPER_RECT.to_string());

    if let Some(ref t) = diagram.title {
        out.push(format!(
            "<text x=\"24\" y=\"28\" fill=\"var(--sc-ink)\" font-size=\"16\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.01em\">{}</text>",
            esc_xml(t)
        ));
    }
    if let Some(ref s) = diagram.subtitle {
        let sy = if diagram.title.is_some() { 46.0 } else { 28.0 };
        out.push(format!(
            "<text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(sy),
            esc_xml(s)
        ));
    }

    // Donut wedges via pure f64 trig
    for w in &layout.wedges {
        if w.value <= 0.0 {
            continue;
        }
        let paint = series_svg_paint(w.phase, w.index);
        let span = w.end_angle - w.start_angle;
        if span >= 2.0 * PI - 1e-4 {
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"2\"><title>{}: {} (100%)</title></circle>",
                fmt_num(layout.cx),
                fmt_num(layout.cy),
                fmt_num(layout.outer_r),
                paint.stroke,
                esc_xml(&w.label),
                fmt_num(w.value)
            ));
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"var(--sc-paper)\"/>",
                fmt_num(layout.cx),
                fmt_num(layout.cy),
                fmt_num(layout.inner_r)
            ));
        } else {
            let x1 = round4(layout.cx + layout.outer_r * w.start_angle.cos());
            let y1 = round4(layout.cy + layout.outer_r * w.start_angle.sin());
            let x2 = round4(layout.cx + layout.outer_r * w.end_angle.cos());
            let y2 = round4(layout.cy + layout.outer_r * w.end_angle.sin());
            let ix2 = round4(layout.cx + layout.inner_r * w.end_angle.cos());
            let iy2 = round4(layout.cy + layout.inner_r * w.end_angle.sin());
            let ix1 = round4(layout.cx + layout.inner_r * w.start_angle.cos());
            let iy1 = round4(layout.cy + layout.inner_r * w.start_angle.sin());
            let large_arc = if span > PI { 1 } else { 0 };
            let d = format!(
                "M {} {} A {} {} 0 {large_arc} 1 {} {} L {} {} A {} {} 0 {large_arc} 0 {} {} Z",
                fmt_num(x1),
                fmt_num(y1),
                fmt_num(layout.outer_r),
                fmt_num(layout.outer_r),
                fmt_num(x2),
                fmt_num(y2),
                fmt_num(ix2),
                fmt_num(iy2),
                fmt_num(layout.inner_r),
                fmt_num(layout.inner_r),
                fmt_num(ix1),
                fmt_num(iy1)
            );
            out.push(format!(
                "<path class=\"pie-slice\" d=\"{d}\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"2\"><title>{}: {} ({:.1}%)</title></path>",
                paint.stroke,
                esc_xml(&w.label),
                fmt_num(w.value),
                w.pct
            ));
        }

        if w.pct >= 7.5 {
            let mid = (w.start_angle + w.end_angle) * 0.5;
            let lbl_r = (layout.outer_r + layout.inner_r) * 0.5;
            let lx = round4(layout.cx + lbl_r * mid.cos());
            let ly = round4(layout.cy + lbl_r * mid.sin());
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-paper)\" font-size=\"10.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{:.0}%</text>",
                fmt_num(lx),
                fmt_num(ly),
                w.pct
            ));
        }
    }

    // Center summary badge inside donut cutout
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"15\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
        fmt_num(layout.cx),
        fmt_num(layout.cy - 7.0),
        fmt_num(layout.total)
    ));
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">TOTAL</text>",
        fmt_num(layout.cx),
        fmt_num(layout.cy + 10.0)
    ));

    // Right-hand legend
    for (i, w) in layout.wedges.iter().enumerate() {
        let paint = series_svg_paint(w.phase, w.index);
        let ry = layout.legend_y + (i as f64) * 26.0 + 10.0;
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"12\" height=\"12\" rx=\"3\" fill=\"{}\"/>",
            fmt_num(layout.legend_x),
            fmt_num(ry - 6.0),
            paint.stroke
        ));
        let txt = if diagram.show_data {
            format!("{} — {} ({:.1}%)", w.label, fmt_num(w.value), w.pct)
        } else {
            format!("{} ({:.1}%)", w.label, w.pct)
        };
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.legend_x + 20.0),
            fmt_num(ry),
            esc_xml(&txt)
        ));
    }

    out.push("</svg>".to_string());
    let built = BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    };
    Ok((built, layout))
}

pub fn render_pie_svg(
    diagram: &PieChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_pie_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_pie_html(
    diagram: &PieChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, layout) = render_pie_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Pie Chart");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!("{} slices · total {}", diagram.slices.len(), fmt_num(layout.total))
        });

    let top_slice = layout
        .wedges
        .iter()
        .max_by(|a, b| a.value.total_cmp(&b.value));
    let metrics = vec![
        html_metric("Slices", diagram.slices.len(), Some("Segments".to_string()), false),
        html_metric("Total", fmt_num(layout.total), Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))), true),
        html_metric(
            "Largest Share",
            top_slice.map(|w| format!("{:.1}%", w.pct)).unwrap_or_else(|| "—".to_string()),
            top_slice.map(|w| w.label.clone()),
            false,
        ),
    ];

    let rows: Vec<Vec<String>> = layout
        .wedges
        .iter()
        .map(|w| vec![w.label.clone(), fmt_num(w.value).to_string(), format!("{:.1}%", w.pct)])
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · PIE CHART",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} slices · {}×{}",
                diagram.slices.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Slice breakdown",
            table_headers: &["Label", "Value", "Share"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

pub(crate) fn build_pie_excalidraw_doc(
    diagram: &PieChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_pie(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5049_4543_4841_5254, pal.paper.clone());

    doc.rect("pie-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);

    if let Some(ref t) = diagram.title {
        doc.text("pie-title", 24.0, 16.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    // Excalidraw pie approximation: outer ring + inner donut + radial spoke lines + proportional legend bars
    doc.ellipse(
        "pie-outer",
        layout.cx - layout.outer_r,
        layout.cy - layout.outer_r,
        layout.outer_r * 2.0,
        layout.outer_r * 2.0,
        &pal.ink,
        &pal.zone_fill,
    )
    .stroke_width(1.6);

    for (i, w) in layout.wedges.iter().enumerate() {
        let (stroke, _) = series_hex_paint(w.phase, w.index, resolved.theme, &pal);
        let x1 = round4(layout.cx + layout.inner_r * w.start_angle.cos());
        let y1 = round4(layout.cy + layout.inner_r * w.start_angle.sin());
        let x2 = round4(layout.cx + layout.outer_r * w.start_angle.cos());
        let y2 = round4(layout.cy + layout.outer_r * w.start_angle.sin());
        doc.line(format!("pie-spoke-{i}"), x1, y1, x2, y2, &pal.ink, 1.4, "solid");

        let mid = (w.start_angle + w.end_angle) * 0.5;
        let lbl_r = (layout.outer_r + layout.inner_r) * 0.5;
        let lx = round4(layout.cx + lbl_r * mid.cos());
        let ly = round4(layout.cy + lbl_r * mid.sin());
        if w.pct >= 7.5 {
            doc.text(
                format!("pie-pct-{i}"),
                lx - 20.0,
                ly - 8.0,
                40.0,
                16.0,
                format!("{:.0}%", w.pct),
                10.0,
                3,
                "center",
                "middle",
                &stroke,
                None,
            );
        }

        // Right-hand labeled proportional legend bar
        let ry = layout.legend_y + (i as f64) * 26.0;
        let swatch_id = format!("pie-swatch-{i}");
        doc.rect(swatch_id, layout.legend_x, ry + 3.0, 14.0, 14.0, &stroke, &stroke)
            .stroke_width(1.2);
        let txt = format!("{} — {} ({:.1}%)", w.label, fmt_num(w.value), w.pct);
        doc.text(
            format!("pie-leg-{i}"),
            layout.legend_x + 22.0,
            ry + 1.0,
            (layout.svg_w - layout.legend_x - 36.0).max(120.0),
            18.0,
            txt,
            11.0,
            2,
            "left",
            "middle",
            &pal.ink,
            None,
        );
    }

    let center_id = "pie-center";
    let center_txt_id = "pie-center-txt";
    doc.ellipse(
        center_id,
        layout.cx - layout.inner_r,
        layout.cy - layout.inner_r,
        layout.inner_r * 2.0,
        layout.inner_r * 2.0,
        &pal.paper_border,
        &pal.paper,
    )
    .stroke_width(1.4)
    .bind_text(center_txt_id);
    doc.text(
        center_txt_id,
        layout.cx - layout.inner_r + 6.0,
        layout.cy - 14.0,
        (layout.inner_r * 2.0 - 12.0).max(24.0),
        28.0,
        format!("{}\nTOTAL", fmt_num(layout.total)),
        11.0,
        3,
        "center",
        "middle",
        &pal.ink,
        Some(center_id),
    );

    Ok(doc)
}

pub fn render_pie_excalidraw(
    diagram: &PieChartDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_pie_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XY_FIXTURE: &str = r#"
xychart-beta
  title "Quarterly Revenue vs Target ($M)"
  x-axis [Q1, Q2, Q3, Q4]
  y-axis "Revenue ($M)" 0 --> 120
  bar "Actual" [54, 72, 88, 108]
  line "Target" [50, 68, 85, 100]
"#;

    const PIE_FIXTURE: &str = r#"
pie showData
  title Production Traffic Share
  "Direct API" : 48.5
  "Web App" : 27.0
  "Mobile iOS" : 14.5
  "Webhooks" : 10.0
"#;

    #[test]
    fn parses_mermaid_and_json_xychart() {
        let diag = parse_mermaid_xychart(XY_FIXTURE, None).expect("xychart parses");
        assert_eq!(diag.title.as_deref(), Some("Quarterly Revenue vs Target ($M)"));
        assert_eq!(diag.x_categories, vec!["Q1", "Q2", "Q3", "Q4"]);
        assert_eq!(diag.y_range, Some((0.0, 120.0)));
        assert_eq!(diag.series.len(), 2);
        assert_eq!(diag.series[0].kind, XySeriesKind::Bar);
        assert_eq!(diag.series[1].kind, XySeriesKind::Line);

        let json = r#"{
          "kind": "xychart",
          "title": "Latency P99",
          "xCategories": ["Mon", "Tue", "Wed"],
          "series": [{ "kind": "line", "label": "P99 ms", "values": [12.5, 15.0, 11.2] }]
        }"#;
        let jdiag = parse_json_xychart(json).expect("json xychart parses");
        assert_eq!(jdiag.series[0].values.len(), 3);
    }

    #[test]
    fn renders_xychart_svg_html_and_excalidraw() {
        let diag = parse_mermaid_xychart(XY_FIXTURE, None).expect("xychart parses");
        let svg = render_xychart_svg(&diag, None).expect("svg ok");
        assert!(svg.svg.contains("<svg "));
        assert!(svg.svg.contains("xy-bar-series"));
        assert!(svg.svg.contains("xy-line-series"));
        assert!(!svg.svg.contains("NaN"));

        let html = render_xychart_html(&diag, None).expect("html ok");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · XY CHART"));

        let ex = render_xychart_excalidraw(&diag, None).expect("excalidraw ok");
        assert!(!ex.contains("var(--"));
        assert!(!ex.contains("NaN"));
        let v: Value = serde_json::from_str(&ex).unwrap();
        assert_eq!(v["type"], "excalidraw");
    }

    #[test]
    fn parses_and_renders_pie_chart_including_single_slice() {
        let diag = parse_mermaid_pie(PIE_FIXTURE, None).expect("pie parses");
        assert!(diag.show_data);
        assert_eq!(diag.slices.len(), 4);

        let svg = render_pie_svg(&diag, None).expect("pie svg ok");
        assert!(svg.svg.contains("pie-slice"));
        assert!(svg.svg.contains("49%") || svg.svg.contains("48.5"));
        assert!(!svg.svg.contains("NaN"));

        let html = render_pie_html(&diag, None).expect("pie html ok");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · PIE CHART"));

        let ex = render_pie_excalidraw(&diag, None).expect("pie excalidraw ok");
        assert!(!ex.contains("var(--"));
        assert!(!ex.contains("NaN"));

        // Single 100% slice must render cleanly without degenerate SVG arc
        let single = parse_mermaid_pie("pie\n  \"All\" : 100", None).expect("single pie ok");
        let single_svg = render_pie_svg(&single, None).expect("single svg ok");
        assert!(single_svg.svg.contains("<circle "));
        assert!(!single_svg.svg.contains("NaN"));
    }

    #[test]
    fn parses_example_revenue_xychart_and_traffic_pie_fixtures() {
        let xy_raw = include_str!("../../../examples/families/revenue-xychart.mmd");
        let xy = parse_mermaid_xychart(xy_raw, None).expect("revenue-xychart.mmd must parse");
        assert_eq!(xy.series.len(), 3);
        let xy_svg = render_xychart_svg(&xy, None).expect("xy svg ok");
        assert!(xy_svg.svg.contains("Annual Recurring Revenue"));

        let pie_raw = include_str!("../../../examples/families/traffic-pie.mmd");
        let pie = parse_mermaid_pie(pie_raw, None).expect("traffic-pie.mmd must parse");
        assert_eq!(pie.slices.len(), 5);
        let pie_svg = render_pie_svg(&pie, None).expect("pie svg ok");
        assert!(pie_svg.svg.contains("Edge Gateway Traffic Breakdown"));
    }

    #[test]
    fn xychart_uses_accent_for_series_zero_and_series_palette_for_subsequent() {
        let xy = parse_mermaid_xychart(
            "xychart-beta\n  x-axis [A, B]\n  bar \"Primary\" [10, 20]\n  bar \"Secondary\" [15, 25]\n  line \"Trend\" [12, 22]",
            None,
        )
        .expect("xychart parses");

        let svg = render_xychart_svg(&xy, None).expect("svg ok");
        assert!(svg.svg.contains("stroke=\"var(--sc-accent)\""));
        assert!(svg.svg.contains("stroke=\"var(--sc-series-1)\""));
        assert!(svg.svg.contains("stroke=\"var(--sc-series-2)\""));

        let ex_light = render_xychart_excalidraw(
            &xy,
            Some(&RenderOptions {
                preset: Some("editorial-cool".to_string()),
                ..Default::default()
            }),
        )
        .expect("light excalidraw ok");
        assert!(ex_light.contains("#bf4520"));
        assert!(ex_light.contains(SERIES_PALETTE_LIGHT[0]));
        assert!(ex_light.contains(SERIES_PALETTE_LIGHT[1]));

        let ex_dark = render_xychart_excalidraw(
            &xy,
            Some(&RenderOptions {
                preset: Some("terminal".to_string()),
                ..Default::default()
            }),
        )
        .expect("dark excalidraw ok");
        assert!(ex_dark.contains("#ff5a36"));
        assert!(ex_dark.contains(SERIES_PALETTE_DARK[0]));
        assert!(ex_dark.contains(SERIES_PALETTE_DARK[1]));
    }
}
