use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::editorial::geometry::{esc_xml, fmt_num};
use crate::profiles::ThemeMode;

static NEXT_SVG_SEQ: AtomicUsize = AtomicUsize::new(1);

pub(crate) fn next_svg_seq() -> usize {
    NEXT_SVG_SEQ.fetch_add(1, Ordering::Relaxed)
}

pub(crate) const SVG_PAPER_RECT: &str = "<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>";

pub(crate) fn push_dot_grid_pattern(out: &mut Vec<String>, prefix: &str, opacity: &str) {
    out.push(format!(
        "  <pattern id=\"{prefix}grid\" width=\"20\" height=\"20\" patternUnits=\"userSpaceOnUse\"><circle cx=\"1\" cy=\"1\" r=\"0.85\" fill=\"var(--sc-grid)\" opacity=\"{opacity}\"/></pattern>"
    ));
}

pub(crate) struct SvgHeaderSpec<'a> {
    pub xml_decl: bool,
    pub root_id: &'a str,
    pub title_id: &'a str,
    pub desc_id: &'a str,
    pub theme: ThemeMode,
    pub width: f64,
    pub height: f64,
    pub extra_style: Option<&'a str>,
    pub title: &'a str,
    pub desc: &'a str,
    pub css: &'a str,
}

fn format_svg_open_tag(spec: &SvgHeaderSpec<'_>) -> String {
    let w_s = fmt_num(spec.width);
    let h_s = fmt_num(spec.height);
    let theme_attr = spec.theme.data_theme_attr();
    let mut s = String::with_capacity(192);
    let _ = write!(
        s,
        "<svg id=\"{}\"{theme_attr} viewBox=\"0 0 {w_s} {h_s}\" width=\"{w_s}\" height=\"{h_s}\" style=\"min-width:min(100%,{w_s}px)",
        esc_xml(spec.root_id)
    );
    if let Some(extra) = spec.extra_style {
        s.push(';');
        s.push_str(extra);
    }
    let _ = write!(
        s,
        "\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"{} {}\">",
        esc_xml(spec.title_id),
        esc_xml(spec.desc_id),
    );
    s
}

pub(crate) fn write_svg_preamble(out: &mut String, spec: &SvgHeaderSpec<'_>) {
    if spec.xml_decl {
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    }
    out.push_str(&format_svg_open_tag(spec));
    let _ = writeln!(
        out,
        "\n<title id=\"{}\">{}</title>",
        esc_xml(spec.title_id),
        esc_xml(spec.title),
    );
    let _ = writeln!(
        out,
        "<desc id=\"{}\">{}</desc>",
        esc_xml(spec.desc_id),
        esc_xml(spec.desc),
    );
    out.push_str("<defs>\n  <style>");
    out.push_str(spec.css);
    out.push_str("</style>\n");
}

pub(crate) fn push_svg_preamble(out: &mut Vec<String>, spec: &SvgHeaderSpec<'_>) {
    if spec.xml_decl {
        out.push("<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string());
    }
    out.push(format_svg_open_tag(spec));
    out.push(format!(
        "<title id=\"{}\">{}</title>",
        esc_xml(spec.title_id),
        esc_xml(spec.title),
    ));
    out.push(format!(
        "<desc id=\"{}\">{}</desc>",
        esc_xml(spec.desc_id),
        esc_xml(spec.desc),
    ));
    out.push("<defs>".to_string());
    out.push(format!("  <style>{}</style>", spec.css));
}
