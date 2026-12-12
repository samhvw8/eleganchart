pub mod atlas_layout;
pub mod banded_layout;
pub mod deconflict;
pub mod emit_excalidraw;
pub mod emit_svg;
pub mod flow_layout;
pub mod geometry;
pub mod html_shell;
pub mod route_polish;
pub mod theme;
pub mod types;

use std::collections::BTreeMap;

use crate::profiles::{resolve_render_options, MotionMode, RenderOptions, ResolvedRenderOptions};

use self::banded_layout::SectionLayoutOptions;
use self::emit_excalidraw::emit_sections_excalidraw;
use self::emit_svg::{BuiltSvg, FinalizedSection};
use self::flow_layout::{build_section_svg, layout_section};
use self::geometry::{esc_xml, fmt_num, FONT_SANS};
use self::html_shell::render_html_shell;
use self::types::{EditorialPage, EditorialSection, HtmlDiagramBlock, HtmlShellPage};

fn section_layout_options(
    resolved: &ResolvedRenderOptions,
    allow_motion: bool,
) -> SectionLayoutOptions<'_> {
    SectionLayoutOptions {
        theme: resolved.theme,
        profile: resolved.profile.as_ref(),
        density: resolved.density,
        layout: resolved.layout,
        layout_explicit: resolved.layout_explicit,
        edge_style: resolved.edge_style,
        motion: if allow_motion {
            resolved.motion
        } else {
            MotionMode::Off
        },
    }
}

fn slugify_title(title: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = true;
    for ch in title.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "statechart".to_string()
    } else {
        out
    }
}

pub fn render_editorial_svg(
    sections: &[EditorialSection],
    slug_prefix: &str,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let layout_opts = section_layout_options(&resolved, true);

    let built: Vec<(&EditorialSection, BuiltSvg)> = sections
        .iter()
        .enumerate()
        .map(|(idx, sec)| (sec, build_section_svg(sec, idx, slug_prefix, layout_opts)))
        .collect();

    if built.len() == 1 {
        let b = &built[0].1;
        return Ok(BuiltSvg {
            svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", b.svg),
            width: b.width,
            height: b.height,
        });
    }

    let max_w = built
        .iter()
        .map(|(_, b)| b.width)
        .fold(760.0_f64, f64::max);
    let gap = 24.0;
    let header_h = 28.0;
    let mut y = 0.0;
    let mut parts: Vec<String> = Vec::new();
    for (sec, b) in built {
        if let Some(ref title) = sec.title {
            if !title.is_empty() {
                parts.push(format!(
                    "<text x=\"4\" y=\"{}\" fill=\"#0f172a\" font-size=\"13\" font-weight=\"600\" font-family=\"{FONT_SANS}\">{}</text>",
                    fmt_num(y + 18.0),
                    esc_xml(title)
                ));
                y += header_h;
            }
        }
        parts.push(format!(
            "<g transform=\"translate(0,{})\">{}</g>",
            fmt_num(y),
            b.svg
        ));
        y += b.height + gap;
    }
    let total_h = (y - gap).max(120.0);
    let max_w_s = fmt_num(max_w);
    let total_h_s = fmt_num(total_h);
    let mut lines = Vec::with_capacity(parts.len() + 3);
    lines.push("<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string());
    lines.push(format!(
        "<svg viewBox=\"0 0 {max_w_s} {total_h_s}\" width=\"{max_w_s}\" height=\"{total_h_s}\" xmlns=\"http://www.w3.org/2000/svg\">"
    ));
    lines.extend(parts);
    lines.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: lines.join("\n"),
        width: max_w,
        height: total_h,
    })
}

pub fn render_editorial_excalidraw(
    sections: &[EditorialSection],
    slug_prefix: &str,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let resolved = resolve_render_options(options)?;
    let layout_opts = section_layout_options(&resolved, false);
    let finalized: Vec<FinalizedSection<'_>> = sections
        .iter()
        .enumerate()
        .map(|(idx, sec)| layout_section(sec, idx, slug_prefix, layout_opts))
        .collect();
    Ok(emit_sections_excalidraw(&finalized))
}

pub fn render_editorial_html(
    page: &EditorialPage,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let resolved = resolve_render_options(options)?;
    let layout_opts = section_layout_options(&resolved, false);
    let slug = slugify_title(&page.title);

    let blocks: Vec<HtmlDiagramBlock> = page
        .sections
        .iter()
        .enumerate()
        .map(|(i, section)| {
            let built = build_section_svg(section, i, &slug, layout_opts);
            let title = section
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&page.title)
                .to_string();
            let meta = section
                .subtitle
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    format!(
                        "{} nodes · {} edges · {}×{}",
                        section.nodes.len(),
                        section.edges.len(),
                        fmt_num(built.width),
                        fmt_num(built.height)
                    )
                });
            HtmlDiagramBlock {
                title,
                meta,
                svg: built.svg,
            }
        })
        .collect();

    let table_rows: Vec<Vec<String>> = page
        .sections
        .iter()
        .flat_map(|sec| {
            let name_of: BTreeMap<&str, &str> = sec
                .nodes
                .iter()
                .map(|n| (n.id.as_str(), n.label.as_str()))
                .collect();
            let sec_name = sec
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&sec.id);
            sec.edges.iter().map(move |e| {
                let from_name = name_of.get(e.from.as_str()).copied().unwrap_or(&e.from);
                let to_name = name_of.get(e.to.as_str()).copied().unwrap_or(&e.to);
                let label = e
                    .label
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("→");
                vec![
                    sec_name.to_string(),
                    from_name.to_string(),
                    label.to_string(),
                    to_name.to_string(),
                ]
            })
        })
        .collect();

    render_html_shell(
        &HtmlShellPage {
            title: page.title.clone(),
            eyebrow: page.eyebrow.clone(),
            subtitle: page.subtitle.clone(),
            metrics: page.metrics.clone(),
            blocks,
            cards_heading: page.cards_heading.clone(),
            cards_meta: page.cards_meta.clone(),
            cards: page.cards.clone(),
            ledger_heading: page.ledger_heading.clone(),
            ledger_meta: page.ledger_meta.clone(),
            ledger: page.ledger.clone(),
            notes_heading: page.notes_heading.clone(),
            notes: page.notes.clone(),
            table_heading: Some(
                page.transitions_heading
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Full edge labels & node index")
                    .to_string(),
            ),
            table_headers: Some(vec![
                "Section".to_string(),
                "From".to_string(),
                "Edge / Relation".to_string(),
                "To".to_string(),
            ]),
            table_rows: Some(table_rows),
            footer_left: page.footer_left.clone(),
            footer_right: page.footer_right.clone(),
        },
        options,
    )
}
