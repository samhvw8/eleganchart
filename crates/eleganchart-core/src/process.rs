use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt::Write;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, rects_overlap, round4, text_width, wrap_text, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{EditorialPhaseColor, EditorialTone, PaletteEntry, Point, Rect};
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc, HexPalette, HexTone};
use crate::frontends::MermaidParseOptions;
use crate::parse_util::{
    non_empty, slugify, slugify_ident, split_quoted_delims, strip_inline_comment, strip_quotes,
};
use crate::profiles::{resolve_render_options, LayoutDensity, RenderOptions};
use crate::svg_util::{
    next_svg_seq, write_dot_grid_pattern, write_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT,
};

const PHASE_ORDER: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Yellow,
    EditorialPhaseColor::Pink,
];

fn phase_by_index(idx: usize) -> EditorialPhaseColor {
    PHASE_ORDER[idx % PHASE_ORDER.len()]
}

fn density_scale(density: LayoutDensity) -> f64 {
    match density {
        LayoutDensity::Compact => 0.86,
        LayoutDensity::Balanced => 1.0,
        LayoutDensity::Spacious => 1.18,
    }
}

fn unique_id(base: &str, used: &mut BTreeSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{base}_{n}");
        if used.insert(cand.clone()) {
            return cand;
        }
        n += 1;
    }
}

struct ParsedHeader<'a> {
    header_idx: usize,
    _header_line: &'a str,
    title: Option<String>,
    subtitle: Option<String>,
}

fn scan_header<'a>(lines: &[&'a str], expected: &[&str], label: &str) -> Result<ParsedHeader<'a>, String> {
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
        return Err(format!(
            "{label} input is empty (expected `{}`).",
            expected.join("` or `")
        ));
    };

    let header_line = lines[h_idx].trim();
    let kw = header_line.split_whitespace().next().unwrap_or("");
    if !expected.iter().any(|e| kw.eq_ignore_ascii_case(e)) {
        return Err(format!(
            "Line {}: expected `{}` header, got \"{header_line}\".",
            h_idx + 1,
            expected.join("` or `")
        ));
    }

    Ok(ParsedHeader {
        header_idx: h_idx,
        _header_line: header_line,
        title,
        subtitle,
    })
}

fn strip_statement_keyword<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let trimmed = line.trim();
    if trimmed.len() < kw.len() {
        return None;
    }
    let (head, tail) = trimmed.split_at(kw.len());
    if !head.eq_ignore_ascii_case(kw) {
        return None;
    }
    if tail.is_empty() {
        return Some("");
    }
    if tail.starts_with(':') || tail.chars().next().is_some_and(char::is_whitespace) {
        Some(tail.trim_start_matches(':').trim())
    } else {
        None
    }
}

fn parse_title_or_subtitle_line(
    line: &str,
    title: &mut Option<String>,
    subtitle: &mut Option<String>,
) -> bool {
    if let Some(rest) = strip_statement_keyword(line, "title") {
        let val = strip_quotes(rest);
        if !val.is_empty() {
            *title = Some(val);
        }
        return true;
    }
    if let Some(rest) = strip_statement_keyword(line, "subtitle") {
        let val = strip_quotes(rest);
        if !val.is_empty() {
            *subtitle = Some(val);
        }
        return true;
    }
    false
}

/// Extract `[key:val]` / `[flag]` segments outside quotes, returning `(clean_text, attrs)`.
fn extract_bracket_attrs(raw: &str) -> (String, Vec<(String, Option<String>)>) {
    let mut clean = String::with_capacity(raw.len());
    let mut attrs = Vec::new();
    let mut quote: Option<char> = None;
    let chars: Vec<(usize, char)> = raw.char_indices().collect();
    let mut i = 0usize;

    while i < chars.len() {
        let (byte_pos, ch) = chars[i];
        if let Some(q) = quote {
            clean.push(ch);
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            clean.push(ch);
            i += 1;
            continue;
        }
        if ch == '[' {
            // Find matching `]` outside quotes
            let mut j = i + 1;
            let mut inner_q: Option<char> = None;
            let mut close_byte: Option<usize> = None;
            while j < chars.len() {
                let (bp, c2) = chars[j];
                if let Some(q) = inner_q {
                    if c2 == q {
                        inner_q = None;
                    }
                } else if c2 == '"' || c2 == '\'' {
                    inner_q = Some(c2);
                } else if c2 == ']' {
                    close_byte = Some(bp);
                    break;
                }
                j += 1;
            }
            if let Some(end_b) = close_byte {
                let inner = raw[byte_pos + 1..end_b].trim();
                if !inner.is_empty() {
                    if let Some(colon) = inner.find(':') {
                        let k = inner[..colon].trim().to_ascii_lowercase();
                        let v = strip_quotes(inner[colon + 1..].trim());
                        attrs.push((k, if v.is_empty() { None } else { Some(v) }));
                    } else if let Some(eq) = inner.find('=') {
                        let k = inner[..eq].trim().to_ascii_lowercase();
                        let v = strip_quotes(inner[eq + 1..].trim());
                        attrs.push((k, if v.is_empty() { None } else { Some(v) }));
                    } else {
                        attrs.push((inner.to_ascii_lowercase(), None));
                    }
                }
                i = j + 1;
                continue;
            }
        }
        clean.push(ch);
        i += 1;
    }

    (clean.split_whitespace().collect::<Vec<_>>().join(" "), attrs)
}

/// Split leading `id` (unquoted identifier) and quoted `"Title"`, or fallback to whole string as title.
fn parse_id_and_label(raw: &str) -> (Option<String>, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, String::new());
    }
    if (trimmed.starts_with('"') && trimmed.ends_with('"'))
        || (trimmed.starts_with('\'') && trimmed.ends_with('\''))
    {
        return (None, strip_quotes(trimmed));
    }
    if let Some(q_idx) = trimmed.find(['"', '\'']) {
        let prefix = trimmed[..q_idx].trim();
        let label = strip_quotes(&trimmed[q_idx..]);
        if !prefix.is_empty()
            && !prefix.contains(char::is_whitespace)
            && !label.is_empty()
        {
            return (Some(prefix.to_string()), label);
        }
    }
    // Check `id: Label`? Only if prefix is single token and rest is label
    (None, strip_quotes(trimmed))
}

fn write_svg_header_text(
    out: &mut String,
    title: Option<&str>,
    subtitle: Option<&str>,
    pad_x: f64,
) -> f64 {
    let mut y = 20.0;
    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"17\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.015em\">{}</text>",
            fmt_num(pad_x),
            fmt_num(y + 12.0),
            esc_xml(t)
        );
        y += 24.0;
    }
    if let Some(s) = subtitle.filter(|s| !s.trim().is_empty()) {
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(pad_x),
            fmt_num(y + 10.0),
            esc_xml(s)
        );
        y += 18.0;
    }
    if title.is_some() || subtitle.is_some() {
        y + 12.0
    } else {
        20.0
    }
}

fn header_band_height(title: Option<&str>, subtitle: Option<&str>) -> f64 {
    let mut h = 20.0;
    if title.is_some_and(|s| !s.trim().is_empty()) {
        h += 24.0;
    }
    if subtitle.is_some_and(|s| !s.trim().is_empty()) {
        h += 18.0;
    }
    if title.is_some() || subtitle.is_some() {
        h + 12.0
    } else {
        20.0
    }
}

fn resolve_svg_palette(
    tone: Option<EditorialTone>,
    phase: Option<EditorialPhaseColor>,
) -> PaletteEntry {
    match tone {
        Some(EditorialTone::Focal) => tone_palette(EditorialTone::Focal),
        Some(EditorialTone::Warn) => tone_palette(EditorialTone::Warn),
        Some(EditorialTone::Link) => tone_palette(EditorialTone::Link),
        Some(EditorialTone::Closed) => tone_palette(EditorialTone::Closed),
        Some(EditorialTone::Muted) => tone_palette(EditorialTone::Muted),
        _ => phase
            .map(phase_palette)
            .unwrap_or_else(|| tone_palette(EditorialTone::Default)),
    }
}

fn draw_excalidraw_header(
    doc: &mut ExcalidrawDoc,
    prefix: &str,
    title: Option<&str>,
    subtitle: Option<&str>,
    svg_w: f64,
    pal: &HexPalette,
) {
    let mut y = 18.0;
    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        doc.text(
            format!("{prefix}-title"),
            24.0,
            y,
            (svg_w - 48.0).max(120.0),
            24.0,
            t,
            16.5,
            2,
            "left",
            "top",
            &pal.ink,
            None,
        );
        y += 24.0;
    }
    if let Some(s) = subtitle.filter(|s| !s.trim().is_empty()) {
        doc.text(
            format!("{prefix}-subtitle"),
            24.0,
            y,
            (svg_w - 48.0).max(120.0),
            18.0,
            s,
            11.5,
            2,
            "left",
            "top",
            &pal.muted,
            None,
        );
    }
}

fn finish_excalidraw_paper(doc: &mut ExcalidrawDoc, prefix: &str, w: f64, h: f64, pal: &HexPalette) {
    doc.rect(
        format!("{prefix}-paper"),
        0.0,
        0.0,
        w,
        h,
        &pal.paper_border,
        &pal.paper,
    )
    .stroke_width(1.0);
}

// ============================================================================
// 1. Fishbone (Ishikawa) Diagram
// ============================================================================

fn default_fishbone_kind() -> String {
    "fishbone".to_string()
}

/// A single root-cause entry inside a fishbone category, with optional sub-causes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FishboneCause {
    pub label: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subcauses: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A category rib branching off the central fishbone spine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FishboneCategory {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<EditorialPhaseColor>,
    #[serde(default)]
    pub causes: Vec<FishboneCause>,
}

/// Ishikawa / fishbone cause-and-effect diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FishboneDiagram {
    #[serde(default = "default_fishbone_kind")]
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub effect: String,
    pub categories: Vec<FishboneCategory>,
}

fn parse_fishbone_cause_item(raw: &str) -> Option<FishboneCause> {
    let trimmed = raw
        .trim()
        .trim_start_matches("- ")
        .trim_start_matches("* ")
        .trim();
    if trimmed.is_empty() {
        return None;
    }
    let (clean, attrs) = extract_bracket_attrs(trimmed);
    let mut note = None;
    for (k, v) in attrs {
        if k == "note" {
            note = v;
        }
    }
    // Support `Cause > Subcause1, Subcause2`
    if let Some(gt) = clean.find(" > ") {
        let main = strip_quotes(&clean[..gt]);
        let subs: Vec<String> = split_quoted_delims(&clean[gt + 3..], &[',', ';'])
            .into_iter()
            .map(|s| strip_quotes(&s))
            .filter(|s| !s.is_empty())
            .collect();
        if main.is_empty() {
            return None;
        }
        return Some(FishboneCause {
            label: main,
            subcauses: subs,
            note,
        });
    }
    let label = strip_quotes(&clean);
    if label.is_empty() {
        None
    } else {
        Some(FishboneCause {
            label,
            subcauses: Vec::new(),
            note,
        })
    }
}

/// Parse a `fishbone` or `ishikawa` DSL block into a [`FishboneDiagram`].
pub fn parse_mermaid_fishbone(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<FishboneDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = scan_header(&lines, &["fishbone", "ishikawa"], "Fishbone")?;

    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut effect: Option<String> = None;
    let mut categories: Vec<FishboneCategory> = Vec::new();
    let mut used_cat_ids = BTreeSet::new();

    let mut in_block = false;
    let mut block_cat_idx: Option<usize> = None;
    let mut block_cause_indent: Option<usize> = None;
    let mut bullet_cat_idx: Option<usize> = None;
    let mut bullet_cause_indent: Option<usize> = None;

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let (code, _) = strip_inline_comment(raw);
        let indent = code.chars().take_while(|c| c.is_whitespace()).count();
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }

        if in_block {
            if trimmed == "}" {
                in_block = false;
                block_cat_idx = None;
                block_cause_indent = None;
                continue;
            }
            let body = if let Some(b) = trimmed.strip_suffix('}') {
                in_block = false;
                b.trim()
            } else {
                trimmed
            };
            if let Some(ci) = block_cat_idx {
                let is_bullet = trimmed.starts_with("- ") || trimmed.starts_with("* ");
                let is_sub_bullet = is_bullet
                    && block_cause_indent.is_some_and(|base| indent > base)
                    && !categories[ci].causes.is_empty();
                if is_sub_bullet {
                    if let Some(sub) = parse_fishbone_cause_item(body) {
                        if let Some(last_cause) = categories[ci].causes.last_mut() {
                            last_cause.subcauses.push(sub.label);
                        }
                    }
                } else {
                    if is_bullet {
                        block_cause_indent = Some(indent);
                    }
                    for part in split_quoted_delims(body, &[',', ';']) {
                        if let Some(cause) = parse_fishbone_cause_item(&part) {
                            categories[ci].causes.push(cause);
                        }
                    }
                }
            }
            if !in_block {
                block_cat_idx = None;
                block_cause_indent = None;
            }
            continue;
        }

        if parse_title_or_subtitle_line(trimmed, &mut title, &mut subtitle) {
            bullet_cat_idx = None;
            bullet_cause_indent = None;
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "effect")
            .or_else(|| strip_statement_keyword(trimmed, "problem"))
        {
            let val = strip_quotes(rest);
            if !val.is_empty() {
                effect = Some(val);
            }
            bullet_cat_idx = None;
            bullet_cause_indent = None;
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "category") {
            let (clean_rest, attrs) = extract_bracket_attrs(rest);
            let mut color = None;
            for (k, v) in attrs {
                if k == "color" || k == "phase" {
                    color = v.as_deref().and_then(EditorialPhaseColor::parse_alias);
                }
            }

            // Check `{ ... }` block on same line or opening `{`
            if let Some(brace_open) = clean_rest.find('{') {
                let name = strip_quotes(&clean_rest[..brace_open]);
                if name.is_empty() {
                    return Err(format!("Line {}: empty category name.", idx + 1));
                }
                let id = unique_id(&slugify_ident(&name, "cat", "c_"), &mut used_cat_ids);
                let mut cat = FishboneCategory {
                    id,
                    label: name,
                    color,
                    causes: Vec::new(),
                };
                let after = clean_rest[brace_open + 1..].trim();
                let (inner, closed) = if let Some(brace_close) = after.rfind('}') {
                    (after[..brace_close].trim(), true)
                } else {
                    (after, false)
                };
                if !inner.is_empty() {
                    for part in split_quoted_delims(inner, &[',', ';']) {
                        if let Some(cause) = parse_fishbone_cause_item(&part) {
                            cat.causes.push(cause);
                        }
                    }
                }
                let ci = categories.len();
                categories.push(cat);
                if !closed {
                    in_block = true;
                    block_cat_idx = Some(ci);
                    block_cause_indent = None;
                }
                bullet_cat_idx = None;
                bullet_cause_indent = None;
                continue;
            }

            // Check `category "Name": cause1, cause2`
            if let Some(colon) = find_colon_outside_quotes(&clean_rest) {
                let name = strip_quotes(&clean_rest[..colon]);
                let rhs = clean_rest[colon + 1..].trim();
                if name.is_empty() {
                    return Err(format!("Line {}: empty category name.", idx + 1));
                }
                let id = unique_id(&slugify_ident(&name, "cat", "c_"), &mut used_cat_ids);
                let mut causes = Vec::new();
                for part in split_quoted_delims(rhs, &[',', ';']) {
                    if let Some(cause) = parse_fishbone_cause_item(&part) {
                        causes.push(cause);
                    }
                }
                let ci = categories.len();
                categories.push(FishboneCategory {
                    id,
                    label: name,
                    color,
                    causes,
                });
                bullet_cat_idx = Some(ci);
                bullet_cause_indent = None;
                continue;
            }

            // Bare `category "Name"` expecting indented bullets or `{` on next line
            let name = strip_quotes(&clean_rest);
            if name.is_empty() {
                return Err(format!("Line {}: empty category name.", idx + 1));
            }
            let id = unique_id(&slugify_ident(&name, "cat", "c_"), &mut used_cat_ids);
            let ci = categories.len();
            categories.push(FishboneCategory {
                id,
                label: name,
                color,
                causes: Vec::new(),
            });
            bullet_cat_idx = Some(ci);
            bullet_cause_indent = None;
            continue;
        }

        if trimmed == "{" {
            if let Some(ci) = bullet_cat_idx {
                in_block = true;
                block_cat_idx = Some(ci);
                block_cause_indent = None;
                bullet_cat_idx = None;
                bullet_cause_indent = None;
                continue;
            }
        }

        if let Some(ci) = bullet_cat_idx {
            if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
                let is_nested = bullet_cause_indent.is_some_and(|base| indent > base)
                    && !categories[ci].causes.is_empty();
                if let Some(cause) = parse_fishbone_cause_item(trimmed) {
                    if is_nested {
                        if let Some(last) = categories[ci].causes.last_mut() {
                            last.subcauses.push(cause.label);
                            continue;
                        }
                    }
                    bullet_cause_indent = Some(indent);
                    categories[ci].causes.push(cause);
                    continue;
                }
            }
        }

        return Err(format!(
            "Line {}: unrecognized fishbone statement \"{trimmed}\".",
            idx + 1
        ));
    }

    if categories.is_empty() {
        return Err("Fishbone diagram must define at least one category.".to_string());
    }
    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }
    let effect = effect
        .or_else(|| title.clone())
        .unwrap_or_else(|| "Root Cause Effect".to_string());
    let id = slugify(title.as_deref().unwrap_or(&effect), "fishbone");

    Ok(FishboneDiagram {
        kind: default_fishbone_kind(),
        id,
        title,
        subtitle,
        effect,
        categories,
    })
}

fn find_colon_outside_quotes(s: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (i, ch) in s.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == ':' {
            return Some(i);
        }
    }
    None
}

/// Parse a `serde_json::Value` into a [`FishboneDiagram`].
pub fn parse_json_fishbone_value(val: &Value) -> Result<FishboneDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Fishbone JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !matches!(kind, "fishbone" | "ishikawa") {
            return Err(format!("Expected kind=\"fishbone\", got \"{kind}\"."));
        }
    }
    let title = non_empty(obj.get("title").and_then(Value::as_str).map(str::to_string));
    let subtitle = non_empty(obj.get("subtitle").and_then(Value::as_str).map(str::to_string));
    let effect = obj
        .get("effect")
        .or_else(|| obj.get("problem"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| title.clone())
        .ok_or_else(|| "Fishbone JSON must specify \"effect\" (or \"problem\").".to_string())?;

    let raw_cats = obj
        .get("categories")
        .and_then(Value::as_array)
        .ok_or_else(|| "Fishbone JSON must contain a \"categories\" array.".to_string())?;
    if raw_cats.is_empty() {
        return Err("Fishbone JSON \"categories\" must not be empty.".to_string());
    }

    let mut used_ids = BTreeSet::new();
    let mut categories = Vec::with_capacity(raw_cats.len());
    for (ci, item) in raw_cats.iter().enumerate() {
        let cobj = item
            .as_object()
            .ok_or_else(|| format!("Fishbone category[{ci}] must be an object."))?;
        let label = cobj
            .get("label")
            .or_else(|| cobj.get("name"))
            .or_else(|| cobj.get("title"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Fishbone category[{ci}] is missing a label."))?
            .to_string();
        let raw_id = cobj
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| slugify_ident(&label, "cat", "c_"));
        let id = unique_id(&raw_id, &mut used_ids);
        let color = cobj
            .get("color")
            .and_then(Value::as_str)
            .and_then(EditorialPhaseColor::parse_alias);

        let mut causes = Vec::new();
        if let Some(arr) = cobj.get("causes").and_then(Value::as_array) {
            for (ki, cv) in arr.iter().enumerate() {
                if let Some(s) = cv.as_str() {
                    if let Some(c) = parse_fishbone_cause_item(s) {
                        causes.push(c);
                    }
                } else if let Some(co) = cv.as_object() {
                    let clabel = co
                        .get("label")
                        .or_else(|| co.get("name"))
                        .or_else(|| co.get("text"))
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| {
                            format!("Fishbone category[{ci}].causes[{ki}] is missing label.")
                        })?
                        .to_string();
                    let subcauses = co
                        .get("subcauses")
                        .and_then(Value::as_array)
                        .map(|sa| {
                            sa.iter()
                                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                                .filter(|s| !s.is_empty())
                                .collect()
                        })
                        .unwrap_or_default();
                    let note = non_empty(co.get("note").and_then(Value::as_str).map(str::to_string));
                    causes.push(FishboneCause {
                        label: clabel,
                        subcauses,
                        note,
                    });
                } else {
                    return Err(format!(
                        "Fishbone category[{ci}].causes[{ki}] must be a string or object."
                    ));
                }
            }
        }
        categories.push(FishboneCategory {
            id,
            label,
            color,
            causes,
        });
    }

    let id = non_empty(obj.get("id").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| slugify(title.as_deref().unwrap_or(&effect), "fishbone"));

    Ok(FishboneDiagram {
        kind: default_fishbone_kind(),
        id,
        title,
        subtitle,
        effect,
        categories,
    })
}

/// Parse a JSON string into a [`FishboneDiagram`].
pub fn parse_json_fishbone(input: &str) -> Result<FishboneDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid fishbone JSON input: {e}"))?;
    parse_json_fishbone_value(&val)
}

#[derive(Debug, Clone)]
struct PlacedFishboneCause {
    label_lines: Vec<String>,
    sub_lines: Vec<String>,
    twig_y: f64,
    twig_x1: f64,
    twig_x2: f64,
    box_rect: Rect,
}

#[derive(Debug, Clone)]
struct PlacedFishboneCategory {
    cat_idx: usize,
    _is_top: bool,
    color: EditorialPhaseColor,
    header_lines: Vec<String>,
    header_rect: Rect,
    attach_x: f64,
    attach_y: f64,
    tip_x: f64,
    tip_y: f64,
    causes: Vec<PlacedFishboneCause>,
}

struct FishboneLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    spine_start_x: f64,
    spine_end_x: f64,
    spine_y: f64,
    head_rect: Rect,
    head_lines: Vec<String>,
    categories: Vec<PlacedFishboneCategory>,
}

struct RelCause {
    label_lines: Vec<String>,
    sub_lines: Vec<String>,
    dy_from_spine: f64,
    rel_twig_x1: f64,
    rel_twig_x2: f64,
    rel_box: Rect,
}

struct RelRib {
    cat_idx: usize,
    is_top: bool,
    color: EditorialPhaseColor,
    header_lines: Vec<String>,
    rel_header: Rect,
    rel_tip_x: f64,
    dy_tip: f64,
    causes: Vec<RelCause>,
    min_rel_x: f64,
    max_rel_x: f64,
}

fn layout_fishbone(diagram: &FishboneDiagram, density: LayoutDensity) -> FishboneLayout {
    let scale = density_scale(density);
    let cot55 = (55.0_f64 * PI / 180.0).cos() / (55.0_f64 * PI / 180.0).sin(); // ~0.7002
    let twig_len = round4(18.0 * scale);
    let cause_gap = round4(10.0 * scale);
    let slot_gap = round4(26.0 * scale);
    let header_top = header_band_height(diagram.title.as_deref(), diagram.subtitle.as_deref());

    let mut rel_ribs = Vec::with_capacity(diagram.categories.len());
    for (ci, cat) in diagram.categories.iter().enumerate() {
        let is_top = ci % 2 == 0;
        let color = cat.color.unwrap_or_else(|| phase_by_index(ci));
        let header_lines = wrap_text(&cat.label, 20, 2);
        let hw = header_lines
            .iter()
            .map(|l| text_width(l, 12.0, false, 0.0))
            .fold(64.0_f64, f64::max);
        let header_w = ceil4(hw + 24.0).max(96.0);
        let header_h = ceil4((header_lines.len() as f64) * 15.0 + 12.0);

        let mut causes_meta: Vec<(Vec<String>, Vec<String>, f64, f64)> = Vec::new();
        for c in &cat.causes {
            let llines = wrap_text(&c.label, 24, 2);
            let mut slines = Vec::new();
            for s in &c.subcauses {
                for wl in wrap_text(&format!("• {s}"), 26, 2) {
                    slines.push(wl);
                }
            }
            let lw = llines
                .iter()
                .map(|l| text_width(l, 11.0, false, 0.0))
                .fold(0.0_f64, f64::max);
            let sw = slines
                .iter()
                .map(|l| text_width(l, 9.5, false, 0.0))
                .fold(0.0_f64, f64::max);
            let bw = ceil4(lw.max(sw) + 18.0).max(68.0);
            let bh = ceil4(
                (llines.len() as f64) * 14.0
                    + (slines.len() as f64) * 12.0
                    + if slines.is_empty() { 10.0 } else { 14.0 },
            );
            causes_meta.push((llines, slines, bw, bh));
        }

        let mut rel_causes = Vec::with_capacity(causes_meta.len());
        let mut cursor_dy = round4(28.0 * scale);
        for (llines, slines, bw, bh) in causes_meta {
            let cy_dist = cursor_dy + bh * 0.5;
            let rib_x = -cy_dist * cot55;
            let twig_x1 = round4(rib_x);
            let twig_x2 = round4(rib_x - twig_len);
            let bx = round4(twig_x2 - bw - 4.0);
            let rel_box = Rect {
                x: bx,
                y: round4(cy_dist - bh * 0.5),
                w: bw,
                h: bh,
            };
            rel_causes.push(RelCause {
                label_lines: llines,
                sub_lines: slines,
                dy_from_spine: cy_dist,
                rel_twig_x1: twig_x1,
                rel_twig_x2: twig_x2,
                rel_box,
            });
            cursor_dy += bh + cause_gap;
        }

        let dy_tip = (cursor_dy + round4(14.0 * scale)).max(round4(88.0 * scale));
        let rel_tip_x = round4(-dy_tip * cot55);
        let rel_header = Rect {
            x: round4(rel_tip_x - header_w * 0.5),
            y: dy_tip,
            w: header_w,
            h: header_h,
        };

        let mut min_rel_x = rel_tip_x.min(rel_header.x).min(0.0);
        let mut max_rel_x = rel_header.x + rel_header.w;
        if max_rel_x < 0.0 {
            max_rel_x = 0.0;
        }
        for rc in &rel_causes {
            min_rel_x = min_rel_x.min(rc.rel_box.x);
            max_rel_x = max_rel_x.max(rc.rel_box.x + rc.rel_box.w);
        }

        rel_ribs.push(RelRib {
            cat_idx: ci,
            is_top,
            color,
            header_lines,
            rel_header,
            rel_tip_x,
            dy_tip,
            causes: rel_causes,
            min_rel_x,
            max_rel_x,
        });
    }

    let max_top_reach = rel_ribs
        .iter()
        .filter(|r| r.is_top)
        .map(|r| r.dy_tip + r.rel_header.h + 10.0)
        .fold(96.0_f64, f64::max);
    let max_bot_reach = rel_ribs
        .iter()
        .filter(|r| !r.is_top)
        .map(|r| r.dy_tip + r.rel_header.h + 10.0)
        .fold(96.0_f64, f64::max);

    let spine_y = round4(header_top + max_top_reach + 14.0);
    let svg_h = ceil4(spine_y + max_bot_reach + 28.0).max(280.0);

    // Place top & bottom ribs left-to-right with zero overlap
    let left_margin = 28.0;
    let mut top_cursor_x = left_margin;
    let mut bot_cursor_x = left_margin + round4(34.0 * scale);
    let mut placed_cats = Vec::with_capacity(rel_ribs.len());
    let mut min_attach_x = f64::MAX;
    let mut max_attach_x = 0.0_f64;
    let mut max_content_x = left_margin;

    for rib in rel_ribs {
        let attach_x = if rib.is_top {
            let ax = round4(top_cursor_x - rib.min_rel_x);
            top_cursor_x = ax + rib.max_rel_x + slot_gap;
            ax
        } else {
            let ax = round4(bot_cursor_x - rib.min_rel_x);
            bot_cursor_x = ax + rib.max_rel_x + slot_gap;
            ax
        };

        min_attach_x = min_attach_x.min(attach_x);
        max_attach_x = max_attach_x.max(attach_x);
        max_content_x = max_content_x.max(attach_x + rib.max_rel_x);

        let tip_x = round4(attach_x + rib.rel_tip_x);
        let tip_y = if rib.is_top {
            round4(spine_y - rib.dy_tip)
        } else {
            round4(spine_y + rib.dy_tip)
        };
        let header_rect = Rect {
            x: round4(attach_x + rib.rel_header.x),
            y: if rib.is_top {
                round4(tip_y - rib.rel_header.h - 6.0)
            } else {
                round4(tip_y + 6.0)
            },
            w: rib.rel_header.w,
            h: rib.rel_header.h,
        };

        let causes = rib
            .causes
            .into_iter()
            .map(|c| {
                let cy = if rib.is_top {
                    round4(spine_y - c.dy_from_spine)
                } else {
                    round4(spine_y + c.dy_from_spine)
                };
                PlacedFishboneCause {
                    label_lines: c.label_lines,
                    sub_lines: c.sub_lines,
                    twig_y: cy,
                    twig_x1: round4(attach_x + c.rel_twig_x1),
                    twig_x2: round4(attach_x + c.rel_twig_x2),
                    box_rect: Rect {
                        x: round4(attach_x + c.rel_box.x),
                        y: round4(cy - c.rel_box.h * 0.5),
                        w: c.rel_box.w,
                        h: c.rel_box.h,
                    },
                }
            })
            .collect();

        placed_cats.push(PlacedFishboneCategory {
            cat_idx: rib.cat_idx,
            _is_top: rib.is_top,
            color: rib.color,
            header_lines: rib.header_lines,
            header_rect,
            attach_x,
            attach_y: spine_y,
            tip_x,
            tip_y,
            causes,
        });
    }

    let head_lines = wrap_text(&diagram.effect, 20, 3);
    let head_text_w = head_lines
        .iter()
        .map(|l| text_width(l, 13.0, false, 0.0))
        .fold(88.0_f64, f64::max);
    let head_w = ceil4(head_text_w + 30.0).max(136.0);
    let head_h = ceil4((head_lines.len() as f64) * 18.0 + 26.0).max(64.0);
    let spine_end_x = round4(max_content_x.max(max_attach_x) + round4(38.0 * scale));
    let spine_start_x = round4((min_attach_x - 42.0).max(left_margin));
    let head_rect = Rect {
        x: spine_end_x,
        y: round4(spine_y - head_h * 0.5),
        w: head_w,
        h: head_h,
    };
    let svg_w = ceil4(head_rect.x + head_rect.w + 28.0).max(520.0);

    FishboneLayout {
        svg_w,
        svg_h,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        spine_start_x,
        spine_end_x,
        spine_y,
        head_rect,
        head_lines,
        categories: placed_cats,
    }
}

fn render_fishbone_svg_inner(
    diagram: &FishboneDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, FishboneLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_fishbone(diagram, resolved.density);

    let seq = next_svg_seq();
    let root_id = format!("fishbone-{}-{seq}", slugify(&diagram.id, "fishbone"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let arrow_id = format!("{root_id}-spine-arrow");
    let prefix = format!("{root_id}-");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());

    let mut out = String::with_capacity(4096 + layout.categories.len() * 640);
    write_svg_preamble(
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
            title: layout.title.as_deref().unwrap_or(&diagram.effect),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Ishikawa fishbone root-cause analysis diagram."),
            css: &base_css,
        },
    );
    write_dot_grid_pattern(&mut out, &prefix, "0.4");
    let _ = writeln!(
        out,
        "  <marker id=\"{arrow_id}\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"8\" markerHeight=\"8\" orient=\"auto-start-reverse\"><path d=\"M 0 1 L 10 5 L 0 9 z\" fill=\"var(--sc-tone-focal-stroke)\"/></marker>"
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');
    let _ = writeln!(
        out,
        "<rect class=\"svg-grid\" width=\"100%\" height=\"100%\" fill=\"url(#{prefix}grid)\"/>"
    );

    write_svg_header_text(
        &mut out,
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        24.0,
    );

    // Central horizontal spine arrow
    let _ = writeln!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-focal-stroke)\" stroke-width=\"3.2\" stroke-linecap=\"round\" marker-end=\"url(#{arrow_id})\"/>",
        fmt_num(layout.spine_start_x),
        fmt_num(layout.spine_y),
        fmt_num(layout.spine_end_x - 2.0),
        fmt_num(layout.spine_y),
    );

    // Category ribs and cause twigs
    for cat in &layout.categories {
        let pal = phase_palette(cat.color);
        let _ = writeln!(out, "<g class=\"fishbone-category\" data-cat=\"{}\">", cat.cat_idx);
        let _ = writeln!(
            out,
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"2.2\" stroke-linecap=\"round\"/>",
            fmt_num(cat.tip_x),
            fmt_num(cat.tip_y),
            fmt_num(cat.attach_x),
            fmt_num(cat.attach_y),
            pal.stroke
        );
        let _ = writeln!(
            out,
            "  <circle cx=\"{}\" cy=\"{}\" r=\"3.5\" fill=\"{}\"/>",
            fmt_num(cat.attach_x),
            fmt_num(cat.attach_y),
            pal.stroke
        );

        // Category header pill
        let hr = cat.header_rect;
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"/>",
            fmt_num(hr.x),
            fmt_num(hr.y),
            fmt_num(hr.w),
            fmt_num(hr.h),
            pal.fill,
            pal.stroke
        );
        let h_start_y = hr.y + hr.h * 0.5 - ((cat.header_lines.len() as f64 - 1.0) * 14.0) * 0.5;
        for (li, line) in cat.header_lines.iter().enumerate() {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"12\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(hr.x + hr.w * 0.5),
                fmt_num(h_start_y + (li as f64) * 14.0),
                pal.text,
                esc_xml(line)
            );
        }

        for cause in &cat.causes {
            let _ = writeln!(
                out,
                "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.3\" stroke-linecap=\"round\"/>",
                fmt_num(cause.twig_x1),
                fmt_num(cause.twig_y),
                fmt_num(cause.twig_x2),
                fmt_num(cause.twig_y),
                pal.stroke
            );
            let _ = writeln!(
                out,
                "  <circle cx=\"{}\" cy=\"{}\" r=\"2.3\" fill=\"{}\"/>",
                fmt_num(cause.twig_x1),
                fmt_num(cause.twig_y),
                pal.stroke
            );
            let br = cause.box_rect;
            let _ = writeln!(
                out,
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(br.x),
                fmt_num(br.y),
                fmt_num(br.w),
                fmt_num(br.h)
            );
            let mut ty = br.y + 11.0;
            for line in &cause.label_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"end\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(br.x + br.w - 8.0),
                    fmt_num(ty),
                    esc_xml(line)
                );
                ty += 14.0;
            }
            for sline in &cause.sub_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-family=\"{FONT_SANS}\" text-anchor=\"end\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(br.x + br.w - 8.0),
                    fmt_num(ty),
                    esc_xml(sline)
                );
                ty += 12.0;
            }
        }
        out.push_str("</g>\n");
    }

    // Focal effect head box
    let fp = tone_palette(EditorialTone::Focal);
    let hr = layout.head_rect;
    out.push_str("<g class=\"fishbone-effect\">\n");
    let _ = writeln!(
        out,
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"9\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/>",
        fmt_num(hr.x),
        fmt_num(hr.y),
        fmt_num(hr.w),
        fmt_num(hr.h),
        fp.fill,
        fp.stroke
    );
    let _ = writeln!(
        out,
        "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9\" font-weight=\"700\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.08em\" text-anchor=\"middle\">EFFECT</text>",
        fmt_num(hr.x + hr.w * 0.5),
        fmt_num(hr.y + 15.0),
        fp.sub_text
    );
    let head_start_y = hr.y
        + 24.0
        + (hr.h - 24.0) * 0.5
        - ((layout.head_lines.len() as f64 - 1.0) * 17.0) * 0.5;
    for (li, line) in layout.head_lines.iter().enumerate() {
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"13\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(hr.x + hr.w * 0.5),
            fmt_num(head_start_y + (li as f64) * 17.0),
            fp.text,
            esc_xml(line)
        );
    }
    out.push_str("</g>\n");

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

/// Render a [`FishboneDiagram`] as a standalone SVG string wrapped in [`BuiltSvg`].
pub fn render_fishbone_svg(
    diagram: &FishboneDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_fishbone_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

/// Render a [`FishboneDiagram`] as a self-contained editorial HTML report page.
pub fn render_fishbone_html(
    diagram: &FishboneDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, _) = render_fishbone_svg_inner(diagram, options)?;
    let total_causes: usize = diagram.categories.iter().map(|c| c.causes.len()).sum();
    let total_subs: usize = diagram
        .categories
        .iter()
        .flat_map(|c| c.causes.iter())
        .map(|c| c.subcauses.len())
        .sum();
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&diagram.effect);
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "Effect: {} · {} categories · {} causes",
                diagram.effect,
                diagram.categories.len(),
                total_causes
            )
        });

    let metrics = vec![
        html_metric("Categories", diagram.categories.len(), Some("Primary ribs".to_string()), false),
        html_metric("Root Causes", total_causes, Some(format!("{total_subs} sub-causes")), true),
        html_metric("Canvas", format!("{}×{}", fmt_num(built.width), fmt_num(built.height)), None, false),
    ];

    let mut rows = Vec::new();
    for cat in &diagram.categories {
        if cat.causes.is_empty() {
            rows.push(vec![cat.label.clone(), "—".to_string(), "—".to_string()]);
        } else {
            for cause in &cat.causes {
                rows.push(vec![
                    cat.label.clone(),
                    cause.label.clone(),
                    if cause.subcauses.is_empty() {
                        "—".to_string()
                    } else {
                        cause.subcauses.join(", ")
                    },
                ]);
            }
        }
    }

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · ISHIKAWA FISHBONE ANALYSIS",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} categories · {} causes · {}×{}",
                diagram.categories.len(),
                total_causes,
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Cause breakdown",
            table_headers: &["Category", "Cause", "Sub-causes"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

/// Build an Excalidraw v2 document for a [`FishboneDiagram`] with resolved hex colors.
pub fn build_fishbone_excalidraw_doc(
    diagram: &FishboneDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_fishbone(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x4649_5348_424f_4e45, pal.paper.clone());

    finish_excalidraw_paper(&mut doc, "fb", layout.svg_w, layout.svg_h, &pal);
    draw_excalidraw_header(
        &mut doc,
        "fb",
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        layout.svg_w,
        &pal,
    );

    doc.arrow(
        "fb-spine",
        layout.spine_start_x,
        layout.spine_y,
        vec![[0.0, 0.0], [round4(layout.spine_end_x - layout.spine_start_x), 0.0]],
        &pal.tone_focal.stroke,
        2.8,
        "solid",
    )
    .elbowed(false);

    for (ci, cat) in layout.categories.iter().enumerate() {
        let ht = pal.phase(cat.color);
        let gid = format!("fb-cat-grp-{ci}");
        doc.line(
            format!("fb-rib-{ci}"),
            cat.tip_x,
            cat.tip_y,
            cat.attach_x,
            cat.attach_y,
            &ht.stroke,
            2.0,
            "solid",
        )
        .groups(vec![gid.clone()]);

        let hr = cat.header_rect;
        let hid = format!("fb-hdr-{ci}");
        let htid = format!("fb-hdr-txt-{ci}");
        doc.rect(hid.clone(), hr.x, hr.y, hr.w, hr.h, &ht.stroke, &ht.fill)
            .stroke_width(1.4)
            .bind_text(htid.clone())
            .groups(vec![gid.clone()]);
        doc.text(
            htid,
            hr.x + 6.0,
            hr.y + 4.0,
            (hr.w - 12.0).max(20.0),
            (hr.h - 8.0).max(16.0),
            cat.header_lines.join("\n"),
            11.5,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&hid),
        )
        .groups(vec![gid.clone()]);

        for (ki, cause) in cat.causes.iter().enumerate() {
            doc.line(
                format!("fb-twig-{ci}-{ki}"),
                cause.twig_x1,
                cause.twig_y,
                cause.twig_x2,
                cause.twig_y,
                &ht.stroke,
                1.2,
                "solid",
            )
            .groups(vec![gid.clone()]);
            let br = cause.box_rect;
            let cid = format!("fb-cause-{ci}-{ki}");
            let ctid = format!("fb-cause-txt-{ci}-{ki}");
            let mut text_body = cause.label_lines.join("\n");
            if !cause.sub_lines.is_empty() {
                text_body.push('\n');
                text_body.push_str(&cause.sub_lines.join("\n"));
            }
            doc.rect(
                cid.clone(),
                br.x,
                br.y,
                br.w,
                br.h,
                &pal.pill_border,
                &pal.pill_bg,
            )
            .stroke_width(1.0)
            .bind_text(ctid.clone())
            .groups(vec![gid.clone()]);
            doc.text(
                ctid,
                br.x + 6.0,
                br.y + 4.0,
                (br.w - 12.0).max(20.0),
                (br.h - 8.0).max(14.0),
                text_body,
                10.5,
                2,
                "right",
                "middle",
                &pal.ink,
                Some(&cid),
            )
            .groups(vec![gid.clone()]);
        }
    }

    let hr = layout.head_rect;
    doc.rect(
        "fb-effect",
        hr.x,
        hr.y,
        hr.w,
        hr.h,
        &pal.tone_focal.stroke,
        &pal.tone_focal.fill,
    )
    .stroke_width(2.0)
    .bind_text("fb-effect-txt");
    doc.text(
        "fb-effect-txt",
        hr.x + 8.0,
        hr.y + 8.0,
        (hr.w - 16.0).max(40.0),
        (hr.h - 16.0).max(20.0),
        format!("EFFECT\n{}", layout.head_lines.join("\n")),
        12.5,
        2,
        "center",
        "middle",
        &pal.tone_focal.text,
        Some("fb-effect"),
    );

    Ok(doc)
}

/// Serialize a [`FishboneDiagram`] to Excalidraw v2 JSON.
pub fn render_fishbone_excalidraw(
    diagram: &FishboneDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_fishbone_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// 2. Traceability Matrix Diagram
// ============================================================================

fn default_traceability_kind() -> String {
    "traceability".to_string()
}

/// A single requirement, design, test, or code artifact inside a traceability column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceabilityItem {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub gap: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
}

/// A vertical column of artifacts in a traceability matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceabilityColumn {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<EditorialPhaseColor>,
    #[serde(default)]
    pub items: Vec<TraceabilityItem>,
}

/// A directed traceability link between two artifacts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceabilityEdge {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Cross-column requirements/design/test/code traceability diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceabilityDiagram {
    #[serde(default = "default_traceability_kind")]
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub columns: Vec<TraceabilityColumn>,
    #[serde(default)]
    pub edges: Vec<TraceabilityEdge>,
}

fn recompute_traceability_gaps(
    columns: &mut [TraceabilityColumn],
    edges: &[TraceabilityEdge],
    explicit_gaps: &BTreeMap<String, bool>,
) {
    let mut in_deg: BTreeMap<String, usize> = BTreeMap::new();
    let mut out_deg: BTreeMap<String, usize> = BTreeMap::new();
    for e in edges {
        *out_deg.entry(e.from.clone()).or_insert(0) += 1;
        *in_deg.entry(e.to.clone()).or_insert(0) += 1;
    }

    let col_count = columns.len();
    for (ci, col) in columns.iter_mut().enumerate() {
        for item in &mut col.items {
            if let Some(&forced) = explicit_gaps.get(&item.id) {
                item.gap = forced;
                continue;
            }
            let ind = in_deg.get(&item.id).copied().unwrap_or(0);
            let outd = out_deg.get(&item.id).copied().unwrap_or(0);
            item.gap = if col_count <= 1 {
                ind == 0 && outd == 0
            } else if ci == 0 {
                outd == 0
            } else if ci + 1 == col_count {
                ind == 0
            } else {
                ind == 0 || outd == 0
            };
        }
    }
}

fn ensure_traceability_column<'a>(
    columns: &'a mut Vec<TraceabilityColumn>,
    col_map: &mut BTreeMap<String, usize>,
    used_col_ids: &mut BTreeSet<String>,
    label: &str,
    color: Option<EditorialPhaseColor>,
) -> usize {
    let key = label.trim().to_ascii_lowercase();
    if let Some(&idx) = col_map.get(&key) {
        if columns[idx].color.is_none() && color.is_some() {
            columns[idx].color = color;
        }
        return idx;
    }
    let id = unique_id(&slugify_ident(label, "col", "c_"), used_col_ids);
    let idx = columns.len();
    col_map.insert(key, idx);
    columns.push(TraceabilityColumn {
        id,
        label: label.trim().to_string(),
        color,
        items: Vec::new(),
    });
    idx
}

fn parse_traceability_item_spec(
    raw: &str,
    used_item_ids: &mut BTreeSet<String>,
) -> Option<(TraceabilityItem, Option<bool>)> {
    let trimmed = raw
        .trim()
        .trim_start_matches("- ")
        .trim_start_matches("* ")
        .trim();
    if trimmed.is_empty() {
        return None;
    }
    let (clean, attrs) = extract_bracket_attrs(trimmed);
    let mut subtitle = None;
    let mut tone = None;
    let mut forced_gap = None;
    for (k, v) in attrs {
        match k.as_str() {
            "sub" | "subtitle" | "note" => subtitle = v,
            "tone" => tone = v.as_deref().and_then(EditorialTone::parse_alias),
            "gap" => {
                forced_gap = match v.as_deref() {
                    Some("false" | "0" | "no") => Some(false),
                    _ => Some(true),
                };
            }
            _ => {}
        }
    }

    let (maybe_id, label) = parse_id_and_label(&clean);
    if label.is_empty() && maybe_id.is_none() {
        return None;
    }
    let id = match maybe_id {
        Some(explicit) => unique_id(&explicit, used_item_ids),
        None => unique_id(&slugify_ident(&label, "item", "i_"), used_item_ids),
    };
    let final_label = if label.is_empty() { id.clone() } else { label };
    Some((
        TraceabilityItem {
            id,
            label: final_label,
            subtitle,
            gap: forced_gap.unwrap_or(false),
            tone,
        },
        forced_gap,
    ))
}

fn parse_traceability_edge_line(raw: &str) -> Option<(String, Vec<String>, Option<String>)> {
    let arrow = if raw.contains("-->") {
        "-->"
    } else if raw.contains("->") {
        "->"
    } else {
        return None;
    };
    let pos = raw.find(arrow)?;
    let from = strip_quotes(raw[..pos].trim());
    let rest = raw[pos + arrow.len()..].trim();
    if from.is_empty() || rest.is_empty() {
        return None;
    }
    // Support `->|label| target` or `-> target : label`
    let (targets_raw, label) = if let Some(after_pipe) = rest.strip_prefix('|') {
        if let Some(end_pipe) = after_pipe.find('|') {
            let lbl = strip_quotes(after_pipe[..end_pipe].trim());
            (
                after_pipe[end_pipe + 1..].trim(),
                if lbl.is_empty() { None } else { Some(lbl) },
            )
        } else {
            (rest, None)
        }
    } else if let Some(colon) = find_colon_outside_quotes(rest) {
        let lbl = strip_quotes(rest[colon + 1..].trim());
        (
            rest[..colon].trim(),
            if lbl.is_empty() { None } else { Some(lbl) },
        )
    } else {
        (rest, None)
    };

    let targets: Vec<String> = split_quoted_delims(targets_raw, &[','])
        .into_iter()
        .map(|s| strip_quotes(&s))
        .filter(|s| !s.is_empty())
        .collect();
    if targets.is_empty() {
        None
    } else {
        Some((from, targets, label))
    }
}

/// Parse a `traceability` DSL block into a [`TraceabilityDiagram`].
pub fn parse_mermaid_traceability(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<TraceabilityDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = scan_header(&lines, &["traceability"], "Traceability")?;

    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut columns: Vec<TraceabilityColumn> = Vec::new();
    let mut col_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut used_col_ids = BTreeSet::new();
    let mut used_item_ids = BTreeSet::new();
    let mut explicit_gaps: BTreeMap<String, bool> = BTreeMap::new();
    let mut edges: Vec<TraceabilityEdge> = Vec::new();

    let mut active_col: Option<usize> = None;

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let (code, _) = strip_inline_comment(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(ci) = active_col {
            if trimmed == "}" {
                active_col = None;
                continue;
            }
            let body = if let Some(b) = trimmed.strip_suffix('}') {
                active_col = None;
                b.trim()
            } else {
                trimmed
            };
            for part in split_quoted_delims(body, &[',', ';']) {
                if let Some((item, forced)) = parse_traceability_item_spec(&part, &mut used_item_ids) {
                    if let Some(fg) = forced {
                        explicit_gaps.insert(item.id.clone(), fg);
                    }
                    columns[ci].items.push(item);
                }
            }
            continue;
        }

        if parse_title_or_subtitle_line(trimmed, &mut title, &mut subtitle) {
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "column")
            .or_else(|| strip_statement_keyword(trimmed, "col"))
        {
            let (clean, attrs) = extract_bracket_attrs(rest);
            let mut color = None;
            for (k, v) in attrs {
                if k == "color" || k == "phase" {
                    color = v.as_deref().and_then(EditorialPhaseColor::parse_alias);
                }
            }
            if let Some(brace_open) = clean.find('{') {
                let col_label = strip_quotes(&clean[..brace_open]);
                if col_label.is_empty() {
                    return Err(format!("Line {}: empty column label.", idx + 1));
                }
                let ci = ensure_traceability_column(
                    &mut columns,
                    &mut col_map,
                    &mut used_col_ids,
                    &col_label,
                    color,
                );
                let after = clean[brace_open + 1..].trim();
                let (inner, closed) = if let Some(brace_close) = after.rfind('}') {
                    (after[..brace_close].trim(), true)
                } else {
                    (after, false)
                };
                if !inner.is_empty() {
                    for part in split_quoted_delims(inner, &[',', ';']) {
                        if let Some((item, forced)) =
                            parse_traceability_item_spec(&part, &mut used_item_ids)
                        {
                            if let Some(fg) = forced {
                                explicit_gaps.insert(item.id.clone(), fg);
                            }
                            columns[ci].items.push(item);
                        }
                    }
                }
                if !closed {
                    active_col = Some(ci);
                }
            } else {
                let col_label = strip_quotes(&clean);
                if col_label.is_empty() {
                    return Err(format!("Line {}: empty column label.", idx + 1));
                }
                ensure_traceability_column(
                    &mut columns,
                    &mut col_map,
                    &mut used_col_ids,
                    &col_label,
                    color,
                );
            }
            continue;
        }

        if let Some((from, targets, label)) = parse_traceability_edge_line(trimmed) {
            for to in targets {
                edges.push(TraceabilityEdge {
                    from: from.clone(),
                    to,
                    label: label.clone(),
                });
            }
            continue;
        }

        // Direct item line: `REQ-1 [Requirements] "Rate Limit" [gap]`
        if let Some(open_b) = trimmed.find('[') {
            if let Some(close_rel) = trimmed[open_b + 1..].find(']') {
                let id_part = trimmed[..open_b].trim();
                let col_name = strip_quotes(trimmed[open_b + 1..open_b + 1 + close_rel].trim());
                let tail = trimmed[open_b + 1 + close_rel + 1..].trim();
                if !id_part.is_empty()
                    && !id_part.contains(char::is_whitespace)
                    && !col_name.is_empty()
                    && !col_name.contains(':')
                {
                    let ci = ensure_traceability_column(
                        &mut columns,
                        &mut col_map,
                        &mut used_col_ids,
                        &col_name,
                        None,
                    );
                    let combined = if tail.is_empty() {
                        format!("{id_part} \"{id_part}\"")
                    } else {
                        format!("{id_part} {tail}")
                    };
                    if let Some((item, forced)) =
                        parse_traceability_item_spec(&combined, &mut used_item_ids)
                    {
                        if let Some(fg) = forced {
                            explicit_gaps.insert(item.id.clone(), fg);
                        }
                        columns[ci].items.push(item);
                        continue;
                    }
                }
            }
        }

        return Err(format!(
            "Line {}: unrecognized traceability statement \"{trimmed}\".",
            idx + 1
        ));
    }

    if columns.is_empty() {
        return Err("Traceability diagram must define at least one column.".to_string());
    }
    let known_ids: BTreeSet<String> = columns
        .iter()
        .flat_map(|c| c.items.iter().map(|i| i.id.clone()))
        .collect();
    if known_ids.is_empty() {
        return Err("Traceability diagram must define at least one item.".to_string());
    }
    for (ei, e) in edges.iter().enumerate() {
        if !known_ids.contains(&e.from) || !known_ids.contains(&e.to) {
            return Err(format!(
                "Traceability edge[{ei}] ({} -> {}) references an undeclared item.",
                e.from, e.to
            ));
        }
    }

    recompute_traceability_gaps(&mut columns, &edges, &explicit_gaps);

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }
    let id = slugify(title.as_deref().unwrap_or("traceability"), "traceability");

    Ok(TraceabilityDiagram {
        kind: default_traceability_kind(),
        id,
        title,
        subtitle,
        columns,
        edges,
    })
}

/// Parse a `serde_json::Value` into a [`TraceabilityDiagram`].
pub fn parse_json_traceability_value(val: &Value) -> Result<TraceabilityDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Traceability JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if kind != "traceability" {
            return Err(format!("Expected kind=\"traceability\", got \"{kind}\"."));
        }
    }

    let title = non_empty(obj.get("title").and_then(Value::as_str).map(str::to_string));
    let subtitle = non_empty(obj.get("subtitle").and_then(Value::as_str).map(str::to_string));
    let raw_cols = obj
        .get("columns")
        .and_then(Value::as_array)
        .ok_or_else(|| "Traceability JSON must contain a \"columns\" array.".to_string())?;
    if raw_cols.is_empty() {
        return Err("Traceability JSON \"columns\" must not be empty.".to_string());
    }

    let mut used_col_ids = BTreeSet::new();
    let mut used_item_ids = BTreeSet::new();
    let mut explicit_gaps: BTreeMap<String, bool> = BTreeMap::new();
    let mut columns = Vec::with_capacity(raw_cols.len());

    for (ci, col_val) in raw_cols.iter().enumerate() {
        let co = col_val
            .as_object()
            .ok_or_else(|| format!("Traceability column[{ci}] must be an object."))?;
        let label = co
            .get("label")
            .or_else(|| co.get("title"))
            .or_else(|| co.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Traceability column[{ci}] is missing a label."))?
            .to_string();
        let raw_cid = co
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| slugify_ident(&label, "col", "c_"));
        let cid = unique_id(&raw_cid, &mut used_col_ids);
        let color = co
            .get("color")
            .and_then(Value::as_str)
            .and_then(EditorialPhaseColor::parse_alias);

        let raw_items = co
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut items = Vec::with_capacity(raw_items.len());
        for (ii, iv) in raw_items.iter().enumerate() {
            let io = iv
                .as_object()
                .ok_or_else(|| format!("Traceability column[{ci}].items[{ii}] must be an object."))?;
            let ilabel = io
                .get("label")
                .or_else(|| io.get("title"))
                .or_else(|| io.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let iid = io
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let final_label = ilabel
                .or_else(|| iid.clone())
                .ok_or_else(|| {
                    format!("Traceability column[{ci}].items[{ii}] must have id or label.")
                })?;
            let raw_id = iid.unwrap_or_else(|| slugify_ident(&final_label, "item", "i_"));
            let final_id = unique_id(&raw_id, &mut used_item_ids);
            let sub = non_empty(io.get("subtitle").and_then(Value::as_str).map(str::to_string));
            let tone = io
                .get("tone")
                .and_then(Value::as_str)
                .and_then(EditorialTone::parse_alias);
            let explicit_gap = io.get("gap").and_then(Value::as_bool);
            if let Some(fg) = explicit_gap {
                explicit_gaps.insert(final_id.clone(), fg);
            }
            items.push(TraceabilityItem {
                id: final_id,
                label: final_label,
                subtitle: sub,
                gap: explicit_gap.unwrap_or(false),
                tone,
            });
        }
        columns.push(TraceabilityColumn {
            id: cid,
            label,
            color,
            items,
        });
    }

    let known_ids: BTreeSet<String> = columns
        .iter()
        .flat_map(|c| c.items.iter().map(|i| i.id.clone()))
        .collect();
    if known_ids.is_empty() {
        return Err("Traceability JSON must contain at least one item.".to_string());
    }

    let mut edges = Vec::new();
    if let Some(raw_edges) = obj.get("edges").and_then(Value::as_array) {
        for (ei, ev) in raw_edges.iter().enumerate() {
            let eo = ev
                .as_object()
                .ok_or_else(|| format!("Traceability edge[{ei}] must be an object."))?;
            let from = eo
                .get("from")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format!("Traceability edge[{ei}] is missing \"from\"."))?
                .to_string();
            let to = eo
                .get("to")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format!("Traceability edge[{ei}] is missing \"to\"."))?
                .to_string();
            if !known_ids.contains(&from) || !known_ids.contains(&to) {
                return Err(format!(
                    "Traceability edge[{ei}] ({from} -> {to}) references an undeclared item."
                ));
            }
            let label = non_empty(eo.get("label").and_then(Value::as_str).map(str::to_string));
            edges.push(TraceabilityEdge { from, to, label });
        }
    }

    recompute_traceability_gaps(&mut columns, &edges, &explicit_gaps);

    let id = non_empty(obj.get("id").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| slugify(title.as_deref().unwrap_or("traceability"), "traceability"));

    Ok(TraceabilityDiagram {
        kind: default_traceability_kind(),
        id,
        title,
        subtitle,
        columns,
        edges,
    })
}

/// Parse a JSON string into a [`TraceabilityDiagram`].
pub fn parse_json_traceability(input: &str) -> Result<TraceabilityDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid traceability JSON input: {e}"))?;
    parse_json_traceability_value(&val)
}

#[derive(Debug, Clone)]
struct PlacedTraceItem {
    raw: TraceabilityItem,
    col_idx: usize,
    title_lines: Vec<String>,
    sub_lines: Vec<String>,
    rect: Rect,
}

#[derive(Debug, Clone)]
struct PlacedTraceCol {
    label: String,
    color: EditorialPhaseColor,
    header_rect: Rect,
    band_rect: Rect,
    gap_count: usize,
    item_count: usize,
}

#[derive(Debug, Clone)]
struct RoutedTraceEdge {
    from_id: String,
    to_id: String,
    label: Option<String>,
    is_skip: bool,
    pts: Vec<Point>,
    cubic: Option<(Point, Point, Point, Point)>,
    pill_rect: Option<Rect>,
}

struct TraceabilityLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    cols: Vec<PlacedTraceCol>,
    items: Vec<PlacedTraceItem>,
    edges: Vec<RoutedTraceEdge>,
    gap_count: usize,
    footer_y: f64,
}

fn layout_traceability(
    diagram: &TraceabilityDiagram,
    density: LayoutDensity,
) -> TraceabilityLayout {
    let scale = density_scale(density);
    let header_top = header_band_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let col_w = round4(204.0 * scale).max(176.0);
    let col_gap = round4(74.0 * scale).max(58.0);
    let card_pad_x = 12.0;
    let card_gap_y = round4(14.0 * scale);
    let col_hdr_h = 38.0;
    let pad_x = 24.0;

    // Reserve top bypass clearance if any edge skips columns
    let id_to_col: BTreeMap<&str, usize> = diagram
        .columns
        .iter()
        .enumerate()
        .flat_map(|(ci, c)| c.items.iter().map(move |it| (it.id.as_str(), ci)))
        .collect();
    let has_skip = diagram.edges.iter().any(|e| {
        match (id_to_col.get(e.from.as_str()), id_to_col.get(e.to.as_str())) {
            (Some(&a), Some(&b)) => b > a + 1 || a > b,
            _ => false,
        }
    });
    let top_bypass_pad = if has_skip { 28.0 } else { 8.0 };
    let board_top = round4(header_top + top_bypass_pad);

    let mut placed_items = Vec::new();
    let mut item_idx_by_id: BTreeMap<String, usize> = BTreeMap::new();
    let mut max_col_h = 120.0_f64;

    // Precompute card geometries column by column
    let mut col_card_blocks: Vec<Vec<(TraceabilityItem, Vec<String>, Vec<String>, f64)>> =
        Vec::with_capacity(diagram.columns.len());

    for col in &diagram.columns {
        let mut cards = Vec::with_capacity(col.items.len());
        let mut h_acc = col_hdr_h + 16.0;
        for item in &col.items {
            let max_chars = ((col_w - card_pad_x * 2.0 - 24.0) / 6.3).floor().max(14.0) as usize;
            let tlines = wrap_text(&item.label, max_chars, 3);
            let slines = item
                .subtitle
                .as_deref()
                .map(|s| wrap_text(s, max_chars + 2, 2))
                .unwrap_or_default();
            let card_h = ceil4(
                28.0 + (tlines.len() as f64) * 15.0
                    + if slines.is_empty() {
                        0.0
                    } else {
                        (slines.len() as f64) * 13.0 + 4.0
                    }
                    + 10.0,
            )
            .max(64.0);
            h_acc += card_h + card_gap_y;
            cards.push((item.clone(), tlines, slines, card_h));
        }
        max_col_h = max_col_h.max(h_acc + 8.0);
        col_card_blocks.push(cards);
    }

    let mut placed_cols = Vec::with_capacity(diagram.columns.len());
    let mut total_gaps = 0usize;

    for (ci, (col, cards)) in diagram.columns.iter().zip(col_card_blocks).enumerate() {
        let cx = round4(pad_x + (ci as f64) * (col_w + col_gap));
        let col_pad = 10.0;
        let band_rect = Rect {
            x: round4(cx - col_pad),
            y: board_top,
            w: round4(col_w + col_pad * 2.0),
            h: max_col_h,
        };
        let header_rect = Rect {
            x: band_rect.x,
            y: band_rect.y,
            w: band_rect.w,
            h: col_hdr_h,
        };
        let mut cur_y = board_top + col_hdr_h + 14.0;
        let mut col_gaps = 0usize;
        let item_count = cards.len();
        for (item, tlines, slines, card_h) in cards {
            if item.gap {
                col_gaps += 1;
                total_gaps += 1;
            }
            let idx = placed_items.len();
            item_idx_by_id.insert(item.id.clone(), idx);
            placed_items.push(PlacedTraceItem {
                raw: item,
                col_idx: ci,
                title_lines: tlines,
                sub_lines: slines,
                rect: Rect {
                    x: cx,
                    y: round4(cur_y),
                    w: col_w,
                    h: card_h,
                },
            });
            cur_y += card_h + card_gap_y;
        }
        placed_cols.push(PlacedTraceCol {
            label: col.label.clone(),
            color: col.color.unwrap_or_else(|| phase_by_index(ci)),
            header_rect,
            band_rect,
            gap_count: col_gaps,
            item_count,
        });
    }

    let svg_w = ceil4(
        pad_x * 2.0
            + (diagram.columns.len() as f64) * col_w
            + (diagram.columns.len().saturating_sub(1) as f64) * col_gap,
    )
    .max(460.0);
    let bottom_bypass_pad = if has_skip { 32.0 } else { 16.0 };
    let footer_y = round4(board_top + max_col_h + bottom_bypass_pad);
    let svg_h = ceil4(footer_y + 42.0);

    // Distribute anchor slots per node side so multiple connectors spread cleanly
    let mut out_counts: BTreeMap<usize, usize> = BTreeMap::new();
    let mut in_counts: BTreeMap<usize, usize> = BTreeMap::new();
    for e in &diagram.edges {
        if let (Some(&u), Some(&v)) = (item_idx_by_id.get(&e.from), item_idx_by_id.get(&e.to)) {
            *out_counts.entry(u).or_insert(0) += 1;
            *in_counts.entry(v).or_insert(0) += 1;
        }
    }
    let mut out_seen: BTreeMap<usize, usize> = BTreeMap::new();
    let mut in_seen: BTreeMap<usize, usize> = BTreeMap::new();

    let mut routed_edges = Vec::with_capacity(diagram.edges.len());
    let mut skip_lane = 0usize;
    let mut placed_pills: Vec<Rect> = Vec::new();

    for e in &diagram.edges {
        let Some(&u) = item_idx_by_id.get(&e.from) else {
            continue;
        };
        let Some(&v) = item_idx_by_id.get(&e.to) else {
            continue;
        };
        let ur = placed_items[u].rect;
        let vr = placed_items[v].rect;
        let uc = placed_items[u].col_idx;
        let vc = placed_items[v].col_idx;

        let u_tot = out_counts.get(&u).copied().unwrap_or(1).max(1);
        let u_k = out_seen.entry(u).or_insert(0);
        let u_frac = (*u_k as f64 + 1.0) / (u_tot as f64 + 1.0);
        *u_k += 1;

        let v_tot = in_counts.get(&v).copied().unwrap_or(1).max(1);
        let v_k = in_seen.entry(v).or_insert(0);
        let v_frac = (*v_k as f64 + 1.0) / (v_tot as f64 + 1.0);
        *v_k += 1;

        let sy = round4(ur.y + ur.h * u_frac);
        let ey = round4(vr.y + vr.h * v_frac);

        let (pts, cubic, is_skip) = if vc == uc + 1 {
            let sx = round4(ur.x + ur.w);
            let ex = round4(vr.x);
            let dx = (ex - sx).abs() * 0.52;
            let p0 = Point { x: sx, y: sy };
            let c1 = Point { x: round4(sx + dx), y: sy };
            let c2 = Point { x: round4(ex - dx), y: ey };
            let p1 = Point { x: ex, y: ey };
            (vec![p0, c1, c2, p1], Some((p0, c1, c2, p1)), false)
        } else if vc > uc + 1 {
            let lane_y = round4(board_top - 10.0 - (skip_lane as f64) * 10.0).max(header_top + 6.0);
            skip_lane += 1;
            let sx = round4(ur.x + ur.w);
            let ex = round4(vr.x);
            let gx1 = round4(sx + 18.0);
            let gx2 = round4(ex - 18.0);
            (
                vec![
                    Point { x: sx, y: sy },
                    Point { x: gx1, y: lane_y },
                    Point { x: gx2, y: lane_y },
                    Point { x: ex, y: ey },
                ],
                None,
                true,
            )
        } else if vc == uc {
            let gutter_x = round4(ur.x + ur.w + 22.0 + (skip_lane as f64) * 8.0);
            skip_lane += 1;
            let sx = round4(ur.x + ur.w);
            let ex = round4(vr.x + vr.w);
            let p0 = Point { x: sx, y: sy };
            let c1 = Point { x: gutter_x, y: sy };
            let c2 = Point { x: gutter_x, y: ey };
            let p1 = Point { x: ex, y: ey };
            (vec![p0, c1, c2, p1], Some((p0, c1, c2, p1)), true)
        } else {
            let lane_y = round4(board_top + max_col_h + 12.0 + (skip_lane as f64) * 10.0);
            skip_lane += 1;
            let sx = round4(ur.x);
            let ex = round4(vr.x + vr.w);
            (
                vec![
                    Point { x: sx, y: sy },
                    Point { x: round4(sx - 16.0), y: lane_y },
                    Point { x: round4(ex + 16.0), y: lane_y },
                    Point { x: ex, y: ey },
                ],
                None,
                true,
            )
        };

        let pill_rect = e.label.as_deref().filter(|s| !s.is_empty()).map(|lbl| {
            let pw = ceil4(text_width(lbl, 9.5, false, 0.0) + 12.0).max(28.0);
            let ph = 18.0;
            let (mx, my) = if let Some((p0, c1, c2, p1)) = cubic {
                (
                    round4(0.125 * p0.x + 0.375 * c1.x + 0.375 * c2.x + 0.125 * p1.x),
                    round4(0.125 * p0.y + 0.375 * c1.y + 0.375 * c2.y + 0.125 * p1.y),
                )
            } else {
                let mid = &pts[pts.len() / 2];
                (mid.x, mid.y)
            };
            let mut chosen = Rect {
                x: round4(mx - pw * 0.5),
                y: round4(my - ph * 0.5),
                w: pw,
                h: ph,
            };
            for off in [0.0, -16.0, 16.0, -32.0, 32.0] {
                let cand = Rect {
                    x: round4((mx - pw * 0.5).clamp(6.0, svg_w - pw - 6.0)),
                    y: round4((my + off - ph * 0.5).clamp(6.0, svg_h - ph - 6.0)),
                    w: pw,
                    h: ph,
                };
                if placed_items.iter().all(|it| !rects_overlap(cand, it.rect, 2.0))
                    && placed_pills.iter().all(|p| !rects_overlap(cand, *p, 2.0))
                {
                    chosen = cand;
                    break;
                }
            }
            placed_pills.push(chosen);
            chosen
        });

        routed_edges.push(RoutedTraceEdge {
            from_id: e.from.clone(),
            to_id: e.to.clone(),
            label: e.label.clone(),
            is_skip,
            pts,
            cubic,
            pill_rect,
        });
    }

    TraceabilityLayout {
        svg_w,
        svg_h,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        cols: placed_cols,
        items: placed_items,
        edges: routed_edges,
        gap_count: total_gaps,
        footer_y,
    }
}

fn render_traceability_svg_inner(
    diagram: &TraceabilityDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, TraceabilityLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_traceability(diagram, resolved.density);

    let seq = next_svg_seq();
    let root_id = format!("trace-{}-{seq}", slugify(&diagram.id, "traceability"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let arrow_id = format!("{root_id}-arrow");
    let prefix = format!("{root_id}-");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());

    let mut out = String::with_capacity(4096 + (layout.items.len() + layout.edges.len()) * 384);
    write_svg_preamble(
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
            title: layout.title.as_deref().unwrap_or("Traceability Matrix"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Cross-stage requirements traceability and coverage gap view."),
            css: &base_css,
        },
    );
    write_dot_grid_pattern(&mut out, &prefix, "0.4");
    let _ = writeln!(
        out,
        "  <marker id=\"{arrow_id}\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"6.5\" markerHeight=\"6.5\" orient=\"auto-start-reverse\"><path d=\"M 0 1.5 L 10 5 L 0 8.5 z\" fill=\"var(--sc-edge)\"/></marker>"
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');
    let _ = writeln!(
        out,
        "<rect class=\"svg-grid\" width=\"100%\" height=\"100%\" fill=\"url(#{prefix}grid)\"/>"
    );

    write_svg_header_text(
        &mut out,
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        24.0,
    );

    // Column bands
    for (ci, col) in layout.cols.iter().enumerate() {
        let pal = phase_palette(col.color);
        let br = col.band_rect;
        let hr = col.header_rect;
        let _ = writeln!(out, "<g class=\"trace-col\" data-col=\"{ci}\">");
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"var(--sc-zone-fill)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_num(br.x),
            fmt_num(br.y),
            fmt_num(br.w),
            fmt_num(br.h)
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
            fmt_num(hr.x),
            fmt_num(hr.y),
            fmt_num(hr.w),
            fmt_num(hr.h),
            pal.fill,
            pal.stroke
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"12\" font-weight=\"700\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(hr.x + 12.0),
            fmt_num(hr.y + hr.h * 0.5),
            pal.text,
            esc_xml(&col.label)
        );
        let count_txt = if col.gap_count > 0 {
            format!("{} · {} gap", col.item_count, col.gap_count)
        } else {
            format!("{}", col.item_count)
        };
        let cw = ceil4(text_width(&count_txt, 9.5, true, 0.0) + 12.0).max(24.0);
        let pill_fill = if col.gap_count > 0 {
            "var(--sc-badge-fill)"
        } else {
            pal.pill_fill
        };
        let pill_text = if col.gap_count > 0 {
            "var(--sc-badge-text)"
        } else {
            pal.sub_text
        };
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"18\" rx=\"9\" fill=\"{pill_fill}\"/>",
            fmt_num(hr.x + hr.w - cw - 10.0),
            fmt_num(hr.y + hr.h * 0.5 - 9.0),
            fmt_num(cw)
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{pill_text}\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(hr.x + hr.w - cw * 0.5 - 10.0),
            fmt_num(hr.y + hr.h * 0.5),
            esc_xml(&count_txt)
        );
        out.push_str("</g>\n");
    }

    // Connectors between columns sit cleanly in gutters; draw before cards so endpoints touch cleanly
    for edge in &layout.edges {
        let dash = if edge.is_skip {
            " stroke-dasharray=\"5 3\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\"><path class=\"edge-stroke\" d=\"",
            esc_xml(&edge.from_id),
            esc_xml(&edge.to_id)
        );
        if let Some((p0, c1, c2, p1)) = edge.cubic {
            let _ = write!(
                out,
                "M {} {} C {} {}, {} {}, {} {}",
                fmt_num(p0.x),
                fmt_num(p0.y),
                fmt_num(c1.x),
                fmt_num(c1.y),
                fmt_num(c2.x),
                fmt_num(c2.y),
                fmt_num(p1.x),
                fmt_num(p1.y),
            );
        } else {
            let _ = write!(out, "M {} {}", fmt_num(edge.pts[0].x), fmt_num(edge.pts[0].y));
            for p in &edge.pts[1..] {
                let _ = write!(out, " L {} {}", fmt_num(p.x), fmt_num(p.y));
            }
        }
        let _ = writeln!(
            out,
            "\" fill=\"none\" stroke=\"var(--sc-edge)\" stroke-width=\"1.6\"{dash} marker-end=\"url(#{arrow_id})\"/></g>"
        );
    }

    // Artifact cards
    for item in &layout.items {
        let col_color = layout.cols[item.col_idx].color;
        let pal = if item.raw.gap {
            tone_palette(EditorialTone::Focal)
        } else if let Some(t) = item.raw.tone {
            tone_palette(t)
        } else {
            phase_palette(col_color)
        };
        let r = item.rect;
        let stroke_w = if item.raw.gap { "1.8" } else { "1.3" };
        let dash = if item.raw.gap {
            " stroke-dasharray=\"5 3\""
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<g class=\"trace-item\" data-id=\"{}\" data-gap=\"{}\">",
            esc_xml(&item.raw.id),
            item.raw.gap
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{stroke_w}\"{dash}/>",
            fmt_num(r.x),
            fmt_num(r.y),
            fmt_num(r.w),
            fmt_num(r.h),
            pal.fill,
            pal.stroke
        );
        // ID tag
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(r.x + 10.0),
            fmt_num(r.y + 13.0),
            pal.sub_text,
            esc_xml(&item.raw.id)
        );
        // GAP / OK pill
        let (badge_txt, badge_bg, badge_fg, badge_stroke) = if item.raw.gap {
            (
                "GAP",
                "var(--sc-badge-fill)",
                "var(--sc-badge-text)",
                "var(--sc-badge-stroke)",
            )
        } else {
            ("OK", pal.pill_fill, pal.sub_text, pal.tag_stroke)
        };
        let bw = if item.raw.gap { 36.0 } else { 28.0 };
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"15\" rx=\"4\" fill=\"{badge_bg}\" stroke=\"{badge_stroke}\" stroke-width=\"0.8\"/>",
            fmt_num(r.x + r.w - bw - 8.0),
            fmt_num(r.y + 6.0),
            fmt_num(bw)
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{badge_fg}\" font-size=\"8.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{badge_txt}</text>",
            fmt_num(r.x + r.w - bw * 0.5 - 8.0),
            fmt_num(r.y + 13.5)
        );

        let mut ty = r.y + 30.0;
        for line in &item.title_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(r.x + 10.0),
                fmt_num(ty),
                pal.text,
                esc_xml(line)
            );
            ty += 15.0;
        }
        for sline in &item.sub_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(r.x + 10.0),
                fmt_num(ty),
                esc_xml(sline)
            );
            ty += 13.0;
        }
        out.push_str("</g>\n");
    }

    // Edge label pills rendered above cards/connectors
    for edge in &layout.edges {
        if let (Some(pr), Some(lbl)) = (edge.pill_rect, edge.label.as_deref()) {
            let _ = writeln!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(pr.x),
                fmt_num(pr.y),
                fmt_num(pr.w),
                fmt_num(pr.h)
            );
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"9.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(pr.x + pr.w * 0.5),
                fmt_num(pr.y + pr.h * 0.5),
                esc_xml(lbl)
            );
        }
    }

    // Summary footer
    let fy = layout.footer_y;
    let total_items = layout.items.len();
    let total_links = layout.edges.len();
    let gap_label = if layout.gap_count == 0 {
        "0 gaps · Full coverage".to_string()
    } else if layout.gap_count == 1 {
        "1 coverage gap".to_string()
    } else {
        format!("{} coverage gaps", layout.gap_count)
    };
    let gap_tone = if layout.gap_count > 0 {
        tone_palette(EditorialTone::Focal)
    } else {
        tone_palette(EditorialTone::Closed)
    };
    out.push_str("<g class=\"trace-footer\">\n");
    let _ = writeln!(
        out,
        "  <line x1=\"14\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
        fmt_num(fy - 8.0),
        fmt_num(layout.svg_w - 14.0),
        fmt_num(fy - 8.0)
    );
    let _ = writeln!(
        out,
        "  <text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10.5\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{} columns · {total_items} items · {total_links} links</text>",
        fmt_num(fy + 10.0),
        layout.cols.len()
    );
    let gw = ceil4(text_width(&gap_label, 10.0, true, 0.0) + 18.0);
    let _ = writeln!(
        out,
        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"20\" rx=\"10\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
        fmt_num(layout.svg_w - gw - 20.0),
        fmt_num(fy),
        fmt_num(gw),
        gap_tone.fill,
        gap_tone.stroke
    );
    let _ = writeln!(
        out,
        "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
        fmt_num(layout.svg_w - gw * 0.5 - 20.0),
        fmt_num(fy + 10.0),
        gap_tone.text,
        esc_xml(&gap_label)
    );
    out.push_str("</g>\n");

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

/// Render a [`TraceabilityDiagram`] as a standalone SVG wrapped in [`BuiltSvg`].
pub fn render_traceability_svg(
    diagram: &TraceabilityDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_traceability_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

/// Render a [`TraceabilityDiagram`] as a self-contained editorial HTML report page.
pub fn render_traceability_html(
    diagram: &TraceabilityDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, layout) = render_traceability_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Traceability Matrix");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} stages · {} artifacts · {} links · {} gaps",
                diagram.columns.len(),
                layout.items.len(),
                diagram.edges.len(),
                layout.gap_count
            )
        });

    let metrics = vec![
        html_metric("Artifacts", layout.items.len(), Some(format!("Across {} columns", diagram.columns.len())), false),
        html_metric("Trace Links", diagram.edges.len(), None, false),
        html_metric(
            "Coverage Gaps",
            layout.gap_count,
            Some(if layout.gap_count == 0 { "Full coverage" } else { "Unlinked artifacts" }.to_string()),
            layout.gap_count > 0,
        ),
    ];

    let mut rows = Vec::new();
    for col in &diagram.columns {
        for item in &col.items {
            let out_targets: Vec<&str> = diagram
                .edges
                .iter()
                .filter(|e| e.from == item.id)
                .map(|e| e.to.as_str())
                .collect();
            let in_sources: Vec<&str> = diagram
                .edges
                .iter()
                .filter(|e| e.to == item.id)
                .map(|e| e.from.as_str())
                .collect();
            rows.push(vec![
                col.label.clone(),
                item.id.clone(),
                item.label.clone(),
                if in_sources.is_empty() { "—".into() } else { in_sources.join(", ") },
                if out_targets.is_empty() { "—".into() } else { out_targets.join(", ") },
                if item.gap { "GAP".into() } else { "OK".into() },
            ]);
        }
    }

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · TRACEABILITY MATRIX",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} items · {} links · {} gaps",
                layout.items.len(),
                diagram.edges.len(),
                layout.gap_count
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Artifact coverage ledger",
            table_headers: &["Stage", "ID", "Artifact", "Upstream", "Downstream", "Status"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

/// Build an Excalidraw v2 document for a [`TraceabilityDiagram`].
pub fn build_traceability_excalidraw_doc(
    diagram: &TraceabilityDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_traceability(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5452_4143_4530_3031, pal.paper.clone());

    finish_excalidraw_paper(&mut doc, "tr", layout.svg_w, layout.svg_h, &pal);
    draw_excalidraw_header(
        &mut doc,
        "tr",
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        layout.svg_w,
        &pal,
    );

    for (ci, col) in layout.cols.iter().enumerate() {
        let ht = pal.phase(col.color);
        let br = col.band_rect;
        let hr = col.header_rect;
        doc.rect(
            format!("tr-col-band-{ci}"),
            br.x,
            br.y,
            br.w,
            br.h,
            &pal.zone_stroke,
            &pal.zone_fill,
        )
        .stroke_width(1.0);
        let hid = format!("tr-col-hdr-{ci}");
        let htid = format!("tr-col-txt-{ci}");
        doc.rect(hid.clone(), hr.x, hr.y, hr.w, hr.h, &ht.stroke, &ht.fill)
            .stroke_width(1.3)
            .bind_text(htid.clone());
        doc.text(
            htid,
            hr.x + 8.0,
            hr.y + 6.0,
            (hr.w - 16.0).max(20.0),
            (hr.h - 12.0).max(16.0),
            format!("{} ({})", col.label, col.item_count),
            11.5,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&hid),
        );
    }

    for (ei, edge) in layout.edges.iter().enumerate() {
        let p0 = edge.pts[0];
        let rel: Vec<[f64; 2]> = edge
            .pts
            .iter()
            .map(|p| [round4(p.x - p0.x), round4(p.y - p0.y)])
            .collect();
        doc.arrow(
            format!("tr-edge-{ei}"),
            p0.x,
            p0.y,
            rel,
            &pal.edge,
            1.5,
            if edge.is_skip { "dashed" } else { "solid" },
        )
        .elbowed(false);
        if let (Some(pr), Some(lbl)) = (edge.pill_rect, edge.label.as_deref()) {
            let pid = format!("tr-epill-{ei}");
            let ptid = format!("tr-epill-txt-{ei}");
            doc.rect(pid.clone(), pr.x, pr.y, pr.w, pr.h, &pal.pill_border, &pal.pill_bg)
                .stroke_width(1.0)
                .bind_text(ptid.clone());
            doc.text(
                ptid,
                pr.x + 4.0,
                pr.y + 2.0,
                (pr.w - 8.0).max(16.0),
                (pr.h - 4.0).max(12.0),
                lbl,
                9.5,
                2,
                "center",
                "middle",
                &pal.pill_text,
                Some(&pid),
            );
        }
    }

    for (ii, item) in layout.items.iter().enumerate() {
        let col_color = layout.cols[item.col_idx].color;
        let ht = if item.raw.gap {
            &pal.tone_focal
        } else {
            pal.resolve_tone_or_phase(item.raw.tone, Some(col_color))
        };
        let r = item.rect;
        let cid = format!("tr-item-{ii}");
        let tid = format!("tr-item-txt-{ii}");
        let tag = if item.raw.gap { " [GAP]" } else { "" };
        let mut txt = format!("{}{tag}\n{}", item.raw.id, item.title_lines.join("\n"));
        if !item.sub_lines.is_empty() {
            txt.push('\n');
            txt.push_str(&item.sub_lines.join("\n"));
        }
        doc.rect(cid.clone(), r.x, r.y, r.w, r.h, &ht.stroke, &ht.fill)
            .stroke_width(if item.raw.gap { 1.8 } else { 1.3 })
            .stroke_style(if item.raw.gap { "dashed" } else { "solid" })
            .bind_text(tid.clone());
        doc.text(
            tid,
            r.x + 8.0,
            r.y + 6.0,
            (r.w - 16.0).max(20.0),
            (r.h - 12.0).max(16.0),
            txt,
            10.5,
            2,
            "left",
            "middle",
            &ht.text,
            Some(&cid),
        );
    }

    let gap_label = format!(
        "{} cols · {} items · {} links · {} gaps",
        layout.cols.len(),
        layout.items.len(),
        layout.edges.len(),
        layout.gap_count
    );
    doc.text(
        "tr-footer",
        24.0,
        layout.footer_y,
        (layout.svg_w - 48.0).max(120.0),
        18.0,
        gap_label,
        10.5,
        3,
        "left",
        "middle",
        if layout.gap_count > 0 {
            &pal.tone_focal.text
        } else {
            &pal.tone_closed.text
        },
        None,
    );

    Ok(doc)
}

/// Serialize a [`TraceabilityDiagram`] to Excalidraw v2 JSON.
pub fn render_traceability_excalidraw(
    diagram: &TraceabilityDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_traceability_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// 3. Security / RBAC Matrix Diagram
// ============================================================================

fn default_matrix_kind() -> String {
    "matrix".to_string()
}

/// Permission level inside a [`SecurityMatrixDiagram`] cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatrixPermission {
    Admin,
    Rwx,
    Rw,
    W,
    R,
    Audit,
    Deny,
    None,
    Custom(String),
}

impl MatrixPermission {
    /// Parse a permission string (`ADMIN`, `RWX`, `RW`, `W`, `R`, `AUDIT`, `DENY`, `-`).
    pub fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        match trimmed.to_ascii_uppercase().as_str() {
            "ADMIN" => Self::Admin,
            "RWX" => Self::Rwx,
            "RW" => Self::Rw,
            "W" | "WRITE" => Self::W,
            "R" | "READ" => Self::R,
            "AUDIT" => Self::Audit,
            "DENY" | "NO" | "BLOCK" | "X" => Self::Deny,
            "-" | "NONE" | "" | "—" => Self::None,
            _ => Self::Custom(trimmed.to_string()),
        }
    }

    /// Canonical display text (including accessible `×` marker on `DENY`).
    pub fn display_label(&self) -> String {
        match self {
            Self::Admin => "ADMIN".to_string(),
            Self::Rwx => "RWX".to_string(),
            Self::Rw => "RW".to_string(),
            Self::W => "W".to_string(),
            Self::R => "R".to_string(),
            Self::Audit => "AUDIT".to_string(),
            Self::Deny => "× DENY".to_string(),
            Self::None => "—".to_string(),
            Self::Custom(s) => s.clone(),
        }
    }

    /// Canonical serialization string.
    pub fn canonical_str(&self) -> &str {
        match self {
            Self::Admin => "ADMIN",
            Self::Rwx => "RWX",
            Self::Rw => "RW",
            Self::W => "W",
            Self::R => "R",
            Self::Audit => "AUDIT",
            Self::Deny => "DENY",
            Self::None => "-",
            Self::Custom(s) => s.as_str(),
        }
    }
}

impl Serialize for MatrixPermission {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.canonical_str())
    }
}

impl<'de> Deserialize<'de> for MatrixPermission {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Ok(Self::parse(&s))
    }
}

/// A resource / component row in a [`SecurityMatrixDiagram`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityMatrixRow {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default)]
    pub cells: Vec<MatrixPermission>,
}

/// Role-based access control / security permission matrix diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityMatrixDiagram {
    #[serde(default = "default_matrix_kind")]
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub roles: Vec<String>,
    pub rows: Vec<SecurityMatrixRow>,
}

/// Parse a `securityMatrix` or `rbacMatrix` DSL block into a [`SecurityMatrixDiagram`].
pub fn parse_mermaid_security_matrix(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<SecurityMatrixDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = scan_header(&lines, &["securityMatrix", "rbacMatrix"], "SecurityMatrix")?;

    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut roles: Vec<String> = Vec::new();
    let mut rows: Vec<SecurityMatrixRow> = Vec::new();
    let mut used_ids = BTreeSet::new();
    let mut current_group: Option<String> = None;

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let (code, _) = strip_inline_comment(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == "}" {
            current_group = None;
            continue;
        }
        if parse_title_or_subtitle_line(trimmed, &mut title, &mut subtitle) {
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "roles")
            .or_else(|| strip_statement_keyword(trimmed, "cols"))
            .or_else(|| strip_statement_keyword(trimmed, "columns"))
        {
            roles = split_quoted_delims(rest, &[',', '|', ';'])
                .into_iter()
                .map(|s| strip_quotes(&s))
                .filter(|s| !s.is_empty())
                .collect();
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "group") {
            let gname = strip_quotes(rest.trim_end_matches('{').trim());
            current_group = if gname.is_empty() { None } else { Some(gname) };
            continue;
        }

        // Row syntax: `[Component|row] ["Label" | id "Label"]: R, RW, AUDIT, ADMIN`
        let body = strip_statement_keyword(trimmed, "Component")
            .or_else(|| strip_statement_keyword(trimmed, "row"))
            .unwrap_or(trimmed);
        let Some(colon) = find_colon_outside_quotes(body) else {
            return Err(format!(
                "Line {}: expected `roles: ...` or `Row: cells...`, got \"{trimmed}\".",
                idx + 1
            ));
        };
        let lhs = body[..colon].trim();
        let rhs = body[colon + 1..].trim();
        let (clean_lhs, attrs) = extract_bracket_attrs(lhs);
        let mut row_group = current_group.clone();
        for (k, v) in attrs {
            if k == "group" {
                row_group = v;
            }
        }
        let (maybe_id, label) = parse_id_and_label(&clean_lhs);
        if label.is_empty() {
            return Err(format!("Line {}: empty row label.", idx + 1));
        }
        let id = match maybe_id {
            Some(explicit) => unique_id(&explicit, &mut used_ids),
            None => unique_id(&slugify_ident(&label, "row", "r_"), &mut used_ids),
        };
        let cells: Vec<MatrixPermission> = split_quoted_delims(rhs, &[',', '|', ';'])
            .into_iter()
            .map(|c| MatrixPermission::parse(&strip_quotes(&c)))
            .collect();
        rows.push(SecurityMatrixRow {
            id,
            label,
            group: row_group,
            cells,
        });
    }

    if roles.is_empty() {
        return Err("SecurityMatrix must declare `roles: ...` or `cols: ...`.".to_string());
    }
    if rows.is_empty() {
        return Err("SecurityMatrix must define at least one row.".to_string());
    }
    for row in &mut rows {
        while row.cells.len() < roles.len() {
            row.cells.push(MatrixPermission::None);
        }
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }
    let id = slugify(title.as_deref().unwrap_or("security-matrix"), "security-matrix");

    Ok(SecurityMatrixDiagram {
        kind: default_matrix_kind(),
        id,
        title,
        subtitle,
        roles,
        rows,
    })
}

/// Parse a `serde_json::Value` into a [`SecurityMatrixDiagram`].
pub fn parse_json_security_matrix_value(val: &Value) -> Result<SecurityMatrixDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "SecurityMatrix JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !matches!(kind, "matrix" | "securityMatrix" | "rbacMatrix") {
            return Err(format!("Expected kind=\"matrix\", got \"{kind}\"."));
        }
    }
    let title = non_empty(obj.get("title").and_then(Value::as_str).map(str::to_string));
    let subtitle = non_empty(obj.get("subtitle").and_then(Value::as_str).map(str::to_string));

    let roles: Vec<String> = obj
        .get("roles")
        .or_else(|| obj.get("cols"))
        .or_else(|| obj.get("columns"))
        .and_then(Value::as_array)
        .ok_or_else(|| "SecurityMatrix JSON must contain a \"roles\" array.".to_string())?
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();
    if roles.is_empty() {
        return Err("SecurityMatrix JSON \"roles\" must not be empty.".to_string());
    }

    let raw_rows = obj
        .get("rows")
        .and_then(Value::as_array)
        .ok_or_else(|| "SecurityMatrix JSON must contain a \"rows\" array.".to_string())?;
    if raw_rows.is_empty() {
        return Err("SecurityMatrix JSON \"rows\" must not be empty.".to_string());
    }

    let mut used_ids = BTreeSet::new();
    let mut rows = Vec::with_capacity(raw_rows.len());
    for (ri, rv) in raw_rows.iter().enumerate() {
        let ro = rv
            .as_object()
            .ok_or_else(|| format!("SecurityMatrix row[{ri}] must be an object."))?;
        let label = ro
            .get("label")
            .or_else(|| ro.get("name"))
            .or_else(|| ro.get("component"))
            .or_else(|| ro.get("resource"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("SecurityMatrix row[{ri}] is missing a label."))?
            .to_string();
        let raw_id = ro
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| slugify_ident(&label, "row", "r_"));
        let id = unique_id(&raw_id, &mut used_ids);
        let group = non_empty(ro.get("group").and_then(Value::as_str).map(str::to_string));
        let mut cells: Vec<MatrixPermission> = ro
            .get("cells")
            .or_else(|| ro.get("permissions"))
            .or_else(|| ro.get("values"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|cv| {
                        cv.as_str()
                            .map(MatrixPermission::parse)
                            .unwrap_or(MatrixPermission::None)
                    })
                    .collect()
            })
            .unwrap_or_default();
        while cells.len() < roles.len() {
            cells.push(MatrixPermission::None);
        }
        rows.push(SecurityMatrixRow {
            id,
            label,
            group,
            cells,
        });
    }

    let id = non_empty(obj.get("id").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| slugify(title.as_deref().unwrap_or("security-matrix"), "security-matrix"));

    Ok(SecurityMatrixDiagram {
        kind: default_matrix_kind(),
        id,
        title,
        subtitle,
        roles,
        rows,
    })
}

/// Parse a JSON string into a [`SecurityMatrixDiagram`].
pub fn parse_json_security_matrix(input: &str) -> Result<SecurityMatrixDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid securityMatrix JSON input: {e}"))?;
    parse_json_security_matrix_value(&val)
}

fn permission_svg_style(perm: &MatrixPermission) -> Option<PaletteEntry> {
    match perm {
        MatrixPermission::Admin => Some(tone_palette(EditorialTone::Focal)),
        MatrixPermission::Rwx => Some(phase_palette(EditorialPhaseColor::Purple)),
        MatrixPermission::Rw => Some(phase_palette(EditorialPhaseColor::Teal)),
        MatrixPermission::W => Some(tone_palette(EditorialTone::Link)),
        MatrixPermission::R => Some(tone_palette(EditorialTone::Default)),
        MatrixPermission::Audit => Some(phase_palette(EditorialPhaseColor::Blue)),
        MatrixPermission::Deny => Some(tone_palette(EditorialTone::Warn)),
        MatrixPermission::None => None,
        MatrixPermission::Custom(_) => Some(tone_palette(EditorialTone::Muted)),
    }
}

fn permission_hex_style<'a>(perm: &MatrixPermission, pal: &'a HexPalette) -> Option<&'a HexTone> {
    match perm {
        MatrixPermission::Admin => Some(&pal.tone_focal),
        MatrixPermission::Rwx => Some(pal.phase(EditorialPhaseColor::Purple)),
        MatrixPermission::Rw => Some(pal.phase(EditorialPhaseColor::Teal)),
        MatrixPermission::W => Some(&pal.tone_link),
        MatrixPermission::R => Some(&pal.tone_default),
        MatrixPermission::Audit => Some(pal.phase(EditorialPhaseColor::Blue)),
        MatrixPermission::Deny => Some(&pal.tone_warn),
        MatrixPermission::None => None,
        MatrixPermission::Custom(_) => Some(&pal.tone_muted),
    }
}

enum MatrixVisualRow {
    Group { label: String, y: f64, h: f64 },
    Data { row_idx: usize, y: f64, h: f64, zebra: bool },
}

struct SecurityMatrixLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    table_x: f64,
    table_y: f64,
    table_w: f64,
    table_h: f64,
    hdr_h: f64,
    label_col_w: f64,
    role_col_w: f64,
    rows: Vec<MatrixVisualRow>,
    legend_y: f64,
}

fn layout_security_matrix(
    diagram: &SecurityMatrixDiagram,
    density: LayoutDensity,
) -> SecurityMatrixLayout {
    let scale = density_scale(density);
    let header_top = header_band_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let pad_x = 24.0;

    let max_label_w = diagram
        .rows
        .iter()
        .map(|r| text_width(&r.label, 11.5, false, 0.0))
        .fold(120.0_f64, f64::max);
    let label_col_w = ceil4(max_label_w + 28.0).clamp(160.0, 290.0);

    let max_role_w = diagram
        .roles
        .iter()
        .map(|r| text_width(r, 11.0, false, 0.0))
        .fold(64.0_f64, f64::max);
    let role_col_w = ceil4((max_role_w + 24.0).max(88.0 * scale)).max(84.0);

    let table_x = pad_x;
    let table_y = round4(header_top + 4.0);
    let hdr_h = round4(40.0 * scale).max(34.0);
    let row_h = round4(38.0 * scale).max(32.0);
    let grp_h = 26.0;

    let mut cur_y = table_y + hdr_h;
    let mut visual_rows = Vec::new();
    let mut last_group: Option<String> = None;
    let mut data_zebra = false;

    for (ri, row) in diagram.rows.iter().enumerate() {
        if let Some(ref g) = row.group {
            if last_group.as_deref() != Some(g.as_str()) {
                visual_rows.push(MatrixVisualRow::Group {
                    label: g.clone(),
                    y: cur_y,
                    h: grp_h,
                });
                cur_y += grp_h;
                last_group = Some(g.clone());
                data_zebra = false;
            }
        }
        visual_rows.push(MatrixVisualRow::Data {
            row_idx: ri,
            y: cur_y,
            h: row_h,
            zebra: data_zebra,
        });
        cur_y += row_h;
        data_zebra = !data_zebra;
    }

    let table_w = round4(label_col_w + (diagram.roles.len() as f64) * role_col_w);
    let table_h = round4(cur_y - table_y);
    let legend_y = round4(cur_y + 18.0);
    let svg_w = ceil4(pad_x * 2.0 + table_w).max(460.0);
    let svg_h = ceil4(legend_y + 34.0);

    SecurityMatrixLayout {
        svg_w,
        svg_h,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        table_x,
        table_y,
        table_w,
        table_h,
        hdr_h,
        label_col_w,
        role_col_w,
        rows: visual_rows,
        legend_y,
    }
}

fn render_security_matrix_svg_inner(
    diagram: &SecurityMatrixDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, SecurityMatrixLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_security_matrix(diagram, resolved.density);

    let seq = next_svg_seq();
    let root_id = format!("matrix-{}-{seq}", slugify(&diagram.id, "matrix"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());

    let mut out = String::with_capacity(4096 + layout.rows.len() * (192 + diagram.roles.len() * 96));
    write_svg_preamble(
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
            title: layout.title.as_deref().unwrap_or("Security Access Matrix"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Role-based access control permissions matrix."),
            css: &base_css,
        },
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');

    write_svg_header_text(
        &mut out,
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        24.0,
    );

    // Table container & header
    let _ = writeln!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"var(--sc-tone-default-fill)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1.2\"/>",
        fmt_num(layout.table_x),
        fmt_num(layout.table_y),
        fmt_num(layout.table_w),
        fmt_num(layout.table_h)
    );
    let _ = writeln!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"var(--sc-zone-fill)\"/>",
        fmt_num(layout.table_x),
        fmt_num(layout.table_y),
        fmt_num(layout.table_w),
        fmt_num(layout.hdr_h)
    );
    let _ = writeln!(
        out,
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.05em\" dominant-baseline=\"central\">COMPONENT / RESOURCE</text>",
        fmt_num(layout.table_x + 14.0),
        fmt_num(layout.table_y + layout.hdr_h * 0.5)
    );
    for (ci, role) in diagram.roles.iter().enumerate() {
        let cx = layout.table_x + layout.label_col_w + (ci as f64 + 0.5) * layout.role_col_w;
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(cx),
            fmt_num(layout.table_y + layout.hdr_h * 0.5),
            esc_xml(role)
        );
    }

    // Visual rows
    for vr in &layout.rows {
        match vr {
            MatrixVisualRow::Group { label, y, h } => {
                let _ = writeln!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--sc-pill-zone-bg)\"/>",
                    fmt_num(layout.table_x + 1.0),
                    fmt_num(*y),
                    fmt_num(layout.table_w - 2.0),
                    fmt_num(*h)
                );
                let _ = writeln!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
                    fmt_num(layout.table_x),
                    fmt_num(*y),
                    fmt_num(layout.table_x + layout.table_w),
                    fmt_num(*y)
                );
                let _ = writeln!(
                    out,
                    "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.06em\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(layout.table_x + 14.0),
                    fmt_num(*y + *h * 0.5),
                    esc_xml(&label.to_ascii_uppercase())
                );
            }
            MatrixVisualRow::Data {
                row_idx,
                y,
                h,
                zebra,
            } => {
                let row = &diagram.rows[*row_idx];
                if *zebra {
                    let _ = writeln!(
                        out,
                        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--sc-tone-muted-fill)\" fill-opacity=\"0.75\"/>",
                        fmt_num(layout.table_x + 1.0),
                        fmt_num(*y),
                        fmt_num(layout.table_w - 2.0),
                        fmt_num(*h)
                    );
                }
                let _ = writeln!(
                    out,
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
                    fmt_num(layout.table_x),
                    fmt_num(*y),
                    fmt_num(layout.table_x + layout.table_w),
                    fmt_num(*y)
                );
                let _ = writeln!(
                    out,
                    "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(layout.table_x + 14.0),
                    fmt_num(*y + *h * 0.5),
                    esc_xml(&row.label)
                );
                for (ci, perm) in row.cells.iter().take(diagram.roles.len()).enumerate() {
                    let cx = layout.table_x
                        + layout.label_col_w
                        + (ci as f64 + 0.5) * layout.role_col_w;
                    let cy = *y + *h * 0.5;
                    let label = perm.display_label();
                    if let Some(pal) = permission_svg_style(perm) {
                        let pw = ceil4(text_width(&label, 9.5, true, 0.0) + 16.0)
                            .clamp(38.0, layout.role_col_w - 12.0);
                        let ph = 22.0;
                        let _ = writeln!(
                            out,
                            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.1\"/>",
                            fmt_num(cx - pw * 0.5),
                            fmt_num(cy - ph * 0.5),
                            fmt_num(pw),
                            fmt_num(ph),
                            pal.fill,
                            pal.stroke
                        );
                        let _ = writeln!(
                            out,
                            "<text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                            fmt_num(cx),
                            fmt_num(cy),
                            pal.text,
                            esc_xml(&label)
                        );
                    } else {
                        let _ = writeln!(
                            out,
                            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"12\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">—</text>",
                            fmt_num(cx),
                            fmt_num(cy)
                        );
                    }
                }
            }
        }
    }

    // Vertical column divider hairlines
    for ci in 0..diagram.roles.len() {
        let vx = layout.table_x + layout.label_col_w + (ci as f64) * layout.role_col_w;
        let _ = writeln!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
            fmt_num(vx),
            fmt_num(layout.table_y),
            fmt_num(vx),
            fmt_num(layout.table_y + layout.table_h)
        );
    }

    // Outer table crisp border
    let _ = writeln!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"none\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1.2\"/>",
        fmt_num(layout.table_x),
        fmt_num(layout.table_y),
        fmt_num(layout.table_w),
        fmt_num(layout.table_h)
    );

    // Accessible legend strip
    let legend_items = [
        ("ADMIN", Some(MatrixPermission::Admin)),
        ("RWX", Some(MatrixPermission::Rwx)),
        ("RW", Some(MatrixPermission::Rw)),
        ("R", Some(MatrixPermission::R)),
        ("AUDIT", Some(MatrixPermission::Audit)),
        ("× DENY", Some(MatrixPermission::Deny)),
    ];
    let mut lx = layout.table_x;
    for (lbl, perm_opt) in legend_items {
        if let Some(ref p) = perm_opt {
            if let Some(pal) = permission_svg_style(p) {
                let lw = ceil4(text_width(lbl, 9.0, true, 0.0) + 14.0).max(30.0);
                let _ = writeln!(
                    out,
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"18\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
                    fmt_num(lx),
                    fmt_num(layout.legend_y),
                    fmt_num(lw),
                    pal.fill,
                    pal.stroke
                );
                let _ = writeln!(
                    out,
                    "<text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(lx + lw * 0.5),
                    fmt_num(layout.legend_y + 9.0),
                    pal.text,
                    esc_xml(lbl)
                );
                lx += lw + 8.0;
            }
        }
    }

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

/// Render a [`SecurityMatrixDiagram`] as a standalone SVG wrapped in [`BuiltSvg`].
pub fn render_security_matrix_svg(
    diagram: &SecurityMatrixDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_security_matrix_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

/// Render a [`SecurityMatrixDiagram`] as a self-contained editorial HTML report page.
pub fn render_security_matrix_html(
    diagram: &SecurityMatrixDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, _) = render_security_matrix_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Security Access Matrix");
    let admin_cells = diagram
        .rows
        .iter()
        .flat_map(|r| r.cells.iter())
        .filter(|p| matches!(p, MatrixPermission::Admin))
        .count();
    let deny_cells = diagram
        .rows
        .iter()
        .flat_map(|r| r.cells.iter())
        .filter(|p| matches!(p, MatrixPermission::Deny))
        .count();

    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} roles · {} resources · {} ADMIN grants · {} DENY rules",
                diagram.roles.len(),
                diagram.rows.len(),
                admin_cells,
                deny_cells
            )
        });

    let metrics = vec![
        html_metric("Roles", diagram.roles.len(), None, false),
        html_metric("Resources", diagram.rows.len(), Some(format!("{admin_cells} ADMIN grants")), true),
        html_metric("Explicit Denies", deny_cells, None, false),
    ];

    let mut headers = vec!["Resource"];
    for r in &diagram.roles {
        headers.push(r.as_str());
    }
    let table_rows: Vec<Vec<String>> = diagram
        .rows
        .iter()
        .map(|row| {
            let mut r = vec![row.label.clone()];
            for perm in row.cells.iter().take(diagram.roles.len()) {
                r.push(perm.display_label());
            }
            r
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · RBAC / SECURITY MATRIX",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!("{} roles × {} resources", diagram.roles.len(), diagram.rows.len()),
            svg: &built.svg,
            metrics,
            table_heading: "Access control matrix",
            table_headers: &headers,
            table_rows: Some(table_rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

/// Build an Excalidraw v2 document for a [`SecurityMatrixDiagram`].
pub fn build_security_matrix_excalidraw_doc(
    diagram: &SecurityMatrixDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_security_matrix(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5242_4143_4d54_5258, pal.paper.clone());

    finish_excalidraw_paper(&mut doc, "mx", layout.svg_w, layout.svg_h, &pal);
    draw_excalidraw_header(
        &mut doc,
        "mx",
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        layout.svg_w,
        &pal,
    );

    doc.rect(
        "mx-table",
        layout.table_x,
        layout.table_y,
        layout.table_w,
        layout.table_h,
        &pal.paper_border,
        &pal.tone_default.fill,
    )
    .stroke_width(1.2);

    doc.rect(
        "mx-hdr-bg",
        layout.table_x,
        layout.table_y,
        layout.table_w,
        layout.hdr_h,
        &pal.paper_border,
        &pal.zone_fill,
    )
    .stroke_width(1.0);
    doc.text(
        "mx-hdr-res",
        layout.table_x + 10.0,
        layout.table_y + 8.0,
        layout.label_col_w - 20.0,
        layout.hdr_h - 16.0,
        "COMPONENT / RESOURCE",
        10.5,
        3,
        "left",
        "middle",
        &pal.muted,
        None,
    );
    for (ci, role) in diagram.roles.iter().enumerate() {
        let rx = layout.table_x + layout.label_col_w + (ci as f64) * layout.role_col_w;
        doc.text(
            format!("mx-hdr-role-{ci}"),
            rx + 4.0,
            layout.table_y + 8.0,
            layout.role_col_w - 8.0,
            layout.hdr_h - 16.0,
            role,
            11.0,
            2,
            "center",
            "middle",
            &pal.ink,
            None,
        );
    }

    for (vi, vr) in layout.rows.iter().enumerate() {
        match vr {
            MatrixVisualRow::Group { label, y, h } => {
                doc.rect(
                    format!("mx-grp-{vi}"),
                    layout.table_x,
                    *y,
                    layout.table_w,
                    *h,
                    &pal.paper_border,
                    &pal.zone_fill,
                )
                .stroke_width(1.0);
                doc.text(
                    format!("mx-grp-txt-{vi}"),
                    layout.table_x + 12.0,
                    *y + 4.0,
                    layout.table_w - 24.0,
                    *h - 8.0,
                    label.to_ascii_uppercase(),
                    9.5,
                    3,
                    "left",
                    "middle",
                    &pal.muted,
                    None,
                );
            }
            MatrixVisualRow::Data {
                row_idx,
                y,
                h,
                zebra,
            } => {
                let row = &diagram.rows[*row_idx];
                if *zebra {
                    doc.rect(
                        format!("mx-row-bg-{row_idx}"),
                        layout.table_x,
                        *y,
                        layout.table_w,
                        *h,
                        &pal.paper_border,
                        &pal.tone_muted.fill,
                    )
                    .stroke_width(0.8);
                } else {
                    doc.line(
                        format!("mx-row-ln-{row_idx}"),
                        layout.table_x,
                        *y,
                        layout.table_x + layout.table_w,
                        *y,
                        &pal.paper_border,
                        1.0,
                        "solid",
                    );
                }
                doc.text(
                    format!("mx-row-lbl-{row_idx}"),
                    layout.table_x + 12.0,
                    *y + 6.0,
                    layout.label_col_w - 20.0,
                    *h - 12.0,
                    &row.label,
                    11.0,
                    2,
                    "left",
                    "middle",
                    &pal.ink,
                    None,
                );
                for (ci, perm) in row.cells.iter().take(diagram.roles.len()).enumerate() {
                    let cx = layout.table_x
                        + layout.label_col_w
                        + (ci as f64 + 0.5) * layout.role_col_w;
                    let cy = *y + *h * 0.5;
                    let label = perm.display_label();
                    if let Some(ht) = permission_hex_style(perm, &pal) {
                        let pw = ceil4(text_width(&label, 9.5, true, 0.0) + 16.0)
                            .clamp(38.0, layout.role_col_w - 12.0);
                        let ph = 22.0;
                        let pid = format!("mx-cell-{row_idx}-{ci}");
                        let ptid = format!("mx-cell-txt-{row_idx}-{ci}");
                        doc.rect(
                            pid.clone(),
                            cx - pw * 0.5,
                            cy - ph * 0.5,
                            pw,
                            ph,
                            &ht.stroke,
                            &ht.fill,
                        )
                        .stroke_width(1.1)
                        .bind_text(ptid.clone());
                        doc.text(
                            ptid,
                            cx - pw * 0.5 + 3.0,
                            cy - ph * 0.5 + 2.0,
                            pw - 6.0,
                            ph - 4.0,
                            label,
                            9.5,
                            3,
                            "center",
                            "middle",
                            &ht.text,
                            Some(&pid),
                        );
                    } else {
                        doc.text(
                            format!("mx-cell-none-{row_idx}-{ci}"),
                            cx - 12.0,
                            cy - 8.0,
                            24.0,
                            16.0,
                            "—",
                            11.5,
                            3,
                            "center",
                            "middle",
                            &pal.soft,
                            None,
                        );
                    }
                }
            }
        }
    }

    for ci in 0..diagram.roles.len() {
        let vx = layout.table_x + layout.label_col_w + (ci as f64) * layout.role_col_w;
        doc.line(
            format!("mx-vdiv-{ci}"),
            vx,
            layout.table_y,
            vx,
            layout.table_y + layout.table_h,
            &pal.paper_border,
            1.0,
            "solid",
        );
    }

    Ok(doc)
}

/// Serialize a [`SecurityMatrixDiagram`] to Excalidraw v2 JSON.
pub fn render_security_matrix_excalidraw(
    diagram: &SecurityMatrixDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_security_matrix_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// 4. Kanban / Story Map Diagram
// ============================================================================

fn default_kanban_kind() -> String {
    "kanban".to_string()
}

/// A task or story card inside a [`KanbanColumn`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KanbanCard {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default)]
    pub blocked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
}

/// A vertical column on a [`KanbanDiagram`], with optional WIP limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KanbanColumn {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wip_limit: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<EditorialPhaseColor>,
    #[serde(default)]
    pub cards: Vec<KanbanCard>,
}

impl KanbanColumn {
    /// Returns `true` when this column holds strictly more cards than its `wip_limit`.
    pub fn is_over_wip(&self) -> bool {
        self.wip_limit.is_some_and(|limit| self.cards.len() > limit)
    }
}

/// Kanban board or Story Map with optional WIP limits and horizontal release cuts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KanbanDiagram {
    #[serde(default = "default_kanban_kind")]
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub columns: Vec<KanbanColumn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub releases: Vec<String>,
}

fn parse_release_cut_line(trimmed: &str) -> Option<String> {
    if !(trimmed.starts_with("---") && trimmed.ends_with("---")) || trimmed.len() < 7 {
        return None;
    }
    let inner = trimmed.trim_matches('-').trim();
    if inner.is_empty() {
        None
    } else {
        Some(strip_quotes(inner))
    }
}

fn parse_kanban_card_item(
    raw: &str,
    active_release: Option<&str>,
    used_card_ids: &mut BTreeSet<String>,
) -> Option<KanbanCard> {
    let trimmed = raw
        .trim()
        .trim_start_matches("- ")
        .trim_start_matches("* ")
        .trim();
    if trimmed.is_empty() {
        return None;
    }
    let (clean, attrs) = extract_bracket_attrs(trimmed);
    let mut tags = Vec::new();
    let mut owner = None;
    let mut blocked = false;
    let mut tone = None;
    let mut card_release = active_release.map(str::to_string);

    for (k, v) in attrs {
        match k.as_str() {
            "tag" | "tags" => {
                if let Some(val) = v {
                    for t in split_quoted_delims(&val, &[',']) {
                        let ts = strip_quotes(&t);
                        if !ts.is_empty() {
                            tags.push(ts);
                        }
                    }
                }
            }
            "owner" | "assignee" => owner = v,
            "blocked" => {
                blocked = !matches!(v.as_deref(), Some("false" | "0" | "no"));
            }
            "release" => card_release = v,
            "tone" => tone = v.as_deref().and_then(EditorialTone::parse_alias),
            _ => {}
        }
    }

    let (maybe_id, title) = parse_id_and_label(&clean);
    if title.is_empty() && maybe_id.is_none() {
        return None;
    }
    let final_title = if title.is_empty() {
        maybe_id.clone().unwrap_or_default()
    } else {
        title
    };
    let id = match maybe_id {
        Some(explicit) => unique_id(&explicit, used_card_ids),
        None => unique_id(&slugify_ident(&final_title, "card", "k_"), used_card_ids),
    };

    Some(KanbanCard {
        id,
        title: final_title,
        tags,
        owner,
        blocked,
        release: card_release,
        tone,
    })
}

fn ensure_kanban_column<'a>(
    columns: &'a mut Vec<KanbanColumn>,
    col_map: &mut BTreeMap<String, usize>,
    used_col_ids: &mut BTreeSet<String>,
    title: &str,
    wip_limit: Option<usize>,
    color: Option<EditorialPhaseColor>,
) -> usize {
    let key = title.trim().to_ascii_lowercase();
    if let Some(&idx) = col_map.get(&key) {
        if columns[idx].wip_limit.is_none() && wip_limit.is_some() {
            columns[idx].wip_limit = wip_limit;
        }
        if columns[idx].color.is_none() && color.is_some() {
            columns[idx].color = color;
        }
        return idx;
    }
    let id = unique_id(&slugify_ident(title, "col", "col_"), used_col_ids);
    let idx = columns.len();
    col_map.insert(key, idx);
    columns.push(KanbanColumn {
        id,
        title: title.trim().to_string(),
        wip_limit,
        color,
        cards: Vec::new(),
    });
    idx
}

fn record_release(releases: &mut Vec<String>, name: &str) {
    if !name.is_empty() && !releases.iter().any(|r| r == name) {
        releases.push(name.to_string());
    }
}

/// Parse a `kanban` or `storyMap` DSL block into a [`KanbanDiagram`].
pub fn parse_mermaid_kanban(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<KanbanDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = scan_header(&lines, &["kanban", "storyMap"], "Kanban")?;

    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut columns: Vec<KanbanColumn> = Vec::new();
    let mut col_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut used_col_ids = BTreeSet::new();
    let mut used_card_ids = BTreeSet::new();
    let mut releases: Vec<String> = Vec::new();

    let mut scope_release: Option<String> = None;
    let mut in_release_block = false;
    let mut active_col: Option<usize> = None;
    let mut in_col_brace = false;
    let mut col_release: Option<String> = None;

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let (code, _) = strip_inline_comment(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(rel_name) = parse_release_cut_line(trimmed) {
            record_release(&mut releases, &rel_name);
            if in_col_brace || active_col.is_some() {
                col_release = Some(rel_name);
            } else {
                scope_release = Some(rel_name);
            }
            continue;
        }

        if in_col_brace {
            if trimmed == "}" {
                in_col_brace = false;
                active_col = None;
                col_release = None;
                continue;
            }
            let body = if let Some(b) = trimmed.strip_suffix('}') {
                in_col_brace = false;
                b.trim()
            } else {
                trimmed
            };
            if let Some(ci) = active_col {
                for part in split_quoted_delims(body, &[',', ';']) {
                    if let Some(rel) = parse_release_cut_line(&part) {
                        record_release(&mut releases, &rel);
                        col_release = Some(rel);
                        continue;
                    }
                    let effective_rel = col_release.as_deref().or(scope_release.as_deref());
                    if let Some(card) =
                        parse_kanban_card_item(&part, effective_rel, &mut used_card_ids)
                    {
                        if let Some(ref cr) = card.release {
                            record_release(&mut releases, cr);
                        }
                        columns[ci].cards.push(card);
                    }
                }
            }
            if !in_col_brace {
                active_col = None;
                col_release = None;
            }
            continue;
        }

        if trimmed == "}" && in_release_block {
            in_release_block = false;
            scope_release = None;
            active_col = None;
            continue;
        }

        if parse_title_or_subtitle_line(trimmed, &mut title, &mut subtitle) {
            active_col = None;
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "release") {
            let clean = rest.trim_end_matches('{').trim();
            let rel_name = strip_quotes(clean);
            if rel_name.is_empty() {
                return Err(format!("Line {}: empty release name.", idx + 1));
            }
            record_release(&mut releases, &rel_name);
            scope_release = Some(rel_name);
            in_release_block = rest.trim_end().ends_with('{');
            active_col = None;
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "column")
            .or_else(|| strip_statement_keyword(trimmed, "col"))
        {
            let (clean, attrs) = extract_bracket_attrs(rest);
            let mut wip_limit = None;
            let mut color = None;
            for (k, v) in attrs {
                if k == "wip" {
                    wip_limit = v.and_then(|s| s.parse::<usize>().ok());
                } else if k == "color" || k == "phase" {
                    color = v.as_deref().and_then(EditorialPhaseColor::parse_alias);
                }
            }

            if let Some(brace_open) = clean.find('{') {
                let col_title = strip_quotes(&clean[..brace_open]);
                if col_title.is_empty() {
                    return Err(format!("Line {}: empty column title.", idx + 1));
                }
                let ci = ensure_kanban_column(
                    &mut columns,
                    &mut col_map,
                    &mut used_col_ids,
                    &col_title,
                    wip_limit,
                    color,
                );
                let after = clean[brace_open + 1..].trim();
                let (inner, closed) = if let Some(brace_close) = after.rfind('}') {
                    (after[..brace_close].trim(), true)
                } else {
                    (after, false)
                };
                if !inner.is_empty() {
                    let effective_rel = scope_release.as_deref();
                    for part in split_quoted_delims(inner, &[',', ';']) {
                        if let Some(rel) = parse_release_cut_line(&part) {
                            record_release(&mut releases, &rel);
                            col_release = Some(rel);
                            continue;
                        }
                        if let Some(card) = parse_kanban_card_item(
                            &part,
                            col_release.as_deref().or(effective_rel),
                            &mut used_card_ids,
                        ) {
                            if let Some(ref cr) = card.release {
                                record_release(&mut releases, cr);
                            }
                            columns[ci].cards.push(card);
                        }
                    }
                }
                if !closed {
                    active_col = Some(ci);
                    in_col_brace = true;
                } else {
                    active_col = None;
                    col_release = None;
                }
            } else {
                let col_title = strip_quotes(&clean);
                if col_title.is_empty() {
                    return Err(format!("Line {}: empty column title.", idx + 1));
                }
                let ci = ensure_kanban_column(
                    &mut columns,
                    &mut col_map,
                    &mut used_col_ids,
                    &col_title,
                    wip_limit,
                    color,
                );
                active_col = Some(ci);
                col_release = None;
            }
            continue;
        }

        if let Some(ci) = active_col {
            if trimmed == "{" {
                in_col_brace = true;
                continue;
            }
            let effective_rel = col_release.as_deref().or(scope_release.as_deref());
            if let Some(card) = parse_kanban_card_item(trimmed, effective_rel, &mut used_card_ids) {
                if let Some(ref cr) = card.release {
                    record_release(&mut releases, cr);
                }
                columns[ci].cards.push(card);
                continue;
            }
        }

        return Err(format!(
            "Line {}: unrecognized kanban statement \"{trimmed}\".",
            idx + 1
        ));
    }

    if columns.is_empty() {
        return Err("Kanban diagram must define at least one column.".to_string());
    }
    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }
    let id = slugify(title.as_deref().unwrap_or("kanban"), "kanban");

    Ok(KanbanDiagram {
        kind: default_kanban_kind(),
        id,
        title,
        subtitle,
        columns,
        releases,
    })
}

/// Parse a `serde_json::Value` into a [`KanbanDiagram`].
pub fn parse_json_kanban_value(val: &Value) -> Result<KanbanDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Kanban JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !matches!(kind, "kanban" | "storyMap") {
            return Err(format!("Expected kind=\"kanban\", got \"{kind}\"."));
        }
    }
    let title = non_empty(obj.get("title").and_then(Value::as_str).map(str::to_string));
    let subtitle = non_empty(obj.get("subtitle").and_then(Value::as_str).map(str::to_string));
    let raw_cols = obj
        .get("columns")
        .and_then(Value::as_array)
        .ok_or_else(|| "Kanban JSON must contain a \"columns\" array.".to_string())?;
    if raw_cols.is_empty() {
        return Err("Kanban JSON \"columns\" must not be empty.".to_string());
    }

    let mut releases: Vec<String> = obj
        .get("releases")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let mut used_col_ids = BTreeSet::new();
    let mut used_card_ids = BTreeSet::new();
    let mut columns = Vec::with_capacity(raw_cols.len());

    for (ci, cv) in raw_cols.iter().enumerate() {
        let co = cv
            .as_object()
            .ok_or_else(|| format!("Kanban column[{ci}] must be an object."))?;
        let ctitle = co
            .get("title")
            .or_else(|| co.get("label"))
            .or_else(|| co.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Kanban column[{ci}] is missing a title."))?
            .to_string();
        let raw_cid = co
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| slugify_ident(&ctitle, "col", "col_"));
        let cid = unique_id(&raw_cid, &mut used_col_ids);
        let wip_limit = co
            .get("wipLimit")
            .or_else(|| co.get("wip_limit"))
            .or_else(|| co.get("wip"))
            .and_then(Value::as_u64)
            .map(|n| n as usize);
        let color = co
            .get("color")
            .and_then(Value::as_str)
            .and_then(EditorialPhaseColor::parse_alias);

        let raw_cards = co
            .get("cards")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut cards = Vec::with_capacity(raw_cards.len());
        for (ki, kv) in raw_cards.iter().enumerate() {
            if let Some(s) = kv.as_str() {
                if let Some(card) = parse_kanban_card_item(s, None, &mut used_card_ids) {
                    cards.push(card);
                }
                continue;
            }
            let ko = kv
                .as_object()
                .ok_or_else(|| format!("Kanban column[{ci}].cards[{ki}] must be an object."))?;
            let ktitle = ko
                .get("title")
                .or_else(|| ko.get("label"))
                .or_else(|| ko.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format!("Kanban column[{ci}].cards[{ki}] is missing title."))?
                .to_string();
            let raw_kid = ko
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| slugify_ident(&ktitle, "card", "k_"));
            let kid = unique_id(&raw_kid, &mut used_card_ids);
            let tags: Vec<String> = ko
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let owner = non_empty(ko.get("owner").and_then(Value::as_str).map(str::to_string));
            let blocked = ko.get("blocked").and_then(Value::as_bool).unwrap_or(false);
            let release = non_empty(ko.get("release").and_then(Value::as_str).map(str::to_string));
            if let Some(ref rel) = release {
                record_release(&mut releases, rel);
            }
            let tone = ko
                .get("tone")
                .and_then(Value::as_str)
                .and_then(EditorialTone::parse_alias);
            cards.push(KanbanCard {
                id: kid,
                title: ktitle,
                tags,
                owner,
                blocked,
                release,
                tone,
            });
        }
        columns.push(KanbanColumn {
            id: cid,
            title: ctitle,
            wip_limit,
            color,
            cards,
        });
    }

    let id = non_empty(obj.get("id").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| slugify(title.as_deref().unwrap_or("kanban"), "kanban"));

    Ok(KanbanDiagram {
        kind: default_kanban_kind(),
        id,
        title,
        subtitle,
        columns,
        releases,
    })
}

/// Parse a JSON string into a [`KanbanDiagram`].
pub fn parse_json_kanban(input: &str) -> Result<KanbanDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid kanban JSON input: {e}"))?;
    parse_json_kanban_value(&val)
}

#[derive(Debug, Clone)]
struct PlacedKanbanCard {
    raw: KanbanCard,
    _col_idx: usize,
    title_lines: Vec<String>,
    rect: Rect,
}

#[derive(Debug, Clone)]
struct PlacedKanbanCol {
    col_idx: usize,
    title: String,
    wip_limit: Option<usize>,
    card_count: usize,
    over_wip: bool,
    color: EditorialPhaseColor,
    band_rect: Rect,
    header_rect: Rect,
}

#[derive(Debug, Clone)]
struct PlacedReleaseCut {
    label: String,
    y: f64,
}

struct KanbanLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    cols: Vec<PlacedKanbanCol>,
    cards: Vec<PlacedKanbanCard>,
    release_cuts: Vec<PlacedReleaseCut>,
}

fn layout_kanban(diagram: &KanbanDiagram, density: LayoutDensity) -> KanbanLayout {
    let scale = density_scale(density);
    let header_top = header_band_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let pad_x = 24.0;
    let col_w = round4(228.0 * scale).max(196.0);
    let col_gap = round4(18.0 * scale).max(14.0);
    let hdr_h = 44.0;
    let card_pad_x = 12.0;
    let card_gap_y = round4(10.0 * scale);
    let board_top = round4(header_top + 6.0);

    // Determine ordered release bands
    let mut band_keys: Vec<Option<String>> = Vec::new();
    let has_unreleased = diagram
        .columns
        .iter()
        .any(|c| c.cards.iter().any(|k| k.release.is_none()));
    if has_unreleased || diagram.releases.is_empty() {
        band_keys.push(None);
    }
    for rel in &diagram.releases {
        if !band_keys.iter().any(|b| b.as_deref() == Some(rel.as_str())) {
            band_keys.push(Some(rel.clone()));
        }
    }
    for col in &diagram.columns {
        for card in &col.cards {
            if let Some(ref rel) = card.release {
                if !band_keys.iter().any(|b| b.as_deref() == Some(rel.as_str())) {
                    band_keys.push(Some(rel.clone()));
                }
            }
        }
    }

    let measure_card = |card: &KanbanCard| -> (Vec<String>, f64) {
        let card_w = col_w - 20.0;
        let max_chars = ((card_w - card_pad_x * 2.0) / 6.3).floor().max(16.0) as usize;
        let tlines = wrap_text(&card.title, max_chars, 3);
        let has_meta = !card.tags.is_empty() || card.owner.is_some();
        let h = ceil4(
            24.0 + (tlines.len() as f64) * 15.0 + if has_meta { 24.0 } else { 6.0 } + 6.0,
        )
        .max(58.0);
        (tlines, h)
    };

    let mut cur_y = board_top + hdr_h + 14.0;
    let mut placed_cards = Vec::new();
    let mut release_cuts = Vec::new();

    for (bi, bkey) in band_keys.iter().enumerate() {
        if let Some(ref rel_name) = bkey {
            let cut_y = cur_y + if bi > 0 { 8.0 } else { 2.0 };
            release_cuts.push(PlacedReleaseCut {
                label: rel_name.clone(),
                y: round4(cut_y),
            });
            cur_y = cut_y + 24.0;
        }

        let band_start_y = cur_y;
        let mut band_max_h = 0.0_f64;

        for (ci, col) in diagram.columns.iter().enumerate() {
            let col_x = pad_x + (ci as f64) * (col_w + col_gap);
            let mut cy = band_start_y;
            for card in col.cards.iter().filter(|k| &k.release == bkey) {
                let (tlines, ch) = measure_card(card);
                placed_cards.push(PlacedKanbanCard {
                    raw: card.clone(),
                    _col_idx: ci,
                    title_lines: tlines,
                    rect: Rect {
                        x: round4(col_x + 10.0),
                        y: round4(cy),
                        w: round4(col_w - 20.0),
                        h: ch,
                    },
                });
                cy += ch + card_gap_y;
            }
            band_max_h = band_max_h.max(cy - band_start_y);
        }

        if band_max_h < 1.0 && bkey.is_some() {
            band_max_h = 28.0;
        }
        cur_y = band_start_y + band_max_h + if bi + 1 < band_keys.len() { 6.0 } else { 8.0 };
    }

    let board_h = (cur_y - board_top).max(hdr_h + 72.0);
    let mut placed_cols = Vec::with_capacity(diagram.columns.len());
    for (ci, col) in diagram.columns.iter().enumerate() {
        let col_x = round4(pad_x + (ci as f64) * (col_w + col_gap));
        placed_cols.push(PlacedKanbanCol {
            col_idx: ci,
            title: col.title.clone(),
            wip_limit: col.wip_limit,
            card_count: col.cards.len(),
            over_wip: col.is_over_wip(),
            color: col.color.unwrap_or_else(|| phase_by_index(ci)),
            band_rect: Rect {
                x: col_x,
                y: board_top,
                w: col_w,
                h: round4(board_h),
            },
            header_rect: Rect {
                x: col_x,
                y: board_top,
                w: col_w,
                h: hdr_h,
            },
        });
    }

    let svg_w = ceil4(
        pad_x * 2.0
            + (diagram.columns.len() as f64) * col_w
            + (diagram.columns.len().saturating_sub(1) as f64) * col_gap,
    )
    .max(460.0);
    let svg_h = ceil4(board_top + board_h + 24.0);

    KanbanLayout {
        svg_w,
        svg_h,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        cols: placed_cols,
        cards: placed_cards,
        release_cuts,
    }
}

fn render_kanban_svg_inner(
    diagram: &KanbanDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, KanbanLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_kanban(diagram, resolved.density);

    let seq = next_svg_seq();
    let root_id = format!("kanban-{}-{seq}", slugify(&diagram.id, "kanban"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());

    let mut out = String::with_capacity(4096 + (layout.cols.len() + layout.cards.len()) * 384);
    write_svg_preamble(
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
            title: layout.title.as_deref().unwrap_or("Kanban Board"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Kanban workflow and story map board."),
            css: &base_css,
        },
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');

    write_svg_header_text(
        &mut out,
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        24.0,
    );

    // Columns
    for col in &layout.cols {
        let pal = phase_palette(col.color);
        let br = col.band_rect;
        let hr = col.header_rect;
        let _ = writeln!(out, "<g class=\"kanban-col\" data-col=\"{}\">", col.col_idx);
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"9\" fill=\"var(--sc-zone-fill)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_num(br.x),
            fmt_num(br.y),
            fmt_num(br.w),
            fmt_num(br.h)
        );
        let hdr_pal = if col.over_wip {
            tone_palette(EditorialTone::Focal)
        } else {
            pal
        };
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"9\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"/>",
            fmt_num(hr.x),
            fmt_num(hr.y),
            fmt_num(hr.w),
            fmt_num(hr.h),
            hdr_pal.fill,
            hdr_pal.stroke
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"12.5\" font-weight=\"700\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(hr.x + 12.0),
            fmt_num(hr.y + hr.h * 0.5),
            hdr_pal.text,
            esc_xml(&col.title)
        );

        let wip_txt = match col.wip_limit {
            Some(lim) if col.over_wip => format!("WIP: {}/{} !", col.card_count, lim),
            Some(lim) => format!("WIP {}/{}", col.card_count, lim),
            None => format!("{}", col.card_count),
        };
        let pw = ceil4(text_width(&wip_txt, 9.5, true, 0.0) + 14.0).max(24.0);
        let (pfill, pstroke, ptext) = if col.over_wip {
            (
                "var(--sc-badge-fill)",
                "var(--sc-badge-stroke)",
                "var(--sc-badge-text)",
            )
        } else {
            (hdr_pal.pill_fill, hdr_pal.tag_stroke, hdr_pal.sub_text)
        };
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"20\" rx=\"10\" fill=\"{pfill}\" stroke=\"{pstroke}\" stroke-width=\"0.9\"/>",
            fmt_num(hr.x + hr.w - pw - 10.0),
            fmt_num(hr.y + hr.h * 0.5 - 10.0),
            fmt_num(pw)
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{ptext}\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(hr.x + hr.w - pw * 0.5 - 10.0),
            fmt_num(hr.y + hr.h * 0.5),
            esc_xml(&wip_txt)
        );
        out.push_str("</g>\n");
    }

    // Release cut lines spanning across columns
    for cut in &layout.release_cuts {
        let x1 = 16.0;
        let x2 = layout.svg_w - 16.0;
        let lbl = if cut.label.to_ascii_lowercase().starts_with("release") {
            cut.label.clone()
        } else {
            format!("Release: {}", cut.label)
        };
        let lw = ceil4(text_width(&lbl, 9.5, true, 0.0) + 18.0);
        out.push_str("<g class=\"kanban-release-cut\">\n");
        let _ = writeln!(
            out,
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-link-stroke)\" stroke-width=\"1.4\" stroke-dasharray=\"6 4\"/>",
            fmt_num(x1),
            fmt_num(cut.y),
            fmt_num(x2),
            fmt_num(cut.y)
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"18\" rx=\"9\" fill=\"var(--sc-tone-link-fill)\" stroke=\"var(--sc-tone-link-stroke)\" stroke-width=\"1\"/>",
            fmt_num(28.0),
            fmt_num(cut.y - 9.0),
            fmt_num(lw)
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-tone-link-text)\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(28.0 + lw * 0.5),
            fmt_num(cut.y),
            esc_xml(&lbl)
        );
        out.push_str("</g>\n");
    }

    // Cards
    for card in &layout.cards {
        let r = card.rect;
        let pal = if card.raw.blocked {
            tone_palette(EditorialTone::Focal)
        } else if let Some(t) = card.raw.tone {
            tone_palette(t)
        } else {
            tone_palette(EditorialTone::Default)
        };
        let stroke_w = if card.raw.blocked { "1.6" } else { "1.1" };
        let _ = writeln!(
            out,
            "<g class=\"kanban-card\" data-id=\"{}\" data-blocked=\"{}\">",
            esc_xml(&card.raw.id),
            card.raw.blocked
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{stroke_w}\"/>",
            fmt_num(r.x),
            fmt_num(r.y),
            fmt_num(r.w),
            fmt_num(r.h),
            pal.fill,
            pal.stroke
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9\" font-weight=\"600\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(r.x + 10.0),
            fmt_num(r.y + 12.0),
            pal.sub_text,
            esc_xml(&card.raw.id)
        );
        if card.raw.blocked {
            let _ = writeln!(
                out,
                "  <rect x=\"{}\" y=\"{}\" width=\"54\" height=\"14\" rx=\"4\" fill=\"var(--sc-badge-fill)\" stroke=\"var(--sc-badge-stroke)\" stroke-width=\"0.8\"/>",
                fmt_num(r.x + r.w - 62.0),
                fmt_num(r.y + 5.0)
            );
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-badge-text)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">BLOCKED</text>",
                fmt_num(r.x + r.w - 35.0),
                fmt_num(r.y + 12.0)
            );
        }

        let mut ty = r.y + 27.0;
        for line in &card.title_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(r.x + 10.0),
                fmt_num(ty),
                pal.text,
                esc_xml(line)
            );
            ty += 15.0;
        }

        // Bottom tags & owner pills
        let owner_reserve = card
            .raw
            .owner
            .as_deref()
            .map(|o| text_width(&format!("@{o}"), 9.0, true, 0.0) + 8.0)
            .unwrap_or(0.0);
        let mut px = r.x + 10.0;
        let py = r.y + r.h - 20.0;
        for tag in &card.raw.tags {
            let tw = ceil4(text_width(tag, 8.5, true, 0.0) + 12.0);
            if px + tw > r.x + r.w - 10.0 - owner_reserve {
                break;
            }
            let _ = writeln!(
                out,
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"var(--sc-pill-zone-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"0.7\"/>",
                fmt_num(px),
                fmt_num(py),
                fmt_num(tw)
            );
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"8.5\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(px + tw * 0.5),
                fmt_num(py + 7.0),
                esc_xml(tag)
            );
            px += tw + 5.0;
        }
        if let Some(ref owner) = card.raw.owner {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9\" font-family=\"{FONT_MONO}\" text-anchor=\"end\" dominant-baseline=\"central\">@{}</text>",
                fmt_num(r.x + r.w - 10.0),
                fmt_num(py + 7.0),
                esc_xml(owner)
            );
        }
        out.push_str("</g>\n");
    }

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

/// Render a [`KanbanDiagram`] as a standalone SVG wrapped in [`BuiltSvg`].
pub fn render_kanban_svg(
    diagram: &KanbanDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_kanban_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

/// Render a [`KanbanDiagram`] as a self-contained editorial HTML report page.
pub fn render_kanban_html(
    diagram: &KanbanDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, _) = render_kanban_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Kanban Board");
    let total_cards: usize = diagram.columns.iter().map(|c| c.cards.len()).sum();
    let blocked_cards: usize = diagram
        .columns
        .iter()
        .flat_map(|c| c.cards.iter())
        .filter(|k| k.blocked)
        .count();
    let over_wip_cols = diagram.columns.iter().filter(|c| c.is_over_wip()).count();

    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} columns · {} cards · {} blocked · {} over WIP",
                diagram.columns.len(),
                total_cards,
                blocked_cards,
                over_wip_cols
            )
        });

    let metrics = vec![
        html_metric("Columns", diagram.columns.len(), Some(format!("{over_wip_cols} over WIP")), over_wip_cols > 0),
        html_metric("Cards", total_cards, Some(format!("{blocked_cards} blocked")), blocked_cards > 0),
        html_metric("Releases", diagram.releases.len(), None, false),
    ];

    let mut rows = Vec::new();
    for col in &diagram.columns {
        for card in &col.cards {
            rows.push(vec![
                col.title.clone(),
                card.id.clone(),
                card.title.clone(),
                card.release.clone().unwrap_or_else(|| "—".into()),
                card.owner.clone().unwrap_or_else(|| "—".into()),
                if card.blocked {
                    "BLOCKED".into()
                } else if card.tags.is_empty() {
                    "—".into()
                } else {
                    card.tags.join(", ")
                },
            ]);
        }
    }

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · KANBAN & STORY MAP",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!("{} columns · {} cards", diagram.columns.len(), total_cards),
            svg: &built.svg,
            metrics,
            table_heading: "Board items",
            table_headers: &["Column", "ID", "Title", "Release", "Owner", "Status / Tags"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

/// Build an Excalidraw v2 document for a [`KanbanDiagram`].
pub fn build_kanban_excalidraw_doc(
    diagram: &KanbanDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_kanban(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x4b41_4e42_414e_3031, pal.paper.clone());

    finish_excalidraw_paper(&mut doc, "kb", layout.svg_w, layout.svg_h, &pal);
    draw_excalidraw_header(
        &mut doc,
        "kb",
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        layout.svg_w,
        &pal,
    );

    for col in &layout.cols {
        let ht = if col.over_wip {
            &pal.tone_focal
        } else {
            pal.phase(col.color)
        };
        let br = col.band_rect;
        let hr = col.header_rect;
        doc.rect(
            format!("kb-col-band-{}", col.col_idx),
            br.x,
            br.y,
            br.w,
            br.h,
            &pal.zone_stroke,
            &pal.zone_fill,
        )
        .stroke_width(1.0);
        let hid = format!("kb-col-hdr-{}", col.col_idx);
        let htid = format!("kb-col-txt-{}", col.col_idx);
        let wip_str = match col.wip_limit {
            Some(lim) if col.over_wip => format!(" [WIP {}/{}!]", col.card_count, lim),
            Some(lim) => format!(" [WIP {}/{}]", col.card_count, lim),
            None => format!(" ({})", col.card_count),
        };
        doc.rect(hid.clone(), hr.x, hr.y, hr.w, hr.h, &ht.stroke, &ht.fill)
            .stroke_width(1.3)
            .bind_text(htid.clone());
        doc.text(
            htid,
            hr.x + 8.0,
            hr.y + 6.0,
            (hr.w - 16.0).max(20.0),
            (hr.h - 12.0).max(16.0),
            format!("{}{wip_str}", col.title),
            11.5,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&hid),
        );
    }

    for (ri, cut) in layout.release_cuts.iter().enumerate() {
        doc.line(
            format!("kb-cut-{ri}"),
            16.0,
            cut.y,
            layout.svg_w - 16.0,
            cut.y,
            &pal.tone_link.stroke,
            1.4,
            "dashed",
        );
        let cid = format!("kb-cut-pill-{ri}");
        let ctid = format!("kb-cut-txt-{ri}");
        let lbl = if cut.label.to_ascii_lowercase().starts_with("release") {
            cut.label.clone()
        } else {
            format!("Release: {}", cut.label)
        };
        let lw = ceil4(text_width(&lbl, 9.5, true, 0.0) + 18.0);
        doc.rect(
            cid.clone(),
            28.0,
            cut.y - 9.0,
            lw,
            18.0,
            &pal.tone_link.stroke,
            &pal.tone_link.fill,
        )
        .stroke_width(1.0)
        .bind_text(ctid.clone());
        doc.text(
            ctid,
            32.0,
            cut.y - 7.0,
            (lw - 8.0).max(20.0),
            14.0,
            lbl,
            9.5,
            3,
            "center",
            "middle",
            &pal.tone_link.text,
            Some(&cid),
        );
    }

    for (ci, card) in layout.cards.iter().enumerate() {
        let ht = if card.raw.blocked {
            &pal.tone_focal
        } else {
            pal.resolve_tone_or_phase(card.raw.tone, None)
        };
        let r = card.rect;
        let cid = format!("kb-card-{ci}");
        let tid = format!("kb-card-txt-{ci}");
        let mut body = format!(
            "{}{}\n{}",
            card.raw.id,
            if card.raw.blocked { " [BLOCKED]" } else { "" },
            card.title_lines.join("\n")
        );
        let mut meta = Vec::new();
        if !card.raw.tags.is_empty() {
            meta.push(card.raw.tags.join(", "));
        }
        if let Some(ref o) = card.raw.owner {
            meta.push(format!("@{o}"));
        }
        if !meta.is_empty() {
            body.push('\n');
            body.push_str(&meta.join(" · "));
        }
        doc.rect(cid.clone(), r.x, r.y, r.w, r.h, &ht.stroke, &ht.fill)
            .stroke_width(if card.raw.blocked { 1.6 } else { 1.1 })
            .bind_text(tid.clone());
        doc.text(
            tid,
            r.x + 8.0,
            r.y + 6.0,
            (r.w - 16.0).max(20.0),
            (r.h - 12.0).max(16.0),
            body,
            10.5,
            2,
            "left",
            "middle",
            &ht.text,
            Some(&cid),
        );
    }

    Ok(doc)
}

/// Serialize a [`KanbanDiagram`] to Excalidraw v2 JSON.
pub fn render_kanban_excalidraw(
    diagram: &KanbanDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_kanban_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// 5. Loop / Flywheel Diagram
// ============================================================================

fn default_loop_kind() -> String {
    "loop".to_string()
}

/// Optional central hub inside a [`LoopDiagram`] flywheel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopHub {
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
}

/// A step node positioned along the perimeter of a [`LoopDiagram`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopStep {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<EditorialPhaseColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
}

/// A directional transition edge between two steps in a [`LoopDiagram`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopEdge {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Circular loop / compounding flywheel diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopDiagram {
    #[serde(default = "default_loop_kind")]
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hub: Option<LoopHub>,
    pub steps: Vec<LoopStep>,
    #[serde(default)]
    pub edges: Vec<LoopEdge>,
}

fn ensure_loop_step(
    raw_ref: &str,
    steps: &mut Vec<LoopStep>,
    id_set: &mut BTreeSet<String>,
    label_to_id: &mut BTreeMap<String, String>,
) -> Option<String> {
    let (clean, attrs) = extract_bracket_attrs(raw_ref.trim());
    let mut sub = None;
    let mut color = None;
    let mut tone = None;
    for (k, v) in attrs {
        match k.as_str() {
            "sub" | "subtitle" | "note" => sub = v,
            "color" | "phase" => color = v.as_deref().and_then(EditorialPhaseColor::parse_alias),
            "tone" => tone = v.as_deref().and_then(EditorialTone::parse_alias),
            _ => {}
        }
    }

    let (maybe_id, label) = parse_id_and_label(&clean);
    if label.is_empty() && maybe_id.is_none() {
        return None;
    }

    // Match existing step by explicit ID first, then by case-insensitive label
    if let Some(ref eid) = maybe_id {
        if id_set.contains(eid) {
            if let Some(st) = steps.iter_mut().find(|s| &s.id == eid) {
                if st.subtitle.is_none() && sub.is_some() {
                    st.subtitle = sub;
                }
                if st.color.is_none() && color.is_some() {
                    st.color = color;
                }
                if st.tone.is_none() && tone.is_some() {
                    st.tone = tone;
                }
            }
            return Some(eid.clone());
        }
    }
    if maybe_id.is_none() {
        if id_set.contains(&label) {
            return Some(label);
        }
        let lkey = label.to_ascii_lowercase();
        if let Some(existing_id) = label_to_id.get(&lkey) {
            return Some(existing_id.clone());
        }
    }

    let final_label = if label.is_empty() {
        maybe_id.clone().unwrap_or_default()
    } else {
        label
    };
    let raw_id = maybe_id.unwrap_or_else(|| slugify_ident(&final_label, "step", "s_"));
    let final_id = unique_id(&raw_id, id_set);
    label_to_id
        .entry(final_label.to_ascii_lowercase())
        .or_insert_with(|| final_id.clone());
    steps.push(LoopStep {
        id: final_id.clone(),
        label: final_label,
        subtitle: sub,
        color,
        tone,
    });
    Some(final_id)
}

fn auto_close_loop_edges(steps: &[LoopStep]) -> Vec<LoopEdge> {
    if steps.len() < 2 {
        return Vec::new();
    }
    (0..steps.len())
        .map(|i| LoopEdge {
            from: steps[i].id.clone(),
            to: steps[(i + 1) % steps.len()].id.clone(),
            label: None,
        })
        .collect()
}

/// Parse a `loop` or `flywheel` DSL block into a [`LoopDiagram`].
pub fn parse_mermaid_loop(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<LoopDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let hdr = scan_header(&lines, &["loop", "flywheel"], "Loop")?;

    let mut title = hdr.title;
    let mut subtitle = hdr.subtitle;
    let mut hub: Option<LoopHub> = None;
    let mut steps: Vec<LoopStep> = Vec::new();
    let mut id_set = BTreeSet::new();
    let mut label_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut edges: Vec<LoopEdge> = Vec::new();

    for (idx, raw) in lines.iter().enumerate().skip(hdr.header_idx + 1) {
        let (code, _) = strip_inline_comment(raw);
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if parse_title_or_subtitle_line(trimmed, &mut title, &mut subtitle) {
            continue;
        }

        if let Some(rest) = strip_statement_keyword(trimmed, "hub") {
            let (clean, attrs) = extract_bracket_attrs(rest);
            let mut hsub = None;
            for (k, v) in attrs {
                if k == "sub" || k == "subtitle" {
                    hsub = v;
                }
            }
            if let Some(pipe) = clean.find('|') {
                let ht = strip_quotes(clean[..pipe].trim());
                let hs = strip_quotes(clean[pipe + 1..].trim());
                if !ht.is_empty() {
                    hub = Some(LoopHub {
                        title: ht,
                        subtitle: if hs.is_empty() { hsub } else { Some(hs) },
                    });
                }
            } else {
                let parts = split_quoted_delims(&clean, &[';']);
                let ht = parts
                    .first()
                    .map(|s| strip_quotes(s))
                    .unwrap_or_default();
                if !ht.is_empty() {
                    hub = Some(LoopHub {
                        title: ht,
                        subtitle: hsub,
                    });
                }
            }
            continue;
        }

        // Edge syntax: `lhs ->|label| rhs` or `lhs --> rhs : label`
        if let Some(arrow_pos) = trimmed.find("-->").or_else(|| trimmed.find("->")) {
            let arrow_len = if trimmed[arrow_pos..].starts_with("-->") {
                3
            } else {
                2
            };
            let lhs = trimmed[..arrow_pos].trim();
            let rhs_all = trimmed[arrow_pos + arrow_len..].trim();
            let (rhs, edge_label) = if let Some(after_pipe) = rhs_all.strip_prefix('|') {
                if let Some(end_pipe) = after_pipe.find('|') {
                    let lbl = strip_quotes(after_pipe[..end_pipe].trim());
                    (
                        after_pipe[end_pipe + 1..].trim(),
                        if lbl.is_empty() { None } else { Some(lbl) },
                    )
                } else {
                    (rhs_all, None)
                }
            } else if let Some(colon) = find_colon_outside_quotes(rhs_all) {
                let lbl = strip_quotes(rhs_all[colon + 1..].trim());
                (
                    rhs_all[..colon].trim(),
                    if lbl.is_empty() { None } else { Some(lbl) },
                )
            } else {
                (rhs_all, None)
            };

            let Some(from_id) = ensure_loop_step(lhs, &mut steps, &mut id_set, &mut label_to_id)
            else {
                return Err(format!("Line {}: invalid loop edge source.", idx + 1));
            };
            let Some(to_id) = ensure_loop_step(rhs, &mut steps, &mut id_set, &mut label_to_id)
            else {
                return Err(format!("Line {}: invalid loop edge target.", idx + 1));
            };
            edges.push(LoopEdge {
                from: from_id,
                to: to_id,
                label: edge_label,
            });
            continue;
        }

        // Shorthand step line: `step "Title" [sub:"..."]` or `1 "Title"`
        let step_body = strip_statement_keyword(trimmed, "step").unwrap_or(trimmed);
        if ensure_loop_step(step_body, &mut steps, &mut id_set, &mut label_to_id).is_some() {
            continue;
        }

        return Err(format!(
            "Line {}: unrecognized loop statement \"{trimmed}\".",
            idx + 1
        ));
    }

    if steps.len() < 2 {
        return Err("Loop diagram must define at least two steps.".to_string());
    }
    if edges.is_empty() {
        edges = auto_close_loop_edges(&steps);
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }
    let id = slugify(
        title
            .as_deref()
            .or_else(|| hub.as_ref().map(|h| h.title.as_str()))
            .unwrap_or("loop"),
        "loop",
    );

    Ok(LoopDiagram {
        kind: default_loop_kind(),
        id,
        title,
        subtitle,
        hub,
        steps,
        edges,
    })
}

/// Parse a `serde_json::Value` into a [`LoopDiagram`].
pub fn parse_json_loop_value(val: &Value) -> Result<LoopDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Loop JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if !matches!(kind, "loop" | "flywheel") {
            return Err(format!("Expected kind=\"loop\", got \"{kind}\"."));
        }
    }
    let title = non_empty(obj.get("title").and_then(Value::as_str).map(str::to_string));
    let subtitle = non_empty(obj.get("subtitle").and_then(Value::as_str).map(str::to_string));

    let hub = match obj.get("hub") {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(LoopHub {
            title: s.trim().to_string(),
            subtitle: None,
        }),
        Some(Value::Object(ho)) => {
            let ht = ho
                .get("title")
                .or_else(|| ho.get("label"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            ht.map(|t| LoopHub {
                title: t,
                subtitle: non_empty(ho.get("subtitle").and_then(Value::as_str).map(str::to_string)),
            })
        }
        _ => None,
    };

    let raw_steps = obj
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| "Loop JSON must contain a \"steps\" array.".to_string())?;
    if raw_steps.len() < 2 {
        return Err("Loop JSON must contain at least two steps.".to_string());
    }

    let mut id_set = BTreeSet::new();
    let mut label_to_id: BTreeMap<String, String> = BTreeMap::new();
    let mut steps = Vec::with_capacity(raw_steps.len());

    for (si, sv) in raw_steps.iter().enumerate() {
        if let Some(s) = sv.as_str() {
            ensure_loop_step(s, &mut steps, &mut id_set, &mut label_to_id);
            continue;
        }
        let so = sv
            .as_object()
            .ok_or_else(|| format!("Loop step[{si}] must be a string or object."))?;
        let label = so
            .get("label")
            .or_else(|| so.get("title"))
            .or_else(|| so.get("name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let explicit_id = so
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let final_label = label
            .or_else(|| explicit_id.clone())
            .ok_or_else(|| format!("Loop step[{si}] must have id or label."))?;
        let raw_id = explicit_id.unwrap_or_else(|| slugify_ident(&final_label, "step", "s_"));
        let final_id = unique_id(&raw_id, &mut id_set);
        label_to_id
            .entry(final_label.to_ascii_lowercase())
            .or_insert_with(|| final_id.clone());
        let sub = non_empty(so.get("subtitle").and_then(Value::as_str).map(str::to_string));
        let color = so
            .get("color")
            .and_then(Value::as_str)
            .and_then(EditorialPhaseColor::parse_alias);
        let tone = so
            .get("tone")
            .and_then(Value::as_str)
            .and_then(EditorialTone::parse_alias);
        steps.push(LoopStep {
            id: final_id,
            label: final_label,
            subtitle: sub,
            color,
            tone,
        });
    }

    let resolve_ref = |raw: &str| -> Option<String> {
        let t = raw.trim();
        if id_set.contains(t) {
            Some(t.to_string())
        } else {
            label_to_id.get(&t.to_ascii_lowercase()).cloned()
        }
    };

    let mut edges = Vec::new();
    if let Some(raw_edges) = obj.get("edges").and_then(Value::as_array) {
        for (ei, ev) in raw_edges.iter().enumerate() {
            let eo = ev
                .as_object()
                .ok_or_else(|| format!("Loop edge[{ei}] must be an object."))?;
            let from_raw = eo
                .get("from")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("Loop edge[{ei}] is missing \"from\"."))?;
            let to_raw = eo
                .get("to")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("Loop edge[{ei}] is missing \"to\"."))?;
            let from = resolve_ref(from_raw).ok_or_else(|| {
                format!("Loop edge[{ei}] references unknown step \"{from_raw}\".")
            })?;
            let to = resolve_ref(to_raw).ok_or_else(|| {
                format!("Loop edge[{ei}] references unknown step \"{to_raw}\".")
            })?;
            let label = non_empty(eo.get("label").and_then(Value::as_str).map(str::to_string));
            edges.push(LoopEdge { from, to, label });
        }
    }
    if edges.is_empty() {
        edges = auto_close_loop_edges(&steps);
    }

    let id = non_empty(obj.get("id").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| slugify(title.as_deref().unwrap_or("loop"), "loop"));

    Ok(LoopDiagram {
        kind: default_loop_kind(),
        id,
        title,
        subtitle,
        hub,
        steps,
        edges,
    })
}

/// Parse a JSON string into a [`LoopDiagram`].
pub fn parse_json_loop(input: &str) -> Result<LoopDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid loop JSON input: {e}"))?;
    parse_json_loop_value(&val)
}

#[derive(Debug, Clone)]
struct PlacedLoopStep {
    idx: usize,
    raw: LoopStep,
    color: EditorialPhaseColor,
    angle: f64,
    cx: f64,
    cy: f64,
    rect: Rect,
    title_lines: Vec<String>,
    sub_lines: Vec<String>,
}

#[derive(Debug, Clone)]
struct RoutedLoopArc {
    from_idx: usize,
    to_idx: usize,
    label: Option<String>,
    start: Point,
    ctrl: Point,
    end: Point,
    pill_rect: Option<Rect>,
}

struct LoopLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    cx: f64,
    cy: f64,
    ring_r: f64,
    hub_r: f64,
    hub_title_lines: Vec<String>,
    hub_sub_lines: Vec<String>,
    steps: Vec<PlacedLoopStep>,
    arcs: Vec<RoutedLoopArc>,
}

/// Clip a ray starting at `(cx, cy)` toward `(tx, ty)` to exit the perimeter of `rect` + `pad`.
fn clip_ray_to_rect_border(rect: Rect, tx: f64, ty: f64, pad: f64) -> Point {
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    let dx = tx - cx;
    let dy = ty - cy;
    let hw = rect.w * 0.5 + pad;
    let hh = rect.h * 0.5 + pad;
    let sx = if dx.abs() > 1e-6 { hw / dx.abs() } else { f64::INFINITY };
    let sy = if dy.abs() > 1e-6 { hh / dy.abs() } else { f64::INFINITY };
    let t = sx.min(sy).min(1.0);
    Point {
        x: round4(cx + dx * t),
        y: round4(cy + dy * t),
    }
}

fn layout_loop(diagram: &LoopDiagram, density: LayoutDensity) -> LoopLayout {
    let scale = density_scale(density);
    let header_top = header_band_height(diagram.title.as_deref(), diagram.subtitle.as_deref());
    let n = diagram.steps.len().max(2);

    let card_w = round4(154.0 * scale).clamp(132.0, 184.0);
    let max_chars = ((card_w - 22.0) / 6.3).floor().max(14.0) as usize;

    let mut step_meta = Vec::with_capacity(n);
    let mut max_card_h = 56.0_f64;
    for st in &diagram.steps {
        let tlines = wrap_text(&st.label, max_chars, 2);
        let slines = st
            .subtitle
            .as_deref()
            .map(|s| wrap_text(s, max_chars + 2, 2))
            .unwrap_or_default();
        let ch = ceil4(
            18.0 + (tlines.len() as f64) * 15.0
                + if slines.is_empty() {
                    0.0
                } else {
                    (slines.len() as f64) * 12.5 + 4.0
                }
                + 10.0,
        )
        .max(54.0);
        max_card_h = max_card_h.max(ch);
        step_meta.push((tlines, slines, ch));
    }

    let hub_r = if diagram.hub.is_some() {
        round4(68.0 * scale).clamp(58.0, 82.0)
    } else {
        round4(44.0 * scale)
    };
    let hub_title_lines = diagram
        .hub
        .as_ref()
        .map(|h| wrap_text(&h.title, 15, 3))
        .unwrap_or_default();
    let hub_sub_lines = diagram
        .hub
        .as_ref()
        .and_then(|h| h.subtitle.as_deref())
        .map(|s| wrap_text(s, 18, 2))
        .unwrap_or_default();

    // Compute minimum ring radius that prevents card-card and card-hub overlaps
    let half_sin = (PI / (n as f64)).sin().max(0.22);
    let min_chord = card_w.hypot(max_card_h) + round4(36.0 * scale);
    let mut ring_r = (min_chord / (2.0 * half_sin))
        .max(hub_r + max_card_h * 0.5 + 44.0)
        .max(168.0);

    // Iteratively expand ring_r if any card overlaps another card or the central hub box
    for _ in 0..24 {
        let hub_rect = Rect {
            x: -hub_r - 12.0,
            y: -hub_r - 12.0,
            w: (hub_r + 12.0) * 2.0,
            h: (hub_r + 12.0) * 2.0,
        };
        let rects: Vec<Rect> = (0..n)
            .map(|i| {
                let ang = -PI * 0.5 + 2.0 * PI * (i as f64) / (n as f64);
                let sx = ring_r * ang.cos();
                let sy = ring_r * ang.sin();
                let ch = step_meta[i].2;
                Rect {
                    x: sx - card_w * 0.5,
                    y: sy - ch * 0.5,
                    w: card_w,
                    h: ch,
                }
            })
            .collect();
        let mut conflict = false;
        for i in 0..n {
            if diagram.hub.is_some() && rects_overlap(rects[i], hub_rect, 8.0) {
                conflict = true;
                break;
            }
            for j in (i + 1)..n {
                if rects_overlap(rects[i], rects[j], 20.0) {
                    conflict = true;
                    break;
                }
            }
            if conflict {
                break;
            }
        }
        if !conflict {
            break;
        }
        ring_r += 18.0;
    }

    let pad_outer = 96.0;
    let cx = round4(ring_r + card_w * 0.5 + pad_outer);
    let cy = round4(header_top + ring_r + max_card_h * 0.5 + pad_outer * 0.72);
    let svg_w = ceil4(cx * 2.0).max(520.0);
    let svg_h = ceil4(cy + ring_r + max_card_h * 0.5 + pad_outer * 0.72).max(460.0);

    let mut placed_steps = Vec::with_capacity(n);
    let mut id_to_idx: BTreeMap<String, usize> = BTreeMap::new();
    for (i, (st, (tlines, slines, ch))) in diagram.steps.iter().zip(step_meta).enumerate() {
        let ang = -PI * 0.5 + 2.0 * PI * (i as f64) / (n as f64);
        let sx = round4(cx + ring_r * ang.cos());
        let sy = round4(cy + ring_r * ang.sin());
        let rect = Rect {
            x: round4(sx - card_w * 0.5),
            y: round4(sy - ch * 0.5),
            w: card_w,
            h: ch,
        };
        id_to_idx.insert(st.id.clone(), i);
        placed_steps.push(PlacedLoopStep {
            idx: i,
            raw: st.clone(),
            color: st.color.unwrap_or_else(|| phase_by_index(i)),
            angle: ang,
            cx: sx,
            cy: sy,
            rect,
            title_lines: tlines,
            sub_lines: slines,
        });
    }

    let mut placed_pills: Vec<Rect> = Vec::new();
    let mut routed_arcs = Vec::with_capacity(diagram.edges.len());

    for e in &diagram.edges {
        let Some(&u) = id_to_idx.get(&e.from) else {
            continue;
        };
        let Some(&v) = id_to_idx.get(&e.to) else {
            continue;
        };
        let su = &placed_steps[u];
        let sv = &placed_steps[v];

        let is_adjacent_cw = (u + 1) % n == v;
        let (start, ctrl, end, label_anchor) = if u == v {
            let dir_x = (su.cx - cx) / ring_r.max(1.0);
            let dir_y = (su.cy - cy) / ring_r.max(1.0);
            let p_out = Point {
                x: round4(su.cx + dir_x * (card_w * 0.5 + 38.0)),
                y: round4(su.cy + dir_y * (su.rect.h * 0.5 + 38.0)),
            };
            let s = clip_ray_to_rect_border(su.rect, p_out.x, p_out.y, 2.0);
            (s, p_out, s, p_out)
        } else if is_adjacent_cw {
            let mut da = sv.angle - su.angle;
            if da <= 0.0 {
                da += 2.0 * PI;
            }
            let mid_ang = su.angle + da * 0.5;
            // Bow outward slightly beyond ring_r for crisp flywheel curvature
            let bow_r = ring_r / (da * 0.5).cos().max(0.45) * 0.96;
            let bow_pt = Point {
                x: round4(cx + bow_r * mid_ang.cos()),
                y: round4(cy + bow_r * mid_ang.sin()),
            };
            let start = clip_ray_to_rect_border(su.rect, bow_pt.x, bow_pt.y, 2.0);
            let end = clip_ray_to_rect_border(sv.rect, bow_pt.x, bow_pt.y, 4.0);
            // Quadratic Bezier midpoint at t=0.5: 0.25*S + 0.5*C + 0.25*E
            let mid = Point {
                x: round4(0.25 * start.x + 0.5 * bow_pt.x + 0.25 * end.x),
                y: round4(0.25 * start.y + 0.5 * bow_pt.y + 0.25 * end.y),
            };
            let outward_pt = Point {
                x: round4(mid.x + mid_ang.cos() * 14.0),
                y: round4(mid.y + mid_ang.sin() * 14.0),
            };
            (start, bow_pt, end, outward_pt)
        } else {
            // Non-adjacent chord: curve gently around the hub without cutting through center
            let mx = (su.cx + sv.cx) * 0.5;
            let my = (su.cy + sv.cy) * 0.5;
            let vx = mx - cx;
            let vy = my - cy;
            let vlen = vx.hypot(vy);
            let (nx, ny) = if vlen > 1.0 {
                (vx / vlen, vy / vlen)
            } else {
                let dx = sv.cx - su.cx;
                let dy = sv.cy - su.cy;
                let dlen = dx.hypot(dy).max(1.0);
                (-dy / dlen, dx / dlen)
            };
            let ctrl_r = (hub_r + 36.0).max(vlen + 32.0);
            let ctrl = Point {
                x: round4(cx + nx * ctrl_r),
                y: round4(cy + ny * ctrl_r),
            };
            let start = clip_ray_to_rect_border(su.rect, ctrl.x, ctrl.y, 2.0);
            let end = clip_ray_to_rect_border(sv.rect, ctrl.x, ctrl.y, 4.0);
            let mid = Point {
                x: round4(0.25 * start.x + 0.5 * ctrl.x + 0.25 * end.x),
                y: round4(0.25 * start.y + 0.5 * ctrl.y + 0.25 * end.y),
            };
            (start, ctrl, end, mid)
        };

        let pill_rect = e.label.as_deref().filter(|s| !s.is_empty()).map(|lbl| {
            let pw = ceil4(text_width(lbl, 9.5, false, 0.0) + 14.0).max(32.0);
            let ph = 18.0;
            let mut chosen = Rect {
                x: round4((label_anchor.x - pw * 0.5).clamp(8.0, svg_w - pw - 8.0)),
                y: round4((label_anchor.y - ph * 0.5).clamp(8.0, svg_h - ph - 8.0)),
                w: pw,
                h: ph,
            };
            let hub_guard = Rect {
                x: cx - hub_r - 4.0,
                y: cy - hub_r - 4.0,
                w: (hub_r + 4.0) * 2.0,
                h: (hub_r + 4.0) * 2.0,
            };
            for (dx, dy) in [
                (0.0, 0.0),
                (0.0, -18.0),
                (0.0, 18.0),
                (-22.0, 0.0),
                (22.0, 0.0),
                (0.0, -32.0),
                (0.0, 32.0),
            ] {
                let cand = Rect {
                    x: round4((label_anchor.x + dx - pw * 0.5).clamp(8.0, svg_w - pw - 8.0)),
                    y: round4((label_anchor.y + dy - ph * 0.5).clamp(8.0, svg_h - ph - 8.0)),
                    w: pw,
                    h: ph,
                };
                if placed_steps.iter().all(|s| !rects_overlap(cand, s.rect, 4.0))
                    && placed_pills.iter().all(|p| !rects_overlap(cand, *p, 3.0))
                    && (diagram.hub.is_none() || !rects_overlap(cand, hub_guard, 2.0))
                {
                    chosen = cand;
                    break;
                }
            }
            placed_pills.push(chosen);
            chosen
        });

        routed_arcs.push(RoutedLoopArc {
            from_idx: u,
            to_idx: v,
            label: e.label.clone(),
            start,
            ctrl,
            end,
            pill_rect,
        });
    }

    LoopLayout {
        svg_w,
        svg_h,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        cx,
        cy,
        ring_r,
        hub_r,
        hub_title_lines,
        hub_sub_lines,
        steps: placed_steps,
        arcs: routed_arcs,
    }
}

fn render_loop_svg_inner(
    diagram: &LoopDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, LoopLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_loop(diagram, resolved.density);

    let seq = next_svg_seq();
    let root_id = format!("loop-{}-{seq}", slugify(&diagram.id, "loop"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let arrow_id = format!("{root_id}-arrow");
    let prefix = format!("{root_id}-");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());

    let mut out = String::with_capacity(4096 + (layout.steps.len() + layout.arcs.len()) * 384);
    write_svg_preamble(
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
            title: layout.title.as_deref().unwrap_or("Flywheel Loop"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Reinforcing flywheel and feedback loop diagram."),
            css: &base_css,
        },
    );
    write_dot_grid_pattern(&mut out, &prefix, "0.4");
    let _ = writeln!(
        out,
        "  <marker id=\"{arrow_id}\" viewBox=\"0 0 10 10\" refX=\"8.5\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M 0 1.2 L 10 5 L 0 8.8 z\" fill=\"var(--sc-arrow)\"/></marker>"
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');
    let _ = writeln!(
        out,
        "<rect class=\"svg-grid\" width=\"100%\" height=\"100%\" fill=\"url(#{prefix}grid)\"/>"
    );

    write_svg_header_text(
        &mut out,
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        24.0,
    );

    // Subtle orbit guide ring
    let _ = writeln!(
        out,
        "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1.2\" stroke-dasharray=\"5 5\"/>",
        fmt_num(layout.cx),
        fmt_num(layout.cy),
        fmt_num(layout.ring_r)
    );

    // Central hub circle
    if diagram.hub.is_some() {
        let hp = tone_palette(EditorialTone::Link);
        out.push_str("<g class=\"loop-hub\">\n");
        let _ = writeln!(
            out,
            "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{}\" stroke-opacity=\"0.22\" stroke-width=\"6\"/>",
            fmt_num(layout.cx),
            fmt_num(layout.cy),
            fmt_num(layout.hub_r + 5.0),
            hp.stroke
        );
        let _ = writeln!(
            out,
            "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.8\"/>",
            fmt_num(layout.cx),
            fmt_num(layout.cy),
            fmt_num(layout.hub_r),
            hp.fill,
            hp.stroke
        );
        let total_lines = layout.hub_title_lines.len() + layout.hub_sub_lines.len();
        let start_y = layout.cy - ((total_lines as f64 - 1.0) * 14.0) * 0.5;
        let mut line_y = start_y;
        for line in &layout.hub_title_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"12.5\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(layout.cx),
                fmt_num(line_y),
                hp.text,
                esc_xml(line)
            );
            line_y += 15.0;
        }
        for sline in &layout.hub_sub_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(layout.cx),
                fmt_num(line_y),
                esc_xml(sline)
            );
            line_y += 13.0;
        }
        out.push_str("</g>\n");
    }

    // Directional arc arrows
    for arc in &layout.arcs {
        let _ = writeln!(
            out,
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\"><path class=\"edge-stroke\" d=\"M {} {} Q {} {}, {} {}\" fill=\"none\" stroke=\"var(--sc-arrow)\" stroke-width=\"2\" marker-end=\"url(#{arrow_id})\"/></g>",
            arc.from_idx,
            arc.to_idx,
            fmt_num(arc.start.x),
            fmt_num(arc.start.y),
            fmt_num(arc.ctrl.x),
            fmt_num(arc.ctrl.y),
            fmt_num(arc.end.x),
            fmt_num(arc.end.y),
        );
    }

    // Step cards
    const SERIES_VARS: [&str; 5] = [
        "var(--sc-series-1)",
        "var(--sc-series-2)",
        "var(--sc-series-3)",
        "var(--sc-series-4)",
        "var(--sc-series-5)",
    ];
    let is_focus = resolved
        .profile
        .as_ref()
        .is_some_and(|p| p.focus_mode || p.name == "editorial-focus");
    for step in &layout.steps {
        let (card_fill, card_stroke, badge_fill, card_text) =
            if is_focus && step.raw.tone.is_none() {
                if step.idx == 0 {
                    (
                        "var(--sc-accent-tint)",
                        "var(--sc-accent)",
                        "var(--sc-accent-tint)",
                        "var(--sc-ink)",
                    )
                } else {
                    (
                        "var(--sc-pill-bg)",
                        SERIES_VARS[(step.idx - 1) % 5],
                        "var(--sc-paper)",
                        "var(--sc-ink)",
                    )
                }
            } else {
                let pal = resolve_svg_palette(step.raw.tone, Some(step.color));
                (pal.fill, pal.stroke, pal.pill_fill, pal.text)
            };
        let r = step.rect;
        let _ = writeln!(
            out,
            "<g class=\"loop-step\" data-id=\"{}\">",
            esc_xml(&step.raw.id)
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"9\" fill=\"{card_fill}\" stroke=\"{card_stroke}\" stroke-width=\"1.6\"/>",
            fmt_num(r.x),
            fmt_num(r.y),
            fmt_num(r.w),
            fmt_num(r.h),
        );
        // Step index badge at top-left corner
        let _ = writeln!(
            out,
            "  <circle cx=\"{}\" cy=\"{}\" r=\"9.5\" fill=\"{badge_fill}\" stroke=\"{card_stroke}\" stroke-width=\"1\"/>",
            fmt_num(r.x + 14.0),
            fmt_num(r.y),
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"{card_text}\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(r.x + 14.0),
            fmt_num(r.y),
            step.idx + 1
        );

        let total_h = (step.title_lines.len() as f64) * 15.0
            + (step.sub_lines.len() as f64) * 12.5;
        let mut ty = r.y + r.h * 0.5 - total_h * 0.5 + 8.0;
        for line in &step.title_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{card_text}\" font-size=\"12\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(r.x + r.w * 0.5),
                fmt_num(ty),
                esc_xml(line)
            );
            ty += 15.0;
        }
        for sline in &step.sub_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(r.x + r.w * 0.5),
                fmt_num(ty),
                esc_xml(sline)
            );
            ty += 12.5;
        }
        out.push_str("</g>\n");
    }

    // Arc label pills rendered last so they sit crisply above arrows
    for arc in &layout.arcs {
        if let (Some(pr), Some(lbl)) = (arc.pill_rect, arc.label.as_deref()) {
            let _ = writeln!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"9\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1.1\"/>",
                fmt_num(pr.x),
                fmt_num(pr.y),
                fmt_num(pr.w),
                fmt_num(pr.h)
            );
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(pr.x + pr.w * 0.5),
                fmt_num(pr.y + pr.h * 0.5),
                esc_xml(lbl)
            );
        }
    }

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

/// Render a [`LoopDiagram`] as a standalone SVG wrapped in [`BuiltSvg`].
pub fn render_loop_svg(
    diagram: &LoopDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_loop_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

/// Render a [`LoopDiagram`] as a self-contained editorial HTML report page.
pub fn render_loop_html(
    diagram: &LoopDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, _) = render_loop_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| diagram.hub.as_ref().map(|h| h.title.as_str()))
        .unwrap_or("Flywheel Loop");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} stages · {} transitions{}",
                diagram.steps.len(),
                diagram.edges.len(),
                diagram
                    .hub
                    .as_ref()
                    .map(|h| format!(" · Hub: {}", h.title))
                    .unwrap_or_default()
            )
        });

    let metrics = vec![
        html_metric("Stages", diagram.steps.len(), None, true),
        html_metric("Transitions", diagram.edges.len(), None, false),
        html_metric(
            "Core Hub",
            diagram
                .hub
                .as_ref()
                .map(|h| h.title.clone())
                .unwrap_or_else(|| "None".into()),
            None,
            false,
        ),
    ];

    let step_labels: BTreeMap<&str, &str> = diagram
        .steps
        .iter()
        .map(|s| (s.id.as_str(), s.label.as_str()))
        .collect();
    let rows: Vec<Vec<String>> = diagram
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            vec![
                format!("{}", i + 1),
                step_labels.get(e.from.as_str()).copied().unwrap_or(&e.from).to_string(),
                step_labels.get(e.to.as_str()).copied().unwrap_or(&e.to).to_string(),
                e.label.clone().unwrap_or_else(|| "—".into()),
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · REINFORCING FLYWHEEL LOOP",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!("{} steps · {} arcs", diagram.steps.len(), diagram.edges.len()),
            svg: &built.svg,
            metrics,
            table_heading: "Cycle transitions",
            table_headers: &["#", "From Stage", "To Stage", "Mechanism / Driver"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

/// Build an Excalidraw v2 document for a [`LoopDiagram`].
pub fn build_loop_excalidraw_doc(
    diagram: &LoopDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_loop(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x4c4f_4f50_464c_5931, pal.paper.clone());

    finish_excalidraw_paper(&mut doc, "lp", layout.svg_w, layout.svg_h, &pal);
    draw_excalidraw_header(
        &mut doc,
        "lp",
        layout.title.as_deref(),
        layout.subtitle.as_deref(),
        layout.svg_w,
        &pal,
    );

    if diagram.hub.is_some() {
        let d = layout.hub_r * 2.0;
        let hid = "lp-hub".to_string();
        let htid = "lp-hub-txt".to_string();
        let mut htext = layout.hub_title_lines.join("\n");
        if !layout.hub_sub_lines.is_empty() {
            htext.push('\n');
            htext.push_str(&layout.hub_sub_lines.join("\n"));
        }
        doc.ellipse(
            hid.clone(),
            layout.cx - layout.hub_r,
            layout.cy - layout.hub_r,
            d,
            d,
            &pal.tone_link.stroke,
            &pal.tone_link.fill,
        )
        .stroke_width(1.8)
        .bind_text(htid.clone());
        doc.text(
            htid,
            layout.cx - layout.hub_r + 8.0,
            layout.cy - layout.hub_r + 8.0,
            (d - 16.0).max(24.0),
            (d - 16.0).max(24.0),
            htext,
            11.5,
            2,
            "center",
            "middle",
            &pal.tone_link.text,
            Some(&hid),
        );
    }

    for (ai, arc) in layout.arcs.iter().enumerate() {
        // Approximate quadratic curve with 5 sampled points so Excalidraw renders curved arc cleanly
        let mut pts = Vec::with_capacity(5);
        for k in 0..=4 {
            let t = (k as f64) / 4.0;
            let u = 1.0 - t;
            let px = u * u * arc.start.x + 2.0 * u * t * arc.ctrl.x + t * t * arc.end.x;
            let py = u * u * arc.start.y + 2.0 * u * t * arc.ctrl.y + t * t * arc.end.y;
            pts.push([round4(px - arc.start.x), round4(py - arc.start.y)]);
        }
        doc.arrow(
            format!("lp-arc-{ai}"),
            arc.start.x,
            arc.start.y,
            pts,
            &pal.edge,
            1.8,
            "solid",
        )
        .elbowed(false);

        if let (Some(pr), Some(lbl)) = (arc.pill_rect, arc.label.as_deref()) {
            let pid = format!("lp-pill-{ai}");
            let ptid = format!("lp-pill-txt-{ai}");
            doc.rect(pid.clone(), pr.x, pr.y, pr.w, pr.h, &pal.pill_border, &pal.pill_bg)
                .stroke_width(1.0)
                .bind_text(ptid.clone());
            doc.text(
                ptid,
                pr.x + 4.0,
                pr.y + 2.0,
                (pr.w - 8.0).max(16.0),
                (pr.h - 4.0).max(12.0),
                lbl,
                9.5,
                2,
                "center",
                "middle",
                &pal.pill_text,
                Some(&pid),
            );
        }
    }

    for step in &layout.steps {
        let ht = pal.resolve_tone_or_phase(step.raw.tone, Some(step.color));
        let r = step.rect;
        let sid = format!("lp-step-{}", step.idx);
        let stid = format!("lp-step-txt-{}", step.idx);
        let mut body = format!("{}. {}", step.idx + 1, step.title_lines.join("\n"));
        if !step.sub_lines.is_empty() {
            body.push('\n');
            body.push_str(&step.sub_lines.join("\n"));
        }
        doc.rect(sid.clone(), r.x, r.y, r.w, r.h, &ht.stroke, &ht.fill)
            .stroke_width(1.5)
            .bind_text(stid.clone());
        doc.text(
            stid,
            r.x + 8.0,
            r.y + 6.0,
            (r.w - 16.0).max(20.0),
            (r.h - 12.0).max(16.0),
            body,
            11.0,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&sid),
        );
    }

    Ok(doc)
}

/// Serialize a [`LoopDiagram`] to Excalidraw v2 JSON.
pub fn render_loop_excalidraw(
    diagram: &LoopDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_loop_excalidraw_doc(diagram, options)?.to_json()
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_svg(svg: &str) {
        assert!(svg.contains("<svg "), "missing <svg opening tag");
        assert!(svg.trim_end().ends_with("</svg>"), "missing </svg> closing tag");
        assert!(!svg.contains("NaN"), "SVG must not contain NaN");
        assert!(!svg.contains("Infinity"), "SVG must not contain Infinity");
    }

    fn assert_valid_html(html: &str) {
        assert!(html.contains("<!doctype html>") || html.contains("<!DOCTYPE html>"));
        assert!(html.contains("<svg "));
        assert!(!html.contains("NaN"));
    }

    fn assert_valid_excalidraw(json_str: &str) {
        assert!(
            !json_str.contains("var(--"),
            "Excalidraw JSON must not contain CSS variables"
        );
        let v: Value = serde_json::from_str(json_str).expect("valid Excalidraw JSON");
        assert_eq!(v["type"].as_str(), Some("excalidraw"));
        assert_eq!(v["version"].as_u64(), Some(2));
        assert!(!v["elements"].as_array().unwrap().is_empty());
    }

    fn assert_no_rect_overlaps(rects: &[(&str, Rect)]) {
        for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                assert!(
                    !rects_overlap(rects[i].1, rects[j].1, 0.0),
                    "Rect overlap between \"{}\" ({:?}) and \"{}\" ({:?})",
                    rects[i].0,
                    rects[i].1,
                    rects[j].0,
                    rects[j].1
                );
            }
        }
    }

    #[test]
    fn fishbone_dsl_json_and_collision_free_renders() {
        let dsl = r#"
ishikawa
  title Checkout Latency Investigation
  effect "High P99 Latency"
  category "Database" { "Lock contention", "Missing composite index" }
  category "Network": Cross-AZ hops, TLS handshake overhead
  category "Application"
    - N+1 ORM queries
      - Unbatched user lookup
    - GC pause spikes
  category "Infrastructure" {
    "CPU throttling on pods"
    "Noisy neighbor IOPS"
  }
"#;
        let diag = parse_mermaid_fishbone(dsl, None).expect("parse fishbone DSL");
        assert_eq!(diag.effect, "High P99 Latency");
        assert_eq!(diag.categories.len(), 4);
        assert_eq!(diag.categories[2].causes[0].subcauses, vec!["Unbatched user lookup"]);

        let layout = layout_fishbone(&diag, LayoutDensity::Balanced);
        let mut boxes: Vec<(&str, Rect)> = vec![("effect", layout.head_rect)];
        for cat in &layout.categories {
            boxes.push(("cat_hdr", cat.header_rect));
            for cause in &cat.causes {
                boxes.push(("cause", cause.box_rect));
            }
        }
        assert_no_rect_overlaps(&boxes);

        let svg = render_fishbone_svg(&diag, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("High P99 Latency"));
        assert!(svg.svg.contains("Lock contention"));

        let html = render_fishbone_html(&diag, None).unwrap();
        assert_valid_html(&html);

        let excalidraw = render_fishbone_excalidraw(&diag, None).unwrap();
        assert_valid_excalidraw(&excalidraw);

        let json_in = r#"{
            "kind": "fishbone",
            "title": "API Error Spike",
            "effect": "502 Bad Gateway Surge",
            "categories": [
                { "label": "Upstream", "causes": ["Timeout", { "label": "Pool exhausted", "subcauses": ["Max conns 64"] }] },
                { "label": "Config", "causes": ["Bad canary weight"] }
            ]
        }"#;
        let diag_json = parse_json_fishbone(json_in).expect("parse fishbone JSON");
        assert_eq!(diag_json.categories.len(), 2);
        assert_eq!(diag_json.categories[0].causes[1].subcauses.len(), 1);
    }

    #[test]
    fn traceability_dsl_json_gap_detection_and_renders() {
        let dsl = r#"
traceability
  title Auth & Rate-Limit Traceability
  column "Requirements" {
    REQ-1 "Rate Limit"
    REQ-2 "Audit Trail"
  }
  column "Design" {
    DES-1 "Token Bucket"
    DES-2 "Event Sink"
  }
  column "Tests" {
    TST-1 "Burst Test"
    TST-2 "Orphan Smoke"
  }
  REQ-3 [Requirements] "MFA Recovery"
  REQ-1 -> DES-1
  DES-1 -> TST-1
  REQ-2 -> DES-2
"#;
        let diag = parse_mermaid_traceability(dsl, None).expect("parse traceability DSL");
        assert_eq!(diag.columns.len(), 3);
        let items: BTreeMap<&str, &TraceabilityItem> = diag
            .columns
            .iter()
            .flat_map(|c| c.items.iter().map(|i| (i.id.as_str(), i)))
            .collect();
        // Full chain: not gaps
        assert!(!items["REQ-1"].gap);
        assert!(!items["DES-1"].gap);
        assert!(!items["TST-1"].gap);
        // Unlinked / incomplete traces: marked as gaps automatically
        assert!(items["REQ-3"].gap, "REQ-3 has no outgoing links");
        assert!(items["DES-2"].gap, "DES-2 has no downstream test");
        assert!(items["TST-2"].gap, "TST-2 has no incoming links");
        assert!(!items["REQ-2"].gap, "REQ-2 links to DES-2");

        let layout = layout_traceability(&diag, LayoutDensity::Balanced);
        assert_eq!(layout.gap_count, 3);
        let card_rects: Vec<(&str, Rect)> = layout
            .items
            .iter()
            .map(|it| (it.raw.id.as_str(), it.rect))
            .collect();
        assert_no_rect_overlaps(&card_rects);

        let svg = render_traceability_svg(&diag, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("GAP"));
        assert!(svg.svg.contains("3 coverage gaps"));

        let html = render_traceability_html(&diag, None).unwrap();
        assert_valid_html(&html);

        let excalidraw = render_traceability_excalidraw(&diag, None).unwrap();
        assert_valid_excalidraw(&excalidraw);

        let json_in = r#"{
            "kind": "traceability",
            "title": "Release Gates",
            "columns": [
                { "label": "Spec", "items": [{ "id": "S1", "label": "Zero downtime" }] },
                { "label": "Test", "items": [{ "id": "T1", "label": "Rolling drain" }, { "id": "T2", "label": "Chaos kill" }] }
            ],
            "edges": [{ "from": "S1", "to": "T1", "label": "verifies" }]
        }"#;
        let dj = parse_json_traceability(json_in).unwrap();
        assert!(!dj.columns[0].items[0].gap);
        assert!(!dj.columns[1].items[0].gap);
        assert!(dj.columns[1].items[1].gap);
    }

    #[test]
    fn security_matrix_dsl_json_and_renders() {
        let dsl = r#"
securityMatrix
  title Platform RBAC Matrix
  roles: Viewer, Operator, Security, Admin
  group "Edge"
  Component "API Gateway": R, RW, AUDIT, ADMIN
  Component "WAF Rules": R, -, RW, ADMIN
  group "Data"
  Component "Secrets Vault": DENY, R, AUDIT, RWX
"#;
        let diag = parse_mermaid_security_matrix(dsl, None).expect("parse securityMatrix DSL");
        assert_eq!(diag.roles.len(), 4);
        assert_eq!(diag.rows.len(), 3);
        assert_eq!(diag.rows[0].cells[3], MatrixPermission::Admin);
        assert_eq!(diag.rows[1].cells[1], MatrixPermission::None);
        assert_eq!(diag.rows[2].cells[0], MatrixPermission::Deny);

        let svg = render_security_matrix_svg(&diag, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("ADMIN"));
        assert!(svg.svg.contains("× DENY"));

        let html = render_security_matrix_html(&diag, None).unwrap();
        assert_valid_html(&html);

        let excalidraw = render_security_matrix_excalidraw(&diag, None).unwrap();
        assert_valid_excalidraw(&excalidraw);

        let json_in = r#"{
            "kind": "matrix",
            "title": "Service Permissions",
            "roles": ["Reader", "Admin"],
            "rows": [
                { "label": "Billing Ledger", "cells": ["AUDIT", "ADMIN"] },
                { "label": "Audit Logs", "cells": ["R", "DENY"] }
            ]
        }"#;
        let dj = parse_json_security_matrix(json_in).unwrap();
        assert_eq!(dj.rows[0].cells[0], MatrixPermission::Audit);
        assert_eq!(dj.rows[1].cells[1], MatrixPermission::Deny);
    }

    #[test]
    fn kanban_wip_detection_release_cuts_and_renders() {
        let dsl = r#"
kanban
  title Q3 Platform Delivery
  column "Todo" [wip:3] {
    K-1 "Schema migration" [tag:db] [owner:sam]
    --- Release v1.0 ---
    K-2 "Multi-region failover" [tag:infra] [blocked]
  }
  column "Doing" [wip:1] {
    K-3 "Rate limiter" [tag:edge] [owner:lin]
    --- Release v1.0 ---
    K-4 "Canary rollback" [tag:ops]
  }
  column "Done" {
    K-5 "TLS 1.3 cutover" [tag:sec]
  }
"#;
        let diag = parse_mermaid_kanban(dsl, None).expect("parse kanban DSL");
        assert_eq!(diag.columns.len(), 3);
        assert!(!diag.columns[0].is_over_wip(), "Todo has 2 <= 3");
        assert!(diag.columns[1].is_over_wip(), "Doing has 2 > 1");
        assert!(!diag.columns[2].is_over_wip(), "Done has no WIP limit");
        assert_eq!(diag.releases, vec!["Release v1.0"]);

        let layout = layout_kanban(&diag, LayoutDensity::Balanced);
        assert_eq!(layout.release_cuts.len(), 1);
        let card_rects: Vec<(&str, Rect)> = layout
            .cards
            .iter()
            .map(|c| (c.raw.id.as_str(), c.rect))
            .collect();
        assert_no_rect_overlaps(&card_rects);

        let svg = render_kanban_svg(&diag, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("WIP: 2/1 !"));
        assert!(svg.svg.contains("BLOCKED"));
        assert!(svg.svg.contains("Release v1.0"));
        assert!(!svg.svg.contains("Release: Release"));

        let html = render_kanban_html(&diag, None).unwrap();
        assert_valid_html(&html);

        let excalidraw = render_kanban_excalidraw(&diag, None).unwrap();
        assert_valid_excalidraw(&excalidraw);

        let json_in = r#"{
            "kind": "kanban",
            "title": "Story Map",
            "columns": [
                { "title": "Backlog", "wipLimit": 2, "cards": [{ "id": "C1", "title": "Auth", "tags": ["p0"], "blocked": true }] },
                { "title": "Active", "wipLimit": 1, "cards": [{ "title": "A" }, { "title": "B" }] }
            ]
        }"#;
        let dj = parse_json_kanban(json_in).unwrap();
        assert!(!dj.columns[0].is_over_wip());
        assert!(dj.columns[1].is_over_wip());
    }

    #[test]
    fn loop_flywheel_dsl_autoclose_json_and_renders() {
        let dsl = r#"
flywheel
  title Product Growth Flywheel
  hub "Compounding Value" | "Self-reinforcing"
  1 "Acquire" ->|converts| "Activate"
  "Activate" ->|delivers| "Retain"
  "Retain" ->|refers| "Acquire"
"#;
        let diag = parse_mermaid_loop(dsl, None).expect("parse loop DSL");
        assert_eq!(diag.steps.len(), 3);
        assert_eq!(diag.edges.len(), 3);
        assert_eq!(diag.hub.as_ref().unwrap().title, "Compounding Value");

        let layout = layout_loop(&diag, LayoutDensity::Balanced);
        let step_rects: Vec<(&str, Rect)> = layout
            .steps
            .iter()
            .map(|s| (s.raw.label.as_str(), s.rect))
            .collect();
        assert_no_rect_overlaps(&step_rects);

        let svg = render_loop_svg(&diag, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("Compounding") && svg.svg.contains("Value"));
        assert!(svg.svg.contains("converts"));

        let html = render_loop_html(&diag, None).unwrap();
        assert_valid_html(&html);

        let excalidraw = render_loop_excalidraw(&diag, None).unwrap();
        assert_valid_excalidraw(&excalidraw);

        // Shorthand auto-closing loop with 6 steps
        let shorthand = r#"
loop
  title PDCA Cycle
  step "Plan"
  step "Do"
  step "Check"
  step "Act"
  step "Standardize"
  step "Audit"
"#;
        let d6 = parse_mermaid_loop(shorthand, None).unwrap();
        assert_eq!(d6.steps.len(), 6);
        assert_eq!(d6.edges.len(), 6);
        assert_eq!(d6.edges[5].to, d6.steps[0].id);
        let l6 = layout_loop(&d6, LayoutDensity::Compact);
        let r6: Vec<(&str, Rect)> = l6.steps.iter().map(|s| (s.raw.id.as_str(), s.rect)).collect();
        assert_no_rect_overlaps(&r6);

        let json_in = r#"{
            "kind": "loop",
            "title": "Dev Loop",
            "hub": "Fast Feedback",
            "steps": ["Edit", "Compile", "Test", "Deploy"]
        }"#;
        let dj = parse_json_loop(json_in).unwrap();
        assert_eq!(dj.steps.len(), 4);
        assert_eq!(dj.edges.len(), 4);
    }
}
