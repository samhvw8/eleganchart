use eleganchart_core::editorial::types::LegendKind;
use eleganchart_core::{
    render_editorial_html, render_editorial_svg, EditorialLegendItem, EditorialPage,
    EditorialPhaseColor, EditorialTone, RenderOptions,
};

pub const OFFLINE_EDITORIAL_FOOTER_RIGHT: &str = "Offline editorial skin · 0 network requests";

pub fn joined_or_none(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items.join(", ")
    }
}

pub fn slugify_title(title: &str, fallback: &str) -> String {
    eleganchart_core::slugify_id(title, fallback)
}

pub fn replace_direction_hazard(s: &str, include_td: bool) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 9 < bytes.len() && s.is_char_boundary(i) && s.is_char_boundary(i + 9) {
            let word = &s[i..i + 9];
            if word.eq_ignore_ascii_case("direction") {
                let mut j = i + 9;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j > i + 9 && j + 2 <= bytes.len() {
                    let next2 = &bytes[j..j + 2];
                    let is_dir = if include_td {
                        matches!(next2, b"LR" | b"RL" | b"TB" | b"BT" | b"TD")
                    } else {
                        next2.eq_ignore_ascii_case(b"lr")
                            || next2.eq_ignore_ascii_case(b"rl")
                            || next2.eq_ignore_ascii_case(b"tb")
                            || next2.eq_ignore_ascii_case(b"bt")
                    };
                    if is_dir {
                        out.push_str(word);
                        out.push_str("#32;");
                        i = j;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub fn replace_c4_keywords(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < s.len() {
        if s[i..].starts_with("C4Container")
            || s[i..].starts_with("C4Component")
            || s[i..].starts_with("C4Dynamic")
            || s[i..].starts_with("C4Deployment")
        {
            out.push_str("C#52;");
            i += 2;
        } else {
            let ch = s[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

pub fn legend_item(label: impl Into<String>, tone: EditorialTone) -> EditorialLegendItem {
    EditorialLegendItem {
        label: label.into(),
        tone,
        kind: None,
        phase_color: None,
        dashed: None,
        dotted: None,
        thick: None,
    }
}

pub fn legend_kind_item(
    label: impl Into<String>,
    tone: EditorialTone,
    kind: LegendKind,
) -> EditorialLegendItem {
    EditorialLegendItem {
        kind: Some(kind),
        ..legend_item(label, tone)
    }
}

pub fn legend_phase_item(
    label: impl Into<String>,
    phase_color: EditorialPhaseColor,
) -> EditorialLegendItem {
    EditorialLegendItem {
        phase_color: Some(phase_color),
        ..legend_item(label, EditorialTone::Default)
    }
}

pub fn render_formal_html(
    page: &EditorialPage,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    render_editorial_html(page, options)
}

pub fn render_formal_svg(
    page: &EditorialPage,
    fallback_slug: &str,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let slug = slugify_title(&page.title, fallback_slug);
    Ok(render_editorial_svg(&page.sections, &slug, options)?.svg)
}
