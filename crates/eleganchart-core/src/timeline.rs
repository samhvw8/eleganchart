use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{ceil4, esc_xml, fmt_num, round4, text_width, wrap_text, FONT_MONO, FONT_SANS};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{EditorialPhaseColor, EditorialTone, PaletteEntry};
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc};
use crate::parse_util::{parse_meta_comment_directives, strip_quotes, strip_ws_inline_comment};
use crate::profiles::{resolve_render_options, RenderOptions};
use crate::svg_util::{push_dot_grid_pattern, push_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT};

const PHASE_CYCLE: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Yellow,
    EditorialPhaseColor::Pink,
];

fn default_timeline_kind() -> String {
    "timeline".to_string()
}

fn default_layers_kind() -> String {
    "layers".to_string()
}

/// A single milestone event inside a timeline period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    #[serde(alias = "text", alias = "title")]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
}

impl TimelineEvent {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            detail: None,
            badge: None,
        }
    }
}

impl From<&str> for TimelineEvent {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for TimelineEvent {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for TimelineEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(ref badge) = self.badge {
            if !badge.is_empty() {
                write!(f, "[{badge}] ")?;
            }
        }
        write!(f, "{}", self.label)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawTimelineEvent {
    Str(String),
    Obj(TimelineEvent),
}

fn deserialize_timeline_events<'de, D>(deserializer: D) -> Result<Vec<TimelineEvent>, D::Error>
where
    D: Deserializer<'de>,
{
    let items = Vec::<RawTimelineEvent>::deserialize(deserializer)?;
    Ok(items
        .into_iter()
        .filter_map(|item| match item {
            RawTimelineEvent::Str(s) => {
                let t = s.trim();
                (!t.is_empty()).then(|| TimelineEvent::new(t))
            }
            RawTimelineEvent::Obj(ev) => Some(ev),
        })
        .collect())
}

/// A period column in a horizontal milestone timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelinePeriod {
    pub period: String,
    #[serde(default, deserialize_with = "deserialize_timeline_events")]
    pub events: Vec<TimelineEvent>,
}

/// A named phase section spanning one or more contiguous timeline periods.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineSection {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(default, alias = "periods")]
    pub items: Vec<TimelinePeriod>,
}

/// Top-level IR for a horizontal milestone timeline diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineDiagram {
    #[serde(default = "default_timeline_kind")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub sections: Vec<TimelineSection>,
}

/// A component card inside an architecture layer band.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerItem {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
}

/// A horizontal stratified band inside an architecture layer stack diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerBand {
    #[serde(default)]
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(default)]
    pub items: Vec<LayerItem>,
}

/// Top-level IR for a stratified architecture layer stack diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerStackDiagram {
    #[serde(default = "default_layers_kind")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub layers: Vec<LayerBand>,
}

fn match_keyword_arg<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    if line.len() <= kw.len() {
        return None;
    }
    let (head, rest) = line.split_at(kw.len());
    if !head.eq_ignore_ascii_case(kw) {
        return None;
    }
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    let trimmed = rest.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Parse Mermaid `timeline` syntax (including `%% title:` and `%% phase:` directives) into `TimelineDiagram`.
pub fn parse_mermaid_timeline(input: &str) -> Result<TimelineDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut directives: Vec<(String, usize)> = Vec::new();
    let mut header_idx: Option<usize> = None;
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" && directives.is_empty() {
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                if lines[i].trim() == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err("Unclosed YAML frontmatter \"---\" block.".to_string());
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            directives.push((rest.trim().to_string(), i + 1));
            i += 1;
            continue;
        }
        header_idx = Some(i);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err("Mermaid timeline input is empty (expected \"timeline\" header).".to_string());
    };

    let header = lines[h_idx].trim();
    if !header.eq_ignore_ascii_case("timeline") {
        return Err(format!(
            "Line {}: expected \"timeline\" Mermaid header, got \"{header}\".",
            h_idx + 1
        ));
    }

    let mut sections: Vec<TimelineSection> = Vec::new();
    let mut cur_section = TimelineSection {
        label: "Timeline".to_string(),
        phase_color: None,
        items: Vec::new(),
    };
    let mut title_override: Option<String> = None;

    for (idx, raw_line) in lines.iter().enumerate().skip(h_idx + 1) {
        let line_no = idx + 1;
        let raw = raw_line.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(rest) = raw.strip_prefix("%%") {
            directives.push((rest.trim().to_string(), line_no));
            continue;
        }
        let clean = strip_ws_inline_comment(raw);
        if clean.is_empty() {
            continue;
        }

        if let Some(rest) = match_keyword_arg(clean, "title") {
            title_override = Some(strip_quotes(rest));
            continue;
        }
        if let Some(rest) = match_keyword_arg(clean, "section") {
            if !cur_section.items.is_empty() {
                sections.push(cur_section);
            }
            cur_section = TimelineSection {
                label: strip_quotes(rest),
                phase_color: None,
                items: Vec::new(),
            };
            continue;
        }
        if let Some(rest) = clean.strip_prefix(':') {
            let events: Vec<TimelineEvent> = rest
                .split(':')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(TimelineEvent::from)
                .collect();
            let Some(last) = cur_section.items.last_mut() else {
                return Err(format!(
                    "Line {line_no}: continuation \": event\" before any period entry."
                ));
            };
            last.events.extend(events);
            continue;
        }

        let parts: Vec<&str> = clean.split(':').map(str::trim).collect();
        if parts.len() < 2 || parts[0].is_empty() {
            return Err(format!(
                "Line {line_no}: expected \"Period : Event\" in timeline syntax, got \"{clean}\"."
            ));
        }
        let events: Vec<TimelineEvent> = parts[1..]
            .iter()
            .copied()
            .filter(|s| !s.is_empty())
            .map(TimelineEvent::from)
            .collect();
        cur_section.items.push(TimelinePeriod {
            period: parts[0].to_string(),
            events,
        });
    }

    if !cur_section.items.is_empty() {
        sections.push(cur_section);
    }
    if sections.is_empty() {
        return Err("timeline diagram contains zero milestones.".to_string());
    }

    let meta = parse_meta_comment_directives(&directives, false)?;
    for sec in &mut sections {
        if let Some(&(color, _)) = meta.phases.get(&sec.label) {
            sec.phase_color = Some(color);
        }
    }

    Ok(TimelineDiagram {
        kind: default_timeline_kind(),
        id: Some("timeline".to_string()),
        title: title_override.or(meta.title),
        subtitle: None,
        sections,
    })
}

/// Parse a JSON value with `kind: "timeline"` into `TimelineDiagram`.
pub fn parse_json_timeline(val: &Value) -> Result<TimelineDiagram, String> {
    let diagram = TimelineDiagram::deserialize(val)
        .map_err(|e| format!("Invalid JSON timeline diagram: {e}"))?;
    if diagram.kind != "timeline" {
        return Err(format!(
            "Expected JSON diagram kind \"timeline\", got \"{}\".",
            diagram.kind
        ));
    }
    Ok(diagram)
}

/// Parse a JSON value with `kind: "layers"` into `LayerStackDiagram`.
pub fn parse_json_layers(val: &Value) -> Result<LayerStackDiagram, String> {
    let mut diagram = LayerStackDiagram::deserialize(val)
        .map_err(|e| format!("Invalid JSON layer stack diagram: {e}"))?;
    if diagram.kind != "layers" {
        return Err(format!(
            "Expected JSON diagram kind \"layers\", got \"{}\".",
            diagram.kind
        ));
    }
    for (idx, layer) in diagram.layers.iter_mut().enumerate() {
        if layer.id.trim().is_empty() {
            layer.id = format!("layer-{idx}");
        }
    }
    Ok(diagram)
}

struct TimelineEventLayout {
    lines: Vec<String>,
    detail_lines: Vec<String>,
    badge: Option<String>,
    badge_w: f64,
    card_h: f64,
}

struct TimelinePeriodLayout {
    section_label: String,
    section_idx: usize,
    pal: PaletteEntry,
    phase_color: EditorialPhaseColor,
    period: String,
    events: Vec<TimelineEventLayout>,
    col_w: f64,
    total_events_h: f64,
}

struct TimelineBandLayout {
    label: String,
    pal: PaletteEntry,
    phase_color: EditorialPhaseColor,
    x1: f64,
    x2: f64,
}

struct TimelineColPos {
    x: f64,
    cx: f64,
}

struct ComputedTimelineLayout {
    periods: Vec<TimelinePeriodLayout>,
    col_positions: Vec<TimelineColPos>,
    bands: Vec<TimelineBandLayout>,
    section_bar_y: f64,
    period_y: f64,
    spine_y: f64,
    cards_start_y: f64,
    svg_w: f64,
    svg_h: f64,
}

fn layout_timeline(
    diagram: &TimelineDiagram,
    density: crate::profiles::LayoutDensity,
) -> Result<ComputedTimelineLayout, String> {
    use crate::profiles::LayoutDensity;

    let (tl_wrap, tl_min_col_w, tl_margin_x, tl_col_gap, tl_bottom_pad) = match density {
        LayoutDensity::Compact => (21usize, 128.0_f64, 24.0_f64, 12.0_f64, 24.0_f64),
        LayoutDensity::Balanced => (24usize, 152.0_f64, 36.0_f64, 20.0_f64, 36.0_f64),
        LayoutDensity::Spacious => (26usize, 176.0_f64, 48.0_f64, 28.0_f64, 48.0_f64),
    };

    let mut all_periods: Vec<TimelinePeriodLayout> = Vec::new();
    for (si, sec) in diagram.sections.iter().enumerate() {
        let phase_color = sec
            .phase_color
            .unwrap_or_else(|| PHASE_CYCLE[si % PHASE_CYCLE.len()]);
        let pal = phase_palette(phase_color);

        for item in &sec.items {
            let mut events_layout = Vec::with_capacity(item.events.len());
            let mut max_ev_w = 0.0_f64;

            for ev in &item.events {
                let badge = ev
                    .badge
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let badge_w = badge
                    .as_deref()
                    .map(|b| ceil4(text_width(b, 8.0, true, 0.05) + 12.0).max(24.0))
                    .unwrap_or(0.0);

                let lines = wrap_text(&ev.label, tl_wrap, 3);
                for (li, line) in lines.iter().enumerate() {
                    let extra_badge = if li == 0 && badge_w > 0.0 {
                        badge_w + 6.0
                    } else {
                        0.0
                    };
                    max_ev_w = max_ev_w.max(text_width(line, 11.0, false, 0.0) + extra_badge + 28.0);
                }

                let detail_lines = ev
                    .detail
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|d| {
                        let dl = wrap_text(d, tl_wrap + 4, 2);
                        for line in &dl {
                            max_ev_w = max_ev_w.max(text_width(line, 9.5, false, 0.0) + 28.0);
                        }
                        dl
                    })
                    .unwrap_or_default();

                let extra_detail_h = if detail_lines.is_empty() {
                    0.0
                } else {
                    4.0 + (detail_lines.len() as f64) * 13.0
                };
                let extra_badge_h = if badge.is_some() && lines.len() == 1 && detail_lines.is_empty()
                {
                    4.0
                } else {
                    0.0
                };
                let card_h = ceil4(16.0 + (lines.len() as f64) * 15.0 + extra_detail_h + extra_badge_h);

                events_layout.push(TimelineEventLayout {
                    lines,
                    detail_lines,
                    badge,
                    badge_w,
                    card_h,
                });
            }

            let period_w = text_width(&item.period, 11.5, true, 0.02) + 28.0;
            let col_w = ceil4(tl_min_col_w.max(period_w).max(max_ev_w));
            let total_events_h: f64 = events_layout.iter().map(|e| e.card_h).sum::<f64>()
                + (events_layout.len().saturating_sub(1) as f64) * 10.0;

            all_periods.push(TimelinePeriodLayout {
                section_label: sec.label.clone(),
                section_idx: si,
                pal,
                phase_color,
                period: item.period.clone(),
                events: events_layout,
                col_w,
                total_events_h,
            });
        }
    }

    if all_periods.is_empty() {
        return Err("Timeline diagram must define at least one period item.".to_string());
    }

    // Ensure each phase section bar accommodates its uppercase label without overflowing neighboring bands.
    let mut sec_indices: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (pi, p) in all_periods.iter().enumerate() {
        sec_indices.entry(p.section_idx).or_default().push(pi);
    }
    for (sec_idx, indices) in sec_indices {
        let upper = diagram.sections[sec_idx].label.to_uppercase();
        let need_w = ceil4(text_width(&upper, 10.5, true, 0.06) + 38.0);
        let have_w: f64 = indices.iter().map(|&pi| all_periods[pi].col_w).sum::<f64>()
            + (indices.len().saturating_sub(1) as f64) * tl_col_gap;
        if have_w < need_w {
            let extra_per_col = ceil4((need_w - have_w) / (indices.len() as f64));
            for pi in indices {
                all_periods[pi].col_w += extra_per_col;
            }
        }
    }

    let mut x_cursor = tl_margin_x;
    let mut col_positions = Vec::with_capacity(all_periods.len());
    for p in &all_periods {
        col_positions.push(TimelineColPos {
            x: x_cursor,
            cx: round4(x_cursor + p.col_w / 2.0),
        });
        x_cursor += p.col_w + tl_col_gap;
    }

    let max_events_h = all_periods
        .iter()
        .map(|p| p.total_events_h)
        .fold(40.0_f64, f64::max);
    let section_bar_y = 32.0;
    let period_y = 78.0;
    let spine_y = 122.0;
    let cards_start_y = 148.0;
    let svg_w = 760.0_f64.max(ceil4(x_cursor - tl_col_gap + tl_margin_x));
    let svg_h = 240.0_f64.max(ceil4(cards_start_y + max_events_h + tl_bottom_pad));

    let mut bands: Vec<TimelineBandLayout> = Vec::new();
    for (i, p) in all_periods.iter().enumerate() {
        let x1 = col_positions[i].x;
        let x2 = x1 + p.col_w;
        if i > 0 && all_periods[i - 1].section_idx == p.section_idx {
            if let Some(prev) = bands.last_mut() {
                prev.x2 = x2;
            }
        } else {
            bands.push(TimelineBandLayout {
                label: p.section_label.clone(),
                pal: p.pal,
                phase_color: p.phase_color,
                x1,
                x2,
            });
        }
    }

    Ok(ComputedTimelineLayout {
        periods: all_periods,
        col_positions,
        bands,
        section_bar_y,
        period_y,
        spine_y,
        cards_start_y,
        svg_w,
        svg_h,
    })
}

fn sanitize_slug(raw: Option<&str>, fallback: &str) -> String {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback.to_string();
    };
    let clean: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    if clean.is_empty() {
        fallback.to_string()
    } else {
        clean
    }
}

fn render_timeline_svg_inner(
    diagram: &TimelineDiagram,
    options: Option<&RenderOptions>,
    include_xml_decl: bool,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_timeline(diagram, resolved.density)?;
    let slug_prefix = sanitize_slug(diagram.id.as_deref(), "timeline");

    let root_id = format!("{slug_prefix}-0-svg");
    let title_id = format!("{slug_prefix}-0-title");
    let desc_id = format!("{slug_prefix}-0-desc");
    let m_prefix = format!("{slug_prefix}-0-");
    let svg_w_s = fmt_num(layout.svg_w);
    let svg_h_s = fmt_num(layout.svg_h);

    let css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let mut out: Vec<String> = Vec::new();
    push_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: include_xml_decl,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: None,
            title: diagram
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Timeline"),
            desc: diagram
                .subtitle
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Editorial horizontal milestone timeline."),
            css: &css,
        },
    );
    push_dot_grid_pattern(&mut out, &m_prefix, "0.45");
    out.push(format!(
        "  <filter id=\"{m_prefix}shadow\" x=\"-6%\" y=\"-8%\" width=\"112%\" height=\"122%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2.2\" flood-color=\"#000000\" flood-opacity=\"0.10\"/></filter>"
    ));
    out.push("</defs>".to_string());
    out.push(SVG_PAPER_RECT.to_string());
    out.push(format!(
        "<rect width=\"{svg_w_s}\" height=\"{svg_h_s}\" fill=\"url(#{m_prefix}grid)\"/>"
    ));

    // Phase section header bars
    for b in &layout.bands {
        let bw = (b.x2 - b.x1).max(80.0);
        let text_x = b.x1 + round4(bw / 2.0);
        let text_y = layout.section_bar_y + 14.0;
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"28\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
            fmt_num(b.x1),
            fmt_num(layout.section_bar_y),
            fmt_num(bw),
            b.pal.fill,
            b.pal.stroke
        ));
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.06em\">{}</text>",
            fmt_num(text_x),
            fmt_num(text_y),
            b.pal.sub_text,
            esc_xml(&b.label.to_uppercase())
        ));
    }

    // Main horizontal spine
    let spine_left = layout.col_positions[0].cx - 16.0;
    let spine_right = layout.col_positions[layout.col_positions.len() - 1].cx + 16.0;
    let spine_y_s = fmt_num(layout.spine_y);
    out.push(format!(
        "<line x1=\"{}\" y1=\"{spine_y_s}\" x2=\"{}\" y2=\"{spine_y_s}\" stroke=\"var(--sc-edge)\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
        fmt_num(spine_left),
        fmt_num(spine_right)
    ));

    // Periods, stems, markers, and stacked event cards
    for (idx, p) in layout.periods.iter().enumerate() {
        let pos = &layout.col_positions[idx];
        let pw = ceil4(text_width(&p.period, 11.0, true, 0.02) + 20.0).max(76.0);
        let px = round4(pos.cx - pw / 2.0);
        let cx_s = fmt_num(pos.cx);

        out.push(format!(
            "<g class=\"node {}\" data-id=\"p-{idx}\">",
            p.pal.css_class
        ));
        out.push(format!(
            "  <line x1=\"{cx_s}\" y1=\"{}\" x2=\"{cx_s}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1.4\" stroke-dasharray=\"3,3\"/>",
            fmt_num(layout.period_y + 24.0),
            fmt_num(layout.cards_start_y)
        ));
        out.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"24\" rx=\"12\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
            fmt_num(px),
            fmt_num(layout.period_y),
            fmt_num(pw),
            p.pal.pill_fill,
            p.pal.stroke
        ));
        out.push(format!(
            "  <text x=\"{cx_s}\" y=\"{}\" fill=\"{}\" font-size=\"11\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.period_y + 12.0),
            p.pal.sub_text,
            esc_xml(&p.period)
        ));
        out.push(format!(
            "  <circle cx=\"{cx_s}\" cy=\"{spine_y_s}\" r=\"6\" fill=\"var(--sc-paper)\" stroke=\"{}\" stroke-width=\"2.2\"/>",
            p.pal.stroke
        ));
        out.push(format!(
            "  <circle cx=\"{cx_s}\" cy=\"{spine_y_s}\" r=\"2.5\" fill=\"{}\"/>",
            p.pal.stroke
        ));

        let mut cy = layout.cards_start_y;
        for ev in &p.events {
            out.push(format!(
                "  <rect class=\"node-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\" filter=\"url(#{m_prefix}shadow)\"/>",
                fmt_num(pos.x),
                fmt_num(cy),
                fmt_num(p.col_w),
                fmt_num(ev.card_h),
                p.pal.fill,
                p.pal.stroke
            ));

            let mut ty = cy + 16.0;
            let mut inline_done = false;
            if let Some(ref badge) = ev.badge {
                let (bx, by, btx, bty) = if ev.lines.len() == 1 {
                    let total_w = ev.badge_w + 6.0 + text_width(&ev.lines[0], 11.0, false, 0.0);
                    let sx = pos.cx - total_w / 2.0;
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"500\" font-family=\"{FONT_SANS}\">{}</text>",
                        fmt_num(sx + ev.badge_w + 6.0), fmt_num(ty), esc_xml(&ev.lines[0]),
                    ));
                    inline_done = true;
                    (sx, ty - 11.0, sx + round4(ev.badge_w / 2.0), ty - 4.0)
                } else {
                    ty = cy + 31.0;
                    (pos.cx - ev.badge_w / 2.0, cy + 6.0, pos.cx, cy + 13.0)
                };
                out.push(format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.8\"/>\n  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"7.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(bx), fmt_num(by), fmt_num(ev.badge_w), p.pal.pill_fill, p.pal.tag_stroke,
                    fmt_num(btx), fmt_num(bty), p.pal.sub_text, esc_xml(badge),
                ));
            }
            if inline_done {
                ty += 15.0;
            } else {
                for line in &ev.lines {
                    out.push(format!(
                        "  <text x=\"{cx_s}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
                        fmt_num(ty), esc_xml(line)
                    ));
                    ty += 15.0;
                }
            }

            for dline in &ev.detail_lines {
                out.push(format!(
                    "  <text x=\"{cx_s}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
                    fmt_num(ty),
                    esc_xml(dline)
                ));
                ty += 13.0;
            }

            cy += ev.card_h + 10.0;
        }

        out.push("</g>".to_string());
    }

    out.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    })
}

/// Render a `TimelineDiagram` into a standalone XML SVG document.
pub fn render_timeline_svg(
    diagram: &TimelineDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    render_timeline_svg_inner(diagram, options, true)
}

/// Render a `TimelineDiagram` into a self-contained interactive HTML page.
pub fn render_timeline_html(
    diagram: &TimelineDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_timeline_svg_inner(diagram, options, false)?;
    let total_periods: usize = diagram.sections.iter().map(|s| s.items.len()).sum();
    let total_events: usize = diagram
        .sections
        .iter()
        .map(|s| s.items.iter().map(|it| it.events.len()).sum::<usize>())
        .sum();
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Timeline");
    let block_title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Milestone Timeline");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} phases · {total_periods} milestones · {total_events} events",
                diagram.sections.len()
            )
        });
    let table_rows = diagram
        .sections
        .iter()
        .flat_map(|sec| {
            sec.items.iter().flat_map(move |it| {
                it.events.iter().map(move |ev| {
                    let ev_text = match (&ev.badge, &ev.detail) {
                        (Some(b), Some(d)) => format!("[{b}] {} — {d}", ev.label),
                        (Some(b), None) => format!("[{b}] {}", ev.label),
                        (None, Some(d)) => format!("{} — {d}", ev.label),
                        (None, None) => ev.label.clone(),
                    };
                    vec![sec.label.clone(), it.period.clone(), ev_text]
                })
            })
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · TIMELINE",
            subtitle: &subtitle,
            block_title: Some(block_title),
            block_meta: &format!(
                "{total_periods} milestones · {}×{}",
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics: vec![
                html_metric("Phases", diagram.sections.len(), None, false),
                html_metric("Milestones", total_periods, None, false),
                html_metric("Events", total_events, None, false),
            ],
            table_heading: "Full milestone schedule",
            table_headers: &["Phase", "Period", "Event"],
            table_rows: Some(table_rows),
            footer_left: "eleganchart · timeline family",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

struct SizedLayerItem<'a> {
    raw: &'a LayerItem,
    w: f64,
    h: f64,
    badge_w: f64,
}

struct LayerRow<'a> {
    items: Vec<SizedLayerItem<'a>>,
    width: f64,
    height: f64,
}

struct SizedLayer<'a> {
    layer: &'a LayerBand,
    pal: PaletteEntry,
    phase_color: EditorialPhaseColor,
    tone: Option<EditorialTone>,
    rows: Vec<LayerRow<'a>>,
    max_row_w: f64,
    items_block_h: f64,
    h: f64,
    y: f64,
}

struct ComputedLayerStackLayout<'a> {
    layers: Vec<SizedLayer<'a>>,
    label_col_w: f64,
    item_gap_x: f64,
    item_gap_y: f64,
    margin_x: f64,
    layer_w: f64,
    svg_w: f64,
    svg_h: f64,
}

fn layout_layer_stack<'a>(
    diagram: &'a LayerStackDiagram,
    density: crate::profiles::LayoutDensity,
) -> Result<ComputedLayerStackLayout<'a>, String> {
    use crate::profiles::LayoutDensity;

    if diagram.layers.is_empty() {
        return Err("Layer stack diagram must define at least one layer.".to_string());
    }

    let min_label_col_w = match density {
        LayoutDensity::Compact => 156.0,
        LayoutDensity::Balanced => 184.0,
        LayoutDensity::Spacious => 212.0,
    };
    let label_col_w = diagram
        .layers
        .iter()
        .map(|l| {
            let lw = text_width(&l.label, 13.0, false, 0.0);
            let sw = l
                .subtitle
                .as_deref()
                .map_or(0.0, |s| text_width(s, 10.0, false, 0.0));
            ceil4(lw.max(sw) + 34.0)
        })
        .fold(min_label_col_w, f64::max);

    let max_row_target = match density {
        LayoutDensity::Compact => 960.0,
        LayoutDensity::Balanced => 840.0,
        LayoutDensity::Spacious => 760.0,
    };
    let item_gap_x = match density {
        LayoutDensity::Compact => 8.0,
        LayoutDensity::Balanced => 12.0,
        LayoutDensity::Spacious => 16.0,
    };
    let item_gap_y = match density {
        LayoutDensity::Compact => 8.0,
        LayoutDensity::Balanced => 12.0,
        LayoutDensity::Spacious => 16.0,
    };
    let layer_pad_y = match density {
        LayoutDensity::Compact => 20.0,
        LayoutDensity::Balanced => 28.0,
        LayoutDensity::Spacious => 36.0,
    };
    let min_layer_h: f64 = match density {
        LayoutDensity::Compact => 60.0,
        LayoutDensity::Balanced => 72.0,
        LayoutDensity::Spacious => 84.0,
    };

    let mut sized_layers = Vec::with_capacity(diagram.layers.len());
    for (li, l) in diagram.layers.iter().enumerate() {
        let phase_color = l
            .phase_color
            .unwrap_or_else(|| PHASE_CYCLE[li % PHASE_CYCLE.len()]);
        let pal = match l.tone {
            Some(t) if t != EditorialTone::Default && t != EditorialTone::Muted => tone_palette(t),
            _ => phase_palette(phase_color),
        };

        let items: Vec<SizedLayerItem<'a>> = l
            .items
            .iter()
            .map(|it| {
                let has_badge = it.badge.as_deref().is_some_and(|b| !b.is_empty());
                let badge_w = if let Some(ref b) = it.badge.as_deref().filter(|b| !b.is_empty()) {
                    ceil4(text_width(b, 8.0, true, 0.05) + 12.0).max(24.0) + 8.0
                } else {
                    0.0
                };
                let lw = text_width(&it.label, 12.0, false, 0.0);
                let dw = it
                    .detail
                    .as_deref()
                    .filter(|d| !d.is_empty())
                    .map_or(0.0, |d| text_width(d, 9.5, false, 0.0));
                let w = ceil4(128.0_f64.max((lw + badge_w).max(dw) + 28.0));
                let has_detail = it.detail.as_deref().is_some_and(|d| !d.is_empty());
                let h = if has_detail { 48.0 } else { 34.0 };
                let _ = has_badge;
                SizedLayerItem {
                    raw: it,
                    w,
                    h,
                    badge_w,
                }
            })
            .collect();

        let mut rows: Vec<LayerRow<'a>> = Vec::new();
        let mut cur_row: Vec<SizedLayerItem<'a>> = Vec::new();
        let mut cur_w = 0.0_f64;

        for it in items {
            let add_w = if cur_row.is_empty() { 0.0 } else { item_gap_x } + it.w;
            if !cur_row.is_empty() && cur_w + add_w > max_row_target {
                let row_h = cur_row.iter().map(|r| r.h).fold(0.0_f64, f64::max);
                rows.push(LayerRow {
                    items: cur_row,
                    width: cur_w,
                    height: row_h,
                });
                cur_w = it.w;
                cur_row = vec![it];
            } else {
                cur_w += add_w;
                cur_row.push(it);
            }
        }
        if !cur_row.is_empty() {
            let row_h = cur_row.iter().map(|r| r.h).fold(0.0_f64, f64::max);
            rows.push(LayerRow {
                items: cur_row,
                width: cur_w,
                height: row_h,
            });
        }

        let items_block_h: f64 = rows.iter().map(|r| r.height).sum::<f64>()
            + (rows.len().saturating_sub(1) as f64) * item_gap_y;
        let max_row_w = rows.iter().map(|r| r.width).fold(0.0_f64, f64::max);
        let layer_h = ceil4(min_layer_h.max(items_block_h + layer_pad_y));

        sized_layers.push(SizedLayer {
            layer: l,
            pal,
            phase_color,
            tone: l.tone,
            rows,
            max_row_w,
            items_block_h,
            h: layer_h,
            y: 0.0,
        });
    }

    let max_items_w = sized_layers
        .iter()
        .map(|s| s.max_row_w)
        .fold(360.0_f64, f64::max);
    let margin_x = match density {
        LayoutDensity::Compact => 24.0,
        LayoutDensity::Balanced => 36.0,
        LayoutDensity::Spacious => 48.0,
    };
    let margin_y = match density {
        LayoutDensity::Compact => 22.0,
        LayoutDensity::Balanced => 32.0,
        LayoutDensity::Spacious => 44.0,
    };
    let layer_gap = match density {
        LayoutDensity::Compact => 10.0,
        LayoutDensity::Balanced => 16.0,
        LayoutDensity::Spacious => 22.0,
    };
    let layer_w = ceil4(label_col_w + 24.0 + max_items_w + 24.0);
    let svg_w = 760.0_f64.max(ceil4(layer_w + margin_x * 2.0));

    let mut ly_cursor = margin_y;
    for sl in &mut sized_layers {
        sl.y = ly_cursor;
        ly_cursor += sl.h + layer_gap;
    }
    let svg_h = 220.0_f64.max(ceil4(ly_cursor - layer_gap + margin_y));

    Ok(ComputedLayerStackLayout {
        layers: sized_layers,
        label_col_w,
        item_gap_x,
        item_gap_y,
        margin_x,
        layer_w,
        svg_w,
        svg_h,
    })
}

fn render_layer_stack_svg_inner(
    diagram: &LayerStackDiagram,
    options: Option<&RenderOptions>,
    include_xml_decl: bool,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_layer_stack(diagram, resolved.density)?;
    let slug_prefix = sanitize_slug(diagram.id.as_deref(), "layers");

    let root_id = format!("{slug_prefix}-0-svg");
    let title_id = format!("{slug_prefix}-0-title");
    let desc_id = format!("{slug_prefix}-0-desc");
    let m_prefix = format!("{slug_prefix}-0-");
    let svg_w_s = fmt_num(layout.svg_w);
    let svg_h_s = fmt_num(layout.svg_h);
    let margin_x_s = fmt_num(layout.margin_x);
    let layer_w_s = fmt_num(layout.layer_w);

    let css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let mut out: Vec<String> = Vec::new();
    push_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: include_xml_decl,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: None,
            title: diagram
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Architecture Layer Stack"),
            desc: diagram
                .subtitle
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Stacked architecture and governance layer diagram."),
            css: &css,
        },
    );
    push_dot_grid_pattern(&mut out, &m_prefix, "0.45");
    out.push(format!(
        "  <filter id=\"{m_prefix}shadow\" x=\"-6%\" y=\"-8%\" width=\"112%\" height=\"122%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2.2\" flood-color=\"#000000\" flood-opacity=\"0.10\"/></filter>"
    ));
    for (idx, sl) in layout.layers.iter().enumerate() {
        out.push(format!(
            "  <clipPath id=\"{m_prefix}lclip-{idx}\"><rect x=\"{margin_x_s}\" y=\"{}\" width=\"{layer_w_s}\" height=\"{}\" rx=\"12\"/></clipPath>",
            fmt_num(sl.y),
            fmt_num(sl.h)
        ));
    }
    out.push("</defs>".to_string());
    out.push(SVG_PAPER_RECT.to_string());
    out.push(format!(
        "<rect width=\"{svg_w_s}\" height=\"{svg_h_s}\" fill=\"url(#{m_prefix}grid)\"/>"
    ));

    for (idx, sl) in layout.layers.iter().enumerate() {
        let x = layout.margin_x;
        let ly = sl.y;
        let ly_s = fmt_num(ly);
        let lh_s = fmt_num(sl.h);
        let div_x_s = fmt_num(x + layout.label_col_w);

        out.push(format!(
            "<g class=\"node {}\" data-id=\"{}\">",
            sl.pal.css_class,
            esc_xml(&sl.layer.id)
        ));
        out.push(format!(
            "  <rect class=\"node-bg\" x=\"{margin_x_s}\" y=\"{ly_s}\" width=\"{layer_w_s}\" height=\"{lh_s}\" rx=\"12\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.35\" filter=\"url(#{m_prefix}shadow)\"/>",
            sl.pal.fill, sl.pal.stroke
        ));
        out.push(format!(
            "  <rect x=\"{margin_x_s}\" y=\"{ly_s}\" width=\"5.5\" height=\"{lh_s}\" fill=\"{}\" clip-path=\"url(#{m_prefix}lclip-{idx})\"/>",
            sl.pal.accent
        ));
        out.push(format!(
            "  <line x1=\"{div_x_s}\" y1=\"{}\" x2=\"{div_x_s}\" y2=\"{}\" stroke=\"{}\" stroke-opacity=\"0.35\" stroke-width=\"1\"/>",
            fmt_num(ly + 12.0),
            fmt_num(ly + sl.h - 12.0),
            sl.pal.stroke
        ));

        let has_sub = sl.layer.subtitle.as_deref().is_some_and(|s| !s.is_empty());
        let title_y = ly + if has_sub {
            round4(sl.h / 2.0) - 9.0
        } else {
            round4(sl.h / 2.0)
        };
        let label_x_s = fmt_num(x + 18.0);
        out.push(format!(
            "  <text x=\"{label_x_s}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"13\" font-weight=\"700\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(title_y),
            esc_xml(&sl.layer.label)
        ));
        if let Some(ref sub) = sl.layer.subtitle.as_deref().filter(|s| !s.is_empty()) {
            out.push(format!(
                "  <text x=\"{label_x_s}\" y=\"{}\" fill=\"{}\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(title_y + 17.0),
                sl.pal.sub_text,
                esc_xml(sub)
            ));
        }

        let mut ry = ly + round4((sl.h - sl.items_block_h) / 2.0);
        for row in &sl.rows {
            let mut ix = x + layout.label_col_w + 20.0;
            for it in &row.items {
                let iy = ry + round4((row.height - it.h) / 2.0);
                out.push(format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"var(--sc-pill-bg)\" stroke=\"{}\" stroke-opacity=\"0.55\" stroke-width=\"1\"/>",
                    fmt_num(ix),
                    fmt_num(iy),
                    fmt_num(it.w),
                    fmt_num(it.h),
                    sl.pal.stroke
                ));

                let mut tx = ix + 12.0;
                let has_detail = it.raw.detail.as_deref().is_some_and(|d| !d.is_empty());
                let top_y = if has_detail {
                    iy + 15.0
                } else {
                    iy + round4(it.h / 2.0)
                };
                let top_y_s = fmt_num(top_y);

                if let Some(ref badge) = it.raw.badge.as_deref().filter(|b| !b.is_empty()) {
                    let bw = ceil4(text_width(badge, 8.0, true, 0.05) + 12.0).max(24.0);
                    out.push(format!(
                        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.8\"/>",
                        fmt_num(tx),
                        fmt_num(top_y - 7.0),
                        fmt_num(bw),
                        sl.pal.pill_fill,
                        sl.pal.tag_stroke
                    ));
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{top_y_s}\" fill=\"{}\" font-size=\"7.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(tx + round4(bw / 2.0)),
                        sl.pal.sub_text,
                        esc_xml(badge)
                    ));
                    tx += bw + 7.0;
                    let _ = it.badge_w;
                }

                out.push(format!(
                    "  <text x=\"{}\" y=\"{top_y_s}\" fill=\"var(--sc-ink)\" font-size=\"12\" font-weight=\"600\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(tx),
                    esc_xml(&it.raw.label)
                ));

                if let Some(ref detail) = it.raw.detail.as_deref().filter(|d| !d.is_empty()) {
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9.5\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(ix + 12.0),
                        fmt_num(iy + 34.0),
                        esc_xml(detail)
                    ));
                }

                ix += it.w + layout.item_gap_x;
            }
            ry += row.height + layout.item_gap_y;
        }

        out.push("</g>".to_string());
    }

    out.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    })
}

/// Render a `LayerStackDiagram` into a standalone XML SVG document.
pub fn render_layer_stack_svg(
    diagram: &LayerStackDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    render_layer_stack_svg_inner(diagram, options, true)
}

/// Render a `LayerStackDiagram` into a self-contained interactive HTML page.
pub fn render_layer_stack_html(
    diagram: &LayerStackDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_layer_stack_svg_inner(diagram, options, false)?;
    let total_items: usize = diagram.layers.iter().map(|l| l.items.len()).sum();
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Architecture Layer Stack");
    let block_title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Stack");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("{} layers · {total_items} components", diagram.layers.len()));
    let table_rows = diagram
        .layers
        .iter()
        .flat_map(|l| {
            l.items.iter().map(move |it| {
                let comp = match it.badge.as_deref().filter(|b| !b.is_empty()) {
                    Some(b) => format!("[{b}] {}", it.label),
                    None => it.label.clone(),
                };
                let detail = it
                    .detail
                    .as_deref()
                    .filter(|d| !d.is_empty())
                    .unwrap_or("—")
                    .to_string();
                vec![l.label.clone(), comp, detail]
            })
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · LAYER STACK",
            subtitle: &subtitle,
            block_title: Some(block_title),
            block_meta: &format!(
                "{} layers · {}×{}",
                diagram.layers.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics: vec![
                html_metric("Layers", diagram.layers.len(), None, false),
                html_metric("Components", total_items, None, false),
            ],
            table_heading: "Full layer inventory",
            table_headers: &["Layer", "Component", "Details"],
            table_rows: Some(table_rows),
            footer_left: "eleganchart · layer stack family",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

// ---------------------------------------------------------------------------
// Excalidraw v2 export
// ---------------------------------------------------------------------------

/// Render a `TimelineDiagram` as an Excalidraw v2 JSON document.
pub(crate) fn build_timeline_excalidraw_doc(
    diagram: &TimelineDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_timeline(diagram, resolved.density)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let prefix = sanitize_slug(diagram.id.as_deref(), "timeline");
    let mut doc = ExcalidrawDoc::new(0x5449_4d45_4c49_4e45, pal.paper.clone());

    // 1. Phase section bars
    for (bi, b) in layout.bands.iter().enumerate() {
        let ph = pal.phase(b.phase_color);
        let bw = (b.x2 - b.x1).max(80.0);
        let bid = format!("{prefix}-band-{bi}");
        let btid = format!("{prefix}-band-txt-{bi}");
        doc.rect(
            bid.clone(),
            b.x1,
            layout.section_bar_y,
            bw,
            28.0,
            &ph.stroke,
            &ph.fill,
        )
        .stroke_width(1.2)
        .bind_text(btid.clone());
        let tw = (bw - 12.0).max(24.0);
        doc.text(
            btid,
            b.x1 + (bw - tw) / 2.0,
            layout.section_bar_y + 7.0,
            tw,
            14.0,
            b.label.to_uppercase(),
            10.5,
            3,
            "center",
            "middle",
            &ph.sub_text,
            Some(&bid),
        );
    }

    // 2. Main horizontal spine
    let spine_left = layout.col_positions[0].cx - 16.0;
    let spine_right = layout.col_positions[layout.col_positions.len() - 1].cx + 16.0;
    doc.line(
        format!("{prefix}-spine"),
        spine_left,
        layout.spine_y,
        spine_right,
        layout.spine_y,
        &pal.edge,
        2.0,
        "solid",
    );

    // 3. Periods, vertical stems, markers, and event cards
    for (idx, p) in layout.periods.iter().enumerate() {
        let ph = pal.phase(p.phase_color);
        let pos = &layout.col_positions[idx];
        let pw = ceil4(text_width(&p.period, 11.0, true, 0.02) + 20.0).max(76.0);
        let px = round4(pos.cx - pw / 2.0);

        doc.line(
            format!("{prefix}-stem-{idx}"),
            pos.cx,
            layout.period_y + 24.0,
            pos.cx,
            layout.cards_start_y,
            &pal.paper_border,
            1.4,
            "dashed",
        );

        let pid = format!("{prefix}-period-{idx}");
        let ptid = format!("{prefix}-period-txt-{idx}");
        doc.rect(
            pid.clone(),
            px,
            layout.period_y,
            pw,
            24.0,
            &ph.stroke,
            &ph.pill_fill,
        )
        .stroke_width(1.2)
        .bind_text(ptid.clone());
        doc.text(
            ptid,
            px + 6.0,
            layout.period_y + 5.0,
            (pw - 12.0).max(20.0),
            14.0,
            p.period.clone(),
            11.0,
            3,
            "center",
            "middle",
            &ph.sub_text,
            Some(&pid),
        );

        // Spine outer & inner circle markers
        doc.ellipse(
            format!("{prefix}-dot-outer-{idx}"),
            pos.cx - 6.0,
            layout.spine_y - 6.0,
            12.0,
            12.0,
            &ph.stroke,
            &pal.paper,
        )
        .stroke_width(2.2);
        doc.ellipse(
            format!("{prefix}-dot-inner-{idx}"),
            pos.cx - 2.5,
            layout.spine_y - 2.5,
            5.0,
            5.0,
            &ph.stroke,
            &ph.stroke,
        )
        .stroke_width(1.0);

        let mut cy = layout.cards_start_y;
        for (ei, ev) in p.events.iter().enumerate() {
            let cid = format!("{prefix}-card-{idx}-{ei}");
            let ctid = format!("{prefix}-card-txt-{idx}-{ei}");
            doc.rect(cid.clone(), pos.x, cy, p.col_w, ev.card_h, &ph.stroke, &ph.fill)
                .stroke_width(1.2)
                .bind_text(ctid.clone());

            let mut body_lines = ev.lines.clone();
            if let Some(ref b) = ev.badge {
                if let Some(first) = body_lines.first_mut() {
                    *first = format!("[{b}] {first}");
                }
            }
            body_lines.extend(ev.detail_lines.iter().cloned());
            let body_text = body_lines.join("\n");
            let th = (body_lines.len().max(1) as f64) * 14.5;
            let tw = (p.col_w - 16.0).max(24.0);
            doc.text(
                ctid,
                pos.x + (p.col_w - tw) / 2.0,
                cy + (ev.card_h - th) / 2.0,
                tw,
                th,
                body_text,
                11.0,
                2,
                "center",
                "middle",
                &pal.ink,
                Some(&cid),
            );

            cy += ev.card_h + 10.0;
        }
    }

    Ok(doc)
}

/// Render a `TimelineDiagram` as an Excalidraw v2 JSON document.
pub fn render_timeline_excalidraw(
    diagram: &TimelineDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_timeline_excalidraw_doc(diagram, options)?.to_json()
}

pub(crate) fn build_layer_stack_excalidraw_doc(
    diagram: &LayerStackDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_layer_stack(diagram, resolved.density)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let prefix = sanitize_slug(diagram.id.as_deref(), "layers");
    let mut doc = ExcalidrawDoc::new(0x4c41_5945_5253_544b, pal.paper.clone());

    for (li, sl) in layout.layers.iter().enumerate() {
        let ph = match sl.tone {
            Some(t) if t != EditorialTone::Default && t != EditorialTone::Muted => pal.tone(t),
            _ => pal.phase(sl.phase_color),
        };
        let x = layout.margin_x;
        let ly = sl.y;

        // Outer layer band
        doc.rect(
            format!("{prefix}-layer-{li}"),
            x,
            ly,
            layout.layer_w,
            sl.h,
            &ph.stroke,
            &ph.fill,
        )
        .stroke_width(1.35);

        // Left accent strip
        doc.rect(
            format!("{prefix}-accent-{li}"),
            x,
            ly + 4.0,
            5.5,
            (sl.h - 8.0).max(8.0),
            &ph.stroke,
            &ph.stroke,
        )
        .stroke_width(0.0)
        .roundness(None);

        // Vertical column divider
        doc.line(
            format!("{prefix}-div-{li}"),
            x + layout.label_col_w,
            ly + 12.0,
            x + layout.label_col_w,
            ly + sl.h - 12.0,
            &ph.stroke,
            1.0,
            "solid",
        )
        .opacity(35);

        // Layer title & subtitle
        let has_sub = sl.layer.subtitle.as_deref().is_some_and(|s| !s.is_empty());
        let title_y = ly + if has_sub {
            round4(sl.h / 2.0) - 18.0
        } else {
            round4(sl.h / 2.0) - 9.0
        };
        let lbl_w = (layout.label_col_w - 28.0).max(40.0);
        doc.text(
            format!("{prefix}-lbl-{li}"),
            x + 18.0,
            title_y,
            lbl_w,
            18.0,
            sl.layer.label.clone(),
            13.0,
            2,
            "left",
            "middle",
            &pal.ink,
            None,
        );
        if let Some(sub) = sl.layer.subtitle.as_deref().filter(|s| !s.is_empty()) {
            doc.text(
                format!("{prefix}-sub-{li}"),
                x + 18.0,
                title_y + 20.0,
                lbl_w,
                14.0,
                sub,
                10.0,
                3,
                "left",
                "middle",
                &ph.sub_text,
                None,
            );
        }

        // Item cards
        let mut ry = ly + round4((sl.h - sl.items_block_h) / 2.0);
        let mut item_counter = 0usize;
        for row in &sl.rows {
            let mut ix = x + layout.label_col_w + 20.0;
            for it in &row.items {
                let iy = ry + round4((row.height - it.h) / 2.0);
                doc.rect(
                    format!("{prefix}-item-{li}-{item_counter}"),
                    ix,
                    iy,
                    it.w,
                    it.h,
                    &ph.stroke,
                    &pal.pill_bg,
                )
                .stroke_width(1.0);

                let mut tx = ix + 12.0;
                let has_detail = it.raw.detail.as_deref().is_some_and(|d| !d.is_empty());
                let top_y = if has_detail {
                    iy + 13.0
                } else {
                    iy + round4(it.h / 2.0)
                };

                if let Some(badge) = it.raw.badge.as_deref().filter(|b| !b.is_empty()) {
                    let bw = ceil4(text_width(badge, 8.0, true, 0.05) + 16.0).max(28.0);
                    let bid = format!("{prefix}-badge-{li}-{item_counter}");
                    let btid = format!("{prefix}-badge-txt-{li}-{item_counter}");
                    doc.rect(bid.clone(), tx, top_y - 7.0, bw, 14.0, &ph.stroke, &ph.pill_fill)
                        .stroke_width(0.8)
                        .bind_text(btid.clone());
                    doc.text(
                        btid,
                        tx + 2.0,
                        top_y - 6.0,
                        (bw - 4.0).max(12.0),
                        12.0,
                        badge,
                        8.0,
                        3,
                        "center",
                        "middle",
                        &ph.sub_text,
                        Some(&bid),
                    );
                    tx += bw + 7.0;
                }

                let item_lbl_w = (it.w - (tx - ix) - 10.0).max(24.0);
                doc.text(
                    format!("{prefix}-item-lbl-{li}-{item_counter}"),
                    tx,
                    top_y - 8.0,
                    item_lbl_w,
                    16.0,
                    it.raw.label.clone(),
                    12.0,
                    2,
                    "left",
                    "middle",
                    &pal.ink,
                    None,
                );

                if let Some(detail) = it.raw.detail.as_deref().filter(|d| !d.is_empty()) {
                    doc.text(
                        format!("{prefix}-item-det-{li}-{item_counter}"),
                        ix + 12.0,
                        iy + 29.0,
                        (it.w - 24.0).max(24.0),
                        13.0,
                        detail,
                        9.5,
                        2,
                        "left",
                        "middle",
                        &pal.muted,
                        None,
                    );
                }

                item_counter += 1;
                ix += it.w + layout.item_gap_x;
            }
            ry += row.height + layout.item_gap_y;
        }
    }

    Ok(doc)
}

/// Render a `LayerStackDiagram` as an Excalidraw v2 JSON document.
pub fn render_layer_stack_excalidraw(
    diagram: &LayerStackDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_layer_stack_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE_TIMELINE_MMD: &str = include_str!("../../../examples/release-timeline.mmd");
    const PLATFORM_ROADMAP_MMD: &str =
        include_str!("../../../examples/complex/platform-roadmap-timeline.mmd");
    const ARCH_LAYERS_JSON: &str = include_str!("../../../examples/arch-layers.json");
    const CLOUD_PLATFORM_LAYERS_JSON: &str =
        include_str!("../../../examples/complex/cloud-platform-layers.json");

    fn assert_svg_valid_and_finite(svg: &str, width: f64, height: f64) {
        assert!(width.is_finite() && width > 0.0, "invalid width: {width}");
        assert!(height.is_finite() && height > 0.0, "invalid height: {height}");
        assert!(svg.contains("<svg "), "missing <svg opening tag");
        assert!(svg.contains("</svg>"), "missing </svg> closing tag");
        assert!(!svg.contains("NaN"), "SVG contains NaN");
        assert!(!svg.contains("Infinity"), "SVG contains Infinity");
    }

    fn assert_excalidraw_v2_valid(raw: &str) {
        assert!(!raw.contains("NaN"), "Excalidraw JSON contains NaN");
        assert!(!raw.contains("Infinity"), "Excalidraw JSON contains Infinity");
        let v: Value = serde_json::from_str(raw).expect("valid Excalidraw JSON");
        assert_eq!(v["type"], "excalidraw");
        assert_eq!(v["version"], 2);
        assert_eq!(v["source"], "eleganchart");
        let elements = v["elements"].as_array().expect("elements array");
        assert!(!elements.is_empty(), "Excalidraw elements must not be empty");
        for el in elements {
            assert!(el["x"].is_number());
            assert!(el["y"].is_number());
            assert!(el["width"].is_number());
            assert!(el["height"].is_number());
        }
    }

    #[test]
    fn mermaid_timeline_parses_sections_periods_and_renders_svg_html() {
        let parsed = parse_mermaid_timeline(RELEASE_TIMELINE_MMD).expect("parse release-timeline");
        assert_eq!(parsed.kind, "timeline");
        assert_eq!(parsed.sections.len(), 3);
        assert_eq!(parsed.sections[0].phase_color, Some(EditorialPhaseColor::Tan));
        assert_eq!(parsed.sections[1].phase_color, Some(EditorialPhaseColor::Blue));
        assert_eq!(parsed.sections[2].phase_color, Some(EditorialPhaseColor::Teal));

        let built = render_timeline_svg(&parsed, None).expect("render timeline svg");
        assert_svg_valid_and_finite(&built.svg, built.width, built.height);
        assert!(built.svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(built.svg.contains("PHASE 1"));
        assert!(built.svg.contains("Foundation"));
        assert!(built.svg.contains("Layered Sugiyama engine"));

        let html = render_timeline_html(&parsed, None).expect("render timeline html");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("<svg "));
        assert!(html.contains("</svg>"));
        assert!(html.contains("Full milestone schedule"));
        assert!(!html.contains("NaN"));
        assert!(!html.contains("Infinity"));
    }

    #[test]
    fn complex_platform_roadmap_timeline_prevents_section_bar_overflow() {
        let parsed =
            parse_mermaid_timeline(PLATFORM_ROADMAP_MMD).expect("parse platform-roadmap-timeline");
        assert_eq!(parsed.sections.len(), 4);
        assert_eq!(
            parsed.title.as_deref(),
            Some("Platform Modernization & Verification Roadmap")
        );
        assert_eq!(
            parsed.sections[1].phase_color,
            Some(EditorialPhaseColor::Purple)
        );

        let built = render_timeline_svg(&parsed, None).expect("render complex timeline");
        assert_svg_valid_and_finite(&built.svg, built.width, built.height);

        // Extract section bar widths & labels: `<rect x="..." y="32" width="..." height="28" rx="8" .../>`
        let mut bar_count = 0usize;
        let lines: Vec<&str> = built.svg.lines().collect();
        for i in 0..lines.len().saturating_sub(1) {
            if lines[i].contains("y=\"32\"") && lines[i].contains("height=\"28\" rx=\"8\"") {
                let w_start = lines[i].find("width=\"").unwrap() + 7;
                let w_end = lines[i][w_start..].find('"').unwrap() + w_start;
                let bw: f64 = lines[i][w_start..w_end].parse().unwrap();

                let t_start = lines[i + 1].find('>').unwrap() + 1;
                let t_end = lines[i + 1].rfind("</text>").unwrap();
                let label = &lines[i + 1][t_start..t_end];
                assert!(
                    bw >= (label.len() as f64) * 6.9 + 18.0,
                    "section bar width {bw} too narrow for \"{label}\""
                );
                bar_count += 1;
            }
        }
        assert_eq!(bar_count, 4);

        let excal =
            render_timeline_excalidraw(&parsed, None).expect("render timeline excalidraw");
        assert_excalidraw_v2_valid(&excal);
    }

    #[test]
    fn json_layers_parses_and_renders_svg_html_and_excalidraw() {
        let val: Value = serde_json::from_str(ARCH_LAYERS_JSON).expect("valid json");
        let parsed = parse_json_layers(&val).expect("parse arch-layers");
        assert_eq!(parsed.kind, "layers");
        assert_eq!(parsed.layers.len(), 3);

        let opts = RenderOptions {
            profile: Some(crate::profiles::ProfileSpec::Name("blueprint".to_string())),
            ..Default::default()
        };
        let built = render_layer_stack_svg(&parsed, Some(&opts)).expect("render arch-layers svg");
        assert_svg_valid_and_finite(&built.svg, built.width, built.height);
        assert!(built.svg.contains("Input Frontends"));
        assert!(built.svg.contains("Layout Engines"));
        assert!(built.svg.contains("TLA+"));

        let html = render_layer_stack_html(&parsed, Some(&opts)).expect("render arch-layers html");
        assert!(html.contains("Full layer inventory"));
        assert!(html.contains("<svg "));
        assert!(html.contains("</svg>"));

        let excal =
            render_layer_stack_excalidraw(&parsed, Some(&opts)).expect("render arch excalidraw");
        assert_excalidraw_v2_valid(&excal);
    }

    #[test]
    fn complex_cloud_platform_layers_wraps_rows_and_aligns_clip_paths() {
        let val: Value = serde_json::from_str(CLOUD_PLATFORM_LAYERS_JSON).expect("valid json");
        let parsed = parse_json_layers(&val).expect("parse cloud-platform-layers");
        assert_eq!(parsed.layers.len(), 6);

        let opts = RenderOptions {
            theme: Some("dark".to_string()),
            profile: Some(crate::profiles::ProfileSpec::Name("blueprint".to_string())),
            ..Default::default()
        };
        let built = render_layer_stack_svg(&parsed, Some(&opts)).expect("render cloud layers");
        assert_svg_valid_and_finite(&built.svg, built.width, built.height);
        assert!(
            built.width <= 1250.0,
            "wrapped layer stack should remain <= 1250px wide, got {}",
            built.width
        );

        let layer_ys: Vec<&str> = built
            .svg
            .lines()
            .filter(|l| l.contains("<rect class=\"node-bg\""))
            .map(|l| {
                let s = l.find("y=\"").unwrap() + 3;
                let e = l[s..].find('"').unwrap() + s;
                &l[s..e]
            })
            .collect();
        let clip_ys: Vec<&str> = built
            .svg
            .lines()
            .filter(|l| l.contains("<clipPath id=") && l.contains("lclip-"))
            .map(|l| {
                let s = l.find("y=\"").unwrap() + 3;
                let e = l[s..].find('"').unwrap() + s;
                &l[s..e]
            })
            .collect();
        assert_eq!(layer_ys.len(), 6);
        assert_eq!(clip_ys, layer_ys);

        let accent_bars: Vec<&str> = built
            .svg
            .lines()
            .filter(|l| l.contains("width=\"5.5\""))
            .collect();
        assert_eq!(accent_bars.len(), 6);
        for bar in accent_bars {
            assert!(
                bar.contains("clip-path=\"url("),
                "left accent bar must be clipped: {bar}"
            );
        }
    }

    #[test]
    fn presets_executive_slides_c4_neon_work_for_timeline_and_layers() {
        let timeline =
            parse_mermaid_timeline(PLATFORM_ROADMAP_MMD).expect("parse platform-roadmap-timeline");
        let layers_val: Value =
            serde_json::from_str(CLOUD_PLATFORM_LAYERS_JSON).expect("valid layers json");
        let layers = parse_json_layers(&layers_val).expect("parse cloud-platform-layers");

        for (preset, expected_theme_attr) in [
            ("executive", "data-theme=\"light\""),
            ("c4", "data-theme=\"light\""),
            ("slides", "data-theme=\"dark\""),
            ("neon", "data-theme=\"dark\""),
        ] {
            let opts = RenderOptions {
                preset: Some(preset.to_string()),
                ..Default::default()
            };

            let tl_svg = render_timeline_svg(&timeline, Some(&opts))
                .unwrap_or_else(|e| panic!("timeline svg failed for preset {preset}: {e}"));
            assert_svg_valid_and_finite(&tl_svg.svg, tl_svg.width, tl_svg.height);
            assert!(
                tl_svg.svg.contains(expected_theme_attr),
                "timeline preset {preset} missing {expected_theme_attr}"
            );
            let tl_html = render_timeline_html(&timeline, Some(&opts))
                .unwrap_or_else(|e| panic!("timeline html failed for preset {preset}: {e}"));
            assert!(tl_html.contains(expected_theme_attr));
            assert!(tl_html.contains("<svg ") && tl_html.contains("</svg>"));
            let tl_excal = render_timeline_excalidraw(&timeline, Some(&opts))
                .unwrap_or_else(|e| panic!("timeline excalidraw failed for preset {preset}: {e}"));
            assert_excalidraw_v2_valid(&tl_excal);

            let lay_svg = render_layer_stack_svg(&layers, Some(&opts))
                .unwrap_or_else(|e| panic!("layers svg failed for preset {preset}: {e}"));
            assert_svg_valid_and_finite(&lay_svg.svg, lay_svg.width, lay_svg.height);
            assert!(
                lay_svg.svg.contains(expected_theme_attr),
                "layers preset {preset} missing {expected_theme_attr}"
            );
            let lay_html = render_layer_stack_html(&layers, Some(&opts))
                .unwrap_or_else(|e| panic!("layers html failed for preset {preset}: {e}"));
            assert!(lay_html.contains(expected_theme_attr));
            assert!(lay_html.contains("<svg ") && lay_html.contains("</svg>"));
            let lay_excal = render_layer_stack_excalidraw(&layers, Some(&opts))
                .unwrap_or_else(|e| panic!("layers excalidraw failed for preset {preset}: {e}"));
            assert_excalidraw_v2_valid(&lay_excal);
        }
    }

    #[test]
    fn json_timeline_supports_string_and_object_events_and_roundtrips() {
        let json_val: Value = serde_json::from_str(
            r#"{
            "kind": "timeline",
            "id": "roadmap-json",
            "title": "JSON Roadmap",
            "subtitle": "String and structured events",
            "sections": [
                {
                    "label": "Alpha",
                    "phaseColor": "blue",
                    "items": [
                        {
                            "period": "M1",
                            "events": [
                                "Simple string event",
                                { "badge": "RFC", "label": "Structured event", "detail": "With detail line" }
                            ]
                        }
                    ]
                }
            ]
        }"#,
        )
        .unwrap();

        let parsed = parse_json_timeline(&json_val).expect("parse json timeline");
        assert_eq!(parsed.sections[0].items[0].events.len(), 2);
        assert_eq!(parsed.sections[0].items[0].events[0].label, "Simple string event");
        assert_eq!(
            parsed.sections[0].items[0].events[1].badge.as_deref(),
            Some("RFC")
        );

        let serialized = serde_json::to_value(&parsed).expect("serialize timeline");
        let reparsed = parse_json_timeline(&serialized).expect("reparse timeline");
        assert_eq!(parsed, reparsed);

        let built = render_timeline_svg(&reparsed, None).expect("render json timeline svg");
        assert_svg_valid_and_finite(&built.svg, built.width, built.height);
        assert!(built.svg.contains("RFC"));
        assert!(built.svg.contains("With detail line"));
    }

    #[test]
    fn mermaid_timeline_continuation_and_error_cases() {
        let mmd = "\
timeline
  title Product Launch
  section Prep
    Week 1 : Spec freeze
           : Security audit : Load test
";
        let parsed = parse_mermaid_timeline(mmd).expect("parse continuation");
        assert_eq!(parsed.title.as_deref(), Some("Product Launch"));
        assert_eq!(parsed.sections[0].items[0].events.len(), 3);

        assert!(parse_mermaid_timeline("timeline\n  : orphan").is_err());
        assert!(parse_mermaid_timeline("flowchart LR\n  A --> B").is_err());
        assert!(parse_mermaid_timeline("timeline\n").is_err());
    }
}
