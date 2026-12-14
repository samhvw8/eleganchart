use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::types::{
    EditorialLegendItem, EditorialNode, EditorialPhaseColor, EditorialTone, PaletteEntry,
};
use crate::profiles::{
    theme_profile_svg_css, MotionMode, ThemeProfile, SERIES_PALETTE_DARK, SERIES_PALETTE_LIGHT,
};

pub fn tone_palette(tone: EditorialTone) -> PaletteEntry {
    match tone {
        EditorialTone::Default => PaletteEntry {
            fill: "var(--sc-tone-default-fill)",
            stroke: "var(--sc-tone-default-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-tone-default-accent)",
            sub_text: "var(--sc-muted)",
            pill_fill: "var(--sc-tone-default-pill)",
            tag_stroke: "var(--sc-tone-default-tag)",
            css_class: "tone-default",
        },
        EditorialTone::Muted => PaletteEntry {
            fill: "var(--sc-tone-muted-fill)",
            stroke: "var(--sc-tone-muted-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-tone-muted-accent)",
            sub_text: "var(--sc-muted)",
            pill_fill: "var(--sc-tone-muted-pill)",
            tag_stroke: "var(--sc-tone-muted-tag)",
            css_class: "tone-muted",
        },
        EditorialTone::Focal => PaletteEntry {
            fill: "var(--sc-tone-focal-fill)",
            stroke: "var(--sc-tone-focal-stroke)",
            text: "var(--sc-tone-focal-text)",
            accent: "var(--sc-tone-focal-stroke)",
            sub_text: "var(--sc-tone-focal-text)",
            pill_fill: "var(--sc-tone-focal-pill)",
            tag_stroke: "var(--sc-tone-focal-tag)",
            css_class: "tone-focal",
        },
        EditorialTone::Warn => PaletteEntry {
            fill: "var(--sc-tone-warn-fill)",
            stroke: "var(--sc-tone-warn-stroke)",
            text: "var(--sc-tone-warn-text)",
            accent: "var(--sc-tone-warn-stroke)",
            sub_text: "var(--sc-tone-warn-text)",
            pill_fill: "var(--sc-tone-warn-pill)",
            tag_stroke: "var(--sc-tone-warn-tag)",
            css_class: "tone-warn",
        },
        EditorialTone::Link => PaletteEntry {
            fill: "var(--sc-tone-link-fill)",
            stroke: "var(--sc-tone-link-stroke)",
            text: "var(--sc-tone-link-text)",
            accent: "var(--sc-tone-link-stroke)",
            sub_text: "var(--sc-tone-link-text)",
            pill_fill: "var(--sc-tone-link-pill)",
            tag_stroke: "var(--sc-tone-link-tag)",
            css_class: "tone-link",
        },
        EditorialTone::Closed => PaletteEntry {
            fill: "var(--sc-tone-closed-fill)",
            stroke: "var(--sc-tone-closed-stroke)",
            text: "var(--sc-tone-closed-text)",
            accent: "var(--sc-tone-closed-stroke)",
            sub_text: "var(--sc-tone-closed-text)",
            pill_fill: "var(--sc-tone-closed-pill)",
            tag_stroke: "var(--sc-tone-closed-tag)",
            css_class: "tone-closed",
        },
    }
}

pub fn phase_palette(phase: EditorialPhaseColor) -> PaletteEntry {
    match phase {
        EditorialPhaseColor::Tan => PaletteEntry {
            fill: "var(--sc-phase-tan-fill)",
            stroke: "var(--sc-phase-tan-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-phase-tan-stroke)",
            sub_text: "var(--sc-phase-tan-sub)",
            pill_fill: "var(--sc-phase-tan-pill)",
            tag_stroke: "var(--sc-phase-tan-tag)",
            css_class: "phase-tan",
        },
        EditorialPhaseColor::Blue => PaletteEntry {
            fill: "var(--sc-phase-blue-fill)",
            stroke: "var(--sc-phase-blue-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-phase-blue-stroke)",
            sub_text: "var(--sc-phase-blue-sub)",
            pill_fill: "var(--sc-phase-blue-pill)",
            tag_stroke: "var(--sc-phase-blue-tag)",
            css_class: "phase-blue",
        },
        EditorialPhaseColor::Teal => PaletteEntry {
            fill: "var(--sc-phase-teal-fill)",
            stroke: "var(--sc-phase-teal-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-phase-teal-stroke)",
            sub_text: "var(--sc-phase-teal-sub)",
            pill_fill: "var(--sc-phase-teal-pill)",
            tag_stroke: "var(--sc-phase-teal-tag)",
            css_class: "phase-teal",
        },
        EditorialPhaseColor::Purple => PaletteEntry {
            fill: "var(--sc-phase-purple-fill)",
            stroke: "var(--sc-phase-purple-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-phase-purple-stroke)",
            sub_text: "var(--sc-phase-purple-sub)",
            pill_fill: "var(--sc-phase-purple-pill)",
            tag_stroke: "var(--sc-phase-purple-tag)",
            css_class: "phase-purple",
        },
        EditorialPhaseColor::Yellow => PaletteEntry {
            fill: "var(--sc-phase-yellow-fill)",
            stroke: "var(--sc-phase-yellow-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-phase-yellow-stroke)",
            sub_text: "var(--sc-phase-yellow-sub)",
            pill_fill: "var(--sc-phase-yellow-pill)",
            tag_stroke: "var(--sc-phase-yellow-tag)",
            css_class: "phase-yellow",
        },
        EditorialPhaseColor::Orange => PaletteEntry {
            fill: "var(--sc-phase-orange-fill)",
            stroke: "var(--sc-phase-orange-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-phase-orange-stroke)",
            sub_text: "var(--sc-phase-orange-sub)",
            pill_fill: "var(--sc-phase-orange-pill)",
            tag_stroke: "var(--sc-phase-orange-tag)",
            css_class: "phase-orange",
        },
        EditorialPhaseColor::Pink => PaletteEntry {
            fill: "var(--sc-phase-pink-fill)",
            stroke: "var(--sc-phase-pink-stroke)",
            text: "var(--sc-ink)",
            accent: "var(--sc-phase-pink-stroke)",
            sub_text: "var(--sc-phase-pink-sub)",
            pill_fill: "var(--sc-phase-pink-pill)",
            tag_stroke: "var(--sc-phase-pink-tag)",
            css_class: "phase-pink",
        },
    }
}

fn series_vars_css(palette: &[&str; 5]) -> String {
    let mut out = String::new();
    for (i, hex) in palette.iter().enumerate() {
        let _ = write!(out, "\n    --sc-series-{}: {hex};", i + 1);
    }
    out
}

fn focus_mode_css(root_id: &str) -> String {
    let mut decls = String::from(
        "--sc-tone-focal-pill: var(--sc-tone-focal-fill); \
         --sc-tone-focal-tag: var(--sc-tone-focal-stroke); \
         --sc-badge-fill: var(--sc-tone-focal-fill); \
         --sc-badge-stroke: var(--sc-tone-focal-stroke); \
         --sc-badge-text: var(--sc-tone-focal-text); \
         --sc-bus-0: var(--sc-edge); --sc-bus-1: var(--sc-muted); --sc-bus-2: var(--sc-edge); \
         --sc-bus-3: var(--sc-muted); --sc-bus-4: var(--sc-edge); --sc-bus-5: var(--sc-muted); \
         --sc-tone-warn-fill: var(--sc-paper); --sc-tone-warn-stroke: var(--sc-ink); \
         --sc-tone-warn-text: var(--sc-ink); --sc-tone-warn-pill: var(--sc-grid); --sc-tone-warn-tag: var(--sc-paper-border); \
         --sc-tone-link-fill: var(--sc-pill-bg); --sc-tone-link-stroke: var(--sc-muted); \
         --sc-tone-link-text: var(--sc-ink); --sc-tone-link-pill: var(--sc-paper); --sc-tone-link-tag: var(--sc-paper-border); \
         --sc-tone-closed-fill: var(--sc-paper); --sc-tone-closed-stroke: var(--sc-muted); \
         --sc-tone-closed-text: var(--sc-muted); --sc-tone-closed-pill: var(--sc-grid); --sc-tone-closed-tag: var(--sc-paper-border);",
    );
    for (i, p) in ["tan", "blue", "teal", "purple", "yellow", "orange", "pink"]
        .iter()
        .enumerate()
    {
        let (fill, stroke, pill) = if i % 2 == 0 {
            ("var(--sc-pill-bg)", "var(--sc-muted)", "var(--sc-paper)")
        } else {
            ("var(--sc-paper)", "var(--sc-ink)", "var(--sc-grid)")
        };
        let _ = write!(
            decls,
            " --sc-phase-{p}-fill: {fill}; --sc-phase-{p}-stroke: {stroke}; --sc-phase-{p}-sub: var(--sc-muted); --sc-phase-{p}-pill: {pill}; --sc-phase-{p}-tag: var(--sc-paper-border);"
        );
    }
    format!(
        "\n#{root_id}, #{root_id}[data-theme=\"light\"], #{root_id}[data-theme=\"dark\"] {{ {decls} }}"
    )
}

pub fn svg_theme_style(root_id: &str, profile: Option<&ThemeProfile>) -> String {
    let light_series = series_vars_css(&SERIES_PALETTE_LIGHT);
    let dark_series = series_vars_css(&SERIES_PALETTE_DARK);
    let light_vars = format!(
        "\n    --sc-paper: #f8fafc;\n    --sc-paper-border: #e2e8f0;\n    --sc-grid: #cbd5e1;\n    --sc-ink: #0f172a;\n    --sc-muted: #475569;\n    --sc-soft: #64748b;\n    --sc-edge: #64748b;\n    --sc-edge-back: #94a3b8;\n    --sc-arrow: #475569;\n    --sc-arrow-back: #64748b;\n    --sc-accent: #dc2626;\n    --sc-accent-tint: #fef2f2;{light_series}\n    --sc-bus-0: #2563eb;\n    --sc-bus-1: #0d9488;\n    --sc-bus-2: #7c3aed;\n    --sc-bus-3: #c2410c;\n    --sc-bus-4: #be185d;\n    --sc-bus-5: #047857;\n    --sc-pill-bg: #ffffff;\n    --sc-pill-zone-bg: #f1f5f9;\n    --sc-pill-border: #cbd5e1;\n    --sc-pill-text: #334155;\n    --sc-start: #0f172a;\n    --sc-start-ring: rgba(15,23,42,0.08);\n    --sc-zone-fill: rgba(241,245,249,0.78);\n    --sc-zone-stroke: rgba(100,116,139,0.28);\n    --sc-tag-bg: rgba(255,255,255,0.78);\n    --sc-badge-fill: #fee2e2;\n    --sc-badge-stroke: #dc2626;\n    --sc-badge-text: #b91c1c;\n    --sc-badge-neutral-fill: rgba(15,23,42,0.06);\n    --sc-shadow: rgba(15,23,42,0.06);\n    --sc-tone-default-fill: #ffffff;\n    --sc-tone-default-stroke: #475569;\n    --sc-tone-default-accent: #64748b;\n    --sc-tone-default-pill: #f1f5f9;\n    --sc-tone-default-tag: rgba(51,65,85,0.32);\n    --sc-tone-muted-fill: #f8fafc;\n    --sc-tone-muted-stroke: #64748b;\n    --sc-tone-muted-accent: #94a3b8;\n    --sc-tone-muted-pill: #f1f5f9;\n    --sc-tone-muted-tag: rgba(71,85,105,0.35);\n    --sc-tone-focal-fill: #fef2f2;\n    --sc-tone-focal-stroke: #dc2626;\n    --sc-tone-focal-text: #b91c1c;\n    --sc-tone-focal-pill: #fee2e2;\n    --sc-tone-focal-tag: rgba(220,38,38,0.45);\n    --sc-tone-warn-fill: #fffbeb;\n    --sc-tone-warn-stroke: #d97706;\n    --sc-tone-warn-text: #b45309;\n    --sc-tone-warn-pill: #fef3c7;\n    --sc-tone-warn-tag: rgba(217,119,6,0.45);\n    --sc-tone-link-fill: #eff6ff;\n    --sc-tone-link-stroke: #2563eb;\n    --sc-tone-link-text: #1d4ed8;\n    --sc-tone-link-pill: #dbeafe;\n    --sc-tone-link-tag: rgba(37,99,235,0.45);\n    --sc-tone-closed-fill: #ecfdf5;\n    --sc-tone-closed-stroke: #059669;\n    --sc-tone-closed-text: #047857;\n    --sc-tone-closed-pill: #d1fae5;\n    --sc-tone-closed-tag: rgba(5,150,105,0.45);\n    --sc-phase-tan-fill: #fdfaf5;\n    --sc-phase-tan-stroke: #b08968;\n    --sc-phase-tan-sub: #8b5e3c;\n    --sc-phase-tan-pill: #f5ebe0;\n    --sc-phase-tan-tag: rgba(176,137,104,0.48);\n    --sc-phase-blue-fill: #f3f8ff;\n    --sc-phase-blue-stroke: #3b82f6;\n    --sc-phase-blue-sub: #1d4ed8;\n    --sc-phase-blue-pill: #dbeafe;\n    --sc-phase-blue-tag: rgba(59,130,246,0.45);\n    --sc-phase-teal-fill: #f0fdf9;\n    --sc-phase-teal-stroke: #0f766e;\n    --sc-phase-teal-sub: #0f766e;\n    --sc-phase-teal-pill: #ccfbf1;\n    --sc-phase-teal-tag: rgba(15,118,110,0.45);\n    --sc-phase-purple-fill: #f7f5ff;\n    --sc-phase-purple-stroke: #7c3aed;\n    --sc-phase-purple-sub: #6d28d9;\n    --sc-phase-purple-pill: #ede9fe;\n    --sc-phase-purple-tag: rgba(124,58,237,0.45);\n    --sc-phase-yellow-fill: #fefce8;\n    --sc-phase-yellow-stroke: #ca8a04;\n    --sc-phase-yellow-sub: #854d0e;\n    --sc-phase-yellow-pill: #fef9c3;\n    --sc-phase-yellow-tag: rgba(202,138,4,0.45);\n    --sc-phase-orange-fill: #fff7ed;\n    --sc-phase-orange-stroke: #ea580c;\n    --sc-phase-orange-sub: #c2410c;\n    --sc-phase-orange-pill: #ffedd5;\n    --sc-phase-orange-tag: rgba(234,88,12,0.45);\n    --sc-phase-pink-fill: #fdf2f8;\n    --sc-phase-pink-stroke: #db2777;\n    --sc-phase-pink-sub: #be185d;\n    --sc-phase-pink-pill: #fce7f3;\n    --sc-phase-pink-tag: rgba(219,39,119,0.45);"
    );

    let dark_vars = format!(
        "\n    --sc-paper: #0f172a;\n    --sc-paper-border: #334155;\n    --sc-grid: #334155;\n    --sc-ink: #f1f5f9;\n    --sc-muted: #94a3b8;\n    --sc-soft: #94a3b8;\n    --sc-edge: #94a3b8;\n    --sc-edge-back: #7c8ba1;\n    --sc-arrow: #cbd5e1;\n    --sc-arrow-back: #94a3b8;\n    --sc-accent: #f87171;\n    --sc-accent-tint: #351419;{dark_series}\n    --sc-bus-0: #60a5fa;\n    --sc-bus-1: #2dd4bf;\n    --sc-bus-2: #a78bfa;\n    --sc-bus-3: #fb923c;\n    --sc-bus-4: #f472b6;\n    --sc-bus-5: #34d399;\n    --sc-pill-bg: #1e293b;\n    --sc-pill-zone-bg: #1e293b;\n    --sc-pill-border: #475569;\n    --sc-pill-text: #e2e8f0;\n    --sc-start: #f8fafc;\n    --sc-start-ring: rgba(248,250,252,0.16);\n    --sc-zone-fill: rgba(30,41,59,0.72);\n    --sc-zone-stroke: rgba(148,163,184,0.32);\n    --sc-tag-bg: rgba(15,23,42,0.72);\n    --sc-badge-fill: #450a0a;\n    --sc-badge-stroke: #f87171;\n    --sc-badge-text: #fecaca;\n    --sc-badge-neutral-fill: rgba(248,250,252,0.1);\n    --sc-shadow: rgba(0,0,0,0.42);\n    --sc-tone-default-fill: #1e293b;\n    --sc-tone-default-stroke: #64748b;\n    --sc-tone-default-accent: #94a3b8;\n    --sc-tone-default-pill: #334155;\n    --sc-tone-default-tag: rgba(148,163,184,0.45);\n    --sc-tone-muted-fill: #1e293b;\n    --sc-tone-muted-stroke: #64748b;\n    --sc-tone-muted-accent: #64748b;\n    --sc-tone-muted-pill: #334155;\n    --sc-tone-muted-tag: rgba(148,163,184,0.4);\n    --sc-tone-focal-fill: #351419;\n    --sc-tone-focal-stroke: #f87171;\n    --sc-tone-focal-text: #fecaca;\n    --sc-tone-focal-pill: #450a0a;\n    --sc-tone-focal-tag: rgba(248,113,113,0.5);\n    --sc-tone-warn-fill: #2d1f0d;\n    --sc-tone-warn-stroke: #fbbf24;\n    --sc-tone-warn-text: #fde68a;\n    --sc-tone-warn-pill: #451a03;\n    --sc-tone-warn-tag: rgba(251,191,36,0.5);\n    --sc-tone-link-fill: #172554;\n    --sc-tone-link-stroke: #60a5fa;\n    --sc-tone-link-text: #bfdbfe;\n    --sc-tone-link-pill: #1e3a8a;\n    --sc-tone-link-tag: rgba(96,165,250,0.5);\n    --sc-tone-closed-fill: #0d2b22;\n    --sc-tone-closed-stroke: #34d399;\n    --sc-tone-closed-text: #a7f3d0;\n    --sc-tone-closed-pill: #064e3b;\n    --sc-tone-closed-tag: rgba(52,211,153,0.5);\n    --sc-phase-tan-fill: #27201a;\n    --sc-phase-tan-stroke: #d4a373;\n    --sc-phase-tan-sub: #e6ccb2;\n    --sc-phase-tan-pill: #3b2f24;\n    --sc-phase-tan-tag: rgba(212,163,115,0.45);\n    --sc-phase-blue-fill: #172542;\n    --sc-phase-blue-stroke: #60a5fa;\n    --sc-phase-blue-sub: #93c5fd;\n    --sc-phase-blue-pill: #1e3a5f;\n    --sc-phase-blue-tag: rgba(96,165,250,0.45);\n    --sc-phase-teal-fill: #102a27;\n    --sc-phase-teal-stroke: #2dd4bf;\n    --sc-phase-teal-sub: #5eead4;\n    --sc-phase-teal-pill: #134e4a;\n    --sc-phase-teal-tag: rgba(45,212,191,0.45);\n    --sc-phase-purple-fill: #23193d;\n    --sc-phase-purple-stroke: #a78bfa;\n    --sc-phase-purple-sub: #c4b5fd;\n    --sc-phase-purple-pill: #3b2667;\n    --sc-phase-purple-tag: rgba(167,139,250,0.45);\n    --sc-phase-yellow-fill: #2b240c;\n    --sc-phase-yellow-stroke: #facc15;\n    --sc-phase-yellow-sub: #fde047;\n    --sc-phase-yellow-pill: #423710;\n    --sc-phase-yellow-tag: rgba(250,204,21,0.45);\n    --sc-phase-orange-fill: #2f1a0d;\n    --sc-phase-orange-stroke: #fb923c;\n    --sc-phase-orange-sub: #fdba74;\n    --sc-phase-orange-pill: #4a2610;\n    --sc-phase-orange-tag: rgba(251,146,60,0.45);\n    --sc-phase-pink-fill: #301627;\n    --sc-phase-pink-stroke: #f472b6;\n    --sc-phase-pink-sub: #f9a8d4;\n    --sc-phase-pink-pill: #4c1d3d;\n    --sc-phase-pink-tag: rgba(244,114,182,0.45);"
    );

    let profile_css = theme_profile_svg_css(root_id, profile);
    let hover_css = format!(
        "#{root_id} .edge, #{root_id} .edge-label {{ cursor: pointer; }}\n#{root_id} .edge:hover path.edge-stroke {{ stroke-width: 2.8px; }}"
    );
    let suffix = if profile_css.is_empty() {
        String::new()
    } else {
        format!("\n{profile_css}")
    };
    let focus_suffix = if profile.is_some_and(|p| p.focus_mode || p.name == "editorial-focus") {
        focus_mode_css(root_id)
    } else {
        String::new()
    };
    format!(
        "#{root_id} {{{light_vars}\n}}\n@media (prefers-color-scheme: dark) {{\n  #{root_id} {{{dark_vars}\n  }}\n}}\n#{root_id}[data-theme=\"light\"] {{{light_vars}\n}}\n#{root_id}[data-theme=\"dark\"] {{{dark_vars}\n}}\n{hover_css}{suffix}{focus_suffix}"
    )
}

fn css_attr_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn svg_motion_css<'a>(
    root_id: &str,
    motion: MotionMode,
    node_ids: impl IntoIterator<Item = &'a str>,
    edges: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    if motion == MotionMode::Off {
        return String::new();
    }

    let mut neighbors: BTreeMap<&'a str, BTreeSet<&'a str>> = BTreeMap::new();
    let mut edge_pairs: BTreeSet<(&'a str, &'a str)> = BTreeSet::new();
    for nid in node_ids {
        neighbors.entry(nid).or_default();
    }
    if neighbors.is_empty() {
        return String::new();
    }
    for (u, v) in edges {
        neighbors.entry(u).or_default().insert(v);
        neighbors.entry(v).or_default().insert(u);
        edge_pairs.insert((u, v));
    }

    let mut css = String::with_capacity(neighbors.len() * 512 + edge_pairs.len() * 640 + 1024);
    let _ = write!(
        css,
        "#{root_id} .node {{ cursor: pointer; transition: opacity 0.18s ease, filter 0.18s ease; }}\n\
         #{root_id} .edge, #{root_id} .edge-label {{ cursor: pointer; transition: opacity 0.18s ease; }}\n\
         #{root_id} .edge path.edge-stroke, #{root_id} .edge-label .pill-bg {{ transition: stroke-width 0.15s ease, filter 0.15s ease; }}\n\
         #{root_id}:has(.node:hover, .edge:hover, .edge-label:hover) .node, #{root_id}:has(.node:hover, .edge:hover, .edge-label:hover) .edge, #{root_id}:has(.node:hover, .edge:hover, .edge-label:hover) .edge-label {{ opacity: 0.22; }}\n\
         #{root_id} .node:hover {{ opacity: 1; filter: drop-shadow(0 4px 10px var(--sc-shadow)); }}\n\
         #{root_id} .edge:hover {{ opacity: 1; }}\n\
         #{root_id} .edge:hover path.edge-stroke {{ stroke-width: 2.8px; }}\n\
         #{root_id} .edge:hover .pill-bg, #{root_id} .edge-label:hover .pill-bg {{ stroke-width: 1.6px; }}\n\
         #{root_id} .edge-label:hover {{ opacity: 1; }}"
    );

    let mut hover_flow = String::with_capacity(neighbors.len() * 140 + edge_pairs.len() * 180);
    let mut push_flow_sel = |sel: std::fmt::Arguments<'_>| {
        if !hover_flow.is_empty() {
            hover_flow.push_str(", ");
        }
        let _ = std::fmt::Write::write_fmt(&mut hover_flow, sel);
    };

    for (u, nbrs) in &neighbors {
        let eu = css_attr_escape(u);
        let _ = write!(
            css,
            "\n#{root_id}:has(.node[data-id=\"{eu}\"]:hover) .node[data-id=\"{eu}\"], \
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge[data-from=\"{eu}\"], \
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge[data-to=\"{eu}\"], \
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge-label[data-from=\"{eu}\"], \
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge-label[data-to=\"{eu}\"]"
        );
        for nbr in nbrs {
            let en = css_attr_escape(nbr);
            let _ = write!(
                css,
                ", #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .node[data-id=\"{en}\"]"
            );
        }
        let _ = write!(
            css,
            " {{ opacity: 1; }}\n\
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge[data-from=\"{eu}\"] path.edge-stroke, \
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge[data-to=\"{eu}\"] path.edge-stroke {{ stroke-width: 2.6px; }}\n\
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge-label[data-from=\"{eu}\"] .pill-bg, \
             #{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge-label[data-to=\"{eu}\"] .pill-bg {{ stroke-width: 1.5px; }}"
        );
        push_flow_sel(format_args!(
            "#{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge[data-from=\"{eu}\"] path.edge-stroke"
        ));
        push_flow_sel(format_args!(
            "#{root_id}:has(.node[data-id=\"{eu}\"]:hover) .edge[data-to=\"{eu}\"] path.edge-stroke"
        ));
    }

    for (u, v) in &edge_pairs {
        let eu = css_attr_escape(u);
        let ev = css_attr_escape(v);
        for sel_kind in [".edge", ".edge-label"] {
            let _ = write!(
                css,
                "\n#{root_id}:has({sel_kind}[data-from=\"{eu}\"][data-to=\"{ev}\"]:hover) .node[data-id=\"{eu}\"], \
                 #{root_id}:has({sel_kind}[data-from=\"{eu}\"][data-to=\"{ev}\"]:hover) .node[data-id=\"{ev}\"], \
                 #{root_id}:has({sel_kind}[data-from=\"{eu}\"][data-to=\"{ev}\"]:hover) .edge[data-from=\"{eu}\"][data-to=\"{ev}\"], \
                 #{root_id}:has({sel_kind}[data-from=\"{eu}\"][data-to=\"{ev}\"]:hover) .edge-label[data-from=\"{eu}\"][data-to=\"{ev}\"] {{ opacity: 1; }}\n\
                 #{root_id}:has({sel_kind}[data-from=\"{eu}\"][data-to=\"{ev}\"]:hover) .edge[data-from=\"{eu}\"][data-to=\"{ev}\"] path.edge-stroke {{ stroke-width: 2.8px; }}\n\
                 #{root_id}:has({sel_kind}[data-from=\"{eu}\"][data-to=\"{ev}\"]:hover) .edge-label[data-from=\"{eu}\"][data-to=\"{ev}\"] .pill-bg {{ stroke-width: 1.6px; }}"
            );
            push_flow_sel(format_args!(
                "#{root_id}:has({sel_kind}[data-from=\"{eu}\"][data-to=\"{ev}\"]:hover) .edge[data-from=\"{eu}\"][data-to=\"{ev}\"] path.edge-stroke"
            ));
        }
    }

    let _ = write!(
        css,
        "\n@media (prefers-reduced-motion: no-preference) {{\n\
         \x20 @keyframes sc-flow-{root_id} {{ from {{ stroke-dashoffset: 28; }} to {{ stroke-dashoffset: 0; }} }}\n\
         \x20 @keyframes sc-dash-{root_id} {{ from {{ stroke-dashoffset: 60; }} to {{ stroke-dashoffset: 0; }} }}"
    );
    if motion == MotionMode::Flow {
        let _ = write!(
            css,
            "\n  #{root_id} .edge path.edge-stroke[stroke-dasharray] {{ animation: sc-dash-{root_id} 2.4s linear infinite; }}\n\
             \x20 #{root_id} .edge.edge-back path.edge-stroke {{ stroke-dasharray: 6 4; animation: sc-dash-{root_id} 2.4s linear infinite; }}\n\
             \x20 #{root_id} .edge.edge-long path.edge-stroke {{ stroke-dasharray: 9 5; animation: sc-flow-{root_id} 1.5s linear infinite; }}"
        );
    }
    if !hover_flow.is_empty() {
        let _ = write!(
            css,
            "\n  {hover_flow} {{ stroke-dasharray: 9 5; animation: sc-flow-{root_id} 0.75s linear infinite; }}"
        );
    }
    css.push_str("\n}");
    css
}

pub fn resolve_node_palette(node: &EditorialNode) -> PaletteEntry {
    if let Some(tone @ (EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link | EditorialTone::Closed)) =
        node.tone
    {
        return tone_palette(tone);
    }
    if let Some(pc) = node.phase_color {
        return phase_palette(pc);
    }
    tone_palette(node.tone.unwrap_or(EditorialTone::Default))
}

pub fn resolve_legend_palette(item: &EditorialLegendItem) -> PaletteEntry {
    if matches!(
        item.tone,
        EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link | EditorialTone::Closed
    ) {
        return tone_palette(item.tone);
    }
    if let Some(pc) = item.phase_color {
        return phase_palette(pc);
    }
    tone_palette(item.tone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{resolve_render_options, RenderOptions};

    #[test]
    fn editorial_focus_restrains_non_focal_phases_and_keeps_accent() {
        let resolved = resolve_render_options(Some(&RenderOptions {
            preset: Some("editorial-focus".to_string()),
            ..Default::default()
        }))
        .unwrap();
        let css = svg_theme_style("sc-focus-test", resolved.profile.as_ref());
        assert!(css.contains("--sc-accent: #bf4520;"));
        assert!(css.contains("--sc-tone-focal-stroke: #bf4520;"));
        assert!(css.contains("--sc-phase-blue-fill: var(--sc-paper);"));
        assert!(css.contains("--sc-phase-tan-fill: var(--sc-pill-bg);"));
        assert!(css.contains("--sc-badge-stroke: var(--sc-tone-focal-stroke);"));
    }
}
