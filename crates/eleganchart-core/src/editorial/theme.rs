use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::types::{
    EditorialLegendItem, EditorialNode, EditorialPhaseColor, EditorialTone, PaletteEntry,
};
use crate::profiles::{theme_profile_svg_css, MotionMode, ThemeMode, ThemeProfile};

pub(crate) const BASE_THEME_CSS_MARKER: &str = "/*EC_BASE*/";

thread_local! {
    static DEFER_BASE_THEME: Cell<bool> = const { Cell::new(false) };
}

pub(crate) struct DeferBaseThemeGuard(bool);

impl DeferBaseThemeGuard {
    pub(crate) fn enter() -> Self {
        let prev = DEFER_BASE_THEME.with(|flag| {
            let old = flag.get();
            flag.set(true);
            old
        });
        Self(prev)
    }
}

impl Drop for DeferBaseThemeGuard {
    fn drop(&mut self) {
        let prev = self.0;
        DEFER_BASE_THEME.with(|flag| flag.set(prev));
    }
}

pub(crate) const BASE_THEME_VARS: &[(&str, &str, &str)] = &[
    ("--sc-paper", "#f8fafc", "#0f172a"),
    ("--sc-paper-border", "#e2e8f0", "#334155"),
    ("--sc-grid", "#cbd5e1", "#334155"),
    ("--sc-ink", "#0f172a", "#f1f5f9"),
    ("--sc-muted", "#475569", "#94a3b8"),
    ("--sc-soft", "#64748b", "#94a3b8"),
    ("--sc-edge", "#64748b", "#94a3b8"),
    ("--sc-edge-back", "#94a3b8", "#7c8ba1"),
    ("--sc-arrow", "#475569", "#cbd5e1"),
    ("--sc-arrow-back", "#64748b", "#94a3b8"),
    ("--sc-accent", "#dc2626", "#f87171"),
    ("--sc-accent-tint", "#fef2f2", "#351419"),
    ("--sc-series-1", "#7c8f6f", "#9caf8f"),
    ("--sc-series-2", "#5e7a9b", "#82a0c0"),
    ("--sc-series-3", "#b8915a", "#d3ad7a"),
    ("--sc-series-4", "#9c6b50", "#b88670"),
    ("--sc-series-5", "#6e6479", "#8d8298"),
    ("--sc-bus-0", "#2563eb", "#60a5fa"),
    ("--sc-bus-1", "#0d9488", "#2dd4bf"),
    ("--sc-bus-2", "#7c3aed", "#a78bfa"),
    ("--sc-bus-3", "#c2410c", "#fb923c"),
    ("--sc-bus-4", "#be185d", "#f472b6"),
    ("--sc-bus-5", "#047857", "#34d399"),
    ("--sc-pill-bg", "#fff", "#1e293b"),
    ("--sc-pill-zone-bg", "#f1f5f9", "#1e293b"),
    ("--sc-pill-border", "#cbd5e1", "#475569"),
    ("--sc-pill-text", "#334155", "#e2e8f0"),
    ("--sc-start", "#0f172a", "#f8fafc"),
    ("--sc-start-ring", "rgba(15,23,42,.08)", "rgba(248,250,252,.16)"),
    ("--sc-zone-fill", "rgba(241,245,249,.78)", "rgba(30,41,59,.72)"),
    ("--sc-zone-stroke", "rgba(100,116,139,.28)", "rgba(148,163,184,.32)"),
    ("--sc-tag-bg", "rgba(255,255,255,.78)", "rgba(15,23,42,.72)"),
    ("--sc-badge-fill", "#fee2e2", "#450a0a"),
    ("--sc-badge-stroke", "#dc2626", "#f87171"),
    ("--sc-badge-text", "#b91c1c", "#fecaca"),
    ("--sc-badge-neutral-fill", "rgba(15,23,42,.06)", "rgba(248,250,252,.1)"),
    ("--sc-shadow", "rgba(15,23,42,.06)", "rgba(0,0,0,.42)"),
    ("--sc-tone-default-fill", "#fff", "#1e293b"),
    ("--sc-tone-default-stroke", "#475569", "#64748b"),
    ("--sc-tone-default-accent", "#64748b", "#94a3b8"),
    ("--sc-tone-default-pill", "#f1f5f9", "#334155"),
    ("--sc-tone-default-tag", "rgba(51,65,85,.32)", "rgba(148,163,184,.45)"),
    ("--sc-tone-muted-fill", "#f8fafc", "#1e293b"),
    ("--sc-tone-muted-stroke", "#64748b", "#64748b"),
    ("--sc-tone-muted-accent", "#94a3b8", "#64748b"),
    ("--sc-tone-muted-pill", "#f1f5f9", "#334155"),
    ("--sc-tone-muted-tag", "rgba(71,85,105,.35)", "rgba(148,163,184,.4)"),
    ("--sc-tone-focal-fill", "#fef2f2", "#351419"),
    ("--sc-tone-focal-stroke", "#dc2626", "#f87171"),
    ("--sc-tone-focal-text", "#b91c1c", "#fecaca"),
    ("--sc-tone-focal-pill", "#fee2e2", "#450a0a"),
    ("--sc-tone-focal-tag", "rgba(220,38,38,.45)", "rgba(248,113,113,.5)"),
    ("--sc-tone-warn-fill", "#fffbeb", "#2d1f0d"),
    ("--sc-tone-warn-stroke", "#d97706", "#fbbf24"),
    ("--sc-tone-warn-text", "#b45309", "#fde68a"),
    ("--sc-tone-warn-pill", "#fef3c7", "#451a03"),
    ("--sc-tone-warn-tag", "rgba(217,119,6,.45)", "rgba(251,191,36,.5)"),
    ("--sc-tone-link-fill", "#eff6ff", "#172554"),
    ("--sc-tone-link-stroke", "#2563eb", "#60a5fa"),
    ("--sc-tone-link-text", "#1d4ed8", "#bfdbfe"),
    ("--sc-tone-link-pill", "#dbeafe", "#1e3a8a"),
    ("--sc-tone-link-tag", "rgba(37,99,235,.45)", "rgba(96,165,250,.5)"),
    ("--sc-tone-closed-fill", "#ecfdf5", "#0d2b22"),
    ("--sc-tone-closed-stroke", "#059669", "#34d399"),
    ("--sc-tone-closed-text", "#047857", "#a7f3d0"),
    ("--sc-tone-closed-pill", "#d1fae5", "#064e3b"),
    ("--sc-tone-closed-tag", "rgba(5,150,105,.45)", "rgba(52,211,153,.5)"),
    ("--sc-phase-tan-fill", "#fdfaf5", "#27201a"),
    ("--sc-phase-tan-stroke", "#b08968", "#d4a373"),
    ("--sc-phase-tan-sub", "#8b5e3c", "#e6ccb2"),
    ("--sc-phase-tan-pill", "#f5ebe0", "#3b2f24"),
    ("--sc-phase-tan-tag", "rgba(176,137,104,.48)", "rgba(212,163,115,.45)"),
    ("--sc-phase-blue-fill", "#f3f8ff", "#172542"),
    ("--sc-phase-blue-stroke", "#3b82f6", "#60a5fa"),
    ("--sc-phase-blue-sub", "#1d4ed8", "#93c5fd"),
    ("--sc-phase-blue-pill", "#dbeafe", "#1e3a5f"),
    ("--sc-phase-blue-tag", "rgba(59,130,246,.45)", "rgba(96,165,250,.45)"),
    ("--sc-phase-teal-fill", "#f0fdf9", "#102a27"),
    ("--sc-phase-teal-stroke", "#0f766e", "#2dd4bf"),
    ("--sc-phase-teal-sub", "#0f766e", "#5eead4"),
    ("--sc-phase-teal-pill", "#ccfbf1", "#134e4a"),
    ("--sc-phase-teal-tag", "rgba(15,118,110,.45)", "rgba(45,212,191,.45)"),
    ("--sc-phase-purple-fill", "#f7f5ff", "#23193d"),
    ("--sc-phase-purple-stroke", "#7c3aed", "#a78bfa"),
    ("--sc-phase-purple-sub", "#6d28d9", "#c4b5fd"),
    ("--sc-phase-purple-pill", "#ede9fe", "#3b2667"),
    ("--sc-phase-purple-tag", "rgba(124,58,237,.45)", "rgba(167,139,250,.45)"),
    ("--sc-phase-yellow-fill", "#fefce8", "#2b240c"),
    ("--sc-phase-yellow-stroke", "#ca8a04", "#facc15"),
    ("--sc-phase-yellow-sub", "#854d0e", "#fde047"),
    ("--sc-phase-yellow-pill", "#fef9c3", "#423710"),
    ("--sc-phase-yellow-tag", "rgba(202,138,4,.45)", "rgba(250,204,21,.45)"),
    ("--sc-phase-orange-fill", "#fff7ed", "#2f1a0d"),
    ("--sc-phase-orange-stroke", "#ea580c", "#fb923c"),
    ("--sc-phase-orange-sub", "#c2410c", "#fdba74"),
    ("--sc-phase-orange-pill", "#ffedd5", "#4a2610"),
    ("--sc-phase-orange-tag", "rgba(234,88,12,.45)", "rgba(251,146,60,.45)"),
    ("--sc-phase-pink-fill", "#fdf2f8", "#301627"),
    ("--sc-phase-pink-stroke", "#db2777", "#f472b6"),
    ("--sc-phase-pink-sub", "#be185d", "#f9a8d4"),
    ("--sc-phase-pink-pill", "#fce7f3", "#4c1d3d"),
    ("--sc-phase-pink-tag", "rgba(219,39,119,.45)", "rgba(244,114,182,.45)"),
];

pub(crate) fn base_theme_var_index(name: &str) -> Option<usize> {
    Some(match name {
        "--sc-paper" => 0,
        "--sc-paper-border" => 1,
        "--sc-grid" => 2,
        "--sc-ink" => 3,
        "--sc-muted" => 4,
        "--sc-soft" => 5,
        "--sc-edge" => 6,
        "--sc-edge-back" => 7,
        "--sc-arrow" => 8,
        "--sc-arrow-back" => 9,
        "--sc-accent" => 10,
        "--sc-accent-tint" => 11,
        "--sc-series-1" => 12,
        "--sc-series-2" => 13,
        "--sc-series-3" => 14,
        "--sc-series-4" => 15,
        "--sc-series-5" => 16,
        "--sc-bus-0" => 17,
        "--sc-bus-1" => 18,
        "--sc-bus-2" => 19,
        "--sc-bus-3" => 20,
        "--sc-bus-4" => 21,
        "--sc-bus-5" => 22,
        "--sc-pill-bg" => 23,
        "--sc-pill-zone-bg" => 24,
        "--sc-pill-border" => 25,
        "--sc-pill-text" => 26,
        "--sc-start" => 27,
        "--sc-start-ring" => 28,
        "--sc-zone-fill" => 29,
        "--sc-zone-stroke" => 30,
        "--sc-tag-bg" => 31,
        "--sc-badge-fill" => 32,
        "--sc-badge-stroke" => 33,
        "--sc-badge-text" => 34,
        "--sc-badge-neutral-fill" => 35,
        "--sc-shadow" => 36,
        "--sc-tone-default-fill" => 37,
        "--sc-tone-default-stroke" => 38,
        "--sc-tone-default-accent" => 39,
        "--sc-tone-default-pill" => 40,
        "--sc-tone-default-tag" => 41,
        "--sc-tone-muted-fill" => 42,
        "--sc-tone-muted-stroke" => 43,
        "--sc-tone-muted-accent" => 44,
        "--sc-tone-muted-pill" => 45,
        "--sc-tone-muted-tag" => 46,
        "--sc-tone-focal-fill" => 47,
        "--sc-tone-focal-stroke" => 48,
        "--sc-tone-focal-text" => 49,
        "--sc-tone-focal-pill" => 50,
        "--sc-tone-focal-tag" => 51,
        "--sc-tone-warn-fill" => 52,
        "--sc-tone-warn-stroke" => 53,
        "--sc-tone-warn-text" => 54,
        "--sc-tone-warn-pill" => 55,
        "--sc-tone-warn-tag" => 56,
        "--sc-tone-link-fill" => 57,
        "--sc-tone-link-stroke" => 58,
        "--sc-tone-link-text" => 59,
        "--sc-tone-link-pill" => 60,
        "--sc-tone-link-tag" => 61,
        "--sc-tone-closed-fill" => 62,
        "--sc-tone-closed-stroke" => 63,
        "--sc-tone-closed-text" => 64,
        "--sc-tone-closed-pill" => 65,
        "--sc-tone-closed-tag" => 66,
        "--sc-phase-tan-fill" => 67,
        "--sc-phase-tan-stroke" => 68,
        "--sc-phase-tan-sub" => 69,
        "--sc-phase-tan-pill" => 70,
        "--sc-phase-tan-tag" => 71,
        "--sc-phase-blue-fill" => 72,
        "--sc-phase-blue-stroke" => 73,
        "--sc-phase-blue-sub" => 74,
        "--sc-phase-blue-pill" => 75,
        "--sc-phase-blue-tag" => 76,
        "--sc-phase-teal-fill" => 77,
        "--sc-phase-teal-stroke" => 78,
        "--sc-phase-teal-sub" => 79,
        "--sc-phase-teal-pill" => 80,
        "--sc-phase-teal-tag" => 81,
        "--sc-phase-purple-fill" => 82,
        "--sc-phase-purple-stroke" => 83,
        "--sc-phase-purple-sub" => 84,
        "--sc-phase-purple-pill" => 85,
        "--sc-phase-purple-tag" => 86,
        "--sc-phase-yellow-fill" => 87,
        "--sc-phase-yellow-stroke" => 88,
        "--sc-phase-yellow-sub" => 89,
        "--sc-phase-yellow-pill" => 90,
        "--sc-phase-yellow-tag" => 91,
        "--sc-phase-orange-fill" => 92,
        "--sc-phase-orange-stroke" => 93,
        "--sc-phase-orange-sub" => 94,
        "--sc-phase-orange-pill" => 95,
        "--sc-phase-orange-tag" => 96,
        "--sc-phase-pink-fill" => 97,
        "--sc-phase-pink-stroke" => 98,
        "--sc-phase-pink-sub" => 99,
        "--sc-phase-pink-pill" => 100,
        "--sc-phase-pink-tag" => 101,
        _ => return None,
    })
}

fn emit_masked_vars(out: &mut String, mask: u128, dark: bool) {
    let mut first = true;
    for (idx, &(name, light_val, dark_val)) in BASE_THEME_VARS.iter().enumerate() {
        if (mask & (1u128 << idx)) != 0 {
            if !first {
                out.push(';');
            }
            out.push_str(name);
            out.push(':');
            out.push_str(if dark { dark_val } else { light_val });
            first = false;
        }
    }
}

pub(crate) fn emit_base_theme_css(
    out: &mut String,
    root_id: &str,
    theme: ThemeMode,
    mask: u128,
) {
    if mask == 0 {
        return;
    }
    match theme {
        ThemeMode::Light => {
            let _ = write!(out, "#{root_id},#{root_id}[data-theme=\"light\"]{{");
            emit_masked_vars(out, mask, false);
            out.push('}');
        }
        ThemeMode::Dark => {
            let _ = write!(out, "#{root_id},#{root_id}[data-theme=\"dark\"]{{");
            emit_masked_vars(out, mask, true);
            out.push('}');
        }
        ThemeMode::Auto => {
            let _ = write!(out, "#{root_id},#{root_id}[data-theme=\"light\"]{{");
            emit_masked_vars(out, mask, false);
            let _ = write!(out, "}}@media (prefers-color-scheme: dark){{#{root_id}{{");
            emit_masked_vars(out, mask, true);
            let _ = write!(out, "}}}}#{root_id}[data-theme=\"dark\"]{{");
            emit_masked_vars(out, mask, true);
            out.push('}');
        }
    }
}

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

fn push_focus_mode_css(out: &mut String, root_id: &str) {
    let _ = write!(
        out,
        "\n#{root_id}, #{root_id}[data-theme=\"light\"], #{root_id}[data-theme=\"dark\"] {{ \
         --sc-tone-focal-pill: var(--sc-tone-focal-fill); \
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
         --sc-tone-closed-text: var(--sc-muted); --sc-tone-closed-pill: var(--sc-grid); --sc-tone-closed-tag: var(--sc-paper-border);"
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
            out,
            " --sc-phase-{p}-fill: {fill}; --sc-phase-{p}-stroke: {stroke}; --sc-phase-{p}-sub: var(--sc-muted); --sc-phase-{p}-pill: {pill}; --sc-phase-{p}-tag: var(--sc-paper-border);"
        );
    }
    out.push_str(" }");
}

pub fn svg_theme_style(root_id: &str, profile: Option<&ThemeProfile>) -> String {
    if DEFER_BASE_THEME.with(|flag| flag.get()) {
        let profile_css = theme_profile_svg_css(root_id, profile);
        let is_focus = profile.is_some_and(|p| p.focus_mode || p.name == "editorial-focus");
        let mut out = String::with_capacity(
            BASE_THEME_CSS_MARKER.len()
                + profile_css.len()
                + if is_focus { 1400 } else { 0 }
                + 8,
        );
        out.push_str(BASE_THEME_CSS_MARKER);
        if !profile_css.is_empty() {
            out.push_str(&profile_css);
        }
        if is_focus {
            push_focus_mode_css(&mut out, root_id);
        }
        return out;
    }

    let mut out = String::with_capacity(6144);
    emit_base_theme_css(&mut out, root_id, ThemeMode::Auto, u128::MAX);
    let _ = write!(
        out,
        "\n#{root_id} .edge, #{root_id} .edge-label {{ cursor: pointer; }}\n#{root_id} .edge:hover path.edge-stroke {{ stroke-width: 2.8px; }}"
    );
    let profile_css = theme_profile_svg_css(root_id, profile);
    if !profile_css.is_empty() {
        out.push('\n');
        out.push_str(&profile_css);
    }
    if profile.is_some_and(|p| p.focus_mode || p.name == "editorial-focus") {
        push_focus_mode_css(&mut out, root_id);
    }
    out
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
        assert!(BASE_THEME_VARS.len() <= 128);
        for (idx, &(name, _, _)) in BASE_THEME_VARS.iter().enumerate() {
            assert_eq!(base_theme_var_index(name), Some(idx), "index mismatch for {name}");
        }
    }
}
