use std::fmt::Write as _;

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
use crate::profiles::{resolve_render_options, LayoutDensity, RenderOptions};
use crate::svg_util::{next_svg_seq, write_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT};

const PACKET_PHASES: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Yellow,
    EditorialPhaseColor::Pink,
];

fn default_packet_kind() -> String {
    "packet".to_string()
}

fn default_bit_width() -> u32 {
    32
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PacketField {
    pub start_bit: u32,
    pub end_bit: u32,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<EditorialPhaseColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl PacketField {
    pub fn bit_len(&self) -> u32 {
        self.end_bit.saturating_sub(self.start_bit) + 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PacketDiagram {
    #[serde(default = "default_packet_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default = "default_bit_width")]
    pub bit_width: u32,
    pub fields: Vec<PacketField>,
}

fn split_label_and_color(raw: &str) -> (String, Option<EditorialPhaseColor>) {
    let t = raw.trim();
    if t.starts_with('"') || t.starts_with('\'') {
        let q = t.chars().next().unwrap();
        if let Some(end_q) = t[1..].find(q) {
            let label = t[1..1 + end_q].trim().to_string();
            let rest = t[2 + end_q..].trim();
            let color = rest
                .trim_start_matches(['#', '[', '(', ':'])
                .trim_end_matches([']', ')'])
                .trim();
            return (label, EditorialPhaseColor::parse_alias(color));
        }
    }
    if let Some(hash_idx) = t.rfind('#') {
        if let Some(c) = EditorialPhaseColor::parse_alias(&t[hash_idx + 1..]) {
            return (strip_quotes(&t[..hash_idx]), Some(c));
        }
    }
    (strip_quotes(t), None)
}

fn validate_packet_fields(fields: &mut [PacketField]) -> Result<(), String> {
    if fields.is_empty() {
        return Err("Packet diagram must declare at least one bit field.".to_string());
    }
    for (i, f) in fields.iter().enumerate() {
        if f.start_bit > f.end_bit {
            return Err(format!(
                "Packet field[{i}] \"{}\" has start_bit ({}) > end_bit ({}).",
                f.label, f.start_bit, f.end_bit
            ));
        }
        if f.label.trim().is_empty() {
            return Err(format!("Packet field[{i}] must have a non-empty label."));
        }
    }
    fields.sort_by_key(|f| (f.start_bit, f.end_bit));
    for pair in fields.windows(2) {
        if pair[1].start_bit <= pair[0].end_bit {
            return Err(format!(
                "Overlapping packet fields: \"{}\" ({}-{}) overlaps \"{}\" ({}-{}).",
                pair[0].label,
                pair[0].start_bit,
                pair[0].end_bit,
                pair[1].label,
                pair[1].start_bit,
                pair[1].end_bit
            ));
        }
    }
    Ok(())
}

pub fn parse_mermaid_packet(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<PacketDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();

    let mut header_idx: Option<usize> = None;
    let mut title: Option<String> = None;
    let mut subtitle: Option<String> = None;
    let mut bit_width: u32 = 32;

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
        return Err("Packet input is empty (expected `packet-beta` or `packet`).".to_string());
    };

    let header = lines[h_idx].trim();
    let header_lower = header.to_ascii_lowercase();
    if !matches!(header_lower.as_str(), "packet-beta" | "packet") {
        return Err(format!(
            "Line {}: expected `packet-beta` or `packet` header, got \"{header}\".",
            h_idx + 1
        ));
    }

    let mut fields: Vec<PacketField> = Vec::new();
    let mut next_bit: u32 = 0;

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
        if lower.starts_with("bits:") || lower.starts_with("bits ") || lower.starts_with("width:") {
            let num_str = trimmed
                .split([':', ' '])
                .rfind(|p| !p.trim().is_empty())
                .unwrap_or("");
            let w: u32 = num_str.trim().parse().map_err(|_| {
                format!("Line {line_no}: invalid bit width \"{num_str}\" (expected e.g. 16, 32, or 64).")
            })?;
            if w == 0 || w > 128 {
                return Err(format!(
                    "Line {line_no}: bit width must be between 1 and 128, got {w}."
                ));
            }
            bit_width = w;
            continue;
        }

        let Some((spec_part, label_part)) = trimmed.split_once(':') else {
            return Err(format!(
                "Line {line_no}: expected `<start>-<end>: \"Label\"` or `+<width>: \"Label\"`, got \"{trimmed}\"."
            ));
        };

        let spec = spec_part.trim();
        let (label, explicit_color) = split_label_and_color(label_part);
        if label.is_empty() {
            return Err(format!("Line {line_no}: packet field label must not be empty."));
        }

        let (start_bit, end_bit) = if let Some(rel_str) = spec.strip_prefix('+') {
            let width: u32 = rel_str.trim().parse().map_err(|_| {
                format!("Line {line_no}: invalid relative bit width \"{spec}\".")
            })?;
            if width == 0 {
                return Err(format!("Line {line_no}: relative bit width must be >= 1."));
            }
            let s = next_bit;
            let e = s + width - 1;
            next_bit = e + 1;
            (s, e)
        } else if let Some((s_str, e_str)) = spec.split_once('-') {
            let s: u32 = s_str.trim().parse().map_err(|_| {
                format!("Line {line_no}: invalid start bit \"{s_str}\".")
            })?;
            let e: u32 = e_str.trim().parse().map_err(|_| {
                format!("Line {line_no}: invalid end bit \"{e_str}\".")
            })?;
            if s > e {
                return Err(format!("Line {line_no}: bit range {s}-{e} has start > end."));
            }
            next_bit = next_bit.max(e + 1);
            (s, e)
        } else {
            // Single integer `16: "Flags"` represents relative bit width starting at cursor.
            let width: u32 = spec.parse().map_err(|_| {
                format!("Line {line_no}: invalid bit range or width \"{spec}\".")
            })?;
            if width == 0 {
                return Err(format!("Line {line_no}: bit width must be >= 1."));
            }
            let s = next_bit;
            let e = s + width - 1;
            next_bit = e + 1;
            (s, e)
        };

        fields.push(PacketField {
            start_bit,
            end_bit,
            label,
            color: explicit_color,
            note: None,
        });
    }

    validate_packet_fields(&mut fields)?;

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            title = Some(t.clone());
        }
    }

    let id = slugify(title.as_deref().unwrap_or("packet"), "packet");
    Ok(PacketDiagram {
        kind: default_packet_kind(),
        id,
        title,
        subtitle,
        bit_width,
        fields,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPacketField {
    #[serde(default)]
    start_bit: Option<u32>,
    #[serde(default)]
    end_bit: Option<u32>,
    #[serde(default)]
    width: Option<u32>,
    label: String,
    #[serde(default)]
    color: Option<EditorialPhaseColor>,
    #[serde(default)]
    note: Option<String>,
}

pub fn parse_json_packet_value(val: &Value) -> Result<PacketDiagram, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "Packet JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        if kind != "packet" {
            return Err(format!("Expected kind=\"packet\", got \"{kind}\"."));
        }
    }
    let title = obj
        .get("title")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    let subtitle = obj
        .get("subtitle")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    let bit_width = obj
        .get("bitWidth")
        .or_else(|| obj.get("bits"))
        .or_else(|| obj.get("width"))
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(32);
    if bit_width == 0 || bit_width > 128 {
        return Err(format!("Packet bitWidth must be between 1 and 128, got {bit_width}."));
    }

    let raw_fields: Vec<RawPacketField> = match obj.get("fields") {
        Some(v) => Vec::<RawPacketField>::deserialize(v)
            .map_err(|e| format!("Invalid packet \"fields\" array: {e}"))?,
        None => return Err("Packet JSON must contain a \"fields\" array.".to_string()),
    };

    let mut fields = Vec::with_capacity(raw_fields.len());
    let mut cursor = 0u32;
    for (i, rf) in raw_fields.into_iter().enumerate() {
        let (s, e) = match (rf.start_bit, rf.end_bit, rf.width) {
            (Some(s), Some(e), _) => {
                cursor = cursor.max(e + 1);
                (s, e)
            }
            (Some(s), None, Some(w)) => {
                if w == 0 {
                    return Err(format!("Packet field[{i}] width must be >= 1."));
                }
                let e = s + w - 1;
                cursor = cursor.max(e + 1);
                (s, e)
            }
            (None, None, Some(w)) => {
                if w == 0 {
                    return Err(format!("Packet field[{i}] width must be >= 1."));
                }
                let s = cursor;
                let e = s + w - 1;
                cursor = e + 1;
                (s, e)
            }
            _ => {
                return Err(format!(
                    "Packet field[{i}] \"{}\" must specify startBit+endBit or width.",
                    rf.label
                ));
            }
        };
        fields.push(PacketField {
            start_bit: s,
            end_bit: e,
            label: rf.label,
            color: rf.color,
            note: rf.note,
        });
    }

    validate_packet_fields(&mut fields)?;
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| slugify(title.as_deref().unwrap_or("packet"), "packet"));

    Ok(PacketDiagram {
        kind: default_packet_kind(),
        id,
        title,
        subtitle,
        bit_width,
        fields,
    })
}

pub fn parse_json_packet(input: &str) -> Result<PacketDiagram, String> {
    let val: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid packet JSON input: {e}"))?;
    parse_json_packet_value(&val)
}

#[derive(Debug, Clone)]
struct PacketCell {
    _row: u32,
    col_start: u32,
    col_end: u32,
    abs_start: u32,
    abs_end: u32,
    label: String,
    _is_continuation: bool,
    is_padding: bool,
    color: EditorialPhaseColor,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

struct PacketLayout {
    svg_w: f64,
    svg_h: f64,
    row_bits: u32,
    row_count: u32,
    bit_w: f64,
    row_h: f64,
    grid_x: f64,
    grid_y: f64,
    grid_w: f64,
    title: Option<String>,
    subtitle: Option<String>,
    cells: Vec<PacketCell>,
}

fn layout_packet(diagram: &PacketDiagram, density: LayoutDensity) -> PacketLayout {
    let row_bits = diagram.bit_width.max(1);
    let max_end = diagram.fields.iter().map(|f| f.end_bit).max().unwrap_or(row_bits - 1);
    let row_count = (max_end / row_bits) + 1;

    let base_bit_w = if row_bits <= 16 {
        36.0
    } else if row_bits <= 32 {
        23.0
    } else {
        13.5
    };
    let bit_w = match density {
        LayoutDensity::Compact => base_bit_w * 0.88,
        LayoutDensity::Balanced => base_bit_w,
        LayoutDensity::Spacious => base_bit_w * 1.14,
    };
    let row_h = match density {
        LayoutDensity::Compact => 48.0,
        LayoutDensity::Balanced => 58.0,
        LayoutDensity::Spacious => 68.0,
    };

    let has_title = diagram.title.as_deref().is_some_and(|s| !s.trim().is_empty());
    let has_sub = diagram.subtitle.as_deref().is_some_and(|s| !s.trim().is_empty());

    let pad_x = 24.0;
    let gutter_w = 54.0;
    let ruler_h = 26.0;
    let top_y = 22.0
        + if has_title { 26.0 } else { 0.0 }
        + if has_sub { 18.0 } else { 0.0 }
        + if has_title || has_sub { 8.0 } else { 0.0 };

    let grid_x = pad_x + gutter_w;
    let grid_y = top_y + ruler_h;
    let grid_w = round4((row_bits as f64) * bit_w);

    // Split fields across row boundaries & fill any unmapped bit gaps cleanly
    let mut cells: Vec<PacketCell> = Vec::new();
    let mut field_segments: Vec<(u32, u32, String, bool, EditorialPhaseColor)> = Vec::new();

    for (fi, f) in diagram.fields.iter().enumerate() {
        let color = f.color.unwrap_or(PACKET_PHASES[fi % PACKET_PHASES.len()]);
        let mut cur = f.start_bit;
        let mut first = true;
        while cur <= f.end_bit {
            let row = cur / row_bits;
            let row_end = (row + 1) * row_bits - 1;
            let seg_end = f.end_bit.min(row_end);
            let lbl = if first {
                f.label.clone()
            } else {
                format!("{} (cont.)", f.label)
            };
            field_segments.push((cur, seg_end, lbl, !first, color));
            first = false;
            cur = seg_end + 1;
        }
    }
    field_segments.sort_by_key(|s| (s.0, s.1));

    // Walk row-by-row to insert cells and reserved/gap placeholders if any gaps exist
    let total_bits = row_count * row_bits;
    let mut cursor = 0u32;
    for (s, e, lbl, is_cont, color) in field_segments {
        if cursor < s {
            let mut g_cur = cursor;
            while g_cur < s {
                let row = g_cur / row_bits;
                let row_end = (row + 1) * row_bits - 1;
                let g_end = (s - 1).min(row_end);
                let col_start = g_cur % row_bits;
                let col_end = g_end % row_bits;
                cells.push(PacketCell {
                    _row: row,
                    col_start,
                    col_end,
                    abs_start: g_cur,
                    abs_end: g_end,
                    label: "Reserved".to_string(),
                    _is_continuation: false,
                    is_padding: true,
                    color: EditorialPhaseColor::Tan,
                    x: round4(grid_x + (col_start as f64) * bit_w),
                    y: round4(grid_y + (row as f64) * row_h),
                    w: round4(((col_end - col_start + 1) as f64) * bit_w),
                    h: row_h,
                });
                g_cur = g_end + 1;
            }
        }
        let row = s / row_bits;
        let col_start = s % row_bits;
        let col_end = e % row_bits;
        cells.push(PacketCell {
            _row: row,
            col_start,
            col_end,
            abs_start: s,
            abs_end: e,
            label: lbl,
            _is_continuation: is_cont,
            is_padding: false,
            color,
            x: round4(grid_x + (col_start as f64) * bit_w),
            y: round4(grid_y + (row as f64) * row_h),
            w: round4(((col_end - col_start + 1) as f64) * bit_w),
            h: row_h,
        });
        cursor = e + 1;
    }

    if cursor < total_bits {
        let row = cursor / row_bits;
        let col_start = cursor % row_bits;
        let col_end = row_bits - 1;
        cells.push(PacketCell {
            _row: row,
            col_start,
            col_end,
            abs_start: cursor,
            abs_end: total_bits - 1,
            label: "Padding".to_string(),
            _is_continuation: false,
            is_padding: true,
            color: EditorialPhaseColor::Tan,
            x: round4(grid_x + (col_start as f64) * bit_w),
            y: round4(grid_y + (row as f64) * row_h),
            w: round4(((col_end - col_start + 1) as f64) * bit_w),
            h: row_h,
        });
    }

    let svg_w = ceil4(grid_x + grid_w + pad_x);
    let svg_h = ceil4(grid_y + (row_count as f64) * row_h + 24.0);

    PacketLayout {
        svg_w,
        svg_h,
        row_bits,
        row_count,
        bit_w,
        row_h,
        grid_x,
        grid_y,
        grid_w,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        cells,
    }
}

fn render_packet_svg_inner(
    diagram: &PacketDiagram,
    options: Option<&RenderOptions>,
) -> Result<(BuiltSvg, PacketLayout), String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_packet(diagram, resolved.density);

    let seq = next_svg_seq();
    let root_id = format!("packet-{}-{seq}", slugify(&diagram.id, "packet"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");

    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let mut out = String::with_capacity(4096 + layout.cells.len() * 384);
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
            title: layout.title.as_deref().unwrap_or("Packet Bit-Field Layout"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Bit-level wire protocol frame layout."),
            css: &base_css,
        },
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');

    if let Some(ref t) = layout.title {
        let _ = writeln!(
            out,
            "<text x=\"24\" y=\"28\" fill=\"var(--sc-ink)\" font-size=\"16\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.01em\">{}</text>",
            esc_xml(t)
        );
    }
    if let Some(ref s) = layout.subtitle {
        let sy = if layout.title.is_some() { 46.0 } else { 26.0 };
        let _ = writeln!(
            out,
            "<text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(sy),
            esc_xml(s)
        );
    }

    // Top bit ruler (0..row_bits-1)
    let ruler_label_step = if layout.bit_w >= 20.0 {
        1
    } else if layout.bit_w >= 13.0 {
        4
    } else {
        8
    };
    out.push_str("<g class=\"packet-ruler\">\n");
    let mut major_d = String::with_capacity(512);
    let mut minor_d = String::with_capacity(512);
    let mut ruler_texts = String::with_capacity(1024);
    let gy = fmt_num(layout.grid_y);
    let ruler_y = fmt_num(layout.grid_y - 11.0);
    for bit in 0..=layout.row_bits {
        let bx = round4(layout.grid_x + (bit as f64) * layout.bit_w);
        let major = bit % 8 == 0 || bit == layout.row_bits;
        let tick_h = if major { 9.0 } else { 5.0 };
        let path_target = if major { &mut major_d } else { &mut minor_d };
        let _ = write!(
            path_target,
            "M{} {}V{}",
            fmt_num(bx),
            fmt_num(layout.grid_y - tick_h),
            gy
        );
        if bit < layout.row_bits && (bit % ruler_label_step == 0 || bit == layout.row_bits - 1) {
            let weight = if bit % 8 == 0 { " font-weight=\"700\"" } else { "" };
            let _ = writeln!(
                ruler_texts,
                "  <text x=\"{}\" y=\"{ruler_y}\"{weight}>{bit}</text>",
                fmt_num(bx + layout.bit_w * 0.5)
            );
        }
    }
    if !major_d.is_empty() {
        let _ = writeln!(out, "  <path d=\"{major_d}\" fill=\"none\" stroke=\"var(--sc-muted)\" stroke-width=\"1.3\"/>");
    }
    if !minor_d.is_empty() {
        let _ = writeln!(out, "  <path d=\"{minor_d}\" fill=\"none\" stroke=\"var(--sc-muted)\" stroke-width=\"0.8\"/>");
    }
    if !ruler_texts.is_empty() {
        let _ = writeln!(
            out,
            "  <g fill=\"var(--sc-muted)\" font-size=\"9.5\" font-weight=\"500\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\">"
        );
        out.push_str(&ruler_texts);
        out.push_str("  </g>\n");
    }
    out.push_str("</g>\n");

    // Row offset gutter labels (+0, +32, +64...)
    for row in 0..layout.row_count {
        let ry = layout.grid_y + (row as f64) * layout.row_h;
        let bit_offset = row * layout.row_bits;
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"end\" dominant-baseline=\"central\">+{bit_offset}</text>",
            fmt_num(layout.grid_x - 10.0),
            fmt_num(ry + layout.row_h * 0.5)
        );
    }

    // Cells
    let mut tick_d = String::with_capacity(256);
    let mut meta = String::with_capacity(32);
    for cell in &layout.cells {
        let pal = phase_palette(cell.color);
        let fill = if cell.is_padding {
            "var(--sc-tone-muted-fill)"
        } else {
            pal.fill
        };
        let stroke = if cell.is_padding {
            "var(--sc-tone-muted-stroke)"
        } else {
            pal.stroke
        };
        let text_col = if cell.is_padding {
            "var(--sc-muted)"
        } else {
            pal.text
        };
        let dash = if cell.is_padding {
            " stroke-dasharray=\"4 3\""
        } else {
            ""
        };
        let bit_span = cell.col_end - cell.col_start + 1;

        let _ = writeln!(
            out,
            "<g class=\"packet-field\" data-bits=\"{}-{}\">",
            cell.abs_start, cell.abs_end
        );
        let _ = writeln!(
            out,
            "  <title>{} (bits {}-{}, {} bits)</title>",
            esc_xml(&cell.label),
            cell.abs_start,
            cell.abs_end,
            bit_span
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.2\"{dash}/>",
            fmt_num(cell.x),
            fmt_num(cell.y),
            fmt_num(cell.w),
            fmt_num(cell.h)
        );

        // Internal subtle bit boundary ticks along bottom edge of multi-bit cells
        if cell.col_end > cell.col_start {
            tick_d.clear();
            let yb = fmt_num(cell.y + cell.h);
            for b in (cell.col_start + 1)..=cell.col_end {
                let tx = round4(layout.grid_x + (b as f64) * layout.bit_w);
                let tick_h = if b % 8 == 0 { 7.0 } else { 3.5 };
                let _ = write!(
                    tick_d,
                    "M{} {}V{}",
                    fmt_num(tx),
                    fmt_num(cell.y + cell.h - tick_h),
                    yb
                );
            }
            let _ = writeln!(
                out,
                "  <path d=\"{tick_d}\" fill=\"none\" stroke=\"{stroke}\" stroke-opacity=\"0.45\" stroke-width=\"0.9\"/>"
            );
        }

        // Field label & bit count badge
        let cx = cell.x + cell.w * 0.5;
        let cy = cell.y + cell.h * 0.5;
        let max_chars = ((cell.w - 10.0) / 6.2).floor().max(2.0) as usize;

        if cell.w < 34.0 {
            let truncated = cell.label.chars().count() > max_chars;
            let keep = max_chars.saturating_sub(1).max(1);
            let _ = write!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{text_col}\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">",
                fmt_num(cx),
                fmt_num(cy - 6.0),
            );
            if truncated {
                let end_byte = cell.label.char_indices().nth(keep).map_or(cell.label.len(), |(b, _)| b);
                out.push_str(&esc_xml(&cell.label[..end_byte]));
                out.push('…');
            } else {
                out.push_str(&esc_xml(&cell.label));
            }
            out.push_str("</text>\n");
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"8\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{bit_span}b</text>",
                fmt_num(cx),
                fmt_num(cy + 8.0)
            );
        } else {
            let lines = wrap_text(&cell.label, max_chars, 2);
            let line_h = 13.5;
            let show_sub = cell.w >= 64.0 && !cell.is_padding;
            let total_h = (lines.len() as f64) * line_h + if show_sub { 12.0 } else { 0.0 };
            let mut ty = cy - total_h * 0.5 + line_h * 0.5;
            for line in &lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"{text_col}\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(cx),
                    fmt_num(ty),
                    esc_xml(line)
                );
                ty += line_h;
            }
            if show_sub {
                meta.clear();
                let _ = write!(meta, "{bit_span}b ({}-{})", cell.abs_start, cell.abs_end);
                if text_width(&meta, 8.5, true, 0.0) <= cell.w - 10.0 {
                    let _ = writeln!(
                        out,
                        "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"8.5\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(cx),
                        fmt_num(ty + 2.0),
                        pal.sub_text,
                        esc_xml(&meta)
                    );
                }
            }
        }
        out.push_str("</g>\n");
    }

    // Crisp outer grid border
    let _ = writeln!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\" fill=\"none\" stroke=\"var(--sc-ink)\" stroke-opacity=\"0.35\" stroke-width=\"1.2\"/>",
        fmt_num(layout.grid_x),
        fmt_num(layout.grid_y),
        fmt_num(layout.grid_w),
        fmt_num((layout.row_count as f64) * layout.row_h)
    );

    out.push_str("</svg>");
    let built = BuiltSvg {
        svg: out,
        width: layout.svg_w,
        height: layout.svg_h,
    };
    Ok((built, layout))
}

pub fn render_packet_svg(
    diagram: &PacketDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_packet_svg_inner(diagram, options)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_packet_html(
    diagram: &PacketDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let (built, layout) = render_packet_svg_inner(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Packet Bit-Field Layout");
    let total_bits = diagram.fields.iter().map(|f| f.end_bit).max().map(|m| m + 1).unwrap_or(0);
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{}-bit row width · {} fields · {} total bits ({} bytes)",
                diagram.bit_width,
                diagram.fields.len(),
                total_bits,
                (total_bits + 7) / 8
            )
        });

    let metrics = vec![
        html_metric("Row Width", format!("{} bits", diagram.bit_width), Some(format!("{} rows", layout.row_count)), false),
        html_metric("Total Bits", total_bits, Some(format!("{} bytes", (total_bits + 7) / 8)), true),
        html_metric("Fields", diagram.fields.len(), Some(format!("{}×{} SVG", fmt_num(built.width), fmt_num(built.height))), false),
    ];

    let table_rows: Vec<Vec<String>> = diagram
        .fields
        .iter()
        .map(|f| {
            vec![
                format!("{}-{}", f.start_bit, f.end_bit),
                format!("{} bits", f.bit_len()),
                f.label.clone(),
                f.note.clone().unwrap_or_else(|| "—".to_string()),
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · PACKET BIT-FIELD LAYOUT",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{}-bit rows · {} fields · {}×{}",
                diagram.bit_width,
                diagram.fields.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Bit-field specification",
            table_headers: &["Bit Range", "Width", "Field", "Notes"],
            table_rows: Some(table_rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

pub(crate) fn build_packet_excalidraw_doc(
    diagram: &PacketDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_packet(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5041_434b_4554_3332, pal.paper.clone());

    doc.rect(
        "pkt-paper",
        0.0,
        0.0,
        layout.svg_w,
        layout.svg_h,
        &pal.paper_border,
        &pal.paper,
    )
    .stroke_width(1.0);

    if let Some(ref t) = layout.title {
        doc.text(
            "pkt-title",
            24.0,
            16.0,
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

    let step = if layout.bit_w >= 20.0 { 1 } else if layout.bit_w >= 13.0 { 4 } else { 8 };
    for bit in 0..layout.row_bits {
        if bit % step == 0 || bit == layout.row_bits - 1 {
            let bx = round4(layout.grid_x + (bit as f64) * layout.bit_w);
            doc.text(
                format!("pkt-bit-{bit}"),
                bx,
                layout.grid_y - 22.0,
                layout.bit_w.max(18.0),
                14.0,
                bit.to_string(),
                9.5,
                3,
                "center",
                "middle",
                &pal.muted,
                None,
            );
        }
    }

    for row in 0..layout.row_count {
        let ry = layout.grid_y + (row as f64) * layout.row_h;
        doc.text(
            format!("pkt-row-{row}"),
            12.0,
            ry + layout.row_h * 0.5 - 8.0,
            layout.grid_x - 20.0,
            16.0,
            format!("+{}", row * layout.row_bits),
            10.0,
            3,
            "right",
            "middle",
            &pal.muted,
            None,
        );
    }

    for (ci, cell) in layout.cells.iter().enumerate() {
        let ht = if cell.is_padding {
            &pal.tone_muted
        } else {
            pal.phase(cell.color)
        };
        let cid = format!("pkt-cell-{ci}");
        let tid = format!("pkt-cell-txt-{ci}");
        let span = cell.col_end - cell.col_start + 1;
        let label = if cell.w >= 64.0 && !cell.is_padding {
            format!("{}\n({span}b: {}-{})", cell.label, cell.abs_start, cell.abs_end)
        } else {
            cell.label.clone()
        };
        doc.rect(
            cid.clone(),
            cell.x,
            cell.y,
            cell.w,
            cell.h,
            &ht.stroke,
            &ht.fill,
        )
        .stroke_width(1.2)
        .stroke_style(if cell.is_padding { "dashed" } else { "solid" })
        .roundness(None)
        .bind_text(tid.clone());
        doc.text(
            tid,
            cell.x + 3.0,
            cell.y + 4.0,
            (cell.w - 6.0).max(14.0),
            (cell.h - 8.0).max(16.0),
            label,
            10.5,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&cid),
        );
    }

    Ok(doc)
}

pub fn render_packet_excalidraw(
    diagram: &PacketDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_packet_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TCP_FIXTURE: &str = r#"
packet-beta
  title TCP Header (RFC 9293)
  bits: 32
  0-15: "Source Port"
  +16: "Destination Port"
  0-31: "Sequence Number"
  32-63: "Acknowledgment Number"
"#;

    #[test]
    fn parses_mermaid_packet_ranges_and_relative_widths() {
        let src = r#"
packet-beta
  title UDP + Flags Header
  0-15: "Source Port"
  +16: "Destination Port"
  16: "Length"
  +16: "Checksum"
"#;
        let diag = parse_mermaid_packet(src, None).expect("packet should parse");
        assert_eq!(diag.bit_width, 32);
        assert_eq!(diag.fields.len(), 4);
        assert_eq!((diag.fields[0].start_bit, diag.fields[0].end_bit), (0, 15));
        assert_eq!((diag.fields[1].start_bit, diag.fields[1].end_bit), (16, 31));
        assert_eq!((diag.fields[2].start_bit, diag.fields[2].end_bit), (32, 47));
        assert_eq!((diag.fields[3].start_bit, diag.fields[3].end_bit), (48, 63));
    }

    #[test]
    fn splits_fields_straddling_row_boundaries_with_cont() {
        let src = r#"
packet
  bits: 32
  0-15: "Header"
  16-47: "Wide Payload"
"#;
        let diag = parse_mermaid_packet(src, None).expect("packet should parse");
        let svg = render_packet_svg(&diag, None).expect("svg ok");
        assert!(svg.svg.contains("Wide Payload"));
        assert!(svg.svg.contains("Wide Payload (cont.)"));
        assert!(!svg.svg.contains("NaN"));
    }

    #[test]
    fn parses_json_packet_and_renders_all_outputs() {
        let json = r#"{
          "kind": "packet",
          "title": "Custom Frame",
          "bitWidth": 16,
          "fields": [
            { "startBit": 0, "endBit": 3, "label": "Version" },
            { "width": 12, "label": "Payload Length" },
            { "width": 16, "label": "CRC-16" }
          ]
        }"#;
        let diag = parse_json_packet(json).expect("json packet ok");
        assert_eq!(diag.bit_width, 16);
        assert_eq!(diag.fields[1].start_bit, 4);
        assert_eq!(diag.fields[1].end_bit, 15);

        let html = render_packet_html(&diag, None).expect("html ok");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · PACKET BIT-FIELD LAYOUT"));

        let ex = render_packet_excalidraw(&diag, None).expect("excalidraw ok");
        assert!(!ex.contains("var(--"));
        assert!(!ex.contains("NaN"));
        let v: Value = serde_json::from_str(&ex).unwrap();
        assert_eq!(v["type"], "excalidraw");

        assert!(parse_mermaid_packet(TCP_FIXTURE, None).is_err()); // 0-31 overlaps 0-15 in fixture check
    }

    #[test]
    fn parses_example_tcp_header_packet_fixture() {
        let raw = include_str!("../../../examples/families/tcp-header-packet.mmd");
        let diag = parse_mermaid_packet(raw, None).expect("tcp-header-packet.mmd must parse");
        assert_eq!(diag.bit_width, 32);
        assert_eq!(diag.fields.last().unwrap().end_bit, 191);
        let svg = render_packet_svg(&diag, None).expect("svg ok");
        assert!(svg.svg.contains("TCP Segment Header"));
    }
}
