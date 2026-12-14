use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Auto,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Auto => "auto",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn data_theme_attr(self) -> &'static str {
        match self {
            ThemeMode::Light => " data-theme=\"light\"",
            ThemeMode::Dark => " data-theme=\"dark\"",
            ThemeMode::Auto => "",
        }
    }
}

pub(crate) fn paper_mono_stops(
    dark: bool,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    if dark {
        ("#f4f4f5", "#d4d4d8", "#a1a1aa", "#18181b", "#202024", "#27272a")
    } else {
        ("#18181b", "#3f3f46", "#52525b", "#ffffff", "#fafafa", "#f4f4f5")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LayoutDensity {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

impl LayoutDensity {
    pub fn as_str(self) -> &'static str {
        match self {
            LayoutDensity::Compact => "compact",
            LayoutDensity::Balanced => "balanced",
            LayoutDensity::Spacious => "spacious",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LayoutMode {
    #[default]
    Flow,
    Bands,
    Columns,
    Atlas,
    Organic,
}

impl LayoutMode {
    pub fn as_str(self) -> &'static str {
        match self {
            LayoutMode::Flow => "flow",
            LayoutMode::Bands => "bands",
            LayoutMode::Columns => "columns",
            LayoutMode::Atlas => "atlas",
            LayoutMode::Organic => "organic",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LayoutOption {
    #[default]
    Flow,
    Bands,
    Columns,
    Atlas,
    Organic,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EdgeStyle {
    #[default]
    Rounded,
    Sharp,
    Curved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MotionMode {
    #[default]
    Off,
    Hover,
    Flow,
}

impl MotionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            MotionMode::Off => "off",
            MotionMode::Hover => "hover",
            MotionMode::Flow => "flow",
        }
    }
}

impl EdgeStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            EdgeStyle::Rounded => "rounded",
            EdgeStyle::Sharp => "sharp",
            EdgeStyle::Curved => "curved",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PresentationTarget {
    #[default]
    Auto,
    Report,
    Slides,
    Doc,
    Print,
    Wide,
    Dark,
}

impl PresentationTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            PresentationTarget::Auto => "auto",
            PresentationTarget::Report => "report",
            PresentationTarget::Slides => "slides",
            PresentationTarget::Doc => "doc",
            PresentationTarget::Print => "print",
            PresentationTarget::Wide => "wide",
            PresentationTarget::Dark => "dark",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramPreset {
    pub name: &'static str,
    pub profile: &'static str,
    pub theme: ThemeMode,
    pub density: LayoutDensity,
    pub layout: LayoutMode,
    pub edge_style: EdgeStyle,
    pub motion: MotionMode,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeTokens {
    pub paper: Option<String>,
    pub paper_border: Option<String>,
    pub grid: Option<String>,
    pub card: Option<String>,
    pub ink: Option<String>,
    pub muted: Option<String>,
    pub soft: Option<String>,
    pub edge: Option<String>,
    pub edge_back: Option<String>,
    pub edge_text: Option<String>,
    pub accent: Option<String>,
    pub accent_tint: Option<String>,
    pub link: Option<String>,
    pub pill_bg: Option<String>,
    pub pill_border: Option<String>,
    pub pill_text: Option<String>,
    pub font_sans: Option<String>,
    pub font_mono: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeProfile {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<ThemeTokens>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<ThemeTokens>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focus_mode: bool,
}

/// Harmonious data-series palette for light backgrounds (series 1..5; series 0 uses `--sc-accent`).
pub const SERIES_PALETTE_LIGHT: [&str; 5] = ["#7c8f6f", "#5e7a9b", "#b8915a", "#9c6b50", "#6e6479"];

/// Harmonious data-series palette for dark backgrounds (series 1..5; series 0 uses `--sc-accent`).
pub const SERIES_PALETTE_DARK: [&str; 5] = ["#9caf8f", "#82a0c0", "#d3ad7a", "#b88670", "#8d8298"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderOptions {
    pub theme: Option<String>,
    pub profile: Option<ProfileSpec>,
    pub density: Option<String>,
    pub layout: Option<String>,
    pub edge_style: Option<String>,
    pub motion: Option<String>,
    pub target: Option<String>,
    pub preset: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProfileSpec {
    Name(String),
    Profile(ThemeProfile),
}

#[derive(Debug, Clone)]
pub struct ResolvedRenderOptions {
    pub theme: ThemeMode,
    pub profile: Option<ThemeProfile>,
    pub density: LayoutDensity,
    pub layout: LayoutMode,
    pub layout_auto: bool,
    pub layout_explicit: bool,
    pub edge_style: EdgeStyle,
    pub motion: MotionMode,
    pub target: PresentationTarget,
    pub preset_name: Option<String>,
}

pub fn builtin_profile_names() -> &'static [&'static str] {
    &[
        "default",
        "editorial-warm",
        "blueprint",
        "c4-classic",
        "paper-mono",
        "nord-frost",
        "forest-sage",
        "midnight-neon",
        "terminal",
        "graphite",
        "editorial-cool",
    ]
}

const PROFILE_ROWS: &[(&str, [&str; 15], [&str; 15])] = &[
    (
        "editorial-warm",
        ["#f5f5f5", "#dcd9d2", "#dedbd4", "#faf9f6", "#2d3142", "#5c6274", "#767b8d", "#556070", "#848c9a", "#bf4520", "#fdf0ec", "#1d5fa7", "#ffffff", "#d2cec6", "#2d3142"],
        ["#14151a", "#2b2d36", "#22242d", "#1b1d24", "#edeae2", "#a9a69d", "#8f8d85", "#9ca3af", "#6b7280", "#e06c47", "#351c14", "#60a5fa", "#1b1d24", "#3a3d49", "#edeae2"],
    ),
    (
        "blueprint",
        ["#f4f7fb", "#cbd5e1", "#dce6f2", "#ffffff", "#0c1e35", "#3b526b", "#5a718a", "#2c4c7e", "#6b85ab", "#1d4ed8", "#eff6ff", "#0369a1", "#ffffff", "#bfcde0", "#0c1e35"],
        ["#081426", "#1d3557", "#13294b", "#0d1f38", "#e2edf8", "#95b2d4", "#7b9ac0", "#7aa2d4", "#5278a8", "#60a5fa", "#102a4c", "#38bdf8", "#0d1f38", "#264673", "#e2edf8"],
    ),
    (
        "c4-classic",
        ["#f7f9fc", "#c7d4e6", "#dde6f2", "#ffffff", "#102a43", "#486581", "#627d98", "#334e68", "#829ab1", "#b45309", "#fef3c7", "#1168bd", "#ffffff", "#bcccdc", "#102a43"],
        ["#0b1523", "#243b53", "#15263a", "#102a43", "#f0f4f8", "#9fb3c8", "#829ab1", "#627d98", "#486581", "#f59e0b", "#3a2507", "#4ea8de", "#102a43", "#334e68", "#f0f4f8"],
    ),
    (
        "paper-mono",
        ["#ffffff", "#d4d4d8", "#e4e4e7", "#fafafa", "#18181b", "#52525b", "#71717a", "#27272a", "#71717a", "#18181b", "#f4f4f5", "#3f3f46", "#ffffff", "#a1a1aa", "#18181b"],
        ["#111113", "#27272a", "#1d1d20", "#18181b", "#f4f4f5", "#a1a1aa", "#71717a", "#d4d4d8", "#71717a", "#f4f4f5", "#27272a", "#e4e4e7", "#18181b", "#3f3f46", "#f4f4f5"],
    ),
    (
        "nord-frost",
        ["#eceff4", "#cbd5e1", "#dce3ed", "#f8fafc", "#2e3440", "#4c566a", "#677691", "#434c5e", "#7b88a1", "#a35159", "#f9ebec", "#4e6c90", "#ffffff", "#c5d0df", "#2e3440"],
        ["#242933", "#3b4252", "#2e3440", "#2e3440", "#eceff4", "#d8dee9", "#9aa5b8", "#88c0d0", "#5e81ac", "#ebcb8b", "#3c3526", "#81a1c1", "#2e3440", "#4c566a", "#eceff4"],
    ),
    (
        "forest-sage",
        ["#f5f7f2", "#d2dbc8", "#e3eadc", "#fcfdf9", "#1c2b21", "#4b6151", "#687f6e", "#2f523a", "#6d8b74", "#b45309", "#fef3c7", "#166534", "#ffffff", "#c3d1b7", "#1c2b21"],
        ["#0f1912", "#243829", "#18281c", "#152219", "#e6efe8", "#a5bea9", "#7a9980", "#6eb583", "#447353", "#f59e0b", "#332509", "#4ade80", "#152219", "#2d4a34", "#e6efe8"],
    ),
    (
        "midnight-neon",
        ["#faf9ff", "#ddd6fe", "#ede9fe", "#ffffff", "#1e1b4b", "#4c1d95", "#6d28d9", "#4338ca", "#818cf8", "#dc1c46", "#ffe4e6", "#0277b5", "#ffffff", "#c4b5fd", "#1e1b4b"],
        ["#09090f", "#272740", "#151526", "#111120", "#f1f5f9", "#a5b4fc", "#818cf8", "#38bdf8", "#6366f1", "#fb7185", "#3b1121", "#22d3ee", "#111120", "#312e81", "#f1f5f9"],
    ),
    (
        "terminal",
        ["#f5f5f5", "#d4d4d4", "#e5e5e5", "#ffffff", "#111111", "#525252", "#6b6b6b", "#525252", "#737373", "#c73a18", "#fff0ec", "#1d4ed8", "#ffffff", "#d4d4d4", "#111111"],
        ["#0a0a0a", "#2b2b2b", "#1c1c1c", "#141414", "#f5f5f5", "#9a9a9a", "#808080", "#8c8c8c", "#666666", "#ff5a36", "#33150e", "#58a6ff", "#141414", "#2b2b2b", "#f5f5f5"],
    ),
    (
        "graphite",
        ["#f7f5f0", "#dcd7cd", "#e8e4db", "#fdfcf9", "#1f1e1c", "#5b5750", "#757067", "#5e5952", "#857f75", "#9c431d", "#faf0eb", "#2c5888", "#fdfcf9", "#d4cfc4", "#1f1e1c"],
        ["#1c1b1a", "#363330", "#292725", "#252321", "#f3efe8", "#aba59c", "#8e887f", "#9e988e", "#706b63", "#e38b62", "#382319", "#7db0e8", "#252321", "#44403b", "#f3efe8"],
    ),
    (
        "editorial-cool",
        ["#f5f5f5", "#d8dce3", "#e2e6ed", "#ffffff", "#2d3142", "#4f5d75", "#6d7a91", "#556278", "#8792a6", "#bf4520", "#fdf0ec", "#2e5aa8", "#ffffff", "#cfd5df", "#2d3142"],
        ["#14161f", "#2b3040", "#202433", "#1b1e2b", "#eef1f7", "#9aa6bd", "#7d889e", "#8e9bb3", "#647087", "#f08a59", "#361e14", "#739fdf", "#1b1e2b", "#373d52", "#eef1f7"],
    ),
];

fn tokens_from_row(r: &[&str; 15]) -> ThemeTokens {
    ThemeTokens {
        paper: Some(r[0].into()),
        paper_border: Some(r[1].into()),
        grid: Some(r[2].into()),
        card: Some(r[3].into()),
        ink: Some(r[4].into()),
        muted: Some(r[5].into()),
        soft: Some(r[6].into()),
        edge: Some(r[7].into()),
        edge_back: Some(r[8].into()),
        accent: Some(r[9].into()),
        accent_tint: Some(r[10].into()),
        link: Some(r[11].into()),
        pill_bg: Some(r[12].into()),
        pill_border: Some(r[13].into()),
        pill_text: Some(r[14].into()),
        ..Default::default()
    }
}

pub fn builtin_profile(name: &str) -> Option<ThemeProfile> {
    if name == "default" {
        return Some(ThemeProfile {
            name: "default".into(),
            light: None,
            dark: None,
            focus_mode: false,
        });
    }
    PROFILE_ROWS
        .iter()
        .find(|&&(n, _, _)| n == name)
        .map(|&(n, ref light, ref dark)| ThemeProfile {
            name: n.into(),
            light: Some(tokens_from_row(light)),
            dark: Some(tokens_from_row(dark)),
            focus_mode: false,
        })
}

const fn make_preset(
    name: &'static str,
    profile: &'static str,
    theme: ThemeMode,
    density: LayoutDensity,
    layout: LayoutMode,
    edge_style: EdgeStyle,
    motion: MotionMode,
) -> DiagramPreset {
    DiagramPreset {
        name,
        profile,
        theme,
        density,
        layout,
        edge_style,
        motion,
    }
}

pub fn builtin_presets() -> Vec<DiagramPreset> {
    vec![
        make_preset("c4", "c4-classic", ThemeMode::Light, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("c4-dark", "c4-classic", ThemeMode::Dark, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("compact", "default", ThemeMode::Auto, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("report", "editorial-warm", ThemeMode::Light, LayoutDensity::Balanced, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("slides", "nord-frost", ThemeMode::Dark, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("print", "paper-mono", ThemeMode::Light, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("formal", "blueprint", ThemeMode::Dark, LayoutDensity::Balanced, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("executive", "forest-sage", ThemeMode::Light, LayoutDensity::Balanced, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("neon", "midnight-neon", ThemeMode::Dark, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("spec-bands", "default", ThemeMode::Light, LayoutDensity::Compact, LayoutMode::Bands, EdgeStyle::Sharp, MotionMode::Off),
        make_preset("spec-columns", "default", ThemeMode::Light, LayoutDensity::Compact, LayoutMode::Columns, EdgeStyle::Sharp, MotionMode::Off),
        make_preset("circuit", "blueprint", ThemeMode::Dark, LayoutDensity::Compact, LayoutMode::Bands, EdgeStyle::Sharp, MotionMode::Off),
        make_preset("live", "default", ThemeMode::Auto, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Flow),
        make_preset("pattern", "default", ThemeMode::Light, LayoutDensity::Compact, LayoutMode::Atlas, EdgeStyle::Curved, MotionMode::Off),
        make_preset("pattern-ink", "default", ThemeMode::Light, LayoutDensity::Compact, LayoutMode::Organic, EdgeStyle::Curved, MotionMode::Off),
        make_preset("terminal", "terminal", ThemeMode::Dark, LayoutDensity::Compact, LayoutMode::Flow, EdgeStyle::Sharp, MotionMode::Off),
        make_preset("graphite", "graphite", ThemeMode::Dark, LayoutDensity::Balanced, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("editorial-cool", "editorial-cool", ThemeMode::Light, LayoutDensity::Balanced, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
        make_preset("editorial-focus", "editorial-cool", ThemeMode::Light, LayoutDensity::Balanced, LayoutMode::Flow, EdgeStyle::Rounded, MotionMode::Off),
    ]
}

pub fn builtin_preset(name: &str) -> Option<DiagramPreset> {
    builtin_presets().into_iter().find(|p| p.name == name)
}

pub fn resolve_theme_mode(val: Option<&str>) -> Result<ThemeMode, String> {
    let Some(raw) = val else {
        return Ok(ThemeMode::Auto);
    };
    match raw.trim().to_lowercase().as_str() {
        "auto" => Ok(ThemeMode::Auto),
        "light" => Ok(ThemeMode::Light),
        "dark" => Ok(ThemeMode::Dark),
        _ => Err(format!(
            "Unsupported --theme \"{raw}\". Use auto, light, or dark."
        )),
    }
}

pub fn resolve_layout_density(val: Option<&str>) -> Result<LayoutDensity, String> {
    let Some(raw) = val else {
        return Ok(LayoutDensity::Balanced);
    };
    match raw.trim().to_lowercase().as_str() {
        "compact" => Ok(LayoutDensity::Compact),
        "balanced" => Ok(LayoutDensity::Balanced),
        "spacious" => Ok(LayoutDensity::Spacious),
        _ => Err(format!(
            "Unsupported --density \"{raw}\". Use compact, balanced, or spacious."
        )),
    }
}

pub fn resolve_layout_mode(val: Option<&str>) -> Result<LayoutMode, String> {
    let Some(raw) = val else {
        return Ok(LayoutMode::Flow);
    };
    match raw.trim().to_lowercase().as_str() {
        "flow" => Ok(LayoutMode::Flow),
        "bands" => Ok(LayoutMode::Bands),
        "columns" => Ok(LayoutMode::Columns),
        "atlas" => Ok(LayoutMode::Atlas),
        "organic" => Ok(LayoutMode::Organic),
        _ => Err(format!(
            "Unsupported --layout \"{raw}\". Use flow, bands, columns, atlas, or organic."
        )),
    }
}

pub fn resolve_layout_option(val: Option<&str>) -> Result<LayoutOption, String> {
    let Some(raw) = val else {
        return Ok(LayoutOption::Flow);
    };
    match raw.trim().to_lowercase().as_str() {
        "auto" => Ok(LayoutOption::Auto),
        "flow" => Ok(LayoutOption::Flow),
        "bands" => Ok(LayoutOption::Bands),
        "columns" => Ok(LayoutOption::Columns),
        "atlas" => Ok(LayoutOption::Atlas),
        "organic" => Ok(LayoutOption::Organic),
        _ => Err(format!(
            "Unsupported --layout \"{raw}\". Use auto, flow, bands, columns, atlas, or organic."
        )),
    }
}

pub fn resolve_presentation_target(val: Option<&str>) -> Result<PresentationTarget, String> {
    let Some(raw) = val else {
        return Ok(PresentationTarget::Auto);
    };
    match raw.trim().to_lowercase().as_str() {
        "auto" => Ok(PresentationTarget::Auto),
        "report" => Ok(PresentationTarget::Report),
        "slides" => Ok(PresentationTarget::Slides),
        "doc" => Ok(PresentationTarget::Doc),
        "print" => Ok(PresentationTarget::Print),
        "wide" => Ok(PresentationTarget::Wide),
        "dark" => Ok(PresentationTarget::Dark),
        _ => Err(format!(
            "Unsupported --target \"{raw}\". Use auto, report, slides, doc, print, wide, or dark."
        )),
    }
}

pub fn resolve_edge_style(val: Option<&str>) -> Result<EdgeStyle, String> {
    let Some(raw) = val else {
        return Ok(EdgeStyle::Rounded);
    };
    match raw.trim().to_lowercase().as_str() {
        "rounded" => Ok(EdgeStyle::Rounded),
        "sharp" => Ok(EdgeStyle::Sharp),
        "curved" => Ok(EdgeStyle::Curved),
        _ => Err(format!(
            "Unsupported --edge-style \"{raw}\". Use rounded, sharp, or curved."
        )),
    }
}

pub fn resolve_motion_mode(val: Option<&str>) -> Result<MotionMode, String> {
    let Some(raw) = val else {
        return Ok(MotionMode::Off);
    };
    match raw.trim().to_lowercase().as_str() {
        "off" => Ok(MotionMode::Off),
        "hover" => Ok(MotionMode::Hover),
        "flow" => Ok(MotionMode::Flow),
        _ => Err(format!(
            "Unsupported --motion \"{raw}\". Use off, hover, or flow."
        )),
    }
}

pub fn parse_theme_profile_json(raw: &str, source_label: &str) -> Result<ThemeProfile, String> {
    let val: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| format!("Invalid JSON in theme profile {source_label}: {e}"))?;
    let Some(obj) = val.as_object() else {
        return Err(format!(
            "Theme profile {source_label} must be a JSON object with a string \"name\" field."
        ));
    };
    if !obj.get("name").and_then(|v| v.as_str()).is_some() {
        return Err(format!(
            "Theme profile {source_label} must be a JSON object with a string \"name\" field."
        ));
    }
    serde_json::from_value::<ThemeProfile>(val)
        .map_err(|e| format!("Invalid JSON in theme profile {source_label}: {e}"))
}

pub fn resolve_theme_profile(spec: Option<&ProfileSpec>) -> Result<Option<ThemeProfile>, String> {
    let Some(spec) = spec else {
        return Ok(None);
    };
    match spec {
        ProfileSpec::Profile(p) => Ok(Some(p.clone())),
        ProfileSpec::Name(s) => {
            let key = s.trim();
            if key.is_empty() || key == "default" {
                return Ok(builtin_profile("default"));
            }
            if let Some(p) = builtin_profile(key) {
                return Ok(Some(p));
            }
            let names = builtin_profile_names().join(", ");
            let looks_like_path =
                key.ends_with(".json") || key.contains('/') || key.contains('\\');
            if looks_like_path {
                Err(format!(
                    "Unknown theme profile \"{key}\". File paths require the CLI loader or parse_theme_profile_json(); built-in profiles are [{names}]."
                ))
            } else {
                Err(format!(
                    "Unknown theme profile \"{key}\". Use one of [{names}] or a parsed ThemeProfile object."
                ))
            }
        }
    }
}

pub fn resolve_render_options(options: Option<&RenderOptions>) -> Result<ResolvedRenderOptions, String> {
    let opts = options.cloned().unwrap_or_default();
    let preset = if let Some(ref raw) = opts.preset {
        let key = raw.trim();
        let Some(p) = builtin_preset(key) else {
            let names: Vec<&'static str> = builtin_presets().into_iter().map(|p| p.name).collect();
            return Err(format!(
                "Unknown preset \"{key}\". Use one of [{}].",
                names.join(", ")
            ));
        };
        Some(p)
    } else {
        None
    };

    let theme = if let Some(ref t) = opts.theme {
        resolve_theme_mode(Some(t))?
    } else if let Some(ref p) = preset {
        p.theme
    } else {
        ThemeMode::Auto
    };

    let density = if let Some(ref d) = opts.density {
        resolve_layout_density(Some(d))?
    } else if let Some(ref p) = preset {
        p.density
    } else {
        LayoutDensity::Balanced
    };

    let (layout_opt, layout_explicit) = if let Some(ref l) = opts.layout {
        let opt = resolve_layout_option(Some(l))?;
        (opt, opt != LayoutOption::Auto)
    } else if let Some(ref p) = preset {
        let explicit = p.layout != LayoutMode::Flow || p.name == "live";
        let opt = match p.layout {
            LayoutMode::Flow => LayoutOption::Flow,
            LayoutMode::Bands => LayoutOption::Bands,
            LayoutMode::Columns => LayoutOption::Columns,
            LayoutMode::Atlas => LayoutOption::Atlas,
            LayoutMode::Organic => LayoutOption::Organic,
        };
        (opt, explicit)
    } else {
        (LayoutOption::Flow, false)
    };
    let layout_auto = layout_opt == LayoutOption::Auto;
    let layout = match layout_opt {
        LayoutOption::Auto | LayoutOption::Flow => LayoutMode::Flow,
        LayoutOption::Bands => LayoutMode::Bands,
        LayoutOption::Columns => LayoutMode::Columns,
        LayoutOption::Atlas => LayoutMode::Atlas,
        LayoutOption::Organic => LayoutMode::Organic,
    };

    let edge_style = if let Some(ref e) = opts.edge_style {
        resolve_edge_style(Some(e))?
    } else if let Some(ref p) = preset {
        p.edge_style
    } else {
        EdgeStyle::Rounded
    };

    let motion = if let Some(ref m) = opts.motion {
        resolve_motion_mode(Some(m))?
    } else if let Some(ref p) = preset {
        p.motion
    } else {
        MotionMode::Off
    };

    let target = resolve_presentation_target(opts.target.as_deref())?;
    let profile_spec = opts
        .profile
        .or_else(|| preset.as_ref().map(|p| ProfileSpec::Name(p.profile.to_string())));
    let mut profile = resolve_theme_profile(profile_spec.as_ref())?;
    if preset.as_ref().map(|p| p.name) == Some("editorial-focus") {
        if let Some(ref mut prof) = profile {
            prof.focus_mode = true;
        }
    }

    Ok(ResolvedRenderOptions {
        theme,
        profile,
        density,
        layout,
        layout_auto,
        layout_explicit,
        edge_style,
        motion,
        target,
        preset_name: preset.map(|p| p.name.to_string()),
    })
}

fn push_css_var(out: &mut String, name: &str, val: &str) {
    if !out.is_empty() {
        out.push(' ');
    }
    let _ = write!(out, "{name}: {val};");
}

fn push_svg_vars_block(out: &mut String, t: Option<&ThemeTokens>) {
    let Some(t) = t else {
        return;
    };
    let pairs: &[(&Option<String>, &[&str])] = &[
        (&t.paper, &["--sc-paper", "--sc-pill-zone-bg"]),
        (&t.paper_border, &["--sc-paper-border"]),
        (&t.grid, &["--sc-grid"]),
        (&t.ink, &["--sc-ink", "--sc-start"]),
        (&t.muted, &["--sc-muted"]),
        (&t.soft, &["--sc-soft"]),
        (&t.edge, &["--sc-edge", "--sc-arrow"]),
        (&t.edge_back, &["--sc-edge-back"]),
        (&t.accent, &["--sc-accent", "--sc-tone-focal-stroke", "--sc-tone-focal-accent", "--sc-tone-focal-text"]),
        (&t.accent_tint, &["--sc-accent-tint", "--sc-tone-focal-fill"]),
        (&t.link, &["--sc-tone-link-stroke", "--sc-tone-link-accent", "--sc-tone-link-text"]),
        (&t.pill_bg, &["--sc-pill-bg"]),
        (&t.pill_border, &["--sc-pill-border"]),
        (&t.pill_text, &["--sc-pill-text"]),
    ];
    for (val, vars) in pairs {
        if let Some(ref v) = val {
            for var in *vars {
                push_css_var(out, var, v);
            }
        }
    }
}

fn push_mono_svg_overrides(out: &mut String, dark: bool) {
    let phases = ["tan", "blue", "teal", "purple", "yellow", "orange", "pink"];
    let (ink, mid, soft, fill, alt, pill) = paper_mono_stops(dark);
    let tag = if dark {
        "rgba(244,244,245,0.38)"
    } else {
        "rgba(24,24,27,0.34)"
    };
    for (k, v) in [
        ("--sc-bus-0", ink), ("--sc-bus-1", mid), ("--sc-bus-2", soft),
        ("--sc-bus-3", ink), ("--sc-bus-4", mid), ("--sc-bus-5", soft),
        ("--sc-tone-warn-fill", pill), ("--sc-tone-warn-stroke", ink),
        ("--sc-tone-warn-text", ink), ("--sc-tone-warn-pill", pill), ("--sc-tone-warn-tag", tag),
        ("--sc-tone-closed-fill", fill), ("--sc-tone-closed-stroke", mid),
        ("--sc-tone-closed-text", mid), ("--sc-tone-closed-pill", pill), ("--sc-tone-closed-tag", tag),
        ("--sc-badge-fill", pill), ("--sc-badge-stroke", mid), ("--sc-badge-text", ink),
    ] {
        push_css_var(out, k, v);
    }
    for (i, p) in phases.iter().enumerate() {
        let (stroke, p_fill) = if i % 2 == 0 { (ink, fill) } else { (mid, alt) };
        if !out.is_empty() {
            out.push(' ');
        }
        let _ = write!(
            out,
            "--sc-phase-{p}-fill: {p_fill}; --sc-phase-{p}-stroke: {stroke}; --sc-phase-{p}-sub: {soft}; --sc-phase-{p}-pill: {pill}; --sc-phase-{p}-tag: {tag};"
        );
    }
}

pub fn theme_profile_svg_css(root_id: &str, profile: Option<&ThemeProfile>) -> String {
    let Some(profile) = profile else {
        return String::new();
    };
    if profile.light.is_none() && profile.dark.is_none() {
        return String::new();
    }
    let is_mono = profile.name == "paper-mono" || profile.name == "graphite";
    let mut out = String::new();
    let mut light_decls = String::with_capacity(512);
    push_svg_vars_block(&mut light_decls, profile.light.as_ref());
    if is_mono {
        push_mono_svg_overrides(&mut light_decls, false);
    }
    if !light_decls.is_empty() {
        let _ = write!(out, "#{root_id},#{root_id}[data-theme=\"light\"]{{{light_decls}}}");
    }
    let mut dark_decls = String::with_capacity(512);
    push_svg_vars_block(&mut dark_decls, profile.dark.as_ref());
    if is_mono {
        push_mono_svg_overrides(&mut dark_decls, true);
    }
    if !dark_decls.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        let _ = writeln!(
            out,
            "@media (prefers-color-scheme: dark) {{ #{root_id}:not([data-theme=\"light\"]) {{ {dark_decls} }} }}"
        );
        let _ = write!(out, "#{root_id}[data-theme=\"dark\"] {{ {dark_decls} }}");
    }
    out
}

fn push_html_vars_block(out: &mut String, t: Option<&ThemeTokens>) {
    let Some(t) = t else {
        return;
    };
    for (val, var) in [
        (&t.paper, "--color-paper"),
        (&t.paper_border, "--color-rule"),
        (&t.grid, "--color-paper-2"),
        (&t.card, "--color-card"),
        (&t.ink, "--color-ink"),
        (&t.muted, "--color-muted"),
        (&t.soft, "--color-soft"),
        (&t.accent, "--color-accent"),
        (&t.accent_tint, "--color-accent-tint"),
        (&t.link, "--color-link"),
        (&t.font_sans, "--font-sans"),
        (&t.font_mono, "--font-mono"),
    ] {
        if let Some(ref v) = val {
            push_css_var(out, var, v);
        }
    }
}

pub fn theme_profile_html_css(profile: Option<&ThemeProfile>) -> String {
    let Some(profile) = profile else {
        return String::new();
    };
    if profile.light.is_none() && profile.dark.is_none() {
        return String::new();
    }
    let mut out = String::new();
    let mut light_decls = String::with_capacity(256);
    push_html_vars_block(&mut light_decls, profile.light.as_ref());
    if !light_decls.is_empty() {
        let _ = write!(out, ":root, :root[data-theme=\"light\"] {{ {light_decls} }}");
    }
    let mut dark_decls = String::with_capacity(256);
    push_html_vars_block(&mut dark_decls, profile.dark.as_ref());
    if !dark_decls.is_empty() {
        if !out.is_empty() {
            out.push_str("\n    ");
        }
        let _ = write!(
            out,
            "@media (prefers-color-scheme: dark) {{ :root:not([data-theme=\"light\"]) {{ {dark_decls} }} }}\n    :root[data-theme=\"dark\"] {{ {dark_decls} }}"
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srgb_channel_luminance(c: u8) -> f64 {
        let v = (c as f64) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(hex: &str) -> f64 {
        let h = hex.trim_start_matches('#');
        assert_eq!(h.len(), 6, "expected #rrggbb hex, got {hex}");
        let r = u8::from_str_radix(&h[0..2], 16).unwrap();
        let g = u8::from_str_radix(&h[2..4], 16).unwrap();
        let b = u8::from_str_radix(&h[4..6], 16).unwrap();
        0.2126 * srgb_channel_luminance(r)
            + 0.7152 * srgb_channel_luminance(g)
            + 0.0722 * srgb_channel_luminance(b)
    }

    fn contrast_ratio(a: &str, b: &str) -> f64 {
        let la = relative_luminance(a);
        let lb = relative_luminance(b);
        let (l1, l2) = if la >= lb { (la, lb) } else { (lb, la) };
        (l1 + 0.05) / (l2 + 0.05)
    }

    #[test]
    fn wcag_contrast_all_builtin_profiles() {
        assert_eq!(builtin_profile_names().len(), 11);
        assert_eq!(builtin_presets().len(), 19);

        for &(name, ref light, ref dark) in PROFILE_ROWS {
            for (mode, row) in [("light", light), ("dark", dark)] {
                let paper = row[0];
                let card = row[3];
                let ink = row[4];
                let muted = row[5];
                let edge = row[7];
                let accent = row[9];
                let link = row[11];
                let pill_bg = row[12];
                let pill_text = row[14];

                for (fg_name, fg) in [
                    ("ink", ink),
                    ("muted", muted),
                    ("accent", accent),
                    ("link", link),
                ] {
                    for (bg_name, bg) in [("paper", paper), ("card", card)] {
                        let cr = contrast_ratio(fg, bg);
                        assert!(
                            cr >= 4.5,
                            "{name} ({mode}) {fg_name} ({fg}) vs {bg_name} ({bg}) failed WCAG AA: {cr:.2} < 4.50"
                        );
                    }
                }

                let pill_cr = contrast_ratio(pill_text, pill_bg);
                assert!(
                    pill_cr >= 4.5,
                    "{name} ({mode}) pill_text ({pill_text}) vs pill_bg ({pill_bg}) failed WCAG AA: {pill_cr:.2} < 4.50"
                );

                let edge_cr = contrast_ratio(edge, paper);
                assert!(
                    edge_cr >= 3.0,
                    "{name} ({mode}) edge ({edge}) vs paper ({paper}) failed WCAG 3:1: {edge_cr:.2} < 3.00"
                );
            }
        }
    }

    #[test]
    fn editorial_focus_preset_sets_focus_mode_on_editorial_cool() {
        let opts = RenderOptions {
            preset: Some("editorial-focus".to_string()),
            ..Default::default()
        };
        let resolved = resolve_render_options(Some(&opts)).unwrap();
        let prof = resolved.profile.expect("editorial-focus resolves profile");
        assert_eq!(prof.name, "editorial-cool");
        assert!(prof.focus_mode);

        let graphite = builtin_profile("graphite").expect("graphite profile");
        let css = theme_profile_svg_css("root", Some(&graphite));
        assert!(css.contains("--sc-phase-blue-stroke: #d4d4d8"));
    }
}
