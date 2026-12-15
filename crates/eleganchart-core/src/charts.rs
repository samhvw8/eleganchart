use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, round4, text_width, wrap_text, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style};
use crate::editorial::types::EditorialPhaseColor;
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc};
use crate::frontends::MermaidParseOptions;
use crate::parse_util::{slugify, strip_inline_comment, strip_quotes};
use crate::profiles::{
    resolve_render_options, LayoutDensity, RenderOptions, ThemeMode, ThemeProfile,
    SERIES_PALETTE_DARK, SERIES_PALETTE_LIGHT,
};
use crate::svg_util::{next_svg_seq, push_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT};

const TREEMAP_PHASES: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Pink,
    EditorialPhaseColor::Yellow,
];

// ============================================================================
// Shared parsing, numeric, color & SVG helpers
// ============================================================================

fn charts_svg_css(root_id: &str, profile: Option<&ThemeProfile>) -> String {
    let base = svg_theme_style(root_id, profile);
    format!(
        "{base}\n\
         #{root_id} {{\n\
           --sc-accent: var(--sc-tone-focal-stroke, #bf4520);\n\
           --sc-accent-tint: var(--sc-tone-focal-fill, #fdf0ec);\n\
           --sc-closed-stroke: var(--sc-tone-closed-stroke, #1b5e46);\n\
           --sc-closed-fill: var(--sc-tone-closed-fill, #ecfdf5);\n\
         }}\n\
         #{root_id} .tnum {{ font-variant-numeric: tabular-nums; }}"
    )
}

fn split_leading_quoted(s: &str) -> (Option<String>, &str) {
    let t = s.trim();
    let mut chars = t.chars();
    let Some(q) = chars.next() else {
        return (None, t);
    };
    if q != '"' && q != '\'' {
        return (None, t);
    }
    let mut escaped = false;
    let mut out = String::new();
    for (idx, ch) in t[q.len_utf8()..].char_indices() {
        if escaped {
            out.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == q {
            let end = q.len_utf8() + idx + ch.len_utf8();
            return (Some(out.trim().to_string()), t[end..].trim());
        }
        out.push(ch);
    }
    (None, t)
}

fn split_label_and_number(raw: &str, line_no: usize) -> Result<(String, f64), String> {
    let t = raw.trim();
    let (lbl_opt, rest) = split_leading_quoted(t);
    if let Some(lbl) = lbl_opt {
        let num_str = rest.trim_start_matches([':', '=', ' ']).trim();
        let val: f64 = num_str.parse().map_err(|_| {
            format!("Line {line_no}: expected numeric value after \"{lbl}\", got \"{num_str}\".")
        })?;
        if !val.is_finite() {
            return Err(format!("Line {line_no}: numeric value must be finite."));
        }
        if lbl.is_empty() {
            return Err(format!("Line {line_no}: item label must not be empty."));
        }
        return Ok((lbl, val));
    }

    if let Some((lhs, rhs)) = t.rsplit_once(':') {
        let lbl = strip_quotes(lhs);
        let val: f64 = rhs.trim().parse().map_err(|_| {
            format!("Line {line_no}: invalid numeric value \"{}\".", rhs.trim())
        })?;
        if !val.is_finite() {
            return Err(format!("Line {line_no}: numeric value must be finite."));
        }
        if lbl.is_empty() {
            return Err(format!("Line {line_no}: item label must not be empty."));
        }
        return Ok((lbl, val));
    }

    if let Some((lhs, rhs)) = t.rsplit_once(char::is_whitespace) {
        let lbl = strip_quotes(lhs);
        if let Ok(val) = rhs.trim().parse::<f64>() {
            if !val.is_finite() {
                return Err(format!("Line {line_no}: numeric value must be finite."));
            }
            if !lbl.is_empty() {
                return Ok((lbl, val));
            }
        }
    }

    Err(format!(
        "Line {line_no}: could not parse label and value from \"{t}\"."
    ))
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
        return Err(format!("Line {line_no}: numeric list must not be empty."));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let v: f64 = item
            .trim()
            .parse()
            .map_err(|_| format!("Line {line_no}: invalid numeric value \"{item}\"."))?;
        if !v.is_finite() {
            return Err(format!("Line {line_no}: numeric value must be finite."));
        }
        out.push(v);
    }
    Ok(out)
}

fn strip_directive<'a>(trimmed: &'a str, key: &str) -> Option<&'a str> {
    let bytes = trimmed.as_bytes();
    let kbytes = key.as_bytes();
    if bytes.len() <= kbytes.len() {
        return None;
    }
    if !bytes[..kbytes.len()].eq_ignore_ascii_case(kbytes) {
        return None;
    }
    let next = bytes[kbytes.len()];
    if next == b':' || next.is_ascii_whitespace() {
        Some(trimmed[kbytes.len() + 1..].trim_start_matches([':', ' ', '\t']).trim())
    } else {
        None
    }
}

struct ParsedHeader {
    header_idx: usize,
    matched_kw: String,
    title: Option<String>,
    subtitle: Option<String>,
}

fn parse_dsl_header(
    lines: &[&str],
    expected_keywords: &[&str],
    empty_err: &str,
) -> Result<ParsedHeader, String> {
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
            if let Some(rest) = strip_directive(c, "title") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = strip_directive(c, "subtitle") {
                subtitle = Some(strip_quotes(rest));
            }
            continue;
        }
        header_idx = Some(idx);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err(empty_err.to_string());
    };
    let header = lines[h_idx].trim();
    let kw = header.split_whitespace().next().unwrap_or("");
    let kw_lower = kw.to_ascii_lowercase();
    if !expected_keywords.iter().any(|&k| k == kw_lower) {
        return Err(format!(
            "Line {}: expected `{}`, got \"{header}\".",
            h_idx + 1,
            expected_keywords.join("` or `")
        ));
    }
    let rest = header[kw.len()..].trim();
    if let Some(t_rest) = strip_directive(rest, "title") {
        if !t_rest.is_empty() {
            title = Some(strip_quotes(t_rest));
        }
    }

    Ok(ParsedHeader {
        header_idx: h_idx,
        matched_kw: kw_lower,
        title,
        subtitle,
    })
}

fn nice_step(span: f64, target_ticks: usize) -> f64 {
    let rough = (span / (target_ticks.max(2) as f64)).max(1e-9);
    let exp = rough.log10().floor();
    let pow10 = 10.0_f64.powf(exp);
    let frac = rough / pow10;
    let mult = if frac <= 1.0 {
        1.0
    } else if frac <= 2.0 {
        2.0
    } else if frac <= 2.5 {
        2.5
    } else if frac <= 5.0 {
        5.0
    } else {
        10.0
    };
    mult * pow10
}

fn nice_axis_ticks(raw_min: f64, raw_max: f64, target_ticks: usize) -> (f64, f64, Vec<f64>) {
    let mut lo = raw_min.min(raw_max);
    let mut hi = raw_min.max(raw_max);
    if (hi - lo).abs() < 1e-9 {
        if lo >= 0.0 {
            hi = if hi == 0.0 { 10.0 } else { hi * 1.2 };
            lo = 0.0;
        } else {
            lo *= 1.2;
            hi = 0.0;
        }
    }
    let step = nice_step(hi - lo, target_ticks);
    let y_min = (lo / step).floor() * step;
    let y_max = (hi / step).ceil() * step;
    let mut ticks = Vec::new();
    let count = (((y_max - y_min) / step).round() as usize).clamp(1, 14);
    for i in 0..=count {
        ticks.push(y_min + (i as f64) * step);
    }
    (y_min, y_max, ticks)
}

fn hex_to_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() == 6 {
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        Some((r, g, b))
    } else if h.len() == 3 {
        let r = u8::from_str_radix(&h[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&h[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&h[2..3], 16).ok()? * 17;
        Some((r, g, b))
    } else {
        None
    }
}

fn rgb_to_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn lerp_rgb(a: (u8, u8, u8), b: (u8, u8, u8), t: f64) -> (u8, u8, u8) {
    let f = t.clamp(0.0, 1.0);
    let lerp = |u: u8, v: u8| -> u8 {
        ((u as f64) + ((v as f64) - (u as f64)) * f)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (lerp(a.0, b.0), lerp(a.1, b.1), lerp(a.2, b.2))
}

fn wcag_relative_luminance(r: u8, g: u8, b: u8) -> f64 {
    let lin = |v: u8| -> f64 {
        let c = (v as f64) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

fn contrast_ratio(l1: f64, l2: f64) -> f64 {
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn wcag_contrast_ink(bg_hex: &str, dark_ink: &str, light_ink: &str) -> String {
    let Some((r, g, b)) = hex_to_rgb(bg_hex) else {
        return dark_ink.to_string();
    };
    let bg_lum = wcag_relative_luminance(r, g, b);
    let dark_lum = hex_to_rgb(dark_ink)
        .map(|(dr, dg, db)| wcag_relative_luminance(dr, dg, db))
        .unwrap_or(0.01);
    let light_lum = hex_to_rgb(light_ink)
        .map(|(lr, lg, lb)| wcag_relative_luminance(lr, lg, lb))
        .unwrap_or(0.95);
    let light_c = contrast_ratio(bg_lum, light_lum);
    let dark_c = contrast_ratio(bg_lum, dark_lum);
    if light_c >= 3.8 || light_c >= dark_c {
        light_ink.to_string()
    } else {
        dark_ink.to_string()
    }
}

fn series_svg_color(idx: usize, theme: ThemeMode) -> String {
    if idx == 0 {
        return "var(--sc-accent, #bf4520)".to_string();
    }
    let slot = (idx - 1) % SERIES_PALETTE_LIGHT.len();
    let fallback = if theme == ThemeMode::Dark {
        SERIES_PALETTE_DARK[slot]
    } else {
        SERIES_PALETTE_LIGHT[slot]
    };
    format!("var(--sc-series-{}, {fallback})", slot + 1)
}

fn emit_title_subtitle(out: &mut Vec<String>, title: Option<&str>, subtitle: Option<&str>) {
    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        out.push(format!(
            "<text x=\"24\" y=\"28\" fill=\"var(--sc-ink)\" font-size=\"16\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.01em\">{}</text>",
            esc_xml(t)
        ));
    }
    if let Some(s) = subtitle.filter(|s| !s.trim().is_empty()) {
        let sy = if title.is_some_and(|t| !t.trim().is_empty()) {
            46.0
        } else {
            28.0
        };
        out.push(format!(
            "<text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(sy),
            esc_xml(s)
        ));
    }
}

fn title_block_height(title: Option<&str>, subtitle: Option<&str>) -> f64 {
    let has_t = title.is_some_and(|s| !s.trim().is_empty());
    let has_s = subtitle.is_some_and(|s| !s.trim().is_empty());
    20.0 + if has_t { 26.0 } else { 0.0 } + if has_s { 18.0 } else { 0.0 }
}

// ============================================================================
// 1. WaterfallDiagram
// ============================================================================

fn default_waterfall_kind() -> String {
    "waterfall".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaterfallStepKind {
    Start,
    Add,
    Sub,
    Total,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaterfallStep {
    pub kind: WaterfallStepKind,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaterfallDiagram {
    #[serde(default = "default_waterfall_kind")]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_suffix: Option<String>,
    pub steps: Vec<WaterfallStep>,
}

fn resolve_unit_affixes(diagram: &WaterfallDiagram) -> (String, String) {
    if diagram.unit_prefix.is_some() || diagram.unit_suffix.is_some() {
        return (
            diagram.unit_prefix.clone().unwrap_or_default(),
            diagram.unit_suffix.clone().unwrap_or_default(),
        );
    }
    let Some(ref raw) = diagram.unit else {
        return (String::new(), String::new());
    };
    let u = raw.trim();
    if u.is_empty() {
        return (String::new(), String::new());
    }
    let first = u.chars().next().unwrap();
    if matches!(first, '$' | '€' | '£' | '¥') {
        let prefix = first.to_string();
        let suffix = u[first.len_utf8()..].to_string();
        (prefix, suffix)
    } else {
        (String::new(), u.to_string())
    }
}

fn format_waterfall_val(
    val: f64,
    signed: bool,
    prefix: &str,
    suffix: &str,
) -> String {
    let abs_s = fmt_num(val.abs());
    if val < 0.0 {
        format!("-{prefix}{abs_s}{suffix}")
    } else if signed && val > 0.0 {
        format!("+{prefix}{abs_s}{suffix}")
    } else {
        format!("{prefix}{abs_s}{suffix}")
    }
}

fn parse_waterfall_step_line(trimmed: &str, line_no: usize) -> Result<WaterfallStep, String> {
    let (kind, rest) = if let Some(r) = strip_directive(trimmed, "start") {
        (WaterfallStepKind::Start, r)
    } else if let Some(r) = strip_directive(trimmed, "add") {
        (WaterfallStepKind::Add, r)
    } else if let Some(r) = strip_directive(trimmed, "sub") {
        (WaterfallStepKind::Sub, r)
    } else if let Some(r) = strip_directive(trimmed, "total")
        .or_else(|| strip_directive(trimmed, "subtotal"))
    {
        (WaterfallStepKind::Total, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (WaterfallStepKind::Add, r.trim())
    } else if let Some(r) = trimmed.strip_prefix('-') {
        (WaterfallStepKind::Sub, r.trim())
    } else if let Some(r) = trimmed.strip_prefix('=') {
        (WaterfallStepKind::Total, r.trim())
    } else {
        return Err(format!(
            "Line {line_no}: unrecognized waterfall step \"{trimmed}\". Expected `start`, `add`/`+`, `sub`/`-`, or `total`/`=`."
        ));
    };

    if kind == WaterfallStepKind::Total {
        let (lbl_opt, tail) = split_leading_quoted(rest);
        if let Some(lbl) = lbl_opt {
            if lbl.is_empty() {
                return Err(format!("Line {line_no}: total step label must not be empty."));
            }
            if tail.is_empty() {
                return Ok(WaterfallStep {
                    kind,
                    label: lbl,
                    value: None,
                });
            }
            let num_str = tail.trim_start_matches([':', '=', ' ']).trim();
            let v: f64 = num_str.parse().map_err(|_| {
                format!("Line {line_no}: invalid numeric value \"{num_str}\" for total.")
            })?;
            if !v.is_finite() {
                return Err(format!("Line {line_no}: total value must be finite."));
            }
            return Ok(WaterfallStep {
                kind,
                label: lbl,
                value: Some(v),
            });
        }
        if let Ok((lbl, v)) = split_label_and_number(rest, line_no) {
            return Ok(WaterfallStep {
                kind,
                label: lbl,
                value: Some(v),
            });
        }
        let lbl = strip_quotes(rest);
        if lbl.is_empty() {
            return Err(format!("Line {line_no}: total step label must not be empty."));
        }
        return Ok(WaterfallStep {
            kind,
            label: lbl,
            value: None,
        });
    }

    let (label, val) = split_label_and_number(rest, line_no)?;
    Ok(WaterfallStep {
        kind,
        label,
        value: Some(val),
    })
}

pub fn parse_mermaid_waterfall(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<WaterfallDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = parse_dsl_header(
        &lines,
        &["waterfall"],
        "Waterfall input is empty (expected `waterfall`).",
    )?;
    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut unit: Option<String> = None;
    let mut unit_prefix: Option<String> = None;
    let mut unit_suffix: Option<String> = None;
    let mut steps: Vec<WaterfallStep> = Vec::new();

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let line_no = idx + 1;
        let (code, comment) = strip_inline_comment(raw);
        if let Some(c) = comment {
            if let Some(rest) = strip_directive(c, "title") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = strip_directive(c, "subtitle") {
                subtitle = Some(strip_quotes(rest));
            }
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "title") {
            title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "subtitle") {
            subtitle = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "unit") {
            unit = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "unit-prefix") {
            unit_prefix = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "unit-suffix") {
            unit_suffix = Some(strip_quotes(rest));
            continue;
        }
        steps.push(parse_waterfall_step_line(trimmed, line_no)?);
    }

    if steps.is_empty() {
        return Err("Waterfall diagram must contain at least one step.".to_string());
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("waterfall"), "waterfall");
    Ok(WaterfallDiagram {
        kind: default_waterfall_kind(),
        id,
        title,
        subtitle,
        unit,
        unit_prefix,
        unit_suffix,
        steps,
    })
}

pub fn parse_json_waterfall_value(val: &Value) -> Result<WaterfallDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Waterfall JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !kind.eq_ignore_ascii_case("waterfall") {
            return Err(format!("Expected kind=\"waterfall\", got \"{kind}\"."));
        }
    }
    let mut diag = WaterfallDiagram::deserialize(val)
        .map_err(|e| format!("Invalid waterfall JSON: {e}"))?;
    if diag.steps.is_empty() {
        return Err("Waterfall JSON must contain at least one step.".to_string());
    }
    for (i, st) in diag.steps.iter().enumerate() {
        if st.label.trim().is_empty() {
            return Err(format!("Waterfall step[{i}] label must not be empty."));
        }
        match st.kind {
            WaterfallStepKind::Total => {
                if let Some(v) = st.value {
                    if !v.is_finite() {
                        return Err(format!("Waterfall step[{i}] value must be finite."));
                    }
                }
            }
            WaterfallStepKind::Start | WaterfallStepKind::Add | WaterfallStepKind::Sub => {
                let Some(v) = st.value else {
                    return Err(format!(
                        "Waterfall step[{i}] \"{}\" requires a numeric value.",
                        st.label
                    ));
                };
                if !v.is_finite() {
                    return Err(format!("Waterfall step[{i}] value must be finite."));
                }
            }
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("waterfall"), "waterfall");
    }
    diag.kind = default_waterfall_kind();
    Ok(diag)
}

pub fn parse_json_waterfall(input: &str) -> Result<WaterfallDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid waterfall JSON input: {e}"))?;
    parse_json_waterfall_value(&val)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WaterfallBarKind {
    Start,
    Positive,
    Negative,
    Total,
}

struct ComputedWaterfallBar {
    label: String,
    lines: Vec<String>,
    kind: WaterfallBarKind,
    y_start: f64,
    y_end: f64,
    display_val: f64,
    signed: bool,
    connector_from_prev: Option<f64>,
}

struct WaterfallLayout {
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
    slot_w: f64,
    bar_w: f64,
    prefix: String,
    suffix: String,
    bars: Vec<ComputedWaterfallBar>,
}

fn layout_waterfall(diagram: &WaterfallDiagram, density: LayoutDensity) -> WaterfallLayout {
    let (prefix, suffix) = resolve_unit_affixes(diagram);
    let mut running = 0.0_f64;
    let mut bars = Vec::with_capacity(diagram.steps.len());
    let mut data_min = 0.0_f64;
    let mut data_max = 0.0_f64;

    for (i, st) in diagram.steps.iter().enumerate() {
        let prev = running;
        let (kind, y_start, y_end, display_val, signed) = match st.kind {
            WaterfallStepKind::Start => {
                let v = st.value.unwrap_or(0.0);
                running = v;
                (WaterfallBarKind::Start, 0.0, v, v, false)
            }
            WaterfallStepKind::Add => {
                let v = st.value.unwrap_or(0.0);
                let end = running + v;
                running = end;
                let k = if v >= 0.0 {
                    WaterfallBarKind::Positive
                } else {
                    WaterfallBarKind::Negative
                };
                (k, prev, end, v, true)
            }
            WaterfallStepKind::Sub => {
                let mag = st.value.unwrap_or(0.0).abs();
                let delta = -mag;
                let end = running + delta;
                running = end;
                (WaterfallBarKind::Negative, prev, end, delta, true)
            }
            WaterfallStepKind::Total => {
                let target = st.value.unwrap_or(running);
                running = target;
                (WaterfallBarKind::Total, 0.0, target, target, false)
            }
        };
        data_min = data_min.min(y_start).min(y_end);
        data_max = data_max.max(y_start).max(y_end);
        bars.push(ComputedWaterfallBar {
            label: st.label.clone(),
            lines: wrap_text(&st.label, 14, 2),
            kind,
            y_start,
            y_end,
            display_val,
            signed,
            connector_from_prev: if i > 0 { Some(prev) } else { None },
        });
    }

    let span = (data_max - data_min).abs().max(1.0);
    let pad_hi = data_max + span * 0.12;
    let pad_lo = if data_min < 0.0 {
        data_min - span * 0.10
    } else {
        0.0
    };
    let (y_min, y_max, y_ticks) = nice_axis_ticks(pad_lo, pad_hi, 5);

    let max_tick_w = y_ticks
        .iter()
        .map(|&v| {
            let lbl = format_waterfall_val(v, false, &prefix, &suffix);
            text_width(&lbl, 10.5, true, 0.0)
        })
        .fold(32.0_f64, f64::max);

    let slot_w = match density {
        LayoutDensity::Compact => 78.0,
        LayoutDensity::Balanced => 94.0,
        LayoutDensity::Spacious => 112.0,
    };
    let bar_w = round4(slot_w * 0.56).max(32.0);
    let plot_x = ceil4(max_tick_w + 26.0).max(68.0);
    let plot_y = title_block_height(diagram.title.as_deref(), diagram.subtitle.as_deref()) + 34.0;
    let plot_w = ceil4((bars.len() as f64) * slot_w).max(380.0);
    let plot_h = match density {
        LayoutDensity::Compact => 228.0,
        LayoutDensity::Balanced => 268.0,
        LayoutDensity::Spacious => 312.0,
    };
    let max_label_lines = bars.iter().map(|b| b.lines.len()).max().unwrap_or(1);
    let bottom_pad = 32.0 + (max_label_lines as f64) * 14.0;

    let y_span = (y_max - y_min).max(1e-6);
    let zero_frac = ((0.0_f64.clamp(y_min, y_max) - y_min) / y_span).clamp(0.0, 1.0);
    let zero_y = round4(plot_y + plot_h - zero_frac * plot_h);

    let svg_w = ceil4(plot_x + plot_w + 32.0).max(540.0);
    let svg_h = ceil4(plot_y + plot_h + bottom_pad);

    WaterfallLayout {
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
        slot_w: plot_w / (bars.len().max(1) as f64),
        bar_w,
        prefix,
        suffix,
        bars,
    }
}

fn waterfall_bar_svg_colors(kind: WaterfallBarKind) -> (&'static str, &'static str, &'static str) {
    match kind {
        WaterfallBarKind::Start => (
            "var(--sc-tone-default-pill, #f1f5f9)",
            "var(--sc-ink, #0f172a)",
            "var(--sc-ink, #0f172a)",
        ),
        WaterfallBarKind::Total => (
            "var(--sc-tone-link-fill, #eff6ff)",
            "var(--sc-tone-link-stroke, #2563eb)",
            "var(--sc-tone-link-text, #1d4ed8)",
        ),
        WaterfallBarKind::Positive => (
            "var(--sc-closed-fill, #ecfdf5)",
            "var(--sc-closed-stroke, #1b5e46)",
            "var(--sc-closed-stroke, #1b5e46)",
        ),
        WaterfallBarKind::Negative => (
            "var(--sc-accent-tint, #fdf0ec)",
            "var(--sc-accent, #bf4520)",
            "var(--sc-accent, #bf4520)",
        ),
    }
}

fn render_waterfall_svg_inner(
    diagram: &WaterfallDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, WaterfallLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_waterfall(diagram, resolved.density);
    let seq = next_svg_seq();
    let root_id = format!("waterfall-{}-{seq}", slugify(&diagram.id, "waterfall"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");

    let css = charts_svg_css(&root_id, resolved.profile.as_ref());
    let mut out = Vec::new();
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
            title: diagram.title.as_deref().unwrap_or("Waterfall Chart"),
            desc: diagram
                .subtitle
                .as_deref()
                .unwrap_or("Bridge chart showing positive and negative contributions to a total."),
            css: &css,
        },
    );
    out.push("</defs>".to_string());
    out.push(SVG_PAPER_RECT.to_string());
    emit_title_subtitle(&mut out, diagram.title.as_deref(), diagram.subtitle.as_deref());

    // Legend top-right above plot
    let legend_y = layout.plot_y - 16.0;
    let legend_items = [
        ("Start / Total", "var(--sc-tone-link-fill, #eff6ff)", "var(--sc-tone-link-stroke, #2563eb)"),
        ("Increase (+)", "var(--sc-closed-fill, #ecfdf5)", "var(--sc-closed-stroke, #1b5e46)"),
        ("Decrease (-)", "var(--sc-accent-tint, #fdf0ec)", "var(--sc-accent, #bf4520)"),
    ];
    let mut lx = layout.plot_x + layout.plot_w;
    for &(lbl, fill, stroke) in legend_items.iter().rev() {
        let lw = text_width(lbl, 10.5, false, 0.0);
        lx -= lw + 22.0;
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"11\" height=\"11\" rx=\"2.5\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.2\"/>",
            fmt_num(lx),
            fmt_num(legend_y - 5.5)
        ));
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(lx + 16.0),
            fmt_num(legend_y),
            esc_xml(lbl)
        ));
        lx -= 14.0;
    }

    let y_span = (layout.y_max - layout.y_min).max(1e-6);
    let map_y = |v: f64| -> f64 {
        let frac = ((v - layout.y_min) / y_span).clamp(0.0, 1.0);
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
        let t_lbl = format_waterfall_val(tick, false, &layout.prefix, &layout.suffix);
        out.push(format!(
            "<text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_MONO}\" text-anchor=\"end\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.plot_x - 8.0),
            fmt_num(gy),
            esc_xml(&t_lbl)
        ));
    }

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

    // Connectors first (behind bars)
    for (i, b) in layout.bars.iter().enumerate() {
        let Some(prev_val) = b.connector_from_prev else {
            continue;
        };
        let prev_cx = layout.plot_x + ((i as f64) - 0.5) * layout.slot_w;
        let cur_cx = layout.plot_x + ((i as f64) + 0.5) * layout.slot_w;
        let x1 = round4(prev_cx + layout.bar_w * 0.5);
        let x2 = round4(cur_cx - layout.bar_w * 0.5);
        let cy = map_y(prev_val);
        out.push(format!(
            "<line class=\"wf-bridge\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-soft)\" stroke-width=\"1.1\" stroke-dasharray=\"3 3\"/>",
            fmt_num(x1),
            fmt_num(cy),
            fmt_num(x2),
            fmt_num(cy)
        ));
    }

    // Bars and labels
    for (i, b) in layout.bars.iter().enumerate() {
        let cx = round4(layout.plot_x + (i as f64 + 0.5) * layout.slot_w);
        let bx = round4(cx - layout.bar_w * 0.5);
        let y1 = map_y(b.y_start);
        let y2 = map_y(b.y_end);
        let top_y = y1.min(y2);
        let bar_h = (y1 - y2).abs().max(2.0);
        let (fill, stroke, text_col) = waterfall_bar_svg_colors(b.kind);
        let val_str = format_waterfall_val(b.display_val, b.signed, &layout.prefix, &layout.suffix);

        out.push(format!(
            "<g class=\"wf-bar\" data-step=\"{}\">",
            esc_xml(&b.label)
        ));
        out.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.5\"><title>{}: {}</title></rect>",
            fmt_num(bx),
            fmt_num(top_y),
            fmt_num(layout.bar_w),
            fmt_num(bar_h),
            esc_xml(&b.label),
            esc_xml(&val_str)
        ));

        let label_y = if b.y_end >= b.y_start {
            (top_y - 8.0).max(layout.plot_y + 10.0)
        } else {
            (top_y + bar_h + 13.0).min(layout.plot_y + layout.plot_h - 4.0)
        };
        out.push(format!(
            "  <text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"{text_col}\" font-size=\"11\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\">{}</text>",
            fmt_num(cx),
            fmt_num(label_y),
            esc_xml(&val_str)
        ));
        for (li, line) in b.lines.iter().enumerate() {
            let ly = layout.plot_y + layout.plot_h + 18.0 + (li as f64) * 14.0;
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
                fmt_num(cx),
                fmt_num(ly),
                esc_xml(line)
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

pub fn render_waterfall_svg(
    diagram: &WaterfallDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_waterfall_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_waterfall_html(
    diagram: &WaterfallDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, layout) = render_waterfall_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Waterfall Chart");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} steps", layout.bars.len()));

    let start_val = layout.bars.first().map(|b| b.y_end).unwrap_or(0.0);
    let end_val = layout.bars.last().map(|b| b.y_end).unwrap_or(0.0);
    let net_delta = end_val - start_val;

    let metrics = vec![
        html_metric(
            "Opening",
            format_waterfall_val(start_val, false, &layout.prefix, &layout.suffix),
            layout.bars.first().map(|b| b.label.clone()),
            false,
        ),
        html_metric(
            "Net Change",
            format_waterfall_val(net_delta, true, &layout.prefix, &layout.suffix),
            Some(format!("{} steps", layout.bars.len())),
            false,
        ),
        html_metric(
            "Closing",
            format_waterfall_val(end_val, false, &layout.prefix, &layout.suffix),
            Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))),
            true,
        ),
    ];

    let rows: Vec<Vec<String>> = layout
        .bars
        .iter()
        .map(|b| {
            let kind_lbl = match b.kind {
                WaterfallBarKind::Start => "Start",
                WaterfallBarKind::Positive => "Increase",
                WaterfallBarKind::Negative => "Decrease",
                WaterfallBarKind::Total => "Total",
            };
            vec![
                b.label.clone(),
                kind_lbl.to_string(),
                format_waterfall_val(b.display_val, b.signed, &layout.prefix, &layout.suffix),
                format_waterfall_val(b.y_end, false, &layout.prefix, &layout.suffix),
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · WATERFALL",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} steps · {}×{}",
                layout.bars.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Bridge steps",
            table_headers: &["Step", "Type", "Delta", "Running Total"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

pub fn build_waterfall_excalidraw_doc(
    diagram: &WaterfallDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_waterfall(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5741_5445_5246_414c, pal.paper.clone());

    doc.rect("wf-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);
    if let Some(ref t) = diagram.title {
        doc.text("wf-title", 24.0, 14.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    let y_span = (layout.y_max - layout.y_min).max(1e-6);
    let map_y = |v: f64| -> f64 {
        let frac = ((v - layout.y_min) / y_span).clamp(0.0, 1.0);
        round4(layout.plot_y + layout.plot_h - frac * layout.plot_h)
    };

    for (ti, &tick) in layout.y_ticks.iter().enumerate() {
        let gy = map_y(tick);
        doc.line(format!("wf-grid-{ti}"), layout.plot_x, gy, layout.plot_x + layout.plot_w, gy, &pal.grid, 1.0, "dashed");
        let t_lbl = format_waterfall_val(tick, false, &layout.prefix, &layout.suffix);
        doc.text(format!("wf-ytick-{ti}"), 8.0, gy - 8.0, layout.plot_x - 16.0, 16.0, t_lbl, 10.0, 3, "right", "middle", &pal.muted, None);
    }
    doc.line("wf-axis-y", layout.plot_x, layout.plot_y, layout.plot_x, layout.plot_y + layout.plot_h, &pal.ink, 1.4, "solid");
    doc.line("wf-axis-x", layout.plot_x, layout.zero_y, layout.plot_x + layout.plot_w, layout.zero_y, &pal.ink, 1.4, "solid");

    for (i, b) in layout.bars.iter().enumerate() {
        if let Some(prev_val) = b.connector_from_prev {
            let prev_cx = layout.plot_x + ((i as f64) - 0.5) * layout.slot_w;
            let cur_cx = layout.plot_x + ((i as f64) + 0.5) * layout.slot_w;
            let cy = map_y(prev_val);
            doc.line(
                format!("wf-bridge-{i}"),
                round4(prev_cx + layout.bar_w * 0.5),
                cy,
                round4(cur_cx - layout.bar_w * 0.5),
                cy,
                &pal.soft,
                1.1,
                "dashed",
            );
        }

        let cx = round4(layout.plot_x + (i as f64 + 0.5) * layout.slot_w);
        let bx = round4(cx - layout.bar_w * 0.5);
        let y1 = map_y(b.y_start);
        let y2 = map_y(b.y_end);
        let top_y = y1.min(y2);
        let bar_h = (y1 - y2).abs().max(2.0);
        let ht = match b.kind {
            WaterfallBarKind::Start => &pal.tone_default,
            WaterfallBarKind::Total => &pal.tone_link,
            WaterfallBarKind::Positive => &pal.tone_closed,
            WaterfallBarKind::Negative => &pal.tone_focal,
        };
        let fill = if b.kind == WaterfallBarKind::Start {
            &ht.pill_fill
        } else {
            &ht.fill
        };
        doc.rect(format!("wf-bar-{i}"), bx, top_y, layout.bar_w, bar_h, &ht.stroke, fill)
            .stroke_width(1.5);

        let val_str = format_waterfall_val(b.display_val, b.signed, &layout.prefix, &layout.suffix);
        let val_y = if b.y_end >= b.y_start {
            top_y - 20.0
        } else {
            top_y + bar_h + 4.0
        };
        doc.text(
            format!("wf-val-{i}"),
            bx - 12.0,
            val_y,
            layout.bar_w + 24.0,
            16.0,
            val_str,
            10.5,
            3,
            "center",
            "middle",
            &ht.text,
            None,
        );
        doc.text(
            format!("wf-lbl-{i}"),
            cx - layout.slot_w * 0.45,
            layout.plot_y + layout.plot_h + 8.0,
            layout.slot_w * 0.9,
            28.0,
            b.lines.join("\n"),
            10.5,
            2,
            "center",
            "top",
            &pal.ink,
            None,
        );
    }

    Ok(doc)
}

pub fn render_waterfall_excalidraw(
    diagram: &WaterfallDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_waterfall_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// 2. RadarDiagram
// ============================================================================

fn default_radar_kind() -> String {
    "radar".to_string()
}

fn default_radar_rings() -> usize {
    4
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadarSeries {
    pub label: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadarDiagram {
    #[serde(default = "default_radar_kind")]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub axes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(default = "default_radar_rings")]
    pub rings: usize,
    pub series: Vec<RadarSeries>,
}

pub fn parse_mermaid_radar(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<RadarDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = parse_dsl_header(
        &lines,
        &["radar", "radarchart"],
        "Radar chart input is empty (expected `radar` or `radarChart`).",
    )?;
    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut axes: Vec<String> = Vec::new();
    let mut max_value: Option<f64> = None;
    let mut rings = 4usize;
    let mut series: Vec<RadarSeries> = Vec::new();

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let line_no = idx + 1;
        let (code, comment) = strip_inline_comment(raw);
        if let Some(c) = comment {
            if let Some(rest) = strip_directive(c, "title") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = strip_directive(c, "subtitle") {
                subtitle = Some(strip_quotes(rest));
            }
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "title") {
            title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "subtitle") {
            subtitle = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "axes").or_else(|| strip_directive(trimmed, "axis")) {
            axes = parse_bracket_list(rest)?;
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "max") {
            let v: f64 = rest
                .trim()
                .parse()
                .map_err(|_| format!("Line {line_no}: invalid `max` value \"{rest}\"."))?;
            if !v.is_finite() || v <= 0.0 {
                return Err(format!("Line {line_no}: `max` must be positive and finite."));
            }
            max_value = Some(v);
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "rings") {
            let r: usize = rest
                .trim()
                .parse()
                .map_err(|_| format!("Line {line_no}: invalid `rings` count \"{rest}\"."))?;
            rings = r.clamp(2, 8);
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "series").or_else(|| strip_directive(trimmed, "curve")) {
            let (lbl_opt, list_part) = split_leading_quoted(rest);
            let list_str = list_part.trim_start_matches([':', ' ']).trim();
            let values = parse_number_list(list_str, line_no)?;
            let label = lbl_opt.unwrap_or_else(|| format!("Series {}", series.len() + 1));
            series.push(RadarSeries { label, values });
            continue;
        }
        // Fallback: `"Label": [1, 2, 3]`
        let (lbl_opt, tail) = split_leading_quoted(trimmed);
        if let Some(lbl) = lbl_opt {
            let list_str = tail.trim_start_matches([':', ' ']).trim();
            if list_str.starts_with('[') {
                let values = parse_number_list(list_str, line_no)?;
                series.push(RadarSeries { label: lbl, values });
                continue;
            }
        }
        return Err(format!(
            "Line {line_no}: unrecognized radar directive \"{trimmed}\"."
        ));
    }

    if axes.len() < 3 {
        return Err("Radar chart requires at least 3 axes (`axis [...]`).".to_string());
    }
    if series.is_empty() {
        return Err("Radar chart must contain at least one `series`.".to_string());
    }
    for (i, s) in series.iter().enumerate() {
        if s.values.len() != axes.len() {
            return Err(format!(
                "Radar series[{i}] \"{}\" has {} values, expected {} to match axes.",
                s.label,
                s.values.len(),
                axes.len()
            ));
        }
        if s.values.iter().any(|&v| !v.is_finite() || v < 0.0) {
            return Err(format!(
                "Radar series[{i}] \"{}\" values must be finite and non-negative.",
                s.label
            ));
        }
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("radar"), "radar");
    Ok(RadarDiagram {
        kind: default_radar_kind(),
        id,
        title,
        subtitle,
        axes,
        max_value,
        rings,
        series,
    })
}

pub fn parse_json_radar_value(val: &Value) -> Result<RadarDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Radar JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !matches!(kind.to_ascii_lowercase().as_str(), "radar" | "radarchart") {
            return Err(format!("Expected kind=\"radar\", got \"{kind}\"."));
        }
    }
    let mut diag =
        RadarDiagram::deserialize(val).map_err(|e| format!("Invalid radar JSON: {e}"))?;
    if diag.series.is_empty() {
        return Err("Radar JSON must contain at least one series.".to_string());
    }
    if diag.axes.is_empty() {
        let len = diag.series[0].values.len();
        diag.axes = (1..=len).map(|i| format!("Axis {i}")).collect();
    }
    if diag.axes.len() < 3 {
        return Err("Radar JSON requires at least 3 axes.".to_string());
    }
    if let Some(m) = diag.max_value {
        if !m.is_finite() || m <= 0.0 {
            return Err("Radar JSON `maxValue` must be positive and finite.".to_string());
        }
    }
    for (i, s) in diag.series.iter().enumerate() {
        if s.values.len() != diag.axes.len() {
            return Err(format!(
                "Radar series[{i}] \"{}\" has {} values, expected {}.",
                s.label,
                s.values.len(),
                diag.axes.len()
            ));
        }
        if s.values.iter().any(|&v| !v.is_finite() || v < 0.0) {
            return Err(format!(
                "Radar series[{i}] \"{}\" values must be finite and non-negative.",
                s.label
            ));
        }
    }
    diag.rings = diag.rings.clamp(2, 8);
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("radar"), "radar");
    }
    diag.kind = default_radar_kind();
    Ok(diag)
}

pub fn parse_json_radar(input: &str) -> Result<RadarDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid radar JSON input: {e}"))?;
    parse_json_radar_value(&val)
}

struct RadarLayout {
    svg_w: f64,
    svg_h: f64,
    cx: f64,
    cy: f64,
    radius: f64,
    max_val: f64,
    rings: usize,
    angles: Vec<f64>,
    legend_y: f64,
}

fn resolve_radar_max(diagram: &RadarDiagram) -> f64 {
    if let Some(m) = diagram.max_value {
        return m.max(1e-6);
    }
    let data_max = diagram
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .fold(0.0_f64, f64::max);
    if data_max <= 0.0 {
        10.0
    } else if data_max <= 10.0 {
        10.0
    } else if data_max <= 100.0 {
        100.0
    } else {
        nice_axis_ticks(0.0, data_max, 4).1
    }
}

fn layout_radar(diagram: &RadarDiagram, density: LayoutDensity) -> RadarLayout {
    let n = diagram.axes.len().max(3);
    let radius = match density {
        LayoutDensity::Compact => 136.0,
        LayoutDensity::Balanced => 162.0,
        LayoutDensity::Spacious => 190.0,
    };
    let label_r = radius + 20.0;
    let angles: Vec<f64> = (0..n)
        .map(|i| -FRAC_PI_2 + 2.0 * PI * (i as f64) / (n as f64))
        .collect();

    let mut min_dx = -radius;
    let mut max_dx = radius;
    let mut min_dy = -radius;
    let mut max_dy = radius;
    for (i, ax) in diagram.axes.iter().enumerate() {
        let th = angles[i];
        let lx = label_r * th.cos();
        let ly = label_r * th.sin();
        let lw = text_width(ax, 11.5, false, 0.0);
        if th.cos() > 0.15 {
            max_dx = max_dx.max(lx + lw);
            min_dx = min_dx.min(lx);
        } else if th.cos() < -0.15 {
            min_dx = min_dx.min(lx - lw);
            max_dx = max_dx.max(lx);
        } else {
            min_dx = min_dx.min(lx - lw * 0.5);
            max_dx = max_dx.max(lx + lw * 0.5);
        }
        min_dy = min_dy.min(ly - 14.0);
        max_dy = max_dy.max(ly + 16.0);
    }

    let top_hdr = title_block_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let legend_rows = ((diagram.series.len() + 2) / 3).max(1) as f64;
    let legend_h = legend_rows * 24.0 + 18.0;

    let left_pad = 32.0;
    let right_pad = 32.0;
    let cx = ceil4(left_pad - min_dx);
    let plot_w = ceil4(cx + max_dx + right_pad);
    let title_min_w = diagram
        .title
        .as_deref()
        .map(|t| text_width(t, 16.0, false, 0.0) + 48.0)
        .unwrap_or(0.0);
    let svg_w = plot_w.max(ceil4(title_min_w)).max(520.0);
    let cx_centered = round4(cx + (svg_w - plot_w) * 0.5);
    let cy = ceil4(top_hdr + 14.0 - min_dy);
    let legend_y = ceil4(cy + max_dy + 18.0);
    let svg_h = ceil4(legend_y + legend_h);

    RadarLayout {
        svg_w,
        svg_h,
        cx: cx_centered,
        cy,
        radius,
        max_val: resolve_radar_max(diagram),
        rings: diagram.rings.clamp(2, 8),
        angles,
        legend_y,
    }
}

fn radar_axis_anchor(cos_a: f64, sin_a: f64) -> (&'static str, &'static str) {
    let anchor = if cos_a > 0.15 {
        "start"
    } else if cos_a < -0.15 {
        "end"
    } else {
        "middle"
    };
    let baseline = if sin_a < -0.75 {
        "auto"
    } else if sin_a > 0.75 {
        "hanging"
    } else {
        "central"
    };
    (anchor, baseline)
}

fn render_radar_svg_inner(
    diagram: &RadarDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, RadarLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_radar(diagram, resolved.density);
    let seq = next_svg_seq();
    let root_id = format!("radar-{}-{seq}", slugify(&diagram.id, "radar"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");

    let css = charts_svg_css(&root_id, resolved.profile.as_ref());
    let mut out = Vec::new();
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
            title: diagram.title.as_deref().unwrap_or("Radar Chart"),
            desc: diagram
                .subtitle
                .as_deref()
                .unwrap_or("Multi-axis comparison polygon chart."),
            css: &css,
        },
    );
    out.push("</defs>".to_string());
    out.push(SVG_PAPER_RECT.to_string());
    emit_title_subtitle(&mut out, diagram.title.as_deref(), diagram.subtitle.as_deref());

    // Concentric polygon rings
    for ring in 1..=layout.rings {
        let frac = (ring as f64) / (layout.rings as f64);
        let r = layout.radius * frac;
        let pts: Vec<String> = layout
            .angles
            .iter()
            .map(|&th| {
                format!(
                    "{},{}",
                    fmt_num(round4(layout.cx + r * th.cos())),
                    fmt_num(round4(layout.cy + r * th.sin()))
                )
            })
            .collect();
        let is_outer = ring == layout.rings;
        out.push(format!(
            "<polygon points=\"{}\" fill=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"{}\"{}/>",
            pts.join(" "),
            if is_outer { "var(--sc-zone-fill)" } else { "none" },
            if is_outer { "1.3" } else { "0.9" },
            if is_outer { "" } else { " stroke-dasharray=\"3 3\"" }
        ));
    }

    // Radial spokes & spoke tip labels
    for (i, &th) in layout.angles.iter().enumerate() {
        let sx = round4(layout.cx + layout.radius * th.cos());
        let sy = round4(layout.cy + layout.radius * th.sin());
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1\"/>",
            fmt_num(layout.cx),
            fmt_num(layout.cy),
            fmt_num(sx),
            fmt_num(sy)
        ));
        let lx = round4(layout.cx + (layout.radius + 18.0) * th.cos());
        let ly = round4(layout.cy + (layout.radius + 18.0) * th.sin());
        let (anchor, baseline) = radar_axis_anchor(th.cos(), th.sin());
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"{anchor}\" dominant-baseline=\"{baseline}\">{}</text>",
            fmt_num(lx),
            fmt_num(ly),
            esc_xml(&diagram.axes[i])
        ));
    }

    // Ring numeric tick labels along top spoke
    for ring in 1..=layout.rings {
        let frac = (ring as f64) / (layout.rings as f64);
        let ry = round4(layout.cy - layout.radius * frac);
        let val = layout.max_val * frac;
        out.push(format!(
            "<text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-family=\"{FONT_MONO}\" text-anchor=\"start\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.cx + 5.0),
            fmt_num(ry),
            fmt_num(val)
        ));
    }

    // Series polygons (drawn in reverse so series 0 sits on top)
    for (si, s) in diagram.series.iter().enumerate().rev() {
        let col = series_svg_color(si, resolved.theme);
        let pts: Vec<(f64, f64, f64)> = s
            .values
            .iter()
            .enumerate()
            .map(|(ai, &v)| {
                let frac = (v / layout.max_val).clamp(0.0, 1.0);
                let r = layout.radius * frac;
                let th = layout.angles[ai];
                (
                    round4(layout.cx + r * th.cos()),
                    round4(layout.cy + r * th.sin()),
                    v,
                )
            })
            .collect();
        let poly_pts: Vec<String> = pts
            .iter()
            .map(|&(x, y, _)| format!("{},{}", fmt_num(x), fmt_num(y)))
            .collect();
        let fill_op = if si == 0 { "0.20" } else { "0.14" };
        let stroke_w = if si == 0 { "2.3" } else { "1.9" };
        out.push(format!(
            "<g class=\"radar-series\" data-series=\"{}\">",
            esc_xml(&s.label)
        ));
        out.push(format!(
            "  <polygon points=\"{}\" fill=\"{col}\" fill-opacity=\"{fill_op}\" stroke=\"{col}\" stroke-width=\"{stroke_w}\" stroke-linejoin=\"round\"/>",
            poly_pts.join(" ")
        ));
        for (ai, &(px, py, val)) in pts.iter().enumerate() {
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{col}\" stroke=\"var(--sc-paper)\" stroke-width=\"1.4\"><title>{} · {}: {}</title></circle>",
                fmt_num(px),
                fmt_num(py),
                if si == 0 { "4" } else { "3.4" },
                esc_xml(&s.label),
                esc_xml(&diagram.axes[ai]),
                fmt_num(val)
            ));
        }
        out.push("</g>".to_string());
    }

    // Legend footer
    let item_widths: Vec<f64> = diagram
        .series
        .iter()
        .map(|s| text_width(&s.label, 11.0, false, 0.0) + 30.0)
        .collect();
    let per_row = 3usize;
    for (row_idx, chunk) in diagram.series.chunks(per_row).enumerate() {
        let base_idx = row_idx * per_row;
        let row_w: f64 = item_widths[base_idx..base_idx + chunk.len()].iter().sum::<f64>()
            + (chunk.len().saturating_sub(1) as f64) * 16.0;
        let mut lx = round4((layout.svg_w - row_w) * 0.5).max(24.0);
        let ly = layout.legend_y + (row_idx as f64) * 24.0;
        for (offset, s) in chunk.iter().enumerate() {
            let si = base_idx + offset;
            let col = series_svg_color(si, resolved.theme);
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"12\" height=\"12\" rx=\"3\" fill=\"{col}\" fill-opacity=\"0.28\" stroke=\"{col}\" stroke-width=\"1.6\"/>",
                fmt_num(lx),
                fmt_num(ly - 6.0)
            ));
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(lx + 18.0),
                fmt_num(ly),
                esc_xml(&s.label)
            ));
            lx += item_widths[si] + 16.0;
        }
    }

    out.push("</svg>".to_string());
    let built = BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    };
    Ok((built, layout))
}

pub fn render_radar_svg(
    diagram: &RadarDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_radar_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_radar_html(
    diagram: &RadarDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, layout) = render_radar_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Radar Chart");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} series · {} axes (max {})",
                diagram.series.len(),
                diagram.axes.len(),
                fmt_num(layout.max_val)
            )
        });

    let metrics = vec![
        html_metric("Series", diagram.series.len(), Some("Compared profiles".to_string()), false),
        html_metric("Axes", diagram.axes.len(), Some(format!("Scale 0–{}", fmt_num(layout.max_val))), false),
        html_metric(
            "Canvas",
            format!("{}×{}", fmt_num(built.width), fmt_num(built.height)),
            Some("SVG viewBox".to_string()),
            true,
        ),
    ];

    let mut headers = vec!["Axis".to_string()];
    for s in &diagram.series {
        headers.push(s.label.clone());
    }
    let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();
    let rows: Vec<Vec<String>> = diagram
        .axes
        .iter()
        .enumerate()
        .map(|(ai, ax)| {
            let mut row = vec![ax.clone()];
            for s in &diagram.series {
                row.push(s.values.get(ai).map(|&v| fmt_num(v).to_string()).unwrap_or_else(|| "—".to_string()));
            }
            row
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · RADAR CHART",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} series · {} axes · {}×{}",
                diagram.series.len(),
                diagram.axes.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Axis score matrix",
            table_headers: &header_refs,
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

pub fn build_radar_excalidraw_doc(
    diagram: &RadarDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_radar(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5241_4441_5243_4854, pal.paper.clone());

    doc.rect("radar-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);
    if let Some(ref t) = diagram.title {
        doc.text("radar-title", 24.0, 14.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    for ring in 1..=layout.rings {
        let r = layout.radius * (ring as f64) / (layout.rings as f64);
        let abs_pts: Vec<(f64, f64)> = layout
            .angles
            .iter()
            .map(|&th| (round4(layout.cx + r * th.cos()), round4(layout.cy + r * th.sin())))
            .collect();
        let p0 = abs_pts[0];
        let mut rel: Vec<[f64; 2]> = abs_pts
            .iter()
            .map(|&(x, y)| [round4(x - p0.0), round4(y - p0.1)])
            .collect();
        rel.push([0.0, 0.0]);
        doc.polyline(
            format!("radar-ring-{ring}"),
            p0.0,
            p0.1,
            rel,
            &pal.grid,
            if ring == layout.rings { 1.3 } else { 0.9 },
            if ring == layout.rings { "solid" } else { "dashed" },
        );
    }

    for (i, &th) in layout.angles.iter().enumerate() {
        let sx = round4(layout.cx + layout.radius * th.cos());
        let sy = round4(layout.cy + layout.radius * th.sin());
        doc.line(format!("radar-spoke-{i}"), layout.cx, layout.cy, sx, sy, &pal.grid, 1.0, "solid");
        let lx = round4(layout.cx + (layout.radius + 22.0) * th.cos());
        let ly = round4(layout.cy + (layout.radius + 22.0) * th.sin());
        let lw = text_width(&diagram.axes[i], 11.5, false, 0.0).max(48.0) + 12.0;
        let (tx, align) = if th.cos() > 0.15 {
            (lx, "left")
        } else if th.cos() < -0.15 {
            (lx - lw, "right")
        } else {
            (lx - lw * 0.5, "center")
        };
        doc.text(
            format!("radar-axis-{i}"),
            tx,
            ly - 9.0,
            lw,
            18.0,
            diagram.axes[i].clone(),
            11.5,
            2,
            align,
            "middle",
            &pal.ink,
            None,
        );
    }

    for (si, s) in diagram.series.iter().enumerate() {
        let col = if si == 0 {
            pal.tone_focal.stroke.clone()
        } else {
            pal.bus[(si - 1) % pal.bus.len()].clone()
        };
        let abs_pts: Vec<(f64, f64)> = s
            .values
            .iter()
            .enumerate()
            .map(|(ai, &v)| {
                let frac = (v / layout.max_val).clamp(0.0, 1.0);
                let r = layout.radius * frac;
                let th = layout.angles[ai];
                (round4(layout.cx + r * th.cos()), round4(layout.cy + r * th.sin()))
            })
            .collect();
        let p0 = abs_pts[0];
        let mut rel: Vec<[f64; 2]> = abs_pts
            .iter()
            .map(|&(x, y)| [round4(x - p0.0), round4(y - p0.1)])
            .collect();
        rel.push([0.0, 0.0]);
        doc.polyline(
            format!("radar-poly-{si}"),
            p0.0,
            p0.1,
            rel,
            &col,
            if si == 0 { 2.2 } else { 1.8 },
            "solid",
        );
        for (ai, &(px, py)) in abs_pts.iter().enumerate() {
            doc.ellipse(
                format!("radar-pt-{si}-{ai}"),
                px - 3.5,
                py - 3.5,
                7.0,
                7.0,
                &pal.paper,
                &col,
            )
            .stroke_width(1.2);
        }
    }

    // Legend footer
    let per_row = 3usize;
    for (row_idx, chunk) in diagram.series.chunks(per_row).enumerate() {
        let base_idx = row_idx * per_row;
        let widths: Vec<f64> = chunk
            .iter()
            .map(|s| text_width(&s.label, 11.0, false, 0.0) + 30.0)
            .collect();
        let row_w: f64 = widths.iter().sum::<f64>() + (chunk.len().saturating_sub(1) as f64) * 16.0;
        let mut lx = round4((layout.svg_w - row_w) * 0.5).max(24.0);
        let ly = layout.legend_y + (row_idx as f64) * 24.0;
        for (offset, s) in chunk.iter().enumerate() {
            let si = base_idx + offset;
            let col = if si == 0 {
                pal.tone_focal.stroke.clone()
            } else {
                pal.bus[(si - 1) % pal.bus.len()].clone()
            };
            doc.rect(format!("radar-leg-sw-{si}"), lx, ly - 6.0, 12.0, 12.0, &col, &col)
                .stroke_width(1.2);
            let lbl_w = text_width(&s.label, 11.0, false, 0.0) + 8.0;
            doc.text(
                format!("radar-leg-tx-{si}"),
                lx + 18.0,
                ly - 8.0,
                lbl_w,
                16.0,
                s.label.clone(),
                11.0,
                2,
                "left",
                "middle",
                &pal.ink,
                None,
            );
            lx += widths[offset] + 16.0;
        }
    }

    Ok(doc)
}

pub fn render_radar_excalidraw(
    diagram: &RadarDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_radar_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// 3. HeatmapDiagram (Matrix Heatmap & 10x10 Unit Grid / Waffle)
// ============================================================================

fn default_heatmap_kind() -> String {
    "heatmap".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum HeatmapMode {
    #[default]
    Matrix,
    UnitGrid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapRow {
    pub label: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitGridItem {
    pub label: String,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeatmapDiagram {
    #[serde(default = "default_heatmap_kind")]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub mode: HeatmapMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default)]
    pub x_labels: Vec<String>,
    #[serde(default)]
    pub rows: Vec<HeatmapRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<f64>,
    #[serde(default)]
    pub items: Vec<UnitGridItem>,
}

pub fn parse_mermaid_heatmap(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<HeatmapDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = parse_dsl_header(
        &lines,
        &["heatmap"],
        "Heatmap input is empty (expected `heatmap`).",
    )?;
    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut unit: Option<String> = None;
    let mut x_labels: Vec<String> = Vec::new();
    let mut rows: Vec<HeatmapRow> = Vec::new();
    let mut min_value: Option<f64> = None;
    let mut max_value: Option<f64> = None;

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let line_no = idx + 1;
        let (code, comment) = strip_inline_comment(raw);
        if let Some(c) = comment {
            if let Some(rest) = strip_directive(c, "title") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = strip_directive(c, "subtitle") {
                subtitle = Some(strip_quotes(rest));
            }
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "title") {
            title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "subtitle") {
            subtitle = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "unit") {
            unit = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "x")
            .or_else(|| strip_directive(trimmed, "cols"))
            .or_else(|| strip_directive(trimmed, "columns"))
            .or_else(|| strip_directive(trimmed, "x-axis"))
        {
            x_labels = parse_bracket_list(rest)?;
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "min") {
            let v: f64 = rest
                .trim()
                .parse()
                .map_err(|_| format!("Line {line_no}: invalid `min` value \"{rest}\"."))?;
            if !v.is_finite() {
                return Err(format!("Line {line_no}: `min` must be finite."));
            }
            min_value = Some(v);
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "max") {
            let v: f64 = rest
                .trim()
                .parse()
                .map_err(|_| format!("Line {line_no}: invalid `max` value \"{rest}\"."))?;
            if !v.is_finite() {
                return Err(format!("Line {line_no}: `max` must be finite."));
            }
            max_value = Some(v);
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "row") {
            let (lbl_opt, list_part) = split_leading_quoted(rest);
            let list_str = list_part.trim_start_matches([':', ' ']).trim();
            let values = parse_number_list(list_str, line_no)?;
            let label = lbl_opt.unwrap_or_else(|| format!("Row {}", rows.len() + 1));
            rows.push(HeatmapRow { label, values });
            continue;
        }
        let (lbl_opt, tail) = split_leading_quoted(trimmed);
        if let Some(lbl) = lbl_opt {
            let list_str = tail.trim_start_matches([':', ' ']).trim();
            if list_str.starts_with('[') {
                let values = parse_number_list(list_str, line_no)?;
                rows.push(HeatmapRow { label: lbl, values });
                continue;
            }
        }
        return Err(format!(
            "Line {line_no}: unrecognized heatmap directive \"{trimmed}\"."
        ));
    }

    if rows.is_empty() {
        return Err("Heatmap must contain at least one `row`.".to_string());
    }
    let max_cols = rows.iter().map(|r| r.values.len()).max().unwrap_or(0);
    if x_labels.is_empty() {
        x_labels = (1..=max_cols).map(|i| i.to_string()).collect();
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("heatmap"), "heatmap");
    Ok(HeatmapDiagram {
        kind: default_heatmap_kind(),
        id,
        mode: HeatmapMode::Matrix,
        title,
        subtitle,
        unit,
        x_labels,
        rows,
        min_value,
        max_value,
        total: None,
        items: Vec::new(),
    })
}

pub fn parse_mermaid_unitgrid(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<HeatmapDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = parse_dsl_header(
        &lines,
        &["unitgrid"],
        "Unit grid input is empty (expected `unitGrid`).",
    )?;
    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut unit: Option<String> = None;
    let mut total: Option<f64> = None;
    let mut items: Vec<UnitGridItem> = Vec::new();

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let line_no = idx + 1;
        let (code, comment) = strip_inline_comment(raw);
        if let Some(c) = comment {
            if let Some(rest) = strip_directive(c, "title") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = strip_directive(c, "subtitle") {
                subtitle = Some(strip_quotes(rest));
            }
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "title") {
            title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "subtitle") {
            subtitle = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "unit") {
            unit = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "total") {
            let v: f64 = rest
                .trim()
                .parse()
                .map_err(|_| format!("Line {line_no}: invalid `total` value \"{rest}\"."))?;
            if !v.is_finite() || v <= 0.0 {
                return Err(format!("Line {line_no}: `total` must be positive and finite."));
            }
            total = Some(v);
            continue;
        }
        let body = strip_directive(trimmed, "item").unwrap_or(trimmed);
        let (label, value) = split_label_and_number(body, line_no)?;
        if value < 0.0 {
            return Err(format!(
                "Line {line_no}: unitGrid item \"{label}\" value must be non-negative."
            ));
        }
        items.push(UnitGridItem { label, value });
    }

    if items.is_empty() {
        return Err("Unit grid must contain at least one `item`.".to_string());
    }
    if items.iter().map(|it| it.value).sum::<f64>() <= 0.0 {
        return Err("Unit grid item values must sum to a positive total.".to_string());
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("unitgrid"), "unitgrid");
    Ok(HeatmapDiagram {
        kind: "unitgrid".to_string(),
        id,
        mode: HeatmapMode::UnitGrid,
        title,
        subtitle,
        unit,
        x_labels: Vec::new(),
        rows: Vec::new(),
        min_value: None,
        max_value: None,
        total,
        items,
    })
}

pub fn parse_json_heatmap_value(val: &Value) -> Result<HeatmapDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Heatmap JSON must be an object.".to_string())?;
    let kind_str = obj
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("heatmap")
        .to_ascii_lowercase();
    if !matches!(kind_str.as_str(), "heatmap" | "unitgrid") {
        return Err(format!(
            "Expected kind=\"heatmap\" or \"unitgrid\", got \"{kind_str}\"."
        ));
    }
    let mut diag =
        HeatmapDiagram::deserialize(val).map_err(|e| format!("Invalid heatmap JSON: {e}"))?;
    if kind_str == "unitgrid" || (diag.rows.is_empty() && !diag.items.is_empty()) {
        diag.mode = HeatmapMode::UnitGrid;
        diag.kind = "unitgrid".to_string();
        if diag.items.is_empty() {
            return Err("Unit grid JSON must contain at least one item.".to_string());
        }
        for (i, it) in diag.items.iter().enumerate() {
            if !it.value.is_finite() || it.value < 0.0 {
                return Err(format!(
                    "Unit grid item[{i}] \"{}\" must be finite and non-negative.",
                    it.label
                ));
            }
        }
        if diag.items.iter().map(|it| it.value).sum::<f64>() <= 0.0 {
            return Err("Unit grid items must sum to a positive total.".to_string());
        }
        if let Some(t) = diag.total {
            if !t.is_finite() || t <= 0.0 {
                return Err("Unit grid `total` must be positive and finite.".to_string());
            }
        }
    } else {
        diag.mode = HeatmapMode::Matrix;
        diag.kind = default_heatmap_kind();
        if diag.rows.is_empty() {
            return Err("Heatmap JSON must contain at least one row.".to_string());
        }
        for (i, r) in diag.rows.iter().enumerate() {
            if r.values.is_empty() || r.values.iter().any(|v| !v.is_finite()) {
                return Err(format!(
                    "Heatmap row[{i}] \"{}\" must contain finite values.",
                    r.label
                ));
            }
        }
        if diag.x_labels.is_empty() {
            let max_cols = diag.rows.iter().map(|r| r.values.len()).max().unwrap_or(0);
            diag.x_labels = (1..=max_cols).map(|i| i.to_string()).collect();
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or(&diag.kind), &diag.kind);
    }
    Ok(diag)
}

pub fn parse_json_heatmap(input: &str) -> Result<HeatmapDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid heatmap JSON input: {e}"))?;
    parse_json_heatmap_value(&val)
}

fn sample_heatmap_hex(t: f64, dark: bool, focus: bool) -> String {
    let stops: [(u8, u8, u8); 4] = if focus {
        if dark {
            [
                (30, 41, 59),    // #1e293b
                (71, 85, 105),   // #475569
                (248, 113, 113), // #f87171
                (252, 165, 165), // #fca5a5
            ]
        } else {
            [
                (241, 245, 249), // #f1f5f9
                (203, 213, 225), // #cbd5e1
                (239, 68, 68),   // #ef4444
                (191, 69, 32),   // #bf4520
            ]
        }
    } else if dark {
        [
            (30, 41, 59),    // #1e293b
            (29, 78, 216),   // #1d4ed8
            (13, 148, 136),  // #0d9488
            (167, 243, 208), // #a7f3d0
        ]
    } else {
        [
            (241, 245, 249), // #f1f5f9
            (186, 230, 253), // #bae6fd
            (37, 99, 235),   // #2563eb
            (30, 58, 138),   // #1e3a8a
        ]
    };
    let clamped = t.clamp(0.0, 1.0);
    let scaled = clamped * ((stops.len() - 1) as f64);
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    let local_t = scaled - (idx as f64);
    let (r, g, b) = lerp_rgb(stops[idx], stops[idx + 1], local_t);
    rgb_to_hex(r, g, b)
}

struct HeatmapMatrixLayout {
    svg_w: f64,
    svg_h: f64,
    grid_x: f64,
    grid_y: f64,
    cell_w: f64,
    cell_h: f64,
    col_count: usize,
    v_min: f64,
    v_max: f64,
    legend_y: f64,
}

fn layout_heatmap_matrix(diagram: &HeatmapDiagram, density: LayoutDensity) -> HeatmapMatrixLayout {
    let col_count = diagram
        .x_labels
        .len()
        .max(diagram.rows.iter().map(|r| r.values.len()).max().unwrap_or(1))
        .max(1);
    let row_count = diagram.rows.len().max(1);

    let (mut data_min, mut data_max) = (f64::INFINITY, f64::NEG_INFINITY);
    for r in &diagram.rows {
        for &v in &r.values {
            data_min = data_min.min(v);
            data_max = data_max.max(v);
        }
    }
    if !data_min.is_finite() {
        data_min = 0.0;
        data_max = 100.0;
    }
    let v_min = diagram.min_value.unwrap_or(data_min);
    let v_max = diagram.max_value.unwrap_or(data_max).max(v_min);

    let max_row_lbl_w = diagram
        .rows
        .iter()
        .map(|r| text_width(&r.label, 11.5, false, 0.0))
        .fold(48.0_f64, f64::max);
    let max_col_lbl_w = diagram
        .x_labels
        .iter()
        .map(|c| text_width(c, 11.0, false, 0.0))
        .fold(40.0_f64, f64::max);

    let base_cell_w: f64 = match density {
        LayoutDensity::Compact => 58.0,
        LayoutDensity::Balanced => 68.0,
        LayoutDensity::Spacious => 82.0,
    };
    let cell_w = ceil4(base_cell_w.max(max_col_lbl_w + 16.0));
    let cell_h = match density {
        LayoutDensity::Compact => 36.0,
        LayoutDensity::Balanced => 44.0,
        LayoutDensity::Spacious => 52.0,
    };

    let grid_x = ceil4(max_row_lbl_w + 34.0).max(88.0);
    let top_hdr = title_block_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let grid_y = ceil4(top_hdr + 34.0);
    let grid_w = cell_w * (col_count as f64);
    let grid_h = cell_h * (row_count as f64);
    let legend_y = grid_y + grid_h + 24.0;
    let svg_w = ceil4(grid_x + grid_w + 32.0).max(480.0);
    let svg_h = ceil4(legend_y + 42.0);

    HeatmapMatrixLayout {
        svg_w,
        svg_h,
        grid_x,
        grid_y,
        cell_w,
        cell_h,
        col_count,
        v_min,
        v_max,
        legend_y,
    }
}

struct AllocatedUnitBucket {
    label: String,
    raw_value: f64,
    pct: f64,
    cells: usize,
    is_unallocated: bool,
}

fn allocate_unitgrid_100(diagram: &HeatmapDiagram) -> (f64, Vec<AllocatedUnitBucket>) {
    let raw_sum: f64 = diagram.items.iter().map(|i| i.value).sum();
    let denom = diagram
        .total
        .filter(|&t| t >= raw_sum && t > 0.0)
        .unwrap_or(raw_sum)
        .max(1e-9);

    let mut entries: Vec<(String, f64, bool, f64)> = diagram
        .items
        .iter()
        .map(|it| (it.label.clone(), it.value, false, (it.value / denom) * 100.0))
        .collect();
    if denom > raw_sum + 1e-6 {
        let rem = denom - raw_sum;
        entries.push(("Remaining".to_string(), rem, true, (rem / denom) * 100.0));
    }

    let mut floors: Vec<usize> = entries.iter().map(|e| e.3.floor() as usize).collect();
    let mut assigned: usize = floors.iter().sum();
    let mut remainders: Vec<(usize, f64)> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| (i, e.3 - (floors[i] as f64)))
        .collect();
    remainders.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut idx = 0usize;
    while assigned < 100 && !remainders.is_empty() {
        let target = remainders[idx % remainders.len()].0;
        floors[target] += 1;
        assigned += 1;
        idx += 1;
    }

    let buckets = entries
        .into_iter()
        .enumerate()
        .map(|(i, (label, raw_value, is_unallocated, pct))| AllocatedUnitBucket {
            label,
            raw_value,
            pct,
            cells: floors[i],
            is_unallocated,
        })
        .collect();
    (denom, buckets)
}

struct UnitGridLayout {
    svg_w: f64,
    svg_h: f64,
    grid_x: f64,
    grid_y: f64,
    cell_size: f64,
    cell_gap: f64,
    legend_x: f64,
    legend_y: f64,
    buckets: Vec<AllocatedUnitBucket>,
}

fn layout_unitgrid(diagram: &HeatmapDiagram, density: LayoutDensity) -> UnitGridLayout {
    let (_denom, buckets) = allocate_unitgrid_100(diagram);
    let (cell_size, cell_gap) = match density {
        LayoutDensity::Compact => (22.0, 4.0),
        LayoutDensity::Balanced => (26.0, 4.0),
        LayoutDensity::Spacious => (30.0, 5.0),
    };
    let grid_side = 10.0 * cell_size + 9.0 * cell_gap;
    let top_hdr = title_block_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let grid_x = 28.0;
    let grid_y = ceil4(top_hdr + 14.0);
    let legend_x = grid_x + grid_side + 34.0;
    let unit_str = diagram.unit.as_deref().unwrap_or("");
    let max_leg_w = buckets
        .iter()
        .map(|b| {
            let txt = format!(
                "{} — {}{} ({:.0}%)",
                b.label,
                fmt_num(b.raw_value),
                unit_str,
                b.pct
            );
            text_width(&txt, 11.5, false, 0.0) + 32.0
        })
        .fold(180.0_f64, f64::max);

    let leg_h = (buckets.len() as f64) * 28.0 + 36.0;
    let svg_w = ceil4(legend_x + max_leg_w + 28.0).max(560.0);
    let svg_h = ceil4(grid_y + grid_side.max(leg_h) + 28.0);
    UnitGridLayout {
        svg_w,
        svg_h,
        grid_x,
        grid_y,
        cell_size,
        cell_gap,
        legend_x,
        legend_y: grid_y + 8.0,
        buckets,
    }
}

fn render_heatmap_svg_inner(
    diagram: &HeatmapDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let is_dark = resolved.theme == ThemeMode::Dark;
    let is_focus = resolved
        .profile
        .as_ref()
        .is_some_and(|p| p.focus_mode || p.name == "editorial-focus");
    let seq = next_svg_seq();
    let root_id = format!("heatmap-{}-{seq}", slugify(&diagram.id, &diagram.kind));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let css = charts_svg_css(&root_id, resolved.profile.as_ref());

    if diagram.mode == HeatmapMode::UnitGrid {
        let layout = layout_unitgrid(diagram, resolved.density);
        let mut out = Vec::new();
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
                title: diagram.title.as_deref().unwrap_or("100-Unit Grid"),
                desc: diagram
                    .subtitle
                    .as_deref()
                    .unwrap_or("10x10 proportional unit grid."),
                css: &css,
            },
        );
        out.push("</defs>".to_string());
        out.push(SVG_PAPER_RECT.to_string());
        emit_title_subtitle(&mut out, diagram.title.as_deref(), diagram.subtitle.as_deref());

        let mut cell_owner: Vec<usize> = Vec::with_capacity(100);
        for (bi, b) in layout.buckets.iter().enumerate() {
            for _ in 0..b.cells {
                cell_owner.push(bi);
            }
        }
        cell_owner.truncate(100);

        out.push("<g class=\"unit-grid-cells\">".to_string());
        for (bi, b) in layout.buckets.iter().enumerate() {
            let fill = if b.is_unallocated {
                "var(--sc-grid)".to_string()
            } else {
                series_svg_color(bi, resolved.theme)
            };
            let op = if b.is_unallocated { "0.55" } else { "0.92" };
            let cw = fmt_num(layout.cell_size);
            out.push(format!(
                "  <g fill=\"{fill}\" fill-opacity=\"{op}\"><title>{}: {:.1}%</title>",
                esc_xml(&b.label),
                b.pct
            ));
            for (idx, &owner) in cell_owner.iter().enumerate() {
                if owner == bi {
                    let row = idx / 10;
                    let col = idx % 10;
                    let cx = round4(layout.grid_x + (col as f64) * (layout.cell_size + layout.cell_gap));
                    let cy = round4(layout.grid_y + (row as f64) * (layout.cell_size + layout.cell_gap));
                    out.push(format!(
                        "    <rect x=\"{}\" y=\"{}\" width=\"{cw}\" height=\"{cw}\" rx=\"4\"/>",
                        fmt_num(cx),
                        fmt_num(cy)
                    ));
                }
            }
            out.push("  </g>".to_string());
        }
        out.push("</g>".to_string());

        let unit_str = diagram.unit.as_deref().unwrap_or("");
        for (bi, b) in layout.buckets.iter().enumerate() {
            let ly = layout.legend_y + (bi as f64) * 28.0;
            let fill = if b.is_unallocated {
                "var(--sc-grid)".to_string()
            } else {
                series_svg_color(bi, resolved.theme)
            };
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"14\" height=\"14\" rx=\"3.5\" fill=\"{fill}\"/>",
                fmt_num(layout.legend_x),
                fmt_num(ly - 7.0)
            ));
            let txt = format!(
                "{} — {}{} ({:.0}% · {} cells)",
                b.label,
                fmt_num(b.raw_value),
                unit_str,
                b.pct,
                b.cells
            );
            out.push(format!(
                "<text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(layout.legend_x + 22.0),
                fmt_num(ly),
                esc_xml(&txt)
            ));
        }

        out.push("</svg>".to_string());
        return Ok(BuiltSvg {
            svg: out.join("\n"),
            width: layout.svg_w,
            height: layout.svg_h,
        });
    }

    // Matrix Heatmap mode
    let layout = layout_heatmap_matrix(diagram, resolved.density);
    let mut out = Vec::new();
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
            title: diagram.title.as_deref().unwrap_or("Heatmap"),
            desc: diagram
                .subtitle
                .as_deref()
                .unwrap_or("2D intensity matrix with WCAG contrast labels."),
            css: &css,
        },
    );
    out.push("</defs>".to_string());
    out.push(SVG_PAPER_RECT.to_string());
    emit_title_subtitle(&mut out, diagram.title.as_deref(), diagram.subtitle.as_deref());

    // Column headers
    for ci in 0..layout.col_count {
        let lbl = diagram
            .x_labels
            .get(ci)
            .map(String::as_str)
            .unwrap_or("");
        let cx = round4(layout.grid_x + (ci as f64 + 0.5) * layout.cell_w);
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
            fmt_num(cx),
            fmt_num(layout.grid_y - 10.0),
            esc_xml(lbl)
        ));
    }

    let span = layout.v_max - layout.v_min;
    let unit_str = diagram.unit.as_deref().unwrap_or("");
    for (ri, r) in diagram.rows.iter().enumerate() {
        let ry = round4(layout.grid_y + (ri as f64) * layout.cell_h);
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"end\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.grid_x - 12.0),
            fmt_num(ry + layout.cell_h * 0.5),
            esc_xml(&r.label)
        ));

        for ci in 0..layout.col_count {
            let cx = round4(layout.grid_x + (ci as f64) * layout.cell_w);
            let Some(&val) = r.values.get(ci) else {
                out.push(format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"var(--sc-zone-fill)\" stroke=\"var(--sc-paper)\" stroke-width=\"2\"/>",
                    fmt_num(cx),
                    fmt_num(ry),
                    fmt_num(layout.cell_w),
                    fmt_num(layout.cell_h)
                ));
                continue;
            };
            let t = if span.abs() < 1e-9 {
                0.5
            } else {
                ((val - layout.v_min) / span).clamp(0.0, 1.0)
            };
            let bg_hex = sample_heatmap_hex(t, is_dark, is_focus);
            let txt_hex = if is_dark {
                wcag_contrast_ink(&bg_hex, "#090d14", "#eef2f6")
            } else {
                wcag_contrast_ink(&bg_hex, "#0f172a", "#ffffff")
            };
            let cell_stroke = if is_focus && t >= 0.72 {
                "var(--sc-accent)"
            } else {
                "var(--sc-paper)"
            };
            let col_lbl = diagram.x_labels.get(ci).map(String::as_str).unwrap_or("");
            let cell_txt = format!("{}{}", fmt_num(val), unit_str);

            out.push(format!(
                "<g class=\"heatmap-cell\" data-row=\"{}\" data-col=\"{}\">",
                esc_xml(&r.label),
                esc_xml(col_lbl)
            ));
            out.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{bg_hex}\" stroke=\"{cell_stroke}\" stroke-width=\"2\"><title>{} · {}: {}</title></rect>",
                fmt_num(cx),
                fmt_num(ry),
                fmt_num(layout.cell_w),
                fmt_num(layout.cell_h),
                esc_xml(&r.label),
                esc_xml(col_lbl),
                esc_xml(&cell_txt)
            ));
            out.push(format!(
                "  <text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"{txt_hex}\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(cx + layout.cell_w * 0.5),
                fmt_num(ry + layout.cell_h * 0.5),
                esc_xml(&cell_txt)
            ));
            out.push("</g>".to_string());
        }
    }

    // Color scale legend bar
    let bar_x = layout.grid_x;
    let bar_w = (layout.cell_w * (layout.col_count as f64)).min(220.0).max(140.0);
    let segs = 12usize;
    let seg_w = bar_w / (segs as f64);
    for s in 0..segs {
        let t = (s as f64) / ((segs - 1) as f64);
        let hex = sample_heatmap_hex(t, is_dark, is_focus);
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"10\" fill=\"{hex}\"/>",
            fmt_num(round4(bar_x + (s as f64) * seg_w)),
            fmt_num(layout.legend_y),
            fmt_num(round4(seg_w + 0.6))
        ));
    }
    let bar_stroke = if is_focus {
        "var(--sc-accent)"
    } else {
        "var(--sc-paper-border)"
    };
    out.push(format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"10\" rx=\"2\" fill=\"none\" stroke=\"{bar_stroke}\" stroke-width=\"1\"/>",
        fmt_num(bar_x),
        fmt_num(layout.legend_y),
        fmt_num(bar_w)
    ));
    out.push(format!(
        "<text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_MONO}\">{}{}</text>",
        fmt_num(bar_x),
        fmt_num(layout.legend_y + 22.0),
        fmt_num(layout.v_min),
        esc_xml(unit_str)
    ));
    out.push(format!(
        "<text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_MONO}\" text-anchor=\"end\">{}{}</text>",
        fmt_num(bar_x + bar_w),
        fmt_num(layout.legend_y + 22.0),
        fmt_num(layout.v_max),
        esc_xml(unit_str)
    ));

    out.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    })
}

pub fn render_heatmap_svg(
    diagram: &HeatmapDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let built = render_heatmap_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_heatmap_html(
    diagram: &HeatmapDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_heatmap_svg_inner(diagram, options)?;
    if diagram.mode == HeatmapMode::UnitGrid {
        let (denom, buckets) = allocate_unitgrid_100(diagram);
        let title = diagram
            .title
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or("100-Unit Grid");
        let subtitle = diagram
            .subtitle
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("{} buckets · 10×10 grid (total {})", buckets.len(), fmt_num(denom)));
        let metrics = vec![
            html_metric("Buckets", diagram.items.len(), Some("100 squares".to_string()), false),
            html_metric("Total", fmt_num(denom), Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))), true),
        ];
        let rows: Vec<Vec<String>> = buckets
            .iter()
            .map(|b| {
                vec![
                    b.label.clone(),
                    fmt_num(b.raw_value).to_string(),
                    format!("{:.1}%", b.pct),
                    format!("{} / 100", b.cells),
                ]
            })
            .collect();
        return render_single_diagram_html(
            SingleDiagramHtml {
                title,
                eyebrow: "ELEGANCHART · UNIT GRID",
                subtitle: &subtitle,
                block_title: None,
                block_meta: &format!("10×10 waffle · {}×{}", fmt_num(built.width), fmt_num(built.height)),
                svg: &built.svg,
                metrics,
                table_heading: "Bucket breakdown",
                table_headers: &["Item", "Value", "Share", "Cells"],
                table_rows: Some(rows),
                footer_left: "Generated by eleganchart",
                footer_right: "Offline self-contained",
            },
            options,
        );
    }

    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Heatmap");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} rows × {} columns", diagram.rows.len(), diagram.x_labels.len()));

    let metrics = vec![
        html_metric("Rows", diagram.rows.len(), Some("Series".to_string()), false),
        html_metric("Columns", diagram.x_labels.len(), Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))), true),
    ];
    let mut headers = vec!["Row".to_string()];
    headers.extend(diagram.x_labels.iter().cloned());
    let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();
    let rows: Vec<Vec<String>> = diagram
        .rows
        .iter()
        .map(|r| {
            let mut row = vec![r.label.clone()];
            for ci in 0..diagram.x_labels.len() {
                row.push(r.values.get(ci).map(|&v| fmt_num(v).to_string()).unwrap_or_else(|| "—".to_string()));
            }
            row
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · HEATMAP",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{}×{} cells · {}×{}",
                diagram.rows.len(),
                diagram.x_labels.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Matrix values",
            table_headers: &header_refs,
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

pub fn build_heatmap_excalidraw_doc(
    diagram: &HeatmapDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let is_dark = resolved.theme == ThemeMode::Dark;

    if diagram.mode == HeatmapMode::UnitGrid {
        let layout = layout_unitgrid(diagram, resolved.density);
        let mut doc = ExcalidrawDoc::new(0x554e_4954_4752_4944, pal.paper.clone());
        doc.rect("ug-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
            .stroke_width(1.0);
        if let Some(ref t) = diagram.title {
            doc.text("ug-title", 24.0, 14.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
        }

        let mut cell_owner: Vec<usize> = Vec::with_capacity(100);
        for (bi, b) in layout.buckets.iter().enumerate() {
            for _ in 0..b.cells {
                cell_owner.push(bi);
            }
        }
        cell_owner.truncate(100);

        for idx in 0..100usize {
            let row = idx / 10;
            let col = idx % 10;
            let cx = round4(layout.grid_x + (col as f64) * (layout.cell_size + layout.cell_gap));
            let cy = round4(layout.grid_y + (row as f64) * (layout.cell_size + layout.cell_gap));
            let bi = cell_owner.get(idx).copied().unwrap_or(0);
            let b = &layout.buckets[bi];
            let col_hex = if b.is_unallocated {
                pal.grid.clone()
            } else {
                pal.bus[bi % pal.bus.len()].clone()
            };
            doc.rect(
                format!("ug-cell-{idx}"),
                cx,
                cy,
                layout.cell_size,
                layout.cell_size,
                &col_hex,
                &col_hex,
            )
            .stroke_width(1.0);
        }

        let unit_str = diagram.unit.as_deref().unwrap_or("");
        for (bi, b) in layout.buckets.iter().enumerate() {
            let ly = layout.legend_y + (bi as f64) * 28.0;
            let col_hex = if b.is_unallocated {
                pal.grid.clone()
            } else {
                pal.bus[bi % pal.bus.len()].clone()
            };
            doc.rect(format!("ug-leg-sw-{bi}"), layout.legend_x, ly - 7.0, 14.0, 14.0, &col_hex, &col_hex)
                .stroke_width(1.0);
            let txt = format!(
                "{} — {}{} ({:.0}% · {} cells)",
                b.label,
                fmt_num(b.raw_value),
                unit_str,
                b.pct,
                b.cells
            );
            doc.text(
                format!("ug-leg-tx-{bi}"),
                layout.legend_x + 22.0,
                ly - 9.0,
                (layout.svg_w - layout.legend_x - 36.0).max(160.0),
                18.0,
                txt,
                11.5,
                2,
                "left",
                "middle",
                &pal.ink,
                None,
            );
        }
        return Ok(doc);
    }

    let layout = layout_heatmap_matrix(diagram, resolved.density);
    let mut doc = ExcalidrawDoc::new(0x4845_4154_4d41_5031, pal.paper.clone());
    doc.rect("hm-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);
    if let Some(ref t) = diagram.title {
        doc.text("hm-title", 24.0, 14.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    for ci in 0..layout.col_count {
        let lbl = diagram.x_labels.get(ci).map(String::as_str).unwrap_or("");
        let cx = round4(layout.grid_x + (ci as f64) * layout.cell_w);
        doc.text(
            format!("hm-col-{ci}"),
            cx,
            layout.grid_y - 24.0,
            layout.cell_w,
            18.0,
            lbl.to_string(),
            11.0,
            2,
            "center",
            "middle",
            &pal.ink,
            None,
        );
    }

    let span = layout.v_max - layout.v_min;
    let unit_str = diagram.unit.as_deref().unwrap_or("");
    for (ri, r) in diagram.rows.iter().enumerate() {
        let ry = round4(layout.grid_y + (ri as f64) * layout.cell_h);
        doc.text(
            format!("hm-row-{ri}"),
            12.0,
            ry + layout.cell_h * 0.5 - 9.0,
            layout.grid_x - 24.0,
            18.0,
            r.label.clone(),
            11.5,
            2,
            "right",
            "middle",
            &pal.ink,
            None,
        );
        for ci in 0..layout.col_count {
            let cx = round4(layout.grid_x + (ci as f64) * layout.cell_w);
            let Some(&val) = r.values.get(ci) else {
                continue;
            };
            let t = if span.abs() < 1e-9 {
                0.5
            } else {
                ((val - layout.v_min) / span).clamp(0.0, 1.0)
            };
            let bg_hex = sample_heatmap_hex(t, is_dark, false);
            let txt_hex = if is_dark {
                wcag_contrast_ink(&bg_hex, "#090d14", "#eef2f6")
            } else {
                wcag_contrast_ink(&bg_hex, "#0f172a", "#ffffff")
            };
            let cid = format!("hm-cell-{ri}-{ci}");
            let tid = format!("hm-txt-{ri}-{ci}");
            doc.rect(cid.as_str(), cx, ry, layout.cell_w - 2.0, layout.cell_h - 2.0, &pal.paper, &bg_hex)
                .stroke_width(1.2)
                .bind_text(tid.as_str());
            doc.text(
                tid,
                cx + 4.0,
                ry + 4.0,
                (layout.cell_w - 10.0).max(12.0),
                (layout.cell_h - 10.0).max(12.0),
                format!("{}{}", fmt_num(val), unit_str),
                11.0,
                3,
                "center",
                "middle",
                &txt_hex,
                Some(cid.as_str()),
            );
        }
    }

    Ok(doc)
}

pub fn render_heatmap_excalidraw(
    diagram: &HeatmapDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_heatmap_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// 4. TreemapFunnelDiagram (Squarified Treemap + Funnel / Pyramid)
// ============================================================================

fn default_treemap_kind() -> String {
    "treemap".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum TreemapFunnelKind {
    #[default]
    Treemap,
    Funnel,
    Pyramid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartItem {
    pub label: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreemapFunnelDiagram {
    #[serde(default = "default_treemap_kind")]
    pub kind: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub variant: TreemapFunnelKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default)]
    pub items: Vec<ChartItem>,
}

fn split_group_entries(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for ch in raw.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            cur.push(ch);
            continue;
        }
        if ch == ',' || ch == ';' {
            let t = cur.trim().to_string();
            if !t.is_empty() {
                out.push(t);
            }
            cur.clear();
            continue;
        }
        cur.push(ch);
    }
    let tail = cur.trim().to_string();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

pub fn parse_mermaid_treemap(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<TreemapFunnelDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = parse_dsl_header(
        &lines,
        &["treemap"],
        "Treemap input is empty (expected `treemap`).",
    )?;
    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut unit: Option<String> = None;
    let mut items: Vec<ChartItem> = Vec::new();
    let mut current_group: Option<String> = None;

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let line_no = idx + 1;
        let (code, comment) = strip_inline_comment(raw);
        if let Some(c) = comment {
            if let Some(rest) = strip_directive(c, "title") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = strip_directive(c, "subtitle") {
                subtitle = Some(strip_quotes(rest));
            }
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if current_group.is_some() && trimmed == "}" {
            current_group = None;
            continue;
        }
        if current_group.is_none() {
            if let Some(rest) = strip_directive(trimmed, "title") {
                title = Some(strip_quotes(rest));
                continue;
            }
            if let Some(rest) = strip_directive(trimmed, "subtitle") {
                subtitle = Some(strip_quotes(rest));
                continue;
            }
            if let Some(rest) = strip_directive(trimmed, "unit") {
                unit = Some(strip_quotes(rest));
                continue;
            }
            if let Some(rest) = strip_directive(trimmed, "group") {
                if let Some(brace_pos) = rest.find('{') {
                    let g_name = strip_quotes(&rest[..brace_pos]);
                    if g_name.is_empty() {
                        return Err(format!("Line {line_no}: group name must not be empty."));
                    }
                    let after_brace = rest[brace_pos + 1..].trim();
                    if let Some(close_pos) = after_brace.find('}') {
                        let inline_body = after_brace[..close_pos].trim();
                        for part in split_group_entries(inline_body) {
                            let body = strip_directive(&part, "item").unwrap_or(&part);
                            let (lbl, val) = split_label_and_number(body, line_no)?;
                            if val <= 0.0 {
                                return Err(format!(
                                    "Line {line_no}: treemap item \"{lbl}\" must be positive."
                                ));
                            }
                            items.push(ChartItem {
                                label: lbl,
                                value: val,
                                group: Some(g_name.clone()),
                            });
                        }
                    } else {
                        current_group = Some(g_name);
                        if !after_brace.is_empty() {
                            for part in split_group_entries(after_brace) {
                                let body = strip_directive(&part, "item").unwrap_or(&part);
                                let (lbl, val) = split_label_and_number(body, line_no)?;
                                if val <= 0.0 {
                                    return Err(format!(
                                        "Line {line_no}: treemap item \"{lbl}\" must be positive."
                                    ));
                                }
                                items.push(ChartItem {
                                    label: lbl,
                                    value: val,
                                    group: current_group.clone(),
                                });
                            }
                        }
                    }
                    continue;
                }
                return Err(format!(
                    "Line {line_no}: `group` block must open with `{{`."
                ));
            }
        }

        let mut work = trimmed;
        let mut closed_after = false;
        if current_group.is_some() && work.ends_with('}') {
            work = work[..work.len() - 1].trim();
            closed_after = true;
        }
        if !work.is_empty() {
            for part in split_group_entries(work) {
                let body = strip_directive(&part, "item").unwrap_or(&part);
                let (lbl, val) = split_label_and_number(body, line_no)?;
                if val <= 0.0 {
                    return Err(format!(
                        "Line {line_no}: treemap item \"{lbl}\" must be positive."
                    ));
                }
                items.push(ChartItem {
                    label: lbl,
                    value: val,
                    group: current_group.clone(),
                });
            }
        }
        if closed_after {
            current_group = None;
        }
    }

    if current_group.is_some() {
        return Err("Treemap `group { ... }` block was not closed with `}`.".to_string());
    }
    if items.is_empty() {
        return Err("Treemap must contain at least one item.".to_string());
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("treemap"), "treemap");
    Ok(TreemapFunnelDiagram {
        kind: default_treemap_kind(),
        id,
        variant: TreemapFunnelKind::Treemap,
        title,
        subtitle,
        unit,
        items,
    })
}

pub fn parse_mermaid_funnel(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<TreemapFunnelDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = parse_dsl_header(
        &lines,
        &["funnel", "pyramid"],
        "Funnel/pyramid input is empty (expected `funnel` or `pyramid`).",
    )?;
    let variant = if hdr.matched_kw == "pyramid" {
        TreemapFunnelKind::Pyramid
    } else {
        TreemapFunnelKind::Funnel
    };
    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut unit: Option<String> = None;
    let mut items: Vec<ChartItem> = Vec::new();

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let line_no = idx + 1;
        let (code, comment) = strip_inline_comment(raw);
        if let Some(c) = comment {
            if let Some(rest) = strip_directive(c, "title") {
                title = Some(strip_quotes(rest));
            } else if let Some(rest) = strip_directive(c, "subtitle") {
                subtitle = Some(strip_quotes(rest));
            }
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "title") {
            title = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "subtitle") {
            subtitle = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = strip_directive(trimmed, "unit") {
            unit = Some(strip_quotes(rest));
            continue;
        }
        let body = strip_directive(trimmed, "stage")
            .or_else(|| strip_directive(trimmed, "step"))
            .or_else(|| strip_directive(trimmed, "tier"))
            .unwrap_or(trimmed);
        let (lbl, val) = split_label_and_number(body, line_no)?;
        if val < 0.0 {
            return Err(format!(
                "Line {line_no}: funnel stage \"{lbl}\" must be non-negative."
            ));
        }
        items.push(ChartItem {
            label: lbl,
            value: val,
            group: None,
        });
    }

    if items.is_empty() {
        return Err("Funnel/pyramid must contain at least one stage.".to_string());
    }
    if items[0].value <= 0.0 && items.iter().all(|it| it.value <= 0.0) {
        return Err("Funnel/pyramid must contain at least one positive value.".to_string());
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let kind_str = if variant == TreemapFunnelKind::Pyramid {
        "pyramid"
    } else {
        "funnel"
    };
    let id = slugify(title.as_deref().unwrap_or(kind_str), kind_str);
    Ok(TreemapFunnelDiagram {
        kind: kind_str.to_string(),
        id,
        variant,
        title,
        subtitle,
        unit,
        items,
    })
}

pub fn parse_json_treemap_funnel_value(val: &Value) -> Result<TreemapFunnelDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Treemap/funnel JSON must be an object.".to_string())?;
    let kind_str = obj
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("treemap")
        .to_ascii_lowercase();
    if !matches!(kind_str.as_str(), "treemap" | "funnel" | "pyramid") {
        return Err(format!(
            "Expected kind=\"treemap\", \"funnel\", or \"pyramid\", got \"{kind_str}\"."
        ));
    }

    let mut diag = TreemapFunnelDiagram::deserialize(val)
        .map_err(|e| format!("Invalid treemap/funnel JSON: {e}"))?;

    if diag.items.is_empty() {
        if let Some(stages) = obj.get("stages").and_then(Value::as_array) {
            for s in stages {
                let it: ChartItem = serde_json::from_value(s.clone())
                    .map_err(|e| format!("Invalid stage item in JSON: {e}"))?;
                diag.items.push(it);
            }
        }
    }
    if diag.items.is_empty() {
        if let Some(groups) = obj.get("groups").and_then(Value::as_array) {
            for g in groups {
                let g_name = g
                    .get("label")
                    .or_else(|| g.get("name"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                if let Some(arr) = g.get("items").and_then(Value::as_array) {
                    for it_val in arr {
                        let mut it: ChartItem = serde_json::from_value(it_val.clone())
                            .map_err(|e| format!("Invalid group item in JSON: {e}"))?;
                        if it.group.is_none() {
                            it.group = g_name.clone();
                        }
                        diag.items.push(it);
                    }
                }
            }
        }
    }

    if kind_str == "funnel" {
        if diag.variant == TreemapFunnelKind::Treemap {
            diag.variant = TreemapFunnelKind::Funnel;
        }
        diag.kind = if diag.variant == TreemapFunnelKind::Pyramid {
            "pyramid".to_string()
        } else {
            "funnel".to_string()
        };
    } else if kind_str == "pyramid" {
        diag.variant = TreemapFunnelKind::Pyramid;
        diag.kind = "pyramid".to_string();
    } else {
        diag.kind = match diag.variant {
            TreemapFunnelKind::Treemap => "treemap".to_string(),
            TreemapFunnelKind::Funnel => "funnel".to_string(),
            TreemapFunnelKind::Pyramid => "pyramid".to_string(),
        };
    }

    if diag.items.is_empty() {
        return Err("Treemap/funnel JSON must contain at least one item.".to_string());
    }
    for (i, it) in diag.items.iter().enumerate() {
        if it.label.trim().is_empty() {
            return Err(format!("Chart item[{i}] label must not be empty."));
        }
        if !it.value.is_finite() {
            return Err(format!("Chart item[{i}] value must be finite."));
        }
        if diag.variant == TreemapFunnelKind::Treemap && it.value <= 0.0 {
            return Err(format!(
                "Treemap item[{i}] \"{}\" must be positive.",
                it.label
            ));
        }
        if diag.variant != TreemapFunnelKind::Treemap && it.value < 0.0 {
            return Err(format!(
                "Funnel/pyramid item[{i}] \"{}\" must be non-negative.",
                it.label
            ));
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or(&diag.kind), &diag.kind);
    }
    Ok(diag)
}

pub fn parse_json_treemap_funnel(input: &str) -> Result<TreemapFunnelDiagram, String> {
    let val: Value = serde_json::from_str(input)
        .map_err(|e| format!("Invalid treemap/funnel JSON input: {e}"))?;
    parse_json_treemap_funnel_value(&val)
}

// --- Squarified Treemap Solver ---

#[derive(Clone)]
struct TreemapBox {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    label: String,
    value: f64,
    pct: f64,
    phase: EditorialPhaseColor,
    is_group: bool,
}

fn squarify_worst_aspect(row: &[f64], side_len: f64) -> f64 {
    if row.is_empty() || side_len <= 1e-9 {
        return f64::INFINITY;
    }
    let sum: f64 = row.iter().sum();
    if sum <= 1e-9 {
        return f64::INFINITY;
    }
    let s2 = sum * sum;
    let w2 = side_len * side_len;
    let mut worst = 0.0_f64;
    for &a in row {
        if a <= 1e-9 {
            continue;
        }
        let r1 = (w2 * a) / s2;
        let r2 = s2 / (w2 * a);
        worst = worst.max(r1.max(r2));
    }
    worst
}

fn squarify_rects(items: &[(usize, f64)], x: f64, y: f64, w: f64, h: f64) -> Vec<(usize, f64, f64, f64, f64)> {
    if items.is_empty() || w <= 0.0 || h <= 0.0 {
        return Vec::new();
    }
    let total_val: f64 = items.iter().map(|it| it.1).sum::<f64>().max(1e-9);
    let total_area = w * h;

    let mut indexed: Vec<(usize, f64)> = items
        .iter()
        .map(|&(idx, v)| (idx, (v / total_val) * total_area))
        .collect();
    indexed.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut out = Vec::with_capacity(indexed.len());
    let mut rx = x;
    let mut ry = y;
    let mut rw = w;
    let mut rh = h;
    let mut pos = 0usize;

    while pos < indexed.len() {
        let short_side = rw.min(rh).max(1.0);
        let horiz_strip = rw >= rh; // strip laid vertically along left edge when rw >= rh
        let mut row_areas: Vec<f64> = Vec::new();
        let mut row_end = pos;

        while row_end < indexed.len() {
            let cand_area = indexed[row_end].1;
            if row_areas.is_empty() {
                row_areas.push(cand_area);
                row_end += 1;
                continue;
            }
            let cur_worst = squarify_worst_aspect(&row_areas, short_side);
            row_areas.push(cand_area);
            let next_worst = squarify_worst_aspect(&row_areas, short_side);
            if next_worst <= cur_worst {
                row_end += 1;
            } else {
                row_areas.pop();
                break;
            }
        }

        let row_sum: f64 = row_areas.iter().sum::<f64>().max(1e-9);
        if horiz_strip {
            let strip_w = (row_sum / rh.max(1e-9)).min(rw);
            let mut cy = ry;
            for k in pos..row_end {
                let item_h = if k + 1 == row_end {
                    (ry + rh - cy).max(0.0)
                } else {
                    (indexed[k].1 / row_sum) * rh
                };
                out.push((indexed[k].0, rx, cy, strip_w, item_h));
                cy += item_h;
            }
            rx += strip_w;
            rw = (rw - strip_w).max(0.0);
        } else {
            let strip_h = (row_sum / rw.max(1e-9)).min(rh);
            let mut cx = rx;
            for k in pos..row_end {
                let item_w = if k + 1 == row_end {
                    (rx + rw - cx).max(0.0)
                } else {
                    (indexed[k].1 / row_sum) * rw
                };
                out.push((indexed[k].0, cx, ry, item_w, strip_h));
                cx += item_w;
            }
            ry += strip_h;
            rh = (rh - strip_h).max(0.0);
        }
        pos = row_end;
    }

    out
}

struct TreemapLayout {
    svg_w: f64,
    svg_h: f64,
    boxes: Vec<TreemapBox>,
}

fn layout_treemap(diagram: &TreemapFunnelDiagram, density: LayoutDensity) -> TreemapLayout {
    let total: f64 = diagram.items.iter().map(|it| it.value).sum::<f64>().max(1e-9);
    let top_hdr = title_block_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let (box_w, box_h) = match density {
        LayoutDensity::Compact => (580.0, 320.0),
        LayoutDensity::Balanced => (680.0, 380.0),
        LayoutDensity::Spacious => (780.0, 440.0),
    };
    let origin_x = 24.0;
    let origin_y = ceil4(top_hdr + 10.0);

    let has_groups = diagram.items.iter().any(|it| it.group.is_some());
    let mut boxes: Vec<TreemapBox> = Vec::new();

    if !has_groups {
        let pairs: Vec<(usize, f64)> = diagram
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| (i, it.value))
            .collect();
        let rects = squarify_rects(&pairs, origin_x, origin_y, box_w, box_h);
        for (color_i, (orig_i, x, y, w, h)) in rects.into_iter().enumerate() {
            let it = &diagram.items[orig_i];
            boxes.push(TreemapBox {
                x: round4(x + 2.0),
                y: round4(y + 2.0),
                w: round4((w - 4.0).max(4.0)),
                h: round4((h - 4.0).max(4.0)),
                label: it.label.clone(),
                value: it.value,
                pct: (it.value / total) * 100.0,
                phase: TREEMAP_PHASES[color_i % TREEMAP_PHASES.len()],
                is_group: false,
            });
        }
    } else {
        let mut group_order: Vec<String> = Vec::new();
        let mut by_group: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, it) in diagram.items.iter().enumerate() {
            let key = it
                .group
                .clone()
                .unwrap_or_else(|| format!("__ungrouped_{i}"));
            if !by_group.contains_key(&key) {
                group_order.push(key.clone());
            }
            by_group.entry(key).or_default().push(i);
        }

        let group_pairs: Vec<(usize, f64)> = group_order
            .iter()
            .enumerate()
            .map(|(gi, key)| {
                let sum: f64 = by_group[key].iter().map(|&idx| diagram.items[idx].value).sum();
                (gi, sum)
            })
            .collect();
        let group_rects = squarify_rects(&group_pairs, origin_x, origin_y, box_w, box_h);

        for (gi, gx, gy, gw, gh) in group_rects {
            let key = &group_order[gi];
            let member_indices = &by_group[key];
            let phase = TREEMAP_PHASES[gi % TREEMAP_PHASES.len()];
            let g_sum: f64 = member_indices.iter().map(|&idx| diagram.items[idx].value).sum();

            if key.starts_with("__ungrouped_") && member_indices.len() == 1 {
                let it = &diagram.items[member_indices[0]];
                boxes.push(TreemapBox {
                    x: round4(gx + 2.0),
                    y: round4(gy + 2.0),
                    w: round4((gw - 4.0).max(4.0)),
                    h: round4((gh - 4.0).max(4.0)),
                    label: it.label.clone(),
                    value: it.value,
                    pct: (it.value / total) * 100.0,
                    phase,
                    is_group: false,
                });
                continue;
            }

            let outer_x = round4(gx + 2.0);
            let outer_y = round4(gy + 2.0);
            let outer_w = round4((gw - 4.0).max(8.0));
            let outer_h = round4((gh - 4.0).max(8.0));
            boxes.push(TreemapBox {
                x: outer_x,
                y: outer_y,
                w: outer_w,
                h: outer_h,
                label: key.clone(),
                value: g_sum,
                pct: (g_sum / total) * 100.0,
                phase,
                is_group: true,
            });

            let header_h = if outer_h > 48.0 { 22.0 } else { 4.0 };
            let inner_x = outer_x + 4.0;
            let inner_y = outer_y + header_h + 2.0;
            let inner_w = (outer_w - 8.0).max(4.0);
            let inner_h = (outer_h - header_h - 6.0).max(4.0);
            let child_pairs: Vec<(usize, f64)> = member_indices
                .iter()
                .map(|&idx| (idx, diagram.items[idx].value))
                .collect();
            let child_rects = squarify_rects(&child_pairs, inner_x, inner_y, inner_w, inner_h);
            for (orig_i, cx, cy, cw, ch) in child_rects {
                let it = &diagram.items[orig_i];
                boxes.push(TreemapBox {
                    x: round4(cx + 1.5),
                    y: round4(cy + 1.5),
                    w: round4((cw - 3.0).max(4.0)),
                    h: round4((ch - 3.0).max(4.0)),
                    label: it.label.clone(),
                    value: it.value,
                    pct: (it.value / total) * 100.0,
                    phase,
                    is_group: false,
                });
            }
        }
    }

    TreemapLayout {
        svg_w: ceil4(origin_x * 2.0 + box_w),
        svg_h: ceil4(origin_y + box_h + 24.0),
        boxes,
    }
}

struct FunnelTier {
    label: String,
    value: f64,
    pct_of_top: f64,
    step_conv: Option<f64>,
    y: f64,
    h: f64,
    top_w: f64,
    bot_w: f64,
    phase: EditorialPhaseColor,
}

struct FunnelLayout {
    svg_w: f64,
    svg_h: f64,
    cx: f64,
    max_tier_w: f64,
    is_pyramid: bool,
    tiers: Vec<FunnelTier>,
}

fn layout_funnel(diagram: &TreemapFunnelDiagram, density: LayoutDensity) -> FunnelLayout {
    let is_pyramid = diagram.variant == TreemapFunnelKind::Pyramid;
    let n = diagram.items.len().max(1);
    let top_val = diagram.items[0].value.max(1e-9);
    let max_val = diagram
        .items
        .iter()
        .map(|it| it.value)
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let total_sum: f64 = diagram.items.iter().map(|it| it.value).sum::<f64>().max(1e-9);

    let max_left_w = diagram
        .items
        .iter()
        .map(|it| text_width(&it.label, 11.5, false, 0.0))
        .fold(96.0_f64, f64::max);
    let unit_str = diagram.unit.as_deref().unwrap_or("");
    let max_right_w = diagram
        .items
        .iter()
        .map(|it| {
            let txt = format!("{}{} · 100.0% (→ 100.0%)", fmt_num(it.value), unit_str);
            text_width(&txt, 10.5, true, 0.0)
        })
        .fold(140.0_f64, f64::max);

    let max_tier_w = match density {
        LayoutDensity::Compact => 280.0,
        LayoutDensity::Balanced => 330.0,
        LayoutDensity::Spacious => 380.0,
    };
    let tier_h = match density {
        LayoutDensity::Compact => 42.0,
        LayoutDensity::Balanced => 50.0,
        LayoutDensity::Spacious => 58.0,
    };
    let tier_gap = 6.0;
    let top_hdr = title_block_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let start_y = ceil4(top_hdr + 18.0);
    let left_pad = ceil4(max_left_w + 36.0);
    let right_pad = ceil4(max_right_w + 36.0);
    let cx = round4(left_pad + max_tier_w * 0.5);
    let svg_w = ceil4(left_pad + max_tier_w + right_pad).max(580.0);

    let mut tiers = Vec::with_capacity(n);
    for (i, it) in diagram.items.iter().enumerate() {
        let y = round4(start_y + (i as f64) * (tier_h + tier_gap));
        let (top_w, bot_w) = if is_pyramid {
            let f0 = ((i as f64) / (n as f64)).max(0.0);
            let f1 = ((i + 1) as f64) / (n as f64);
            (round4(max_tier_w * f0), round4(max_tier_w * f1))
        } else {
            let f_cur = (it.value / max_val).clamp(0.28, 1.0);
            let f_next = if i + 1 < n {
                (diagram.items[i + 1].value / max_val).clamp(0.24, 1.0)
            } else {
                (f_cur * 0.84).max(0.22)
            };
            (round4(max_tier_w * f_cur), round4(max_tier_w * f_next))
        };
        let pct_of_top = if is_pyramid {
            (it.value / total_sum) * 100.0
        } else {
            (it.value / top_val) * 100.0
        };
        let step_conv = if i > 0 && diagram.items[i - 1].value > 0.0 {
            Some((it.value / diagram.items[i - 1].value) * 100.0)
        } else {
            None
        };
        tiers.push(FunnelTier {
            label: it.label.clone(),
            value: it.value,
            pct_of_top,
            step_conv,
            y,
            h: tier_h,
            top_w,
            bot_w,
            phase: TREEMAP_PHASES[i % TREEMAP_PHASES.len()],
        });
    }

    let svg_h = ceil4(start_y + (n as f64) * (tier_h + tier_gap) + 24.0);
    FunnelLayout {
        svg_w,
        svg_h,
        cx,
        max_tier_w,
        is_pyramid,
        tiers,
    }
}

fn render_treemap_funnel_svg_inner(
    diagram: &TreemapFunnelDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let seq = next_svg_seq();
    let root_id = format!("{}-{}-{seq}", diagram.kind, slugify(&diagram.id, &diagram.kind));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let css = charts_svg_css(&root_id, resolved.profile.as_ref());
    let unit_str = diagram.unit.as_deref().unwrap_or("");
    let is_focus = resolved
        .profile
        .as_ref()
        .is_some_and(|p| p.focus_mode || p.name == "editorial-focus");

    if diagram.variant == TreemapFunnelKind::Treemap {
        let layout = layout_treemap(diagram, resolved.density);
        let mut out = Vec::new();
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
                title: diagram.title.as_deref().unwrap_or("Treemap"),
                desc: diagram
                    .subtitle
                    .as_deref()
                    .unwrap_or("Proportional squarified treemap."),
                css: &css,
            },
        );
        out.push("</defs>".to_string());
        out.push(SVG_PAPER_RECT.to_string());
        emit_title_subtitle(&mut out, diagram.title.as_deref(), diagram.subtitle.as_deref());

        let mut tile_idx = 0usize;
        for b in &layout.boxes {
            let pal = phase_palette(b.phase);
            if b.is_group {
                out.push(format!(
                    "<g class=\"treemap-group\" data-group=\"{}\">",
                    esc_xml(&b.label)
                ));
                out.push(format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"var(--sc-zone-fill)\" stroke=\"{}\" stroke-width=\"1.2\" stroke-opacity=\"0.65\"/>",
                    fmt_num(b.x),
                    fmt_num(b.y),
                    fmt_num(b.w),
                    fmt_num(b.h),
                    pal.stroke
                ));
                if b.h > 48.0 && b.w > 56.0 {
                    let max_chars = (((b.w - 14.0) / 6.8).floor() as usize).max(4);
                    let lbl = wrap_text(&b.label, max_chars, 1)
                        .into_iter()
                        .next()
                        .unwrap_or_default();
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10.5\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"0.03em\">{}</text>",
                        fmt_num(b.x + 8.0),
                        fmt_num(b.y + 15.0),
                        pal.sub_text,
                        esc_xml(&lbl)
                    ));
                }
                out.push("</g>".to_string());
                continue;
            }

            let (tile_fill, tile_stroke, tile_sub): (String, String, String) = if is_focus {
                let res = if tile_idx == 0 {
                    (
                        "var(--sc-accent-tint)".to_string(),
                        "var(--sc-accent)".to_string(),
                        "var(--sc-accent)".to_string(),
                    )
                } else {
                    let slot = ((tile_idx - 1) % 5) + 1;
                    let s_col = format!("var(--sc-series-{slot})");
                    ("var(--sc-pill-bg)".to_string(), s_col.clone(), s_col)
                };
                tile_idx += 1;
                res
            } else {
                (
                    pal.fill.to_string(),
                    pal.stroke.to_string(),
                    pal.sub_text.to_string(),
                )
            };

            let val_txt = format!("{}{} ({:.1}%)", fmt_num(b.value), unit_str, b.pct);
            out.push(format!(
                "<g class=\"treemap-tile\" data-label=\"{}\">",
                esc_xml(&b.label)
            ));
            out.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"{tile_fill}\" stroke=\"{tile_stroke}\" stroke-width=\"1.5\"><title>{}: {}</title></rect>",
                fmt_num(b.x),
                fmt_num(b.y),
                fmt_num(b.w),
                fmt_num(b.h),
                esc_xml(&b.label),
                esc_xml(&val_txt)
            ));
            if b.w >= 54.0 && b.h >= 34.0 {
                let max_chars = (((b.w - 16.0) / 6.8).floor() as usize).max(4);
                let title_lines = wrap_text(&b.label, max_chars, if b.h >= 54.0 { 2 } else { 1 });
                let mut ty = b.y + 18.0;
                for line in &title_lines {
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\">{}</text>",
                        fmt_num(b.x + 8.0),
                        fmt_num(ty),
                        esc_xml(line)
                    ));
                    ty += 14.0;
                }
                if ty + 8.0 <= b.y + b.h {
                    let metric_lbl = if b.w >= 90.0 {
                        val_txt
                    } else {
                        format!("{:.0}%", b.pct)
                    };
                    out.push(format!(
                        "  <text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"{tile_sub}\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\">{}</text>",
                        fmt_num(b.x + 8.0),
                        fmt_num(ty + 2.0),
                        esc_xml(&metric_lbl)
                    ));
                }
            } else if b.w >= 34.0 && b.h >= 20.0 {
                out.push(format!(
                    "  <text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{:.0}%</text>",
                    fmt_num(b.x + b.w * 0.5),
                    fmt_num(b.y + b.h * 0.5),
                    b.pct
                ));
            }
            out.push("</g>".to_string());
        }

        out.push("</svg>".to_string());
        return Ok(BuiltSvg {
            svg: out.join("\n"),
            width: layout.svg_w,
            height: layout.svg_h,
        });
    }

    // Funnel / Pyramid mode
    let layout = layout_funnel(diagram, resolved.density);
    let mut out = Vec::new();
    let default_title = if layout.is_pyramid {
        "Pyramid Chart"
    } else {
        "Funnel Chart"
    };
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
            title: diagram.title.as_deref().unwrap_or(default_title),
            desc: diagram
                .subtitle
                .as_deref()
                .unwrap_or("Conversion stages and proportional tiers."),
            css: &css,
        },
    );
    out.push("</defs>".to_string());
    out.push(SVG_PAPER_RECT.to_string());
    emit_title_subtitle(&mut out, diagram.title.as_deref(), diagram.subtitle.as_deref());

    let left_edge = layout.cx - layout.max_tier_w * 0.5 - 16.0;
    let right_edge = layout.cx + layout.max_tier_w * 0.5 + 16.0;

    for (i, tier) in layout.tiers.iter().enumerate() {
        let pal = phase_palette(tier.phase);
        let (tier_fill, tier_stroke, tier_sub): (String, String, String) = if is_focus {
            if i == 0 {
                (
                    "var(--sc-accent-tint)".to_string(),
                    "var(--sc-accent)".to_string(),
                    "var(--sc-accent)".to_string(),
                )
            } else {
                let slot = ((i - 1) % 5) + 1;
                let s_col = format!("var(--sc-series-{slot})");
                ("var(--sc-pill-bg)".to_string(), s_col.clone(), s_col)
            }
        } else {
            (
                pal.fill.to_string(),
                pal.stroke.to_string(),
                pal.sub_text.to_string(),
            )
        };
        let x_tl = round4(layout.cx - tier.top_w * 0.5);
        let x_tr = round4(layout.cx + tier.top_w * 0.5);
        let x_br = round4(layout.cx + tier.bot_w * 0.5);
        let x_bl = round4(layout.cx - tier.bot_w * 0.5);
        let y_top = tier.y;
        let y_bot = tier.y + tier.h;
        let y_mid = round4(y_top + tier.h * 0.5);

        let pts = format!(
            "{},{} {},{} {},{} {},{}",
            fmt_num(x_tl),
            fmt_num(y_top),
            fmt_num(x_tr),
            fmt_num(y_top),
            fmt_num(x_br),
            fmt_num(y_bot),
            fmt_num(x_bl),
            fmt_num(y_bot)
        );
        let tip = if let Some(conv) = tier.step_conv {
            format!(
                "{}: {}{} ({:.1}%, step {:.1}%)",
                tier.label,
                fmt_num(tier.value),
                unit_str,
                tier.pct_of_top,
                conv
            )
        } else {
            format!(
                "{}: {}{} ({:.1}%)",
                tier.label,
                fmt_num(tier.value),
                unit_str,
                tier.pct_of_top
            )
        };
        out.push(format!(
            "<g class=\"funnel-tier\" data-stage=\"{}\" data-index=\"{i}\">",
            esc_xml(&tier.label)
        ));
        out.push(format!(
            "  <polygon points=\"{pts}\" fill=\"{tier_fill}\" stroke=\"{tier_stroke}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"><title>{}</title></polygon>",
            esc_xml(&tip)
        ));

        // Left stage label + subtle leader line
        let avg_half = (tier.top_w + tier.bot_w) * 0.25;
        let tier_left_x = round4(layout.cx - avg_half);
        if tier_left_x - left_edge > 6.0 {
            out.push(format!(
                "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1\" stroke-dasharray=\"2 2\"/>",
                fmt_num(left_edge + 4.0),
                fmt_num(y_mid),
                fmt_num(tier_left_x - 4.0),
                fmt_num(y_mid)
            ));
        }
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"end\" dominant-baseline=\"central\">{}</text>",
            fmt_num(left_edge),
            fmt_num(y_mid),
            esc_xml(&tier.label)
        ));

        // Center tier percentage/value if wide enough
        let avg_w = (tier.top_w + tier.bot_w) * 0.5;
        if avg_w >= 48.0 {
            out.push(format!(
                "  <text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"{tier_sub}\" font-size=\"11\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{:.1}%</text>",
                fmt_num(layout.cx),
                fmt_num(y_mid),
                tier.pct_of_top
            ));
        }

        // Right metric + step-to-step conversion label
        let tier_right_x = round4(layout.cx + avg_half);
        if right_edge - tier_right_x > 6.0 {
            out.push(format!(
                "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1\" stroke-dasharray=\"2 2\"/>",
                fmt_num(tier_right_x + 4.0),
                fmt_num(y_mid),
                fmt_num(right_edge - 4.0),
                fmt_num(y_mid)
            ));
        }
        let rhs_txt = match tier.step_conv {
            Some(conv) if !layout.is_pyramid => {
                format!("{}{} · {:.1}% (↓ {:.1}%)", fmt_num(tier.value), unit_str, tier.pct_of_top, conv)
            }
            _ => format!("{}{} · {:.1}%", fmt_num(tier.value), unit_str, tier.pct_of_top),
        };
        out.push(format!(
            "  <text class=\"tnum\" x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(right_edge),
            fmt_num(y_mid),
            esc_xml(&rhs_txt)
        ));
        out.push("</g>".to_string());
    }

    out.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    })
}

pub fn render_treemap_funnel_svg(
    diagram: &TreemapFunnelDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let built = render_treemap_funnel_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_treemap_funnel_html(
    diagram: &TreemapFunnelDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_treemap_funnel_svg_inner(diagram, options)?;
    let (default_title, eyebrow, table_heading, headers): (&str, &str, &str, &[&str]) =
        match diagram.variant {
            TreemapFunnelKind::Treemap => (
                "Treemap",
                "ELEGANCHART · TREEMAP",
                "Tile breakdown",
                &["Item", "Group", "Value", "Share"],
            ),
            TreemapFunnelKind::Funnel => (
                "Funnel Chart",
                "ELEGANCHART · FUNNEL",
                "Stage conversion",
                &["Stage", "Value", "% of Top", "Step Conv."],
            ),
            TreemapFunnelKind::Pyramid => (
                "Pyramid Chart",
                "ELEGANCHART · PYRAMID",
                "Hierarchy tiers",
                &["Tier", "Value", "Share", "Ratio to Prev"],
            ),
        };
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(default_title);
    let total: f64 = diagram.items.iter().map(|it| it.value).sum();
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} items · total {}", diagram.items.len(), fmt_num(total)));

    let unit_str = diagram.unit.as_deref().unwrap_or("");
    let metrics = match diagram.variant {
        TreemapFunnelKind::Treemap => vec![
            html_metric("Items", diagram.items.len(), Some("Tiles".to_string()), false),
            html_metric(
                "Total",
                format!("{}{}", fmt_num(total), unit_str),
                Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))),
                true,
            ),
        ],
        TreemapFunnelKind::Funnel => {
            let top = diagram.items.first().map(|it| it.value).unwrap_or(0.0).max(1e-9);
            let bot = diagram.items.last().map(|it| it.value).unwrap_or(0.0);
            vec![
                html_metric("Stages", diagram.items.len(), Some("Pipeline".to_string()), false),
                html_metric(
                    "Overall Conv.",
                    format!("{:.1}%", (bot / top) * 100.0),
                    Some(format!("{}{} → {}{}", fmt_num(top), unit_str, fmt_num(bot), unit_str)),
                    true,
                ),
            ]
        }
        TreemapFunnelKind::Pyramid => vec![
            html_metric("Tiers", diagram.items.len(), Some("Apex to base".to_string()), false),
            html_metric(
                "Total",
                format!("{}{}", fmt_num(total), unit_str),
                Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))),
                true,
            ),
        ],
    };

    let top_val = diagram.items.first().map(|it| it.value).unwrap_or(1.0).max(1e-9);
    let rows: Vec<Vec<String>> = diagram
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| match diagram.variant {
            TreemapFunnelKind::Treemap => vec![
                it.label.clone(),
                it.group.clone().unwrap_or_else(|| "—".to_string()),
                format!("{}{}", fmt_num(it.value), unit_str),
                format!("{:.1}%", (it.value / total.max(1e-9)) * 100.0),
            ],
            TreemapFunnelKind::Funnel => {
                let conv = if i > 0 && diagram.items[i - 1].value > 0.0 {
                    format!("{:.1}%", (it.value / diagram.items[i - 1].value) * 100.0)
                } else {
                    "—".to_string()
                };
                vec![
                    it.label.clone(),
                    format!("{}{}", fmt_num(it.value), unit_str),
                    format!("{:.1}%", (it.value / top_val) * 100.0),
                    conv,
                ]
            }
            TreemapFunnelKind::Pyramid => {
                let ratio = if i > 0 && diagram.items[i - 1].value > 0.0 {
                    format!("{:.1}%", (it.value / diagram.items[i - 1].value) * 100.0)
                } else {
                    "—".to_string()
                };
                vec![
                    it.label.clone(),
                    format!("{}{}", fmt_num(it.value), unit_str),
                    format!("{:.1}%", (it.value / total.max(1e-9)) * 100.0),
                    ratio,
                ]
            }
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow,
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} items · {}×{}",
                diagram.items.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading,
            table_headers: headers,
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

pub fn build_treemap_funnel_excalidraw_doc(
    diagram: &TreemapFunnelDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let unit_str = diagram.unit.as_deref().unwrap_or("");

    if diagram.variant == TreemapFunnelKind::Treemap {
        let layout = layout_treemap(diagram, resolved.density);
        let mut doc = ExcalidrawDoc::new(0x5452_4545_4d41_5031, pal.paper.clone());
        doc.rect("tm-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
            .stroke_width(1.0);
        if let Some(ref t) = diagram.title {
            doc.text("tm-title", 24.0, 14.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
        }
        for (bi, b) in layout.boxes.iter().enumerate() {
            let ht = pal.phase(b.phase);
            if b.is_group {
                doc.rect(format!("tm-grp-{bi}"), b.x, b.y, b.w, b.h, &ht.stroke, &pal.zone_fill)
                    .stroke_width(1.2);
                if b.h > 48.0 && b.w > 56.0 {
                    doc.text(
                        format!("tm-grplbl-{bi}"),
                        b.x + 8.0,
                        b.y + 4.0,
                        b.w - 16.0,
                        16.0,
                        b.label.clone(),
                        10.5,
                        2,
                        "left",
                        "top",
                        &ht.sub_text,
                        None,
                    );
                }
                continue;
            }
            let rid = format!("tm-tile-{bi}");
            let tid = format!("tm-txt-{bi}");
            doc.rect(rid.as_str(), b.x, b.y, b.w, b.h, &ht.stroke, &ht.fill)
                .stroke_width(1.4)
                .bind_text(tid.as_str());
            if b.w >= 48.0 && b.h >= 28.0 {
                let lbl = format!("{}\n{}{} ({:.1}%)", b.label, fmt_num(b.value), unit_str, b.pct);
                doc.text(
                    tid,
                    b.x + 6.0,
                    b.y + 6.0,
                    (b.w - 12.0).max(16.0),
                    (b.h - 12.0).max(14.0),
                    lbl,
                    11.0,
                    2,
                    "left",
                    "top",
                    &ht.text,
                    Some(rid.as_str()),
                );
            }
        }
        return Ok(doc);
    }

    let layout = layout_funnel(diagram, resolved.density);
    let mut doc = ExcalidrawDoc::new(0x4655_4e4e_454c_3130, pal.paper.clone());
    doc.rect("fn-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);
    if let Some(ref t) = diagram.title {
        doc.text("fn-title", 24.0, 14.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    let left_edge = layout.cx - layout.max_tier_w * 0.5 - 16.0;
    let right_edge = layout.cx + layout.max_tier_w * 0.5 + 16.0;
    for (i, tier) in layout.tiers.iter().enumerate() {
        let ht = pal.phase(tier.phase);
        let avg_w = ((tier.top_w + tier.bot_w) * 0.5).max(24.0);
        let rx = round4(layout.cx - avg_w * 0.5);
        let rid = format!("fn-tier-{i}");
        let tid = format!("fn-pct-{i}");
        doc.rect(rid.as_str(), rx, tier.y, avg_w, tier.h, &ht.stroke, &ht.fill)
            .stroke_width(1.5)
            .bind_text(tid.as_str());
        doc.text(
            tid,
            rx + 4.0,
            tier.y + 4.0,
            (avg_w - 8.0).max(12.0),
            (tier.h - 8.0).max(14.0),
            format!("{:.1}%", tier.pct_of_top),
            11.0,
            3,
            "center",
            "middle",
            &ht.sub_text,
            Some(rid.as_str()),
        );
        doc.text(
            format!("fn-lbl-{i}"),
            16.0,
            tier.y + tier.h * 0.5 - 9.0,
            (left_edge - 16.0).max(60.0),
            18.0,
            tier.label.clone(),
            11.5,
            2,
            "right",
            "middle",
            &pal.ink,
            None,
        );
        let rhs_txt = match tier.step_conv {
            Some(conv) if !layout.is_pyramid => {
                format!("{}{} · {:.1}% (↓ {:.1}%)", fmt_num(tier.value), unit_str, tier.pct_of_top, conv)
            }
            _ => format!("{}{} · {:.1}%", fmt_num(tier.value), unit_str, tier.pct_of_top),
        };
        doc.text(
            format!("fn-rhs-{i}"),
            right_edge,
            tier.y + tier.h * 0.5 - 9.0,
            (layout.svg_w - right_edge - 16.0).max(120.0),
            18.0,
            rhs_txt,
            10.5,
            3,
            "left",
            "middle",
            &pal.muted,
            None,
        );
    }

    Ok(doc)
}

pub fn render_treemap_funnel_excalidraw(
    diagram: &TreemapFunnelDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_treemap_funnel_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    const WATERFALL_FIXTURE: &str = r#"
waterfall
  title "Q4 ARR Bridge"
  subtitle "Net dollar movement"
  unit: "$M"
  start "Opening ARR" 120
  add "New Logos" 48
  + "Expansion" 26
  sub "Churn" 18
  total "Closing ARR"
"#;

    const RADAR_FIXTURE: &str = r#"
radarChart
  title "Diagram Engine Benchmark"
  axis ["Latency", "Cost", "Scale", "Safety", "DX"]
  max: 10
  series "eleganchart" [9, 10, 9, 10, 9]
  series "Default Mermaid" [4, 7, 5, 3, 6]
"#;

    const HEATMAP_FIXTURE: &str = r#"
heatmap
  title "Weekly Error Rate"
  x: [Mon, Tue, Wed, Thu, Fri]
  min: 0
  max: 100
  row "API" [12, 45, 78, 34, 19]
  row "Worker" [5, 22, 91, 60, 41]
"#;

    const UNITGRID_FIXTURE: &str = r#"
unitGrid
  title "Migration Progress"
  total: 100
  item "Migrated" 68
  item "Pending" 24
  item "Blocked" 8
"#;

    const TREEMAP_FIXTURE: &str = r#"
treemap
  title "Storage Footprint"
  unit: "TB"
  group "Relational" { "Postgres OLTP" 42, "Read Replicas" 18 }
  "ClickHouse" 28
  "Object Store" 12
"#;

    const FUNNEL_FIXTURE: &str = r#"
funnel
  title "CLI Adoption Funnel"
  "Visited Docs" 10000
  "Opened Workbench" 4200
  "Rendered SVG" 2850
  "Exported" 1400
"#;

    const PYRAMID_FIXTURE: &str = r#"
pyramid
  title "Testing Pyramid"
  "E2E" 15
  "Integration" 35
  "Unit & Property" 50
"#;

    fn assert_valid_svg_viewbox(svg: &BuiltSvg) {
        assert!(svg.svg.contains("<svg "));
        assert!(svg.width > 0.0 && svg.height > 0.0);
        assert!(svg.svg.contains("tabular-nums"));
        assert!(!svg.svg.contains("NaN"));
        assert!(!svg.svg.contains("Infinity"));
        let needle = "viewBox=\"0 0 ";
        let pos = svg.svg.find(needle).expect("viewBox present");
        let rest = &svg.svg[pos + needle.len()..];
        let end = rest.find('"').expect("viewBox closed");
        let dims: Vec<f64> = rest[..end]
            .split_whitespace()
            .map(|s| s.parse::<f64>().unwrap())
            .collect();
        assert_eq!(dims.len(), 2);
        assert!((dims[0] - svg.width).abs() < 1e-6);
        assert!((dims[1] - svg.height).abs() < 1e-6);
    }

    fn assert_valid_excalidraw(raw: &str) {
        assert!(!raw.contains("var(--"));
        assert!(!raw.contains("NaN"));
        let v: Value = serde_json::from_str(raw).expect("valid excalidraw json");
        assert_eq!(v["type"], "excalidraw");
        assert_eq!(v["version"], 2);
        assert!(!v["elements"].as_array().unwrap().is_empty());
    }

    #[test]
    fn waterfall_dsl_json_svg_html_excalidraw() {
        let wf = parse_mermaid_waterfall(WATERFALL_FIXTURE, None).expect("waterfall DSL");
        assert_eq!(wf.steps.len(), 5);
        assert_eq!(wf.unit.as_deref(), Some("$M"));

        let svg = render_waterfall_svg(&wf, None).expect("wf svg");
        assert_valid_svg_viewbox(&svg);
        assert!(svg.svg.contains("+$48M"));
        assert!(svg.svg.contains("-$18M"));
        assert!(svg.svg.contains("$176M"));
        assert!(svg.svg.contains("--sc-closed-stroke"));
        assert!(svg.svg.contains("--sc-accent"));
        assert!(svg.svg.contains("wf-bridge"));

        let html = render_waterfall_html(&wf, None).expect("wf html");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · WATERFALL"));

        let ex = render_waterfall_excalidraw(&wf, None).expect("wf excalidraw");
        assert_valid_excalidraw(&ex);

        let json = r#"{
          "kind": "waterfall",
          "title": "Cash Bridge",
          "unit": "$M",
          "steps": [
            { "kind": "start", "label": "Start", "value": 50 },
            { "kind": "add", "label": "Inflow", "value": 30 },
            { "kind": "sub", "label": "Outflow", "value": 12 },
            { "kind": "total", "label": "End" }
          ]
        }"#;
        let jwf = parse_json_waterfall(json).expect("json waterfall");
        assert_eq!(jwf.steps.len(), 4);
        assert!(render_waterfall_svg(&jwf, None).is_ok());
    }

    #[test]
    fn radar_dsl_json_svg_html_excalidraw() {
        let rd = parse_mermaid_radar(RADAR_FIXTURE, None).expect("radar DSL");
        assert_eq!(rd.axes.len(), 5);
        assert_eq!(rd.series.len(), 2);
        assert_eq!(rd.max_value, Some(10.0));

        let svg = render_radar_svg(&rd, None).expect("radar svg");
        assert_valid_svg_viewbox(&svg);
        assert!(svg.svg.contains("radar-series"));
        assert!(svg.svg.contains("--sc-accent"));
        assert!(svg.svg.contains("--sc-bus-0"));
        assert!(svg.svg.contains("Default Mermaid"));

        let html = render_radar_html(&rd, None).expect("radar html");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · RADAR CHART"));

        let ex = render_radar_excalidraw(&rd, None).expect("radar excalidraw");
        assert_valid_excalidraw(&ex);

        let json = r#"{
          "kind": "radar",
          "axes": ["A", "B", "C", "D"],
          "series": [{ "label": "S1", "values": [80, 60, 90, 70] }]
        }"#;
        let jrd = parse_json_radar(json).expect("json radar");
        assert_eq!(jrd.axes.len(), 4);
        assert!(render_radar_svg(&jrd, None).is_ok());
    }

    #[test]
    fn heatmap_and_unitgrid_dsl_json_svg_html_excalidraw() {
        let hm = parse_mermaid_heatmap(HEATMAP_FIXTURE, None).expect("heatmap DSL");
        assert_eq!(hm.mode, HeatmapMode::Matrix);
        assert_eq!(hm.rows.len(), 2);

        let svg = render_heatmap_svg(&hm, None).expect("heatmap svg");
        assert_valid_svg_viewbox(&svg);
        assert!(svg.svg.contains("heatmap-cell"));
        assert!(svg.svg.contains("#ffffff"));
        assert!(svg.svg.contains("#0f172a"));

        let html = render_heatmap_html(&hm, None).expect("heatmap html");
        assert!(html.contains("ELEGANCHART · HEATMAP"));

        let ex = render_heatmap_excalidraw(&hm, None).expect("heatmap excalidraw");
        assert_valid_excalidraw(&ex);

        let ug = parse_mermaid_unitgrid(UNITGRID_FIXTURE, None).expect("unitgrid DSL");
        assert_eq!(ug.mode, HeatmapMode::UnitGrid);
        let (_, buckets) = allocate_unitgrid_100(&ug);
        assert_eq!(buckets.iter().map(|b| b.cells).sum::<usize>(), 100);

        let ug_svg = render_heatmap_svg(&ug, None).expect("unitgrid svg");
        assert_valid_svg_viewbox(&ug_svg);
        assert!(ug_svg.svg.contains("unit-grid-cells"));

        let focus_opts = RenderOptions {
            preset: Some("editorial-focus".to_string()),
            ..RenderOptions::default()
        };
        let ug_focus = render_heatmap_svg(&ug, Some(&focus_opts)).expect("unitgrid focus svg");
        assert!(ug_focus.svg.contains("var(--sc-accent"));
        assert!(ug_focus.svg.contains("var(--sc-series-1"));

        let hm_dark = render_heatmap_svg(
            &hm,
            Some(&RenderOptions {
                preset: Some("terminal".to_string()),
                ..RenderOptions::default()
            }),
        )
        .expect("heatmap terminal");
        assert!(!hm_dark.svg.contains("fill=\"#ffffff\""));
        assert!(!hm_dark.svg.contains("fill=\"#0f172a\""));

        let ug_html = render_heatmap_html(&ug, None).expect("unitgrid html");
        assert!(ug_html.contains("ELEGANCHART · UNIT GRID"));

        let ug_ex = render_heatmap_excalidraw(&ug, None).expect("unitgrid excalidraw");
        assert_valid_excalidraw(&ug_ex);

        let json_ug = r#"{
          "kind": "unitgrid",
          "title": "Coverage",
          "total": 100,
          "items": [
            { "label": "Pass", "value": 85 },
            { "label": "Skip", "value": 15 }
          ]
        }"#;
        let jug = parse_json_heatmap(json_ug).expect("json unitgrid");
        assert_eq!(jug.mode, HeatmapMode::UnitGrid);
        assert!(render_heatmap_svg(&jug, None).is_ok());
    }

    #[test]
    fn treemap_funnel_and_pyramid_dsl_json_svg_html_excalidraw() {
        let tm = parse_mermaid_treemap(TREEMAP_FIXTURE, None).expect("treemap DSL");
        assert_eq!(tm.variant, TreemapFunnelKind::Treemap);
        assert_eq!(tm.items.len(), 4);

        let tm_svg = render_treemap_funnel_svg(&tm, None).expect("treemap svg");
        assert_valid_svg_viewbox(&tm_svg);
        assert!(tm_svg.svg.contains("treemap-group"));
        assert!(tm_svg.svg.contains("treemap-tile"));

        let tm_html = render_treemap_funnel_html(&tm, None).expect("treemap html");
        assert!(tm_html.contains("ELEGANCHART · TREEMAP"));

        let tm_ex = render_treemap_funnel_excalidraw(&tm, None).expect("treemap excalidraw");
        assert_valid_excalidraw(&tm_ex);

        let fn_diag = parse_mermaid_funnel(FUNNEL_FIXTURE, None).expect("funnel DSL");
        assert_eq!(fn_diag.variant, TreemapFunnelKind::Funnel);
        let fn_svg = render_treemap_funnel_svg(&fn_diag, None).expect("funnel svg");
        assert_valid_svg_viewbox(&fn_svg);
        assert!(fn_svg.svg.contains("funnel-tier"));
        assert!(fn_svg.svg.contains("42.0%"));

        let fn_html = render_treemap_funnel_html(&fn_diag, None).expect("funnel html");
        assert!(fn_html.contains("ELEGANCHART · FUNNEL"));
        assert_valid_excalidraw(&render_treemap_funnel_excalidraw(&fn_diag, None).unwrap());

        let py_diag = parse_mermaid_funnel(PYRAMID_FIXTURE, None).expect("pyramid DSL");
        assert_eq!(py_diag.variant, TreemapFunnelKind::Pyramid);
        let py_svg = render_treemap_funnel_svg(&py_diag, None).expect("pyramid svg");
        assert_valid_svg_viewbox(&py_svg);
        let py_html = render_treemap_funnel_html(&py_diag, None).expect("pyramid html");
        assert!(py_html.contains("ELEGANCHART · PYRAMID"));

        let json_fn = r#"{
          "kind": "funnel",
          "title": "CLI Adoption Funnel",
          "stages": [
            { "label": "Visited Docs", "value": 10000 },
            { "label": "Opened Workbench", "value": 4200 },
            { "label": "Rendered SVG", "value": 2850 },
            { "label": "Exported", "value": 1400 }
          ]
        }"#;
        let jfn = parse_json_treemap_funnel(json_fn).expect("json funnel");
        assert_eq!(jfn.variant, TreemapFunnelKind::Funnel);
        let jfn_svg = render_treemap_funnel_svg(&jfn, None).expect("json funnel svg");
        assert!(jfn_svg.svg.contains(">100.0%</text>"));
        assert!(jfn_svg.svg.contains(">42.0%</text>"));
        assert!(jfn_svg.svg.contains(">28.5%</text>"));
        assert!(jfn_svg.svg.contains(">14.0%</text>"));

        let focus_opts = RenderOptions {
            preset: Some("editorial-focus".to_string()),
            ..RenderOptions::default()
        };
        let tm_focus = render_treemap_funnel_svg(&tm, Some(&focus_opts)).expect("treemap focus");
        assert!(tm_focus.svg.contains("var(--sc-accent)") && tm_focus.svg.contains("var(--sc-series-1)"));
        let fn_focus = render_treemap_funnel_svg(&jfn, Some(&focus_opts)).expect("funnel focus");
        assert!(fn_focus.svg.contains("var(--sc-accent)") && fn_focus.svg.contains("var(--sc-series-1)"));
    }
}
