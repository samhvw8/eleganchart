use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{ceil4, esc_xml, fmt_num, round4, text_width, FONT_MONO, FONT_SANS};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{EditorialPhaseColor, EditorialTone, PaletteEntry};
use crate::excalidraw::{
    resolve_hex_palette, ExcalidrawBoundRef, ExcalidrawDoc, HexPalette,
};
use crate::parse_util::{non_empty, slugify, strip_quotes};
use crate::profiles::{resolve_render_options, LayoutDensity, RenderOptions, ThemeProfile};
use crate::svg_util::{
    next_svg_seq, push_dot_grid_pattern, push_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT,
};

fn default_sankey_kind() -> String {
    "sankey".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SankeyNode {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SankeyLink {
    pub source: String,
    pub target: String,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SankeyDiagram {
    #[serde(default = "default_sankey_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub nodes: Vec<SankeyNode>,
    pub links: Vec<SankeyLink>,
}

fn parse_csv_row(line: &str) -> Result<Vec<(String, bool)>, String> {
    let mut fields: Vec<(String, bool)> = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut was_quoted = false;
    let mut at_field_start = true;
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    cur.push('"');
                    i += 2;
                    continue;
                } else {
                    in_quotes = false;
                    i += 1;
                    // Skip trailing whitespace until comma or EOL.
                    while i < chars.len() && (chars[i] == ' ' || chars[i] == '\t') {
                        i += 1;
                    }
                    if i < chars.len() && chars[i] != ',' {
                        return Err("unexpected character after closing quote in CSV row".into());
                    }
                    continue;
                }
            }
            cur.push(ch);
            i += 1;
        } else if at_field_start && (ch == ' ' || ch == '\t') {
            i += 1;
        } else if at_field_start && ch == '"' {
            in_quotes = true;
            was_quoted = true;
            at_field_start = false;
            i += 1;
        } else if ch == ',' {
            fields.push((cur.trim().to_string(), was_quoted));
            cur.clear();
            was_quoted = false;
            at_field_start = true;
            i += 1;
        } else {
            at_field_start = false;
            cur.push(ch);
            i += 1;
        }
    }

    if in_quotes {
        return Err("unclosed quote in CSV row".into());
    }

    fields.push((cur.trim().to_string(), was_quoted));
    Ok(fields)
}

fn is_thousands_grouped_tail(parts: &[(String, bool)]) -> bool {
    if parts.len() < 2 || parts.iter().any(|(_, q)| *q) {
        return false;
    }
    let first = parts[0].0.trim();
    if first.is_empty() || first.len() > 3 || !first.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    for (idx, (p, _)) in parts.iter().enumerate().skip(1) {
        let t = p.trim();
        if idx + 1 < parts.len() {
            if t.len() != 3 || !t.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
        } else {
            let (int_part, frac_ok) = match t.split_once('.') {
                Some((a, b)) => (a, !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit())),
                None => (t, true),
            };
            if int_part.len() != 3
                || !int_part.bytes().all(|b| b.is_ascii_digit())
                || !frac_ok
            {
                return false;
            }
        }
    }
    true
}

fn parse_sankey_value(raw: &str) -> Result<f64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("missing flow value".into());
    }
    // Strip thousands commas when valid (e.g. "1,250" or "12,345.67")
    let normalized = if trimmed.contains(',') {
        let parts: Vec<&str> = trimmed.split(',').collect();
        let valid_commas = parts.len() >= 2
            && !parts[0].is_empty()
            && parts[0].len() <= 3
            && parts[0].bytes().all(|b| b.is_ascii_digit())
            && parts[1..parts.len() - 1]
                .iter()
                .all(|p| p.len() == 3 && p.bytes().all(|b| b.is_ascii_digit()))
            && {
                let last = parts[parts.len() - 1];
                let (int_part, frac_ok) = match last.split_once('.') {
                    Some((a, b)) => (a, !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit())),
                    None => (last, true),
                };
                int_part.len() == 3
                    && int_part.bytes().all(|b| b.is_ascii_digit())
                    && frac_ok
            };
        if !valid_commas {
            return Err(format!("invalid numeric value \"{trimmed}\""));
        }
        trimmed.replace(',', "")
    } else {
        trimmed.to_string()
    };

    let v: f64 = normalized
        .parse()
        .map_err(|_| format!("invalid numeric value \"{trimmed}\""))?;
    if !v.is_finite() || v <= 0.0 {
        return Err(format!(
            "flow value must be a finite positive number (got \"{trimmed}\")"
        ));
    }
    Ok(v)
}

#[derive(Default)]
struct DirectiveMeta {
    id: Option<String>,
    title: Option<String>,
    subtitle: Option<String>,
    unit: Option<String>,
    phases: BTreeMap<String, EditorialPhaseColor>,
    tones: BTreeMap<String, EditorialTone>,
    columns: BTreeMap<String, usize>,
}

fn split_kv_items(val: &str) -> Vec<&str> {
    val.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

fn apply_sankey_directive(meta: &mut DirectiveMeta, body: &str, line_no: usize) -> Result<(), String> {
    let Some((key_raw, val_raw)) = body.split_once(':') else {
        return Ok(());
    };
    let key = key_raw.trim().to_ascii_lowercase();
    let val = val_raw.trim();
    if val.is_empty() {
        return Ok(());
    }
    match key.as_str() {
        "title" => meta.title = Some(strip_quotes(val)),
        "subtitle" => meta.subtitle = Some(strip_quotes(val)),
        "unit" => meta.unit = Some(strip_quotes(val)),
        "id" => meta.id = Some(strip_quotes(val)),
        "phase" => {
            for item in split_kv_items(val) {
                let Some((node_id, color_part)) = item.split_once('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% phase directive \"{item}\" (expected node=color)."
                    ));
                };
                let color_name = color_part.split(':').next().unwrap_or("").trim();
                let Some(pc) = EditorialPhaseColor::parse(color_name) else {
                    return Err(format!(
                        "Line {line_no}: unknown phase color \"{color_name}\" in %% phase directive."
                    ));
                };
                meta.phases.insert(strip_quotes(node_id), pc);
            }
        }
        "tone" => {
            for item in split_kv_items(val) {
                let Some((node_id, tone_name)) = item.split_once('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% tone directive \"{item}\" (expected node=tone)."
                    ));
                };
                let Some(t) = EditorialTone::parse(tone_name) else {
                    return Err(format!(
                        "Line {line_no}: unknown tone \"{tone_name}\" in %% tone directive."
                    ));
                };
                meta.tones.insert(strip_quotes(node_id), t);
            }
        }
        "column" | "col" => {
            for item in split_kv_items(val) {
                let Some((node_id, col_str)) = item.split_once('=') else {
                    return Err(format!(
                        "Line {line_no}: invalid %% column directive \"{item}\" (expected node=index)."
                    ));
                };
                let col: usize = col_str.trim().parse().map_err(|_| {
                    format!("Line {line_no}: invalid column index \"{col_str}\" in %% column directive.")
                })?;
                meta.columns.insert(strip_quotes(node_id), col);
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn parse_mermaid_sankey(input: &str) -> Result<SankeyDiagram, String> {
    let lines: Vec<&str> = input.lines().collect();
    let mut i = 0usize;
    let mut meta = DirectiveMeta::default();

    // Skip leading blank lines, YAML frontmatter, and %% directives before header
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" {
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                let fm_line = lines[i].trim();
                if fm_line == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                if let Some((k, v)) = fm_line.split_once(':') {
                    let key = k.trim().to_ascii_lowercase();
                    let val = strip_quotes(v);
                    if !val.is_empty() {
                        match key.as_str() {
                            "title" => meta.title = Some(val),
                            "subtitle" => meta.subtitle = Some(val),
                            "unit" => meta.unit = Some(val),
                            "id" => meta.id = Some(val),
                            _ => {}
                        }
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
            apply_sankey_directive(&mut meta, rest.trim(), i + 1)?;
            i += 1;
            continue;
        }
        break;
    }

    if i >= lines.len() {
        return Err("Mermaid Sankey input is empty (expected `sankey-beta` or `sankey`).".into());
    }

    let header = lines[i].trim().to_ascii_lowercase();
    if header != "sankey-beta" && header != "sankey" {
        return Err(format!(
            "Line {}: expected `sankey-beta` or `sankey` header, found \"{}\".",
            i + 1,
            lines[i].trim()
        ));
    }
    i += 1;

    let mut node_order: Vec<String> = Vec::new();
    let mut node_seen: BTreeSet<String> = BTreeSet::new();
    let mut links: Vec<SankeyLink> = Vec::new();

    while i < lines.len() {
        let line_no = i + 1;
        let trimmed = lines[i].trim();
        i += 1;

        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            apply_sankey_directive(&mut meta, rest.trim(), line_no)?;
            continue;
        }

        let fields = parse_csv_row(trimmed).map_err(|e| format!("Line {line_no}: {e}."))?;
        if fields.len() < 3 {
            return Err(format!(
                "Line {line_no}: expected `Source,Target,Value` CSV row (got {} column(s)).",
                fields.len()
            ));
        }

        let source = fields[0].0.trim().to_string();
        let target = fields[1].0.trim().to_string();
        if source.is_empty() || target.is_empty() {
            return Err(format!(
                "Line {line_no}: source and target node names must not be empty."
            ));
        }
        if source == target {
            return Err(format!(
                "Line {line_no}: self-loop on node \"{source}\" is not allowed in a Sankey diagram."
            ));
        }

        let (value, label) = if fields.len() == 3 {
            let v = parse_sankey_value(&fields[2].0)
                .map_err(|e| format!("Line {line_no}: {e}."))?;
            (v, None)
        } else if is_thousands_grouped_tail(&fields[2..]) {
            let joined = fields[2..]
                .iter()
                .map(|(s, _)| s.trim())
                .collect::<Vec<_>>()
                .join(",");
            let v = parse_sankey_value(&joined).map_err(|e| format!("Line {line_no}: {e}."))?;
            (v, None)
        } else if fields.len() == 4 {
            let v = parse_sankey_value(&fields[2].0)
                .map_err(|e| format!("Line {line_no}: {e}."))?;
            let lbl = fields[3].0.trim().to_string();
            (v, if lbl.is_empty() { None } else { Some(lbl) })
        } else {
            return Err(format!(
                "Line {line_no}: unexpected extra columns ({}) in Sankey CSV row.",
                fields.len()
            ));
        };

        if node_seen.insert(source.clone()) {
            node_order.push(source.clone());
        }
        if node_seen.insert(target.clone()) {
            node_order.push(target.clone());
        }

        links.push(SankeyLink {
            source,
            target,
            value,
            label,
        });
    }

    if links.is_empty() {
        return Err("Mermaid Sankey diagram contains no valid flow rows.".to_string());
    }

    let nodes = node_order
        .into_iter()
        .map(|id| SankeyNode {
            column: meta.columns.get(&id).copied(),
            phase_color: meta.phases.get(&id).copied(),
            tone: meta.tones.get(&id).copied(),
            label: id.clone(),
            id,
        })
        .collect();

    let id = meta
        .id
        .unwrap_or_else(|| meta.title.as_deref().map(|s| slugify(s, "sankey")).unwrap_or_else(|| "sankey".into()));

    Ok(SankeyDiagram {
        kind: "sankey".to_string(),
        id,
        title: meta.title,
        subtitle: meta.subtitle,
        unit: meta.unit,
        nodes,
        links,
    })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawSankeyNode {
    Id(String),
    Obj {
        id: String,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        column: Option<usize>,
        #[serde(default, alias = "phase_color", rename = "phaseColor")]
        phase_color: Option<String>,
        #[serde(default)]
        tone: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawSankeyValue {
    Num(f64),
    Str(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSankeyLink {
    #[serde(alias = "from")]
    source: String,
    #[serde(alias = "to")]
    target: String,
    value: RawSankeyValue,
    #[serde(default)]
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSankeyDiagram {
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    subtitle: Option<String>,
    #[serde(default)]
    unit: Option<String>,
    #[serde(default)]
    nodes: Vec<RawSankeyNode>,
    links: Vec<RawSankeyLink>,
}

pub fn parse_json_sankey(val: &Value) -> Result<SankeyDiagram, String> {
    let raw = RawSankeyDiagram::deserialize(val)
        .map_err(|e| format!("Invalid Sankey JSON: {e}"))?;
    if let Some(kind) = raw.kind.as_deref() {
        if !kind.trim().eq_ignore_ascii_case("sankey") {
            return Err(format!("Expected kind \"sankey\", found \"{kind}\"."));
        }
    }
    if raw.links.is_empty() {
        return Err("Sankey JSON `links` array must not be empty.".to_string());
    }

    let title = non_empty(raw.title);
    let subtitle = non_empty(raw.subtitle);
    let unit = non_empty(raw.unit);
    let id = non_empty(raw.id)
        .unwrap_or_else(|| title.as_deref().map(|s| slugify(s, "sankey")).unwrap_or_else(|| "sankey".into()));

    let mut nodes = Vec::with_capacity(raw.nodes.len());
    let mut node_seen = BTreeSet::new();
    for (idx, item) in raw.nodes.into_iter().enumerate() {
        let node = match item {
            RawSankeyNode::Id(s) => {
                let id_str = s.trim().to_string();
                if id_str.is_empty() {
                    return Err(format!("nodes[{idx}]: id must not be empty."));
                }
                SankeyNode { id: id_str.clone(), label: id_str, ..Default::default() }
            }
            RawSankeyNode::Obj { id, label, column, phase_color, tone } => {
                let id_str = non_empty(Some(id))
                    .ok_or_else(|| format!("nodes[{idx}]: missing non-empty string field `id`."))?;
                let label = non_empty(label).unwrap_or_else(|| id_str.clone());
                let phase_color = non_empty(phase_color)
                    .map(|s| EditorialPhaseColor::parse(&s).ok_or_else(|| format!("nodes[{idx}]: unknown phaseColor \"{s}\".")))
                    .transpose()?;
                let tone = non_empty(tone)
                    .map(|s| EditorialTone::parse(&s).ok_or_else(|| format!("nodes[{idx}]: unknown tone \"{s}\".")))
                    .transpose()?;
                SankeyNode { id: id_str, label, column, phase_color, tone }
            }
        };
        if !node_seen.insert(node.id.clone()) {
            return Err(format!("nodes[{idx}]: duplicate node id \"{}\".", node.id));
        }
        nodes.push(node);
    }

    let mut links = Vec::with_capacity(raw.links.len());
    for (idx, item) in raw.links.into_iter().enumerate() {
        let source = non_empty(Some(item.source))
            .ok_or_else(|| format!("links[{idx}]: missing non-empty string field `source`."))?;
        let target = non_empty(Some(item.target))
            .ok_or_else(|| format!("links[{idx}]: missing non-empty string field `target`."))?;
        if source == target {
            return Err(format!("links[{idx}]: self-loop on node \"{source}\" is not allowed."));
        }
        let value = match item.value {
            RawSankeyValue::Num(n) => n,
            RawSankeyValue::Str(s) => parse_sankey_value(&s).map_err(|e| format!("links[{idx}]: {e}."))?,
        };
        if !value.is_finite() || value <= 0.0 {
            return Err(format!("links[{idx}]: `value` must be a finite positive number."));
        }
        for endpoint in [&source, &target] {
            if node_seen.insert(endpoint.clone()) {
                nodes.push(SankeyNode { id: endpoint.clone(), label: endpoint.clone(), ..Default::default() });
            }
        }
        links.push(SankeyLink { source, target, value, label: non_empty(item.label) });
    }

    Ok(SankeyDiagram { kind: "sankey".to_string(), id, title, subtitle, unit, nodes, links })
}

#[derive(Debug, Clone)]
struct LayoutSankeyNode {
    id: String,
    label: String,
    column: usize,
    sum_in: f64,
    sum_out: f64,
    flow: f64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    cy: f64,
    phase_color: EditorialPhaseColor,
    tone: Option<EditorialTone>,
    palette: PaletteEntry,
    label_x: f64,
    label_y: f64,
    label_w: f64,
    label_h: f64,
    label_side: LabelSide,
    title_text: String,
    meta_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LabelSide {
    Left,
    Right,
}

#[derive(Debug, Clone)]
struct LayoutSankeyLink {
    source_idx: usize,
    target_idx: usize,
    value: f64,
    label: Option<String>,
    sy0: f64,
    sy1: f64,
    ty0: f64,
    ty1: f64,
    x0: f64,
    x1: f64,
    path_d: String,
    stroke_color: &'static str,
    fill_color: &'static str,
}

struct SankeyLayout {
    nodes: Vec<LayoutSankeyNode>,
    links: Vec<LayoutSankeyLink>,
    num_cols: usize,
    col_x: Vec<f64>,
    node_w: f64,
    total_flow: f64,
    ky: f64,
    svg_w: f64,
    svg_h: f64,
    plot_top: f64,
    plot_bottom: f64,
    title: String,
    subtitle: String,
}

const DEFAULT_PHASES: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Pink,
    EditorialPhaseColor::Yellow,
];

fn format_number_commas(n: f64) -> String {
    if !n.is_finite() {
        return "0".to_string();
    }
    let rounded_int = n.round();
    let (int_part, frac_part) = if (n - rounded_int).abs() < 1e-6 {
        (format!("{:.0}", rounded_int.abs()), String::new())
    } else {
        let s = format!("{:.2}", n.abs());
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        match trimmed.split_once('.') {
            Some((a, b)) => (a.to_string(), format!(".{b}")),
            None => (trimmed.to_string(), String::new()),
        }
    };
    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let prefix = if n < 0.0 { "-" } else { "" };
    let rev: String = grouped.chars().rev().collect();
    format!("{prefix}{rev}{frac_part}")
}

fn format_flow_value(n: f64, unit: Option<&str>) -> String {
    let num = format_number_commas(n);
    match unit.map(str::trim).filter(|u| !u.is_empty()) {
        Some(u @ ("$" | "€" | "£" | "¥")) => format!("{u}{num}"),
        Some(u) => format!("{num} {u}"),
        None => num,
    }
}

fn format_pct(part: f64, total: f64) -> String {
    if total <= 0.0 || !part.is_finite() || !total.is_finite() {
        return "0%".to_string();
    }
    let pct = (part / total) * 100.0;
    if (pct - pct.round()).abs() < 0.05 {
        format!("{:.0}%", pct.round())
    } else {
        let s = format!("{pct:.1}");
        format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
    }
}

fn resolve_sankey_node_palette(
    tone: Option<EditorialTone>,
    phase: EditorialPhaseColor,
) -> PaletteEntry {
    if let Some(
        t @ (EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link | EditorialTone::Closed),
    ) = tone
    {
        return tone_palette(t);
    }
    phase_palette(phase)
}

fn compute_sankey_layout(
    diagram: &SankeyDiagram,
    density: LayoutDensity,
) -> Result<SankeyLayout, String> {
    if diagram.links.is_empty() {
        return Err("Sankey diagram must contain at least one link.".to_string());
    }

    // Collect canonical node list preserving diagram.nodes order + any missing link endpoints.
    let mut raw_nodes: Vec<SankeyNode> = Vec::new();
    let mut id_to_idx: BTreeMap<String, usize> = BTreeMap::new();
    for n in &diagram.nodes {
        let id = n.id.trim();
        if id.is_empty() {
            return Err("Sankey node id must not be empty.".to_string());
        }
        if id_to_idx.contains_key(id) {
            return Err(format!("Duplicate Sankey node id \"{id}\"."));
        }
        id_to_idx.insert(id.to_string(), raw_nodes.len());
        raw_nodes.push(SankeyNode {
            id: id.to_string(),
            label: if n.label.trim().is_empty() {
                id.to_string()
            } else {
                n.label.trim().to_string()
            },
            column: n.column,
            phase_color: n.phase_color,
            tone: n.tone,
        });
    }
    for l in &diagram.links {
        let src = l.source.trim();
        let dst = l.target.trim();
        if src.is_empty() || dst.is_empty() {
            return Err("Sankey link source and target must not be empty.".to_string());
        }
        if src == dst {
            return Err(format!("Self-loop on \"{src}\" is not allowed in Sankey."));
        }
        if !l.value.is_finite() || l.value <= 0.0 {
            return Err(format!(
                "Sankey link \"{src}\" -> \"{dst}\" has invalid value {}.",
                l.value
            ));
        }
        for id in [src, dst] {
            if !id_to_idx.contains_key(id) {
                id_to_idx.insert(id.to_string(), raw_nodes.len());
                raw_nodes.push(SankeyNode {
                    id: id.to_string(),
                    label: id.to_string(),
                    column: None,
                    phase_color: None,
                    tone: None,
                });
            }
        }
    }

    let n_nodes = raw_nodes.len();
    let mut adj: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n_nodes];
    let mut rev_adj: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n_nodes];
    let mut sum_in = vec![0.0_f64; n_nodes];
    let mut sum_out = vec![0.0_f64; n_nodes];
    let mut in_deg = vec![0usize; n_nodes];
    let mut out_deg = vec![0usize; n_nodes];

    struct LinkRef {
        u: usize,
        v: usize,
        value: f64,
        label: Option<String>,
    }
    let mut link_refs: Vec<LinkRef> = Vec::with_capacity(diagram.links.len());
    for l in &diagram.links {
        let u = id_to_idx[l.source.trim()];
        let v = id_to_idx[l.target.trim()];
        adj[u].push((v, l.value));
        rev_adj[v].push((u, l.value));
        sum_out[u] += l.value;
        sum_in[v] += l.value;
        out_deg[u] += 1;
        in_deg[v] += 1;
        link_refs.push(LinkRef {
            u,
            v,
            value: l.value,
            label: l.label.clone(),
        });
    }

    // 1. Topological longest-path depth assignment (Kahn's + deterministic cycle break fallback).
    let mut rem_in = in_deg.clone();
    let mut depth = vec![0usize; n_nodes];
    let mut queue: VecDeque<usize> = VecDeque::new();
    let mut visited = vec![false; n_nodes];
    for u in 0..n_nodes {
        if rem_in[u] == 0 {
            queue.push_back(u);
        }
    }

    let mut topo_count = 0usize;
    while topo_count < n_nodes {
        if queue.is_empty() {
            // Deterministic cycle breaker: pick unvisited node with smallest remaining in-degree.
            if let Some(pick) = (0..n_nodes)
                .filter(|&u| !visited[u])
                .min_by_key(|&u| (rem_in[u], u))
            {
                queue.push_back(pick);
            } else {
                break;
            }
        }
        while let Some(u) = queue.pop_front() {
            if visited[u] {
                continue;
            }
            visited[u] = true;
            topo_count += 1;
            for &(v, _) in &adj[u] {
                if !visited[v] {
                    depth[v] = depth[v].max(depth[u] + 1);
                    if rem_in[v] > 0 {
                        rem_in[v] -= 1;
                    }
                    if rem_in[v] == 0 {
                        queue.push_back(v);
                    }
                }
            }
        }
    }

    let max_depth = depth.iter().copied().max().unwrap_or(0);
    // Align terminal sinks (out_deg == 0 && in_deg > 0) to rightmost column `max_depth`.
    let mut raw_col = vec![0usize; n_nodes];
    for u in 0..n_nodes {
        if let Some(explicit_c) = raw_nodes[u].column {
            raw_col[u] = explicit_c;
        } else if out_deg[u] == 0 && in_deg[u] > 0 && max_depth > 0 {
            raw_col[u] = max_depth;
        } else {
            raw_col[u] = depth[u];
        }
    }

    // Compact used columns to contiguous 0..num_cols
    let used_cols: BTreeSet<usize> = raw_col.iter().copied().collect();
    let col_remap: BTreeMap<usize, usize> = used_cols
        .into_iter()
        .enumerate()
        .map(|(new_c, old_c)| (old_c, new_c))
        .collect();
    let mut node_col = vec![0usize; n_nodes];
    for u in 0..n_nodes {
        node_col[u] = col_remap[&raw_col[u]];
    }
    let num_cols = col_remap.len().max(1);

    // Build initial columns sorted by descending flow (breaking ties by input order)
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); num_cols];
    for u in 0..n_nodes {
        columns[node_col[u]].push(u);
    }
    let node_flow: Vec<f64> = (0..n_nodes)
        .map(|u| sum_in[u].max(sum_out[u]).max(0.0))
        .collect();

    // Total flow = sum of column 0 (or sum of sources)
    let total_flow = {
        let src_sum: f64 = (0..n_nodes)
            .filter(|&u| in_deg[u] == 0)
            .map(|u| sum_out[u])
            .sum();
        if src_sum > 0.0 {
            src_sum
        } else {
            columns[0].iter().map(|&u| node_flow[u]).sum::<f64>().max(1.0)
        }
    };

    // Spacing parameters from density
    let (node_w, node_gap, base_plot_h, density_x_scale): (f64, f64, f64, f64) = match density {
        LayoutDensity::Compact => (14.0, 14.0, 400.0, 0.90),
        LayoutDensity::Balanced => (16.0, 18.0, 460.0, 1.00),
        LayoutDensity::Spacious => (18.0, 24.0, 520.0, 1.15),
    };

    let max_nodes_in_col = columns.iter().map(Vec::len).max().unwrap_or(1);
    let plot_h = (base_plot_h).max((max_nodes_in_col as f64) * 58.0);

    // Compute strict vertical flow scale ky so node_flow * ky fits every column with node_gap.
    let mut ky = f64::INFINITY;
    for col in &columns {
        let col_sum: f64 = col.iter().map(|&u| node_flow[u]).sum();
        if col_sum > 0.0 {
            let gaps_h = (col.len().saturating_sub(1) as f64) * node_gap;
            let avail_h = (plot_h - gaps_h).max(40.0);
            ky = ky.min(avail_h / col_sum);
        }
    }
    if !ky.is_finite() || ky <= 0.0 {
        ky = 1.0;
    }

    let node_h: Vec<f64> = (0..n_nodes).map(|u| (node_flow[u] * ky).max(2.0)).collect();

    // Precompute display labels and widths to size margins cleanly
    let unit_ref = diagram.unit.as_deref();
    let mut title_strs: Vec<String> = Vec::with_capacity(n_nodes);
    let mut meta_strs: Vec<String> = Vec::with_capacity(n_nodes);
    let mut label_ws: Vec<f64> = Vec::with_capacity(n_nodes);
    let mut label_hs: Vec<f64> = Vec::with_capacity(n_nodes);

    for u in 0..n_nodes {
        let t = raw_nodes[u].label.clone();
        let m = format!(
            "{} · {}",
            format_flow_value(node_flow[u], unit_ref),
            format_pct(node_flow[u], total_flow)
        );
        let tw = text_width(&t, 12.0, false, 0.0);
        let mw = text_width(&m, 10.0, true, 0.0) + 12.0;
        let box_w = tw.max(mw) + 14.0;
        let box_h = 34.0;
        title_strs.push(t);
        meta_strs.push(m);
        label_ws.push(box_w);
        label_hs.push(box_h);
    }

    // Header height
    let title_str = diagram
        .title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Sankey Flow Diagram")
        .to_string();
    let subtitle_str = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} nodes · {} flows · {} stages · Total {}",
                n_nodes,
                diagram.links.len(),
                num_cols,
                format_flow_value(total_flow, unit_ref)
            )
        });

    let header_h = 64.0;
    let stage_band_h = 26.0;
    let plot_top = ceil4(20.0 + header_h + stage_band_h);
    let plot_bottom = plot_top + plot_h;

    let left_lbl_max = if num_cols > 1 {
        columns[0]
            .iter()
            .map(|&u| label_ws[u])
            .fold(80.0_f64, f64::max)
    } else {
        24.0
    };
    let right_lbl_max = columns[num_cols - 1]
        .iter()
        .map(|&u| label_ws[u])
        .fold(80.0_f64, f64::max);

    let left_margin = ceil4(left_lbl_max + 24.0);
    let right_margin = ceil4(right_lbl_max + 24.0);

    let mid_lbl_max = if num_cols > 2 {
        (1..num_cols - 1)
            .flat_map(|c| columns[c].iter())
            .map(|&u| label_ws[u])
            .fold(100.0_f64, f64::max)
    } else {
        120.0
    };

    let col_step = if num_cols <= 1 {
        0.0
    } else if num_cols == 2 {
        ceil4(340.0 * density_x_scale)
    } else {
        ceil4(((mid_lbl_max + 92.0) * density_x_scale).clamp(196.0, 300.0))
    };

    let min_header_w = text_width(&title_str, 18.0, false, 0.0)
        .max(text_width(&subtitle_str, 12.0, false, 0.0))
        + 48.0;

    let raw_svg_w = left_margin + ((num_cols - 1) as f64) * col_step + node_w + right_margin;
    let svg_w = ceil4(raw_svg_w.max(min_header_w));
    let extra_x = (svg_w - raw_svg_w).max(0.0);
    let effective_col_step = if num_cols > 1 {
        col_step + extra_x / ((num_cols - 1) as f64)
    } else {
        0.0
    };
    let col_x: Vec<f64> = (0..num_cols)
        .map(|c| round4(left_margin + (c as f64) * effective_col_step))
        .collect();

    // Helper: pack a column vertically with strict node_gap, centered in [plot_top, plot_bottom]
    let pack_column_centered = |col: &[usize], node_y: &mut [f64]| {
        let total_bars_h: f64 = col.iter().map(|&u| node_h[u]).sum();
        let total_gaps_h = (col.len().saturating_sub(1) as f64) * node_gap;
        let col_total_h = total_bars_h + total_gaps_h;
        let mut y = (plot_top + (plot_h - col_total_h) * 0.5).max(plot_top);
        for &u in col {
            node_y[u] = y;
            y += node_h[u] + node_gap;
        }
    };

    // Helper: resolve collisions in-place preserving current order
    let resolve_column_collisions = |col: &[usize], node_y: &mut [f64]| {
        if col.is_empty() {
            return;
        }
        // Clamp first node >= plot_top
        if node_y[col[0]] < plot_top {
            node_y[col[0]] = plot_top;
        }
        // Top-to-bottom push
        for k in 1..col.len() {
            let prev = col[k - 1];
            let curr = col[k];
            let min_y = node_y[prev] + node_h[prev] + node_gap;
            if node_y[curr] < min_y {
                node_y[curr] = min_y;
            }
        }
        // Bottom clamp and bottom-to-top push
        let last = col[col.len() - 1];
        if node_y[last] + node_h[last] > plot_bottom {
            node_y[last] = (plot_bottom - node_h[last]).max(plot_top);
            for k in (0..col.len() - 1).rev() {
                let curr = col[k];
                let next = col[k + 1];
                let max_y = node_y[next] - node_gap - node_h[curr];
                if node_y[curr] > max_y {
                    node_y[curr] = max_y.max(plot_top);
                }
            }
        }
    };

    // Initial placement
    let mut node_y = vec![plot_top; n_nodes];
    for col in &columns {
        pack_column_centered(col, &mut node_y);
    }

    // 2. Iterative weighted barycenter ordering + relaxation sweeps to minimize crossings
    let count_crossings = |cols: &[Vec<usize>], ny: &[f64]| -> f64 {
        let mut rank_pos = vec![0usize; n_nodes];
        for col in cols {
            for (pos, &u) in col.iter().enumerate() {
                rank_pos[u] = pos;
            }
        }
        let mut score = 0.0_f64;
        for c in 0..cols.len().saturating_sub(1) {
            let mut edges_c: Vec<(usize, usize, f64)> = Vec::new();
            for &u in &cols[c] {
                for &(v, w) in &adj[u] {
                    if node_col[v] > node_col[u] {
                        edges_c.push((u, v, w));
                    }
                }
            }
            for i in 0..edges_c.len() {
                let (u1, v1, w1) = edges_c[i];
                let y_u1 = ny[u1] + node_h[u1] * 0.5;
                let y_v1 = ny[v1] + node_h[v1] * 0.5;
                for &(u2, v2, w2) in &edges_c[i + 1..] {
                    let y_u2 = ny[u2] + node_h[u2] * 0.5;
                    let y_v2 = ny[v2] + node_h[v2] * 0.5;
                    if (y_u1 < y_u2 && y_v1 > y_v2) || (y_u1 > y_u2 && y_v1 < y_v2) {
                        score += w1.min(w2);
                    }
                }
            }
        }
        score
    };

    let mut best_columns = columns.clone();
    let mut best_y = node_y.clone();
    let mut best_crossings = count_crossings(&best_columns, &best_y);

    for iter in 0..12 {
        let alpha = 0.65 / (1.0 + (iter as f64) * 0.12);
        // Forward sweep (left -> right)
        for c in 1..num_cols {
            let mut bary: BTreeMap<usize, f64> = BTreeMap::new();
            for &v in &columns[c] {
                let mut w_sum = 0.0_f64;
                let mut wy_sum = 0.0_f64;
                for &(u, w) in &rev_adj[v] {
                    if node_col[u] < c {
                        wy_sum += (node_y[u] + node_h[u] * 0.5) * w;
                        w_sum += w;
                    }
                }
                let target_cy = if w_sum > 0.0 {
                    wy_sum / w_sum
                } else {
                    node_y[v] + node_h[v] * 0.5
                };
                bary.insert(v, target_cy);
                let cur_cy = node_y[v] + node_h[v] * 0.5;
                let next_cy = cur_cy + (target_cy - cur_cy) * alpha;
                node_y[v] = next_cy - node_h[v] * 0.5;
            }
            columns[c].sort_by(|&a, &b| {
                bary[&a]
                    .partial_cmp(&bary[&b])
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.cmp(&b))
            });
            if iter < 4 {
                pack_column_centered(&columns[c], &mut node_y);
            } else {
                resolve_column_collisions(&columns[c], &mut node_y);
            }
        }

        // Backward sweep (right -> left)
        for c in (0..num_cols.saturating_sub(1)).rev() {
            let mut bary: BTreeMap<usize, f64> = BTreeMap::new();
            for &u in &columns[c] {
                let mut w_sum = 0.0_f64;
                let mut wy_sum = 0.0_f64;
                for &(v, w) in &adj[u] {
                    if node_col[v] > c {
                        wy_sum += (node_y[v] + node_h[v] * 0.5) * w;
                        w_sum += w;
                    }
                }
                let target_cy = if w_sum > 0.0 {
                    wy_sum / w_sum
                } else {
                    node_y[u] + node_h[u] * 0.5
                };
                bary.insert(u, target_cy);
                let cur_cy = node_y[u] + node_h[u] * 0.5;
                let next_cy = cur_cy + (target_cy - cur_cy) * alpha;
                node_y[u] = next_cy - node_h[u] * 0.5;
            }
            columns[c].sort_by(|&a, &b| {
                bary[&a]
                    .partial_cmp(&bary[&b])
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.cmp(&b))
            });
            if iter < 4 {
                pack_column_centered(&columns[c], &mut node_y);
            } else {
                resolve_column_collisions(&columns[c], &mut node_y);
            }
        }

        let cross = count_crossings(&columns, &node_y);
        if cross + 1e-9 < best_crossings {
            best_crossings = cross;
            best_columns = columns.clone();
            best_y = node_y.clone();
        }
    }

    // Re-pack best columns cleanly with relaxation + strict collision enforcement
    columns = best_columns;
    node_y = best_y;
    for col in &columns {
        resolve_column_collisions(col, &mut node_y);
    }

    // Assign column order index and build LayoutSankeyNode list
    let mut node_order_in_col = vec![0usize; n_nodes];
    for col in &columns {
        for (ord, &u) in col.iter().enumerate() {
            node_order_in_col[u] = ord;
        }
    }

    // Place labels and de-overlap label boxes within each column
    let mut layout_nodes: Vec<LayoutSankeyNode> = Vec::with_capacity(n_nodes);
    for u in 0..n_nodes {
        let col = node_col[u];
        let x = col_x[col];
        let y = round4(node_y[u]);
        let h = node_h[u];
        let cy = y + h * 0.5;
        let phase = raw_nodes[u].phase_color.unwrap_or_else(|| {
            let idx = (col + node_order_in_col[u]) % DEFAULT_PHASES.len();
            DEFAULT_PHASES[idx]
        });
        let palette = resolve_sankey_node_palette(raw_nodes[u].tone, phase);

        let lw = label_ws[u];
        let lh = label_hs[u];
        let (side, lx) = if col == 0 && num_cols > 1 {
            (LabelSide::Left, (x - 10.0 - lw).max(8.0))
        } else {
            let right_x = x + node_w + 10.0;
            if right_x + lw <= svg_w - 8.0 {
                (LabelSide::Right, right_x)
            } else {
                (LabelSide::Left, (x - 10.0 - lw).max(8.0))
            }
        };
        let ly = (cy - lh * 0.5).clamp(plot_top - 4.0, plot_bottom - lh + 4.0);

        layout_nodes.push(LayoutSankeyNode {
            id: raw_nodes[u].id.clone(),
            label: raw_nodes[u].label.clone(),
            column: col,
            sum_in: sum_in[u],
            sum_out: sum_out[u],
            flow: node_flow[u],
            x,
            y,
            w: node_w,
            h,
            cy,
            phase_color: phase,
            tone: raw_nodes[u].tone,
            palette,
            label_x: lx,
            label_y: ly,
            label_w: lw,
            label_h: lh,
            label_side: side,
            title_text: title_strs[u].clone(),
            meta_text: meta_strs[u].clone(),
        });
    }

    // Vertical label collision resolution per column
    let label_gap = 4.0;
    for col in &columns {
        if col.len() <= 1 {
            continue;
        }
        // Top-to-bottom push
        for k in 1..col.len() {
            let prev = col[k - 1];
            let curr = col[k];
            let min_y = layout_nodes[prev].label_y + layout_nodes[prev].label_h + label_gap;
            if layout_nodes[curr].label_y < min_y {
                layout_nodes[curr].label_y = min_y;
            }
        }
        // Bottom clamp & bottom-to-top push
        let last = col[col.len() - 1];
        let max_bottom = plot_bottom + 8.0;
        if layout_nodes[last].label_y + layout_nodes[last].label_h > max_bottom {
            layout_nodes[last].label_y = (max_bottom - layout_nodes[last].label_h).max(plot_top - 4.0);
            for k in (0..col.len() - 1).rev() {
                let curr = col[k];
                let next = col[k + 1];
                let max_y = layout_nodes[next].label_y - label_gap - layout_nodes[curr].label_h;
                if layout_nodes[curr].label_y > max_y {
                    layout_nodes[curr].label_y = max_y.max(plot_top - 4.0);
                }
            }
        }
    }

    // 3. Vertical link slot packing on source right edge and target left edge
    let mut out_links: Vec<Vec<usize>> = vec![Vec::new(); n_nodes];
    let mut in_links: Vec<Vec<usize>> = vec![Vec::new(); n_nodes];
    for (li, lr) in link_refs.iter().enumerate() {
        out_links[lr.u].push(li);
        in_links[lr.v].push(li);
    }

    for u in 0..n_nodes {
        out_links[u].sort_by(|&a, &b| {
            let va = link_refs[a].v;
            let vb = link_refs[b].v;
            layout_nodes[va]
                .cy
                .partial_cmp(&layout_nodes[vb].cy)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| layout_nodes[va].x.partial_cmp(&layout_nodes[vb].x).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.cmp(&b))
        });
        in_links[u].sort_by(|&a, &b| {
            let ua = link_refs[a].u;
            let ub = link_refs[b].u;
            layout_nodes[ua]
                .cy
                .partial_cmp(&layout_nodes[ub].cy)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| layout_nodes[ua].x.partial_cmp(&layout_nodes[ub].x).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.cmp(&b))
        });
    }

    let mut sy0 = vec![0.0_f64; link_refs.len()];
    let mut sy1 = vec![0.0_f64; link_refs.len()];
    let mut ty0 = vec![0.0_f64; link_refs.len()];
    let mut ty1 = vec![0.0_f64; link_refs.len()];

    for u in 0..n_nodes {
        let mut cur_y = layout_nodes[u].y;
        let max_y = layout_nodes[u].y + layout_nodes[u].h;
        for &li in &out_links[u] {
            let h = link_refs[li].value * ky;
            sy0[li] = cur_y;
            sy1[li] = (cur_y + h).min(max_y);
            cur_y += h;
        }
        let mut cur_y_in = layout_nodes[u].y;
        for &li in &in_links[u] {
            let h = link_refs[li].value * ky;
            ty0[li] = cur_y_in;
            ty1[li] = (cur_y_in + h).min(max_y);
            cur_y_in += h;
        }
    }

    let mut layout_links: Vec<LayoutSankeyLink> = Vec::with_capacity(link_refs.len());
    for (li, lr) in link_refs.iter().enumerate() {
        let src = &layout_nodes[lr.u];
        let dst = &layout_nodes[lr.v];
        let x0 = src.x + src.w;
        let x1 = dst.x;
        let a0 = sy0[li];
        let a1 = sy1[li];
        let b0 = ty0[li];
        let b1 = ty1[li];

        let path_d = if x1 > x0 + 2.0 {
            let mx = (x0 + x1) * 0.5;
            format!(
                "M {} {} C {} {}, {} {}, {} {} L {} {} C {} {}, {} {}, {} {} Z",
                fmt_num(x0),
                fmt_num(a0),
                fmt_num(mx),
                fmt_num(a0),
                fmt_num(mx),
                fmt_num(b0),
                fmt_num(x1),
                fmt_num(b0),
                fmt_num(x1),
                fmt_num(b1),
                fmt_num(mx),
                fmt_num(b1),
                fmt_num(mx),
                fmt_num(a1),
                fmt_num(x0),
                fmt_num(a1),
            )
        } else {
            // Back/same-column fallback arc if user forced non-monotonic explicit columns
            let span = ((x0 - x1).abs() * 0.35).max(36.0);
            format!(
                "M {} {} C {} {}, {} {}, {} {} L {} {} C {} {}, {} {}, {} {} Z",
                fmt_num(x0),
                fmt_num(a0),
                fmt_num(x0 + span),
                fmt_num(a0),
                fmt_num(x1 - span),
                fmt_num(b0),
                fmt_num(x1),
                fmt_num(b0),
                fmt_num(x1),
                fmt_num(b1),
                fmt_num(x1 - span),
                fmt_num(b1),
                fmt_num(x0 + span),
                fmt_num(a1),
                fmt_num(x0),
                fmt_num(a1),
            )
        };

        layout_links.push(LayoutSankeyLink {
            source_idx: lr.u,
            target_idx: lr.v,
            value: lr.value,
            label: lr.label.clone(),
            sy0: a0,
            sy1: a1,
            ty0: b0,
            ty1: b1,
            x0,
            x1,
            path_d,
            stroke_color: src.palette.stroke,
            fill_color: src.palette.stroke,
        });
    }

    let max_lbl_bottom = layout_nodes
        .iter()
        .map(|n| n.label_y + n.label_h)
        .fold(plot_bottom, f64::max);
    let svg_h = ceil4(max_lbl_bottom.max(plot_bottom) + 24.0);

    Ok(SankeyLayout {
        nodes: layout_nodes,
        links: layout_links,
        num_cols,
        col_x,
        node_w,
        total_flow,
        ky,
        svg_w,
        svg_h,
        plot_top,
        plot_bottom,
        title: title_str,
        subtitle: subtitle_str,
    })
}

fn css_dom_key(idx: usize, id: &str) -> String {
    let mut s = slugify(id, "sankey");
    if s.is_empty() {
        s = "node".to_string();
    }
    format!("n{idx}-{s}")
}

fn build_sankey_css(
    root_id: &str,
    layout: &SankeyLayout,
    dom_keys: &[String],
    profile: Option<&ThemeProfile>,
) -> String {
    let base = svg_theme_style(root_id, profile);
    let mut rules: Vec<String> = vec![
        base,
        format!(
            "#{root_id} .sankey-link {{ cursor: pointer; transition: opacity 0.18s ease; }}"
        ),
        format!(
            "#{root_id} .sankey-link path.ribbon {{ fill-opacity: 0.34; stroke-width: 0.75px; stroke-opacity: 0.52; transition: fill-opacity 0.16s ease, stroke-opacity 0.16s ease, stroke-width 0.16s ease; }}"
        ),
        format!(
            "#{root_id} .sankey-node {{ cursor: pointer; transition: opacity 0.18s ease; }}"
        ),
        format!(
            "#{root_id} .sankey-node rect.node-bar {{ transition: filter 0.16s ease; }}"
        ),
        format!(
            "#{root_id}:has(.sankey-link:hover, .sankey-node:hover) .sankey-link path.ribbon {{ fill-opacity: 0.12; stroke-opacity: 0.20; }}"
        ),
        format!(
            "#{root_id}:has(.sankey-node:hover) .sankey-node {{ opacity: 0.45; }}"
        ),
        format!(
            "#{root_id} .sankey-link:hover path.ribbon {{ fill-opacity: 0.68; stroke-opacity: 0.92; stroke-width: 1.4px; }}"
        ),
        format!(
            "#{root_id} .sankey-node:hover {{ opacity: 1; }}"
        ),
        format!(
            "#{root_id} .sankey-node:hover rect.node-bar {{ filter: drop-shadow(0 3px 8px var(--sc-shadow)); }}"
        ),
    ];

    for (idx, _n) in layout.nodes.iter().enumerate() {
        let key = &dom_keys[idx];
        let cond = format!("#{root_id}:has(.sankey-node[data-id=\"{key}\"]:hover)");
        rules.push(format!(
            "{cond} .sankey-link[data-from=\"{key}\"] path.ribbon, {cond} .sankey-link[data-to=\"{key}\"] path.ribbon {{ fill-opacity: 0.62; stroke-opacity: 0.88; stroke-width: 1.2px; }}"
        ));
        rules.push(format!(
            "{cond} .sankey-node[data-id=\"{key}\"] {{ opacity: 1; }}"
        ));
    }

    rules.join("\n")
}

pub fn render_sankey_svg(
    diagram: &SankeyDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let layout = compute_sankey_layout(diagram, resolved.density)?;
    let unit_ref = diagram.unit.as_deref();

    let seq = next_svg_seq();
    let slug = slugify(&diagram.id, "sankey");
    let root_id = format!("{slug}-sankey-{seq}");
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");

    let dom_keys: Vec<String> = layout
        .nodes
        .iter()
        .enumerate()
        .map(|(idx, n)| css_dom_key(idx, &n.id))
        .collect();
    let css = build_sankey_css(&root_id, &layout, &dom_keys, resolved.profile.as_ref());
    let w_s = fmt_num(layout.svg_w);
    let h_s = fmt_num(layout.svg_h);
    let extra_style = format!("font-family:{FONT_SANS}");

    let mut out: Vec<String> = Vec::new();
    push_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: true,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: Some(&extra_style),
            title: &layout.title,
            desc: &layout.subtitle,
            css: &css,
        },
    );
    let grid_prefix = format!("{root_id}-");
    push_dot_grid_pattern(&mut out, &grid_prefix, "0.4");
    out.push("</defs>".to_string());

    // Paper + subtle grid
    out.push(SVG_PAPER_RECT.to_string());
    out.push(format!(
        "<rect width=\"{w_s}\" height=\"{h_s}\" rx=\"10\" fill=\"url(#{root_id}-grid)\"/>"
    ));

    // Title & subtitle
    out.push(format!(
        "<text x=\"24\" y=\"34\" fill=\"var(--sc-ink)\" font-size=\"17\" font-weight=\"700\" font-family=\"{FONT_SANS}\">{}</text>",
        esc_xml(&layout.title)
    ));
    out.push(format!(
        "<text x=\"24\" y=\"53\" fill=\"var(--sc-muted)\" font-size=\"12\" font-weight=\"400\" font-family=\"{FONT_SANS}\">{}</text>",
        esc_xml(&layout.subtitle)
    ));
    out.push(format!(
        "<line x1=\"24\" y1=\"66\" x2=\"{}\" y2=\"66\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
        fmt_num(layout.svg_w - 24.0)
    ));

    // Column stage guides & headers
    for (ci, &cx) in layout.col_x.iter().enumerate() {
        let guide_x = cx + layout.node_w * 0.5;
        let label = format!("STAGE {}", ci + 1);
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1\" stroke-dasharray=\"3 4\" opacity=\"0.55\"/>",
            fmt_num(guide_x),
            fmt_num(layout.plot_top - 8.0),
            fmt_num(guide_x),
            fmt_num(layout.plot_bottom + 4.0),
        ));
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"var(--sc-soft)\" font-size=\"9.5\" font-weight=\"600\" letter-spacing=\"0.08em\" font-family=\"{FONT_MONO}\">{label}</text>",
            fmt_num(guide_x),
            fmt_num(layout.plot_top - 16.0),
        ));
    }

    // Links (draw larger flows slightly earlier or smaller on top so thin flows stay clickable)
    let mut link_draw_order: Vec<usize> = (0..layout.links.len()).collect();
    link_draw_order.sort_by(|&a, &b| {
        layout.links[b]
            .value
            .partial_cmp(&layout.links[a].value)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.cmp(&b))
    });

    for li in link_draw_order {
        let l = &layout.links[li];
        let src = &layout.nodes[l.source_idx];
        let dst = &layout.nodes[l.target_idx];
        let val_s = format_flow_value(l.value, unit_ref);
        let pct_s = format_pct(l.value, layout.total_flow);
        let tip = if let Some(ref lbl) = l.label {
            format!("{} → {}: {} ({}, {})", src.label, dst.label, val_s, pct_s, lbl)
        } else {
            format!("{} → {}: {} ({})", src.label, dst.label, val_s, pct_s)
        };
        out.push(format!(
            "<g class=\"sankey-link\" data-from=\"{}\" data-to=\"{}\"><title>{}</title><path class=\"ribbon\" d=\"{}\" fill=\"{}\" stroke=\"{}\"/></g>",
            dom_keys[l.source_idx],
            dom_keys[l.target_idx],
            esc_xml(&tip),
            l.path_d,
            l.fill_color,
            l.stroke_color,
        ));
    }

    // Node bars + crisp title & value/percentage pill labels
    for (idx, n) in layout.nodes.iter().enumerate() {
        let val_s = format_flow_value(n.flow, unit_ref);
        let pct_s = format_pct(n.flow, layout.total_flow);
        let tip = format!("{}: {} ({})", n.label, val_s, pct_s);

        out.push(format!(
            "<g class=\"sankey-node\" data-id=\"{}\" data-col=\"{}\"><title>{}</title>",
            dom_keys[idx],
            n.column,
            esc_xml(&tip),
        ));
        out.push(format!(
            "<rect class=\"node-bar\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"1\"/>",
            fmt_num(n.x),
            fmt_num(n.y),
            fmt_num(n.w),
            fmt_num(n.h),
            n.palette.stroke,
        ));

        // Backdrop pill for intermediate columns so ribbons behind text never reduce legibility
        if n.column > 0 && n.column + 1 < layout.num_cols {
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"var(--sc-pill-bg)\" fill-opacity=\"0.92\" stroke=\"var(--sc-pill-border)\" stroke-width=\"0.75\"/>",
                fmt_num(n.label_x),
                fmt_num(n.label_y),
                fmt_num(n.label_w),
                fmt_num(n.label_h),
            ));
        }

        let meta_w = (text_width(&n.meta_text, 10.0, true, 0.0) + 12.0).min(n.label_w - 6.0);
        let meta_h = 15.0;

        let (anchor, text_x, pill_x) = match n.label_side {
            LabelSide::Left => {
                let tr = n.label_x + n.label_w - 6.0;
                ("end", tr, (tr - meta_w).max(8.0))
            }
            LabelSide::Right => {
                let tl = n.label_x + 6.0;
                ("start", tl, tl)
            }
        };
        let (title_y, pill_y) = (n.label_y + 12.5, n.label_y + 16.5);
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"{anchor}\" fill=\"var(--sc-ink)\" font-size=\"12\" font-weight=\"600\" font-family=\"{FONT_SANS}\">{}</text>\n\
             <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.75\"/>\n\
             <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"var(--sc-pill-text)\" font-size=\"10\" font-weight=\"500\" font-family=\"{FONT_MONO}\">{}</text>",
            fmt_num(text_x), fmt_num(title_y), esc_xml(&n.title_text),
            fmt_num(pill_x), fmt_num(pill_y), fmt_num(meta_w), fmt_num(meta_h), n.palette.pill_fill, n.palette.tag_stroke,
            fmt_num(pill_x + meta_w * 0.5), fmt_num(pill_y + 11.0), esc_xml(&n.meta_text),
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

pub fn render_sankey_html(
    diagram: &SankeyDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let resolved = resolve_render_options(options)?;
    let layout = compute_sankey_layout(diagram, resolved.density)?;
    let built = render_sankey_svg(diagram, options)?;
    let unit_ref = diagram.unit.as_deref();
    let terminal_flow: f64 = layout
        .nodes
        .iter()
        .filter(|n| n.sum_out == 0.0 && n.sum_in > 0.0)
        .map(|n| n.sum_in)
        .sum();
    let max_flow = |pred: fn(&LayoutSankeyNode) -> bool| {
        layout
            .nodes
            .iter()
            .filter(|n| pred(n))
            .max_by(|a, b| a.flow.partial_cmp(&b.flow).unwrap_or(std::cmp::Ordering::Equal))
    };
    let mut metrics = vec![
        html_metric(
            "Total Flow",
            format_flow_value(layout.total_flow, unit_ref),
            Some(format!("{} stages across {} nodes", layout.num_cols, layout.nodes.len())),
            true,
        ),
        html_metric(
            "Weighted Links",
            layout.links.len(),
            Some(format!("Terminal total: {}", format_flow_value(terminal_flow, unit_ref))),
            false,
        ),
    ];
    for (label, node) in [
        ("Top Source", max_flow(|n| n.column == 0)),
        ("Top Outcome", layout.nodes.iter().filter(|n| n.column + 1 == layout.num_cols).max_by(|a, b| a.flow.partial_cmp(&b.flow).unwrap_or(std::cmp::Ordering::Equal))),
    ] {
        if let Some(n) = node {
            metrics.push(html_metric(
                label,
                &n.label,
                Some(format!("{} ({})", format_flow_value(n.flow, unit_ref), format_pct(n.flow, layout.total_flow))),
                false,
            ));
        }
    }
    let table_rows = layout
        .links
        .iter()
        .map(|l| {
            vec![
                layout.nodes[l.source_idx].label.clone(),
                layout.nodes[l.target_idx].label.clone(),
                format_flow_value(l.value, unit_ref),
                format_pct(l.value, layout.total_flow),
            ]
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title: &layout.title,
            eyebrow: "SANKEY FLOW",
            subtitle: &layout.subtitle,
            block_title: None,
            block_meta: &format!(
                "{} nodes · {} flows · {}×{}",
                layout.nodes.len(),
                layout.links.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Weighted Flow Ledger",
            table_headers: &["Source", "Target", "Value", "Share"],
            table_rows: Some(table_rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

fn node_hex_colors(pal: &HexPalette, n: &LayoutSankeyNode) -> (String, String) {
    let ht = pal.resolve_tone_or_phase(n.tone, Some(n.phase_color));
    (ht.fill.clone(), ht.stroke.clone())
}

pub(crate) fn build_sankey_excalidraw_doc(
    diagram: &SankeyDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = compute_sankey_layout(diagram, resolved.density)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5341_4e4b_4559_3031, pal.paper.clone());

    doc.text("sankey-title", 24.0, 18.0, text_width(&layout.title, 17.0, false, 0.0).max(160.0), 24.0, layout.title.clone(), 17.0, 2, "left", "top", &pal.ink, None);
    doc.text("sankey-subtitle", 24.0, 44.0, text_width(&layout.subtitle, 12.0, false, 0.0).max(180.0), 18.0, layout.subtitle.clone(), 12.0, 2, "left", "top", &pal.muted, None);

    for (ci, &cx) in layout.col_x.iter().enumerate() {
        doc.text(format!("sankey-stage-{ci}"), cx + layout.node_w * 0.5 - 30.0, layout.plot_top - 24.0, 60.0, 14.0, format!("STAGE {}", ci + 1), 10.0, 3, "center", "top", &pal.muted, None);
    }

    // Collect bound arrow refs per node
    let mut node_bound: Vec<Vec<ExcalidrawBoundRef>> = vec![Vec::new(); layout.nodes.len()];
    for (li, l) in layout.links.iter().enumerate() {
        let aid = format!("sankey-link-{li}");
        node_bound[l.source_idx].push(ExcalidrawBoundRef { id: aid.clone(), kind: "arrow".to_string() });
        node_bound[l.target_idx].push(ExcalidrawBoundRef { id: aid, kind: "arrow".to_string() });
    }

    // Flow curves (centerline cubic Bezier sampled to Excalidraw smooth arrow)
    for (li, l) in layout.links.iter().enumerate() {
        let (_bg, stroke_hex) = node_hex_colors(&pal, &layout.nodes[l.source_idx]);
        let (y0, y1) = ((l.sy0 + l.sy1) * 0.5, (l.ty0 + l.ty1) * 0.5);
        let (x0, x1, mx) = (l.x0, l.x1, (l.x0 + l.x1) * 0.5);
        let pts: Vec<[f64; 2]> = (0..=4)
            .map(|step| {
                let t = (step as f64) / 4.0;
                let u = 1.0 - t;
                let bx = u * u * u * x0 + 3.0 * u * u * t * mx + 3.0 * u * t * t * mx + t * t * t * x1;
                let by = u * u * u * y0 + 3.0 * u * u * t * y0 + 3.0 * u * t * t * y1 + t * t * t * y1;
                [round4(bx - x0), round4(by - y0)]
            })
            .collect();
        let ribbon_px = (l.value * layout.ky).clamp(1.5, 24.0);
        doc.arrow(format!("sankey-link-{li}"), x0, y0, pts, &stroke_hex, round4(ribbon_px), "solid")
            .opacity(45)
            .start_binding(Some(format!("sankey-node-{}", l.source_idx)), 1.0)
            .end_binding(Some(format!("sankey-node-{}", l.target_idx)), 1.0)
            .elbowed(false);
    }

    // Node bars + title & value labels
    for (ni, n) in layout.nodes.iter().enumerate() {
        let (_pill_hex, accent_hex) = node_hex_colors(&pal, n);
        doc.rect(format!("sankey-node-{ni}"), n.x, n.y, n.w, n.h, &accent_hex, &accent_hex)
            .stroke_width(1.25)
            .bound(std::mem::take(&mut node_bound[ni]));
        let align = match n.label_side { LabelSide::Left => "right", LabelSide::Right => "left" };
        if n.column > 0 && n.column + 1 < layout.num_cols {
            doc.rect(format!("sankey-lbl-bg-{ni}"), n.label_x, n.label_y, n.label_w, n.label_h, &pal.pill_border, &pal.pill_bg)
                .stroke_width(0.75)
                .opacity(92);
        }
        let lw = (n.label_w - 12.0).max(20.0);
        doc.text(format!("sankey-lbl-title-{ni}"), n.label_x + 6.0, n.label_y + 2.0, lw, 15.0, n.title_text.clone(), 12.0, 2, align, "top", &pal.ink, None);
        doc.text(format!("sankey-lbl-meta-{ni}"), n.label_x + 6.0, n.label_y + 18.0, lw, 13.0, n.meta_text.clone(), 10.0, 3, align, "top", &pal.pill_text, None);
    }

    Ok(doc)
}

pub fn render_sankey_excalidraw(
    diagram: &SankeyDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_sankey_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRAFFIC_FUNNEL_FIXTURE: &str =
        include_str!("../../../examples/complex/traffic-funnel-sankey.mmd");

    fn assert_no_nan_or_inf(s: &str, ctx: &str) {
        assert!(!s.contains("NaN"), "{ctx}: output contains NaN");
        assert!(!s.contains("Infinity"), "{ctx}: output contains Infinity");
        assert!(!s.contains("inf\""), "{ctx}: output contains inf");
    }

    fn assert_complete_svg(svg: &str, ctx: &str) {
        assert!(svg.contains("<svg "), "{ctx}: missing <svg tag");
        assert!(svg.trim_end().ends_with("</svg>"), "{ctx}: missing closing </svg>");
        assert_no_nan_or_inf(svg, ctx);
    }

    #[test]
    fn parses_complex_traffic_funnel_fixture() {
        let diag = parse_mermaid_sankey(TRAFFIC_FUNNEL_FIXTURE)
            .expect("traffic-funnel-sankey.mmd should parse");
        assert_eq!(diag.kind, "sankey");
        assert_eq!(
            diag.title.as_deref(),
            Some("Multi-Channel Acquisition & Revenue Funnel")
        );
        assert_eq!(diag.unit.as_deref(), Some("leads"));
        assert_eq!(diag.nodes.len(), 15);
        assert_eq!(diag.links.len(), 29);

        let layout = compute_sankey_layout(&diag, LayoutDensity::Balanced)
            .expect("fixture layout should succeed");
        assert_eq!(layout.num_cols, 5);
        assert!((layout.total_flow - 10_000.0).abs() < 1e-6);

        // Verify source column 0 and terminal column 4 alignment
        for n in &layout.nodes {
            if n.sum_in == 0.0 {
                assert_eq!(n.column, 0, "source node {} should be in col 0", n.id);
            }
            if n.sum_out == 0.0 {
                assert_eq!(
                    n.column,
                    layout.num_cols - 1,
                    "terminal node {} should be in final col",
                    n.id
                );
            }
            // Flow conservation on intermediate nodes of the funnel
            if n.sum_in > 0.0 && n.sum_out > 0.0 {
                assert!(
                    (n.sum_in - n.sum_out).abs() < 1e-6,
                    "intermediate node {} flow mismatch: in={} out={}",
                    n.id,
                    n.sum_in,
                    n.sum_out
                );
            }
        }
    }

    #[test]
    fn parses_mermaid_variants_and_rejects_invalid_inputs() {
        let input = r#"---
title: Compute Pipeline
unit: MWh
---
%% subtitle: Quoted and comma-separated values
sankey

"Hydro, North",Grid Bus,"1,250"
Solar Array,Grid Bus,1,250
Grid Bus,Data Center,2000.5
Grid Bus,Battery Loss,499.5
"#;
        let diag = parse_mermaid_sankey(input).expect("should parse quoted/comma values");
        assert_eq!(diag.title.as_deref(), Some("Compute Pipeline"));
        assert_eq!(diag.subtitle.as_deref(), Some("Quoted and comma-separated values"));
        assert_eq!(diag.unit.as_deref(), Some("MWh"));
        assert_eq!(diag.links.len(), 4);
        assert_eq!(diag.links[0].source, "Hydro, North");
        assert!((diag.links[0].value - 1250.0).abs() < 1e-6);
        assert!((diag.links[1].value - 1250.0).abs() < 1e-6);
        assert!((diag.links[2].value - 2000.5).abs() < 1e-6);

        // Self-loop rejection
        assert!(parse_mermaid_sankey("sankey-beta\nA,A,10\n").is_err());
        // Empty input rejection
        assert!(parse_mermaid_sankey("sankey-beta\n%% just a comment\n").is_err());
        // Non-positive value rejection
        assert!(parse_mermaid_sankey("sankey-beta\nA,B,0\n").is_err());
        assert!(parse_mermaid_sankey("sankey-beta\nA,B,-5\n").is_err());
        // NaN / Infinity rejection
        assert!(parse_mermaid_sankey("sankey-beta\nA,B,NaN\n").is_err());
        assert!(parse_mermaid_sankey("sankey-beta\nA,B,inf\n").is_err());
    }

    #[test]
    fn parses_json_sankey_and_infers_missing_nodes() {
        let val: Value = serde_json::from_str(
            r#"{
            "kind": "sankey",
            "id": "energy-flow",
            "title": "Energy Distribution",
            "unit": "GW",
            "nodes": [
                { "id": "hydro", "label": "Hydro", "phaseColor": "teal", "column": 0 },
                { "id": "solar", "label": "Solar", "phaseColor": "yellow" }
            ],
            "links": [
                { "source": "hydro", "target": "grid", "value": 42.5 },
                { "source": "solar", "target": "grid", "value": 17.5 },
                { "source": "grid", "target": "industry", "value": 40.0, "label": "Direct" },
                { "source": "grid", "target": "residential", "value": 20.0 }
            ]
        }"#,
        )
        .unwrap();

        let diag = parse_json_sankey(&val).expect("valid kind:sankey JSON should parse");
        assert_eq!(diag.kind, "sankey");
        assert_eq!(diag.id, "energy-flow");
        assert_eq!(diag.unit.as_deref(), Some("GW"));
        assert_eq!(diag.nodes.len(), 5);
        assert_eq!(diag.links.len(), 4);

        let bad_kind: Value =
            serde_json::from_str(r#"{ "kind": "timeline", "links": [] }"#).unwrap();
        assert!(parse_json_sankey(&bad_kind).is_err());

        let self_loop: Value = serde_json::from_str(
            r#"{
            "kind": "sankey",
            "links": [{ "source": "A", "target": "A", "value": 10 }]
        }"#,
        )
        .unwrap();
        assert!(parse_json_sankey(&self_loop).is_err());
    }

    #[test]
    fn layout_enforces_proportional_heights_slots_no_overlaps_and_bounds() {
        let diag = parse_mermaid_sankey(TRAFFIC_FUNNEL_FIXTURE).unwrap();
        let layout = compute_sankey_layout(&diag, LayoutDensity::Balanced).unwrap();

        // 1. Node heights strictly proportional to max(sum_in, sum_out)
        for n in &layout.nodes {
            let expected_h = n.flow * layout.ky;
            assert!(
                (n.h - expected_h).abs() < 1e-6,
                "node {} height {} != flow*ky {}",
                n.id,
                n.h,
                expected_h
            );
        }

        // 2. No two nodes in the same column overlap, and no two label boxes in the same column overlap
        let mut by_col: BTreeMap<usize, Vec<&LayoutSankeyNode>> = BTreeMap::new();
        for n in &layout.nodes {
            by_col.entry(n.column).or_default().push(n);
            // Label stays strictly inside canvas horizontal bounds [8, svg_w - 8]
            assert!(
                n.label_x >= 8.0 - 1e-6,
                "node {} label_x={} < 8",
                n.id,
                n.label_x
            );
            assert!(
                n.label_x + n.label_w <= layout.svg_w - 8.0 + 1e-6,
                "node {} label_x+w={} > svg_w-8={}",
                n.id,
                n.label_x + n.label_w,
                layout.svg_w - 8.0
            );
        }
        for (col, mut nodes) in by_col {
            nodes.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
            for pair in nodes.windows(2) {
                assert!(
                    pair[0].y + pair[0].h + 10.0 <= pair[1].y + 1e-6,
                    "col {col}: node {} overlaps {}",
                    pair[0].id,
                    pair[1].id
                );
                assert!(
                    pair[0].label_y + pair[0].label_h <= pair[1].label_y + 1e-6,
                    "col {col}: label {} ({}..{}) overlaps {} ({}..{})",
                    pair[0].id,
                    pair[0].label_y,
                    pair[0].label_y + pair[0].label_h,
                    pair[1].id,
                    pair[1].label_y,
                    pair[1].label_y + pair[1].label_h
                );
            }
        }

        // 3. Link vertical slots fit inside source and target bars and sum accurately
        let mut out_slot_sum: BTreeMap<usize, f64> = BTreeMap::new();
        let mut in_slot_sum: BTreeMap<usize, f64> = BTreeMap::new();
        for l in &layout.links {
            let src = &layout.nodes[l.source_idx];
            let dst = &layout.nodes[l.target_idx];
            assert!(l.sy0 >= src.y - 1e-6 && l.sy1 <= src.y + src.h + 1e-6);
            assert!(l.ty0 >= dst.y - 1e-6 && l.ty1 <= dst.y + dst.h + 1e-6);
            *out_slot_sum.entry(l.source_idx).or_default() += l.sy1 - l.sy0;
            *in_slot_sum.entry(l.target_idx).or_default() += l.ty1 - l.ty0;
        }
        for (ni, n) in layout.nodes.iter().enumerate() {
            if let Some(&sh) = out_slot_sum.get(&ni) {
                assert!(
                    (sh - n.sum_out * layout.ky).abs() < 1e-5 && sh <= n.h + 1e-5,
                    "node {} out slot height mismatch",
                    n.id
                );
            }
            if let Some(&ih) = in_slot_sum.get(&ni) {
                assert!(
                    (ih - n.sum_in * layout.ky).abs() < 1e-5 && ih <= n.h + 1e-5,
                    "node {} in slot height mismatch",
                    n.id
                );
            }
        }
    }

    #[test]
    fn longest_path_assigns_multi_hop_dag_columns_accurately() {
        let diag = parse_mermaid_sankey(
            "sankey-beta\nA,B,10\nB,C,10\nC,D,10\nA,D,5\nA,E,3\n",
        )
        .unwrap();
        let layout = compute_sankey_layout(&diag, LayoutDensity::Balanced).unwrap();
        let col_of = |id: &str| layout.nodes.iter().find(|n| n.id == id).unwrap().column;
        assert_eq!(col_of("A"), 0);
        assert_eq!(col_of("B"), 1);
        assert_eq!(col_of("C"), 2);
        // Both D and E are terminal sinks, aligned at the rightmost column 3
        assert_eq!(col_of("D"), 3);
        assert_eq!(col_of("E"), 3);
    }

    #[test]
    fn renders_svg_across_light_and_dark_presets_with_unique_scoped_ids() {
        let diag = parse_mermaid_sankey(TRAFFIC_FUNNEL_FIXTURE).unwrap();

        let opts_c4 = RenderOptions {
            preset: Some("c4".into()),
            ..Default::default()
        };
        let opts_neon = RenderOptions {
            preset: Some("neon".into()),
            ..Default::default()
        };
        let opts_exec = RenderOptions {
            preset: Some("executive".into()),
            ..Default::default()
        };
        let opts_report = RenderOptions {
            preset: Some("report".into()),
            ..Default::default()
        };
        let opts_print = RenderOptions {
            preset: Some("print".into()),
            ..Default::default()
        };

        let s_c4 = render_sankey_svg(&diag, Some(&opts_c4)).unwrap();
        let s_neon = render_sankey_svg(&diag, Some(&opts_neon)).unwrap();
        let s_exec = render_sankey_svg(&diag, Some(&opts_exec)).unwrap();
        let s_report = render_sankey_svg(&diag, Some(&opts_report)).unwrap();
        let s_print = render_sankey_svg(&diag, Some(&opts_print)).unwrap();

        assert_complete_svg(&s_c4.svg, "c4");
        assert_complete_svg(&s_neon.svg, "neon");
        assert_complete_svg(&s_exec.svg, "executive");
        assert_complete_svg(&s_report.svg, "report");
        assert_complete_svg(&s_print.svg, "print");

        assert!(s_c4.svg.contains("data-theme=\"light\""));
        assert!(s_neon.svg.contains("data-theme=\"dark\""));
        assert!(s_exec.svg.contains("data-theme=\"light\""));
        assert!(s_c4.svg.contains("--sc-paper: #f7f9fc;"));
        assert!(s_neon.svg.contains("--sc-paper: #09090f;"));
        assert!(s_exec.svg.contains("--sc-paper: #f5f7f2;"));
        assert!(s_print.svg.contains("--sc-phase-teal-stroke: #18181b;"));
        assert!(s_c4.svg.contains("fill-opacity: 0.34;"));
        assert!(s_c4.svg.contains(".sankey-link:hover path.ribbon"));
        assert_ne!(
            s_c4.svg.lines().nth(1).unwrap(),
            s_exec.svg.lines().nth(1).unwrap(),
            "scoped SVG root ids must increment via AtomicUsize"
        );
    }

    #[test]
    fn renders_html_shell_and_valid_excalidraw_v2_json() {
        let diag = parse_mermaid_sankey(TRAFFIC_FUNNEL_FIXTURE).unwrap();

        let html = render_sankey_html(
            &diag,
            Some(&RenderOptions {
                preset: Some("report".into()),
                ..Default::default()
            }),
        )
        .expect("render_sankey_html should succeed");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("<svg "));
        assert!(html.contains("</svg>"));
        assert!(html.contains("Weighted Flow Ledger"));
        assert!(html.contains("Organic Search"));
        assert_no_nan_or_inf(&html, "html");

        for preset in ["c4", "neon", "executive"] {
            let ex = render_sankey_excalidraw(
                &diag,
                Some(&RenderOptions {
                    preset: Some(preset.into()),
                    ..Default::default()
                }),
            )
            .expect("render_sankey_excalidraw should succeed");
            assert!(
                !ex.contains("var(--"),
                "Excalidraw output for preset {preset} must not contain CSS vars"
            );
            assert_no_nan_or_inf(&ex, preset);

            let parsed: Value = serde_json::from_str(&ex).expect("valid Excalidraw JSON");
            assert_eq!(parsed["type"], "excalidraw");
            assert_eq!(parsed["version"], 2);
            assert_eq!(parsed["source"], "eleganchart");
            let elements = parsed["elements"].as_array().unwrap();
            assert!(elements.len() >= diag.nodes.len() + diag.links.len());
            let bg = parsed["appState"]["viewBackgroundColor"].as_str().unwrap();
            assert!(bg.starts_with('#'), "resolved hex bg expected, got {bg}");
        }
    }

    #[test]
    fn stress_tests_generated_multi_hop_dags_and_xml_escaping() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next_u64 = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            seed >> 16
        };

        for case in 0..12 {
            let n_nodes = 4 + (case % 9);
            let mut nodes = Vec::with_capacity(n_nodes);
            for i in 0..n_nodes {
                nodes.push(SankeyNode {
                    id: format!("n_{i}"),
                    label: format!("Stage <{}> & Node #{}", i / 3, i),
                    column: None,
                    phase_color: None,
                    tone: None,
                });
            }
            let mut links = Vec::new();
            for u in 0..n_nodes - 1 {
                let fanout = 1 + (next_u64() as usize % 3);
                for f in 0..fanout {
                    let v = (u + 1 + f + (next_u64() as usize % 2)).min(n_nodes - 1);
                    if u < v {
                        let val = ((next_u64() % 500) + 1) as f64 / 2.0;
                        links.push(SankeyLink {
                            source: format!("n_{u}"),
                            target: format!("n_{v}"),
                            value: val,
                            label: None,
                        });
                    }
                }
            }
            let diag = SankeyDiagram {
                kind: "sankey".into(),
                id: format!("gen-{case}"),
                title: Some(format!("Generated <DAG> & Flow #{case}")),
                subtitle: None,
                unit: Some("$".into()),
                nodes,
                links,
            };
            let layout = compute_sankey_layout(&diag, LayoutDensity::Compact).unwrap();
            let mut by_col: BTreeMap<usize, Vec<&LayoutSankeyNode>> = BTreeMap::new();
            for n in &layout.nodes {
                by_col.entry(n.column).or_default().push(n);
                assert!(n.label_x >= 8.0 - 1e-6);
                assert!(n.label_x + n.label_w <= layout.svg_w - 8.0 + 1e-6);
            }
            for (_col, mut col_nodes) in by_col {
                col_nodes.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
                for pair in col_nodes.windows(2) {
                    assert!(pair[0].y + pair[0].h <= pair[1].y + 1e-6);
                    assert!(pair[0].label_y + pair[0].label_h <= pair[1].label_y + 1e-6);
                }
            }
            let svg = render_sankey_svg(&diag, None).unwrap();
            assert_complete_svg(&svg.svg, &format!("gen-svg-{case}"));
            let ex = render_sankey_excalidraw(&diag, None).unwrap();
            assert!(!ex.contains("var(--"));
            assert_no_nan_or_inf(&ex, &format!("gen-ex-{case}"));
        }
    }
}
