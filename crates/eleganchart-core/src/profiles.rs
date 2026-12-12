use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramPreset {
    pub name: String,
    pub description: String,
    pub best_for: String,
    pub profile: String,
    pub theme: ThemeMode,
    pub density: LayoutDensity,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge_style: Option<EdgeStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<MotionMode>,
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
}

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

pub fn layout_guides() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "auto",
            "Analyzes graph width, rank count, and nested C4 depth to pick flow, bands, or columns.",
            "Default choice when unsure which placement mode fits your medium",
        ),
        (
            "flow",
            "2D hierarchical Sugiyama layout with nested L1/L2/L3 boundary envelopes.",
            "Statecharts, nested C4 containers, and wide architecture posters",
        ),
        (
            "bands",
            "Stacks ranked stages into uniform-width horizontal rows with inter-band corridors.",
            "Narrow docs, READMEs, and vertical scroll reports needing <=1400px width",
        ),
        (
            "columns",
            "Places stages as uniform-height vertical columns separated by sharp vertical corridors.",
            "Side-by-side phase pipelines, widescreen 16:9 slides, and multi-column specs",
        ),
        (
            "atlas",
            "Concept Atlas left-accent cards, organic 2D cluster spacing, horizontal dashed strata, and calm curved edges.",
            "Pattern-language semi-lattices, stratified web/concept maps, and mindmaps",
        ),
        (
            "organic",
            "Frameless organic ink typography with tapered mindmap stems, direct charcoal arcs, and dashed horizontal strata.",
            "Classic printed pattern plates and minimal distraction-free ink diagrams",
        ),
    ]
}

pub fn edge_style_guides() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "rounded",
            "Orthogonal routing with 10px quadratic corner arcs.",
            "General architecture charts, statecharts, and editorial diagrams",
        ),
        (
            "sharp",
            "Crisp 0px 90-degree Manhattan corners across every corridor turn.",
            "Technical specs, stage columns/bands, and schematic PCB-style charts",
        ),
        (
            "curved",
            "Smooth quadratic Q and cubic C splines on turns and Z-jogs.",
            "Compact storytelling statecharts (<=12 nodes) and presentation visuals",
        ),
    ]
}

pub fn motion_guides() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "off",
            "Static SVG with baseline hover stroke-width boost only.",
            "Reports, printouts, Excalidraw exports, and byte-deterministic snapshots",
        ),
        (
            "hover",
            "Pure-CSS SVG :has() path tracing that highlights hovered nodes, incident wires, and connected neighbors while gently flowing dashes.",
            "Interactive SVG documentation and embeds (inline <svg> or <object>)",
        ),
        (
            "flow",
            "Combines hover path highlighting with subtle ambient dash motion on dashed, back, and long bus edges (respects prefers-reduced-motion).",
            "Live architecture walkthroughs, developer demos, and standalone SVGs",
        ),
    ]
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
    ]
}

pub fn builtin_profile(name: &str) -> Option<ThemeProfile> {
    match name {
        "default" => Some(ThemeProfile {
            name: "default".into(),
            light: None,
            dark: None,
        }),
        "editorial-warm" => Some(ThemeProfile {
            name: "editorial-warm".into(),
            light: Some(ThemeTokens {
                paper: Some("#f5f5f5".into()),
                paper_border: Some("#dcd9d2".into()),
                grid: Some("#dedbd4".into()),
                card: Some("#faf9f6".into()),
                ink: Some("#2d3142".into()),
                muted: Some("#5c6274".into()),
                soft: Some("#767b8d".into()),
                edge: Some("#556070".into()),
                edge_back: Some("#848c9a".into()),
                accent: Some("#bf4520".into()),
                accent_tint: Some("#fdf0ec".into()),
                link: Some("#1d5fa7".into()),
                pill_bg: Some("#ffffff".into()),
                pill_border: Some("#d2cec6".into()),
                pill_text: Some("#2d3142".into()),
                ..Default::default()
            }),
            dark: Some(ThemeTokens {
                paper: Some("#14151a".into()),
                paper_border: Some("#2b2d36".into()),
                grid: Some("#22242d".into()),
                card: Some("#1b1d24".into()),
                ink: Some("#edeae2".into()),
                muted: Some("#a9a69d".into()),
                soft: Some("#8f8d85".into()),
                edge: Some("#9ca3af".into()),
                edge_back: Some("#6b7280".into()),
                accent: Some("#e06c47".into()),
                accent_tint: Some("#351c14".into()),
                link: Some("#60a5fa".into()),
                pill_bg: Some("#1b1d24".into()),
                pill_border: Some("#3a3d49".into()),
                pill_text: Some("#edeae2".into()),
                ..Default::default()
            }),
        }),
        "blueprint" => Some(ThemeProfile {
            name: "blueprint".into(),
            light: Some(ThemeTokens {
                paper: Some("#f4f7fb".into()),
                paper_border: Some("#cbd5e1".into()),
                grid: Some("#dce6f2".into()),
                card: Some("#ffffff".into()),
                ink: Some("#0c1e35".into()),
                muted: Some("#3b526b".into()),
                soft: Some("#5a718a".into()),
                edge: Some("#2c4c7e".into()),
                edge_back: Some("#6b85ab".into()),
                accent: Some("#1d4ed8".into()),
                accent_tint: Some("#eff6ff".into()),
                link: Some("#0369a1".into()),
                pill_bg: Some("#ffffff".into()),
                pill_border: Some("#bfcde0".into()),
                pill_text: Some("#0c1e35".into()),
                ..Default::default()
            }),
            dark: Some(ThemeTokens {
                paper: Some("#081426".into()),
                paper_border: Some("#1d3557".into()),
                grid: Some("#13294b".into()),
                card: Some("#0d1f38".into()),
                ink: Some("#e2edf8".into()),
                muted: Some("#95b2d4".into()),
                soft: Some("#7b9ac0".into()),
                edge: Some("#7aa2d4".into()),
                edge_back: Some("#5278a8".into()),
                accent: Some("#60a5fa".into()),
                accent_tint: Some("#102a4c".into()),
                link: Some("#38bdf8".into()),
                pill_bg: Some("#0d1f38".into()),
                pill_border: Some("#264673".into()),
                pill_text: Some("#e2edf8".into()),
                ..Default::default()
            }),
        }),
        "c4-classic" => Some(ThemeProfile {
            name: "c4-classic".into(),
            light: Some(ThemeTokens {
                paper: Some("#f7f9fc".into()),
                paper_border: Some("#c7d4e6".into()),
                grid: Some("#dde6f2".into()),
                card: Some("#ffffff".into()),
                ink: Some("#102a43".into()),
                muted: Some("#486581".into()),
                soft: Some("#627d98".into()),
                edge: Some("#334e68".into()),
                edge_back: Some("#829ab1".into()),
                accent: Some("#b45309".into()),
                accent_tint: Some("#fef3c7".into()),
                link: Some("#1168bd".into()),
                pill_bg: Some("#ffffff".into()),
                pill_border: Some("#bcccdc".into()),
                pill_text: Some("#102a43".into()),
                ..Default::default()
            }),
            dark: Some(ThemeTokens {
                paper: Some("#0b1523".into()),
                paper_border: Some("#243b53".into()),
                grid: Some("#15263a".into()),
                card: Some("#102a43".into()),
                ink: Some("#f0f4f8".into()),
                muted: Some("#9fb3c8".into()),
                soft: Some("#829ab1".into()),
                edge: Some("#627d98".into()),
                edge_back: Some("#486581".into()),
                accent: Some("#f59e0b".into()),
                accent_tint: Some("#3a2507".into()),
                link: Some("#4ea8de".into()),
                pill_bg: Some("#102a43".into()),
                pill_border: Some("#334e68".into()),
                pill_text: Some("#f0f4f8".into()),
                ..Default::default()
            }),
        }),
        "paper-mono" => Some(ThemeProfile {
            name: "paper-mono".into(),
            light: Some(ThemeTokens {
                paper: Some("#ffffff".into()),
                paper_border: Some("#d4d4d8".into()),
                grid: Some("#e4e4e7".into()),
                card: Some("#fafafa".into()),
                ink: Some("#18181b".into()),
                muted: Some("#52525b".into()),
                soft: Some("#71717a".into()),
                edge: Some("#27272a".into()),
                edge_back: Some("#71717a".into()),
                accent: Some("#18181b".into()),
                accent_tint: Some("#f4f4f5".into()),
                link: Some("#3f3f46".into()),
                pill_bg: Some("#ffffff".into()),
                pill_border: Some("#a1a1aa".into()),
                pill_text: Some("#18181b".into()),
                ..Default::default()
            }),
            dark: Some(ThemeTokens {
                paper: Some("#111113".into()),
                paper_border: Some("#27272a".into()),
                grid: Some("#1d1d20".into()),
                card: Some("#18181b".into()),
                ink: Some("#f4f4f5".into()),
                muted: Some("#a1a1aa".into()),
                soft: Some("#71717a".into()),
                edge: Some("#d4d4d8".into()),
                edge_back: Some("#71717a".into()),
                accent: Some("#f4f4f5".into()),
                accent_tint: Some("#27272a".into()),
                link: Some("#e4e4e7".into()),
                pill_bg: Some("#18181b".into()),
                pill_border: Some("#3f3f46".into()),
                pill_text: Some("#f4f4f5".into()),
                ..Default::default()
            }),
        }),
        "nord-frost" => Some(ThemeProfile {
            name: "nord-frost".into(),
            light: Some(ThemeTokens {
                paper: Some("#eceff4".into()),
                paper_border: Some("#cbd5e1".into()),
                grid: Some("#dce3ed".into()),
                card: Some("#f8fafc".into()),
                ink: Some("#2e3440".into()),
                muted: Some("#4c566a".into()),
                soft: Some("#677691".into()),
                edge: Some("#434c5e".into()),
                edge_back: Some("#7b88a1".into()),
                accent: Some("#bf616a".into()),
                accent_tint: Some("#f9ebec".into()),
                link: Some("#5e81ac".into()),
                pill_bg: Some("#ffffff".into()),
                pill_border: Some("#c5d0df".into()),
                pill_text: Some("#2e3440".into()),
                ..Default::default()
            }),
            dark: Some(ThemeTokens {
                paper: Some("#242933".into()),
                paper_border: Some("#3b4252".into()),
                grid: Some("#2e3440".into()),
                card: Some("#2e3440".into()),
                ink: Some("#eceff4".into()),
                muted: Some("#d8dee9".into()),
                soft: Some("#9aa5b8".into()),
                edge: Some("#88c0d0".into()),
                edge_back: Some("#5e81ac".into()),
                accent: Some("#ebcb8b".into()),
                accent_tint: Some("#3c3526".into()),
                link: Some("#81a1c1".into()),
                pill_bg: Some("#2e3440".into()),
                pill_border: Some("#4c566a".into()),
                pill_text: Some("#eceff4".into()),
                ..Default::default()
            }),
        }),
        "forest-sage" => Some(ThemeProfile {
            name: "forest-sage".into(),
            light: Some(ThemeTokens {
                paper: Some("#f5f7f2".into()),
                paper_border: Some("#d2dbc8".into()),
                grid: Some("#e3eadc".into()),
                card: Some("#fcfdf9".into()),
                ink: Some("#1c2b21".into()),
                muted: Some("#4b6151".into()),
                soft: Some("#687f6e".into()),
                edge: Some("#2f523a".into()),
                edge_back: Some("#6d8b74".into()),
                accent: Some("#b45309".into()),
                accent_tint: Some("#fef3c7".into()),
                link: Some("#166534".into()),
                pill_bg: Some("#ffffff".into()),
                pill_border: Some("#c3d1b7".into()),
                pill_text: Some("#1c2b21".into()),
                ..Default::default()
            }),
            dark: Some(ThemeTokens {
                paper: Some("#0f1912".into()),
                paper_border: Some("#243829".into()),
                grid: Some("#18281c".into()),
                card: Some("#152219".into()),
                ink: Some("#e6efe8".into()),
                muted: Some("#a5bea9".into()),
                soft: Some("#7a9980".into()),
                edge: Some("#6eb583".into()),
                edge_back: Some("#447353".into()),
                accent: Some("#f59e0b".into()),
                accent_tint: Some("#332509".into()),
                link: Some("#4ade80".into()),
                pill_bg: Some("#152219".into()),
                pill_border: Some("#2d4a34".into()),
                pill_text: Some("#e6efe8".into()),
                ..Default::default()
            }),
        }),
        "midnight-neon" => Some(ThemeProfile {
            name: "midnight-neon".into(),
            light: Some(ThemeTokens {
                paper: Some("#faf9ff".into()),
                paper_border: Some("#ddd6fe".into()),
                grid: Some("#ede9fe".into()),
                card: Some("#ffffff".into()),
                ink: Some("#1e1b4b".into()),
                muted: Some("#4c1d95".into()),
                soft: Some("#6d28d9".into()),
                edge: Some("#4338ca".into()),
                edge_back: Some("#818cf8".into()),
                accent: Some("#e11d48".into()),
                accent_tint: Some("#ffe4e6".into()),
                link: Some("#0284c7".into()),
                pill_bg: Some("#ffffff".into()),
                pill_border: Some("#c4b5fd".into()),
                pill_text: Some("#1e1b4b".into()),
                ..Default::default()
            }),
            dark: Some(ThemeTokens {
                paper: Some("#09090f".into()),
                paper_border: Some("#272740".into()),
                grid: Some("#151526".into()),
                card: Some("#111120".into()),
                ink: Some("#f1f5f9".into()),
                muted: Some("#a5b4fc".into()),
                soft: Some("#818cf8".into()),
                edge: Some("#38bdf8".into()),
                edge_back: Some("#6366f1".into()),
                accent: Some("#fb7185".into()),
                accent_tint: Some("#3b1121".into()),
                link: Some("#22d3ee".into()),
                pill_bg: Some("#111120".into()),
                pill_border: Some("#312e81".into()),
                pill_text: Some("#f1f5f9".into()),
                ..Default::default()
            }),
        }),
        _ => None,
    }
}

pub fn builtin_presets() -> Vec<DiagramPreset> {
    vec![
        DiagramPreset {
            name: "c4".into(),
            description: "Classic C4 architecture palette in space-saving compact light layout".into(),
            best_for: "Wide C4 container diagrams with nested L1/L2/L3 boundaries".into(),
            profile: "c4-classic".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Compact,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "c4-dark".into(),
            description: "Classic C4 architecture palette in dark compact layout".into(),
            best_for: "Dark-mode nested C4 architecture reviews and wide screens".into(),
            profile: "c4-classic".into(),
            theme: ThemeMode::Dark,
            density: LayoutDensity::Compact,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "compact".into(),
            description: "Default crisp palette with compact spacing for large complex graphs".into(),
            best_for: "Tight medium graphs when preserving classic left-to-right flow".into(),
            profile: "default".into(),
            theme: ThemeMode::Auto,
            density: LayoutDensity::Compact,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "report".into(),
            description: "Editorial warm light palette with balanced spacing for HTML/PDF reports".into(),
            best_for: "Long-form HTML reports and readable written engineering postmortems".into(),
            profile: "editorial-warm".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Balanced,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "slides".into(),
            description: "Nord Frost dark compact look sized cleanly for presentation slides".into(),
            best_for: "Keynotes, technical decks, and high-contrast projection on dark backgrounds".into(),
            profile: "nord-frost".into(),
            theme: ThemeMode::Dark,
            density: LayoutDensity::Compact,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "print".into(),
            description: "High-contrast monochrome print palette on pure white with compact layout".into(),
            best_for: "Black-and-white printouts, PDF exports, and ink-only academic papers".into(),
            profile: "paper-mono".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Compact,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "formal".into(),
            description: "Blueprint dark precision look for TLA+ specs and Lean 4 proof trees".into(),
            best_for: "TLA+ state graphs and Lean 4 formal theorem proof trees".into(),
            profile: "blueprint".into(),
            theme: ThemeMode::Dark,
            density: LayoutDensity::Balanced,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "executive".into(),
            description: "Forest sage botanical light palette for strategy and architecture docs".into(),
            best_for: "Product roadmaps, timelines, and calm strategy review decks".into(),
            profile: "forest-sage".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Balanced,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "neon".into(),
            description: "Midnight Neon high-contrast dark compact style for developer demos".into(),
            best_for: "Developer blog demos and vivid dark terminal/product showcases".into(),
            profile: "midnight-neon".into(),
            theme: ThemeMode::Dark,
            density: LayoutDensity::Compact,
            layout: None,
            edge_style: None,
            motion: None,
        },
        DiagramPreset {
            name: "spec-bands".into(),
            description: "Horizontal stacked stage bands with sharp 90-degree corridor elbows for wide systems".into(),
            best_for: "Narrow docs, READMEs, and vertical-scroll specs of wide multi-rank graphs".into(),
            profile: "default".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Compact,
            layout: Some(LayoutMode::Bands),
            edge_style: Some(EdgeStyle::Sharp),
            motion: None,
        },
        DiagramPreset {
            name: "spec-columns".into(),
            description: "Vertical side-by-side stage columns with sharp 90-degree inter-column corridor elbows".into(),
            best_for: "Widescreen phase-by-phase comparisons and crisp multi-column architecture views".into(),
            profile: "default".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Compact,
            layout: Some(LayoutMode::Columns),
            edge_style: Some(EdgeStyle::Sharp),
            motion: None,
        },
        DiagramPreset {
            name: "circuit".into(),
            description: "Blueprint dark PCB-trace style with sharp 90-degree elbows and horizontal stage bands".into(),
            best_for: "Dark PCB/schematic architecture specs that still fit single-screen width".into(),
            profile: "blueprint".into(),
            theme: ThemeMode::Dark,
            density: LayoutDensity::Compact,
            layout: Some(LayoutMode::Bands),
            edge_style: Some(EdgeStyle::Sharp),
            motion: None,
        },
        DiagramPreset {
            name: "live".into(),
            description: "Interactive SVG-only preset with node/edge hover path highlighting and gentle directional dash flow".into(),
            best_for: "Standalone interactive SVGs, architecture walkthroughs, and embeds (SVG output only)".into(),
            profile: "default".into(),
            theme: ThemeMode::Auto,
            density: LayoutDensity::Compact,
            layout: Some(LayoutMode::Flow),
            edge_style: Some(EdgeStyle::Rounded),
            motion: Some(MotionMode::Flow),
        },
        DiagramPreset {
            name: "pattern".into(),
            description: "Concept Atlas left-accent cards with calm curved arcs, 2D organic clusters, and clean horizontal strata".into(),
            best_for: "Christopher Alexander pattern graphs, stratified concept maps, and mindmap graphs".into(),
            profile: "default".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Compact,
            layout: Some(LayoutMode::Atlas),
            edge_style: Some(EdgeStyle::Curved),
            motion: None,
        },
        DiagramPreset {
            name: "pattern-ink".into(),
            description: "Frameless organic ink book-plate style with direct charcoal curves and clean dashed horizontal strata".into(),
            best_for: "Christopher Alexander pattern plates, minimal ink concept maps, and print-ready diagrams".into(),
            profile: "default".into(),
            theme: ThemeMode::Light,
            density: LayoutDensity::Compact,
            layout: Some(LayoutMode::Organic),
            edge_style: Some(EdgeStyle::Curved),
            motion: None,
        },
    ]
}

pub fn builtin_preset(name: &str) -> Option<DiagramPreset> {
    builtin_presets().into_iter().find(|p| p.name == name)
}

pub fn builtin_presets_map() -> BTreeMap<String, DiagramPreset> {
    builtin_presets()
        .into_iter()
        .map(|p| (p.name.clone(), p))
        .collect()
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
            let names: Vec<String> = builtin_presets().into_iter().map(|p| p.name).collect();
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
        match p.layout {
            Some(LayoutMode::Flow) => (LayoutOption::Flow, true),
            Some(LayoutMode::Bands) => (LayoutOption::Bands, true),
            Some(LayoutMode::Columns) => (LayoutOption::Columns, true),
            Some(LayoutMode::Atlas) => (LayoutOption::Atlas, true),
            Some(LayoutMode::Organic) => (LayoutOption::Organic, true),
            None => (LayoutOption::Flow, false),
        }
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
        p.edge_style.unwrap_or(EdgeStyle::Rounded)
    } else {
        EdgeStyle::Rounded
    };

    let motion = if let Some(ref m) = opts.motion {
        resolve_motion_mode(Some(m))?
    } else if let Some(ref p) = preset {
        p.motion.unwrap_or(MotionMode::Off)
    } else {
        MotionMode::Off
    };

    let target = resolve_presentation_target(opts.target.as_deref())?;
    let profile_spec = opts
        .profile
        .or_else(|| preset.as_ref().map(|p| ProfileSpec::Name(p.profile.clone())));
    let profile = resolve_theme_profile(profile_spec.as_ref())?;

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
        preset_name: preset.map(|p| p.name),
    })
}

fn svg_vars_block(t: Option<&ThemeTokens>) -> Vec<String> {
    let Some(t) = t else {
        return Vec::new();
    };
    let mut decls = Vec::new();
    if let Some(ref v) = t.paper {
        decls.push(format!("--sc-paper: {v};"));
        decls.push(format!("--sc-pill-zone-bg: {v};"));
    }
    if let Some(ref v) = t.paper_border {
        decls.push(format!("--sc-paper-border: {v};"));
    }
    if let Some(ref v) = t.grid {
        decls.push(format!("--sc-grid: {v};"));
    }
    if let Some(ref v) = t.ink {
        decls.push(format!("--sc-ink: {v};"));
        decls.push(format!("--sc-start: {v};"));
    }
    if let Some(ref v) = t.muted {
        decls.push(format!("--sc-muted: {v};"));
    }
    if let Some(ref v) = t.soft {
        decls.push(format!("--sc-soft: {v};"));
    }
    if let Some(ref v) = t.edge {
        decls.push(format!("--sc-edge: {v};"));
        decls.push(format!("--sc-arrow: {v};"));
    }
    if let Some(ref v) = t.edge_back {
        decls.push(format!("--sc-edge-back: {v};"));
    }
    if let Some(ref v) = t.accent {
        decls.push(format!("--sc-tone-focal-stroke: {v};"));
        decls.push(format!("--sc-tone-focal-accent: {v};"));
        decls.push(format!("--sc-tone-focal-text: {v};"));
    }
    if let Some(ref v) = t.accent_tint {
        decls.push(format!("--sc-tone-focal-fill: {v};"));
    }
    if let Some(ref v) = t.link {
        decls.push(format!("--sc-tone-link-stroke: {v};"));
        decls.push(format!("--sc-tone-link-accent: {v};"));
        decls.push(format!("--sc-tone-link-text: {v};"));
    }
    if let Some(ref v) = t.pill_bg {
        decls.push(format!("--sc-pill-bg: {v};"));
    }
    if let Some(ref v) = t.pill_border {
        decls.push(format!("--sc-pill-border: {v};"));
    }
    if let Some(ref v) = t.pill_text {
        decls.push(format!("--sc-pill-text: {v};"));
    }
    decls
}

fn mono_svg_overrides(dark: bool) -> Vec<String> {
    let phases = ["tan", "blue", "teal", "purple", "yellow", "orange", "pink"];
    let ink = if dark { "#f4f4f5" } else { "#18181b" };
    let mid = if dark { "#d4d4d8" } else { "#3f3f46" };
    let soft = if dark { "#a1a1aa" } else { "#52525b" };
    let fill = if dark { "#18181b" } else { "#ffffff" };
    let pill = if dark { "#27272a" } else { "#f4f4f5" };
    let tag = if dark {
        "rgba(244,244,245,0.38)"
    } else {
        "rgba(24,24,27,0.34)"
    };
    let mut decls = vec![
        format!("--sc-bus-0: {ink};"),
        format!("--sc-bus-1: {mid};"),
        format!("--sc-bus-2: {soft};"),
        format!("--sc-bus-3: {ink};"),
        format!("--sc-bus-4: {mid};"),
        format!("--sc-bus-5: {soft};"),
        format!("--sc-tone-warn-fill: {pill};"),
        format!("--sc-tone-warn-stroke: {ink};"),
        format!("--sc-tone-warn-text: {ink};"),
        format!("--sc-tone-warn-pill: {pill};"),
        format!("--sc-tone-warn-tag: {tag};"),
        format!("--sc-tone-closed-fill: {fill};"),
        format!("--sc-tone-closed-stroke: {mid};"),
        format!("--sc-tone-closed-text: {mid};"),
        format!("--sc-tone-closed-pill: {pill};"),
        format!("--sc-tone-closed-tag: {tag};"),
        format!("--sc-badge-fill: {pill};"),
        format!("--sc-badge-stroke: {mid};"),
        format!("--sc-badge-text: {ink};"),
    ];
    for (i, p) in phases.iter().enumerate() {
        let stroke = if i % 2 == 0 { ink } else { mid };
        let p_fill = if i % 2 == 0 {
            fill
        } else if dark {
            "#202024"
        } else {
            "#fafafa"
        };
        decls.push(format!("--sc-phase-{p}-fill: {p_fill};"));
        decls.push(format!("--sc-phase-{p}-stroke: {stroke};"));
        decls.push(format!("--sc-phase-{p}-sub: {soft};"));
        decls.push(format!("--sc-phase-{p}-pill: {pill};"));
        decls.push(format!("--sc-phase-{p}-tag: {tag};"));
    }
    decls
}

pub fn theme_profile_svg_css(root_id: &str, profile: Option<&ThemeProfile>) -> String {
    let Some(profile) = profile else {
        return String::new();
    };
    if profile.light.is_none() && profile.dark.is_none() {
        return String::new();
    }
    let mut lines = Vec::new();
    let is_mono = profile.name == "paper-mono";
    let mut light_decls = svg_vars_block(profile.light.as_ref());
    if is_mono {
        light_decls.extend(mono_svg_overrides(false));
    }
    if !light_decls.is_empty() {
        let joined = light_decls.join(" ");
        lines.push(format!("#{root_id} {{ {joined} }}"));
        lines.push(format!("#{root_id}[data-theme=\"light\"] {{ {joined} }}"));
    }
    let mut dark_decls = svg_vars_block(profile.dark.as_ref());
    if is_mono {
        dark_decls.extend(mono_svg_overrides(true));
    }
    if !dark_decls.is_empty() {
        let joined = dark_decls.join(" ");
        lines.push(format!(
            "@media (prefers-color-scheme: dark) {{ #{root_id}:not([data-theme=\"light\"]) {{ {joined} }} }}"
        ));
        lines.push(format!("#{root_id}[data-theme=\"dark\"] {{ {joined} }}"));
    }
    lines.join("\n")
}

fn html_vars_block(t: Option<&ThemeTokens>) -> Vec<String> {
    let Some(t) = t else {
        return Vec::new();
    };
    let mut decls = Vec::new();
    if let Some(ref v) = t.paper {
        decls.push(format!("--color-paper: {v};"));
    }
    if let Some(ref v) = t.paper_border {
        decls.push(format!("--color-rule: {v};"));
    }
    if let Some(ref v) = t.grid {
        decls.push(format!("--color-paper-2: {v};"));
    }
    if let Some(ref v) = t.card {
        decls.push(format!("--color-card: {v};"));
    }
    if let Some(ref v) = t.ink {
        decls.push(format!("--color-ink: {v};"));
    }
    if let Some(ref v) = t.muted {
        decls.push(format!("--color-muted: {v};"));
    }
    if let Some(ref v) = t.soft {
        decls.push(format!("--color-soft: {v};"));
    }
    if let Some(ref v) = t.accent {
        decls.push(format!("--color-accent: {v};"));
    }
    if let Some(ref v) = t.accent_tint {
        decls.push(format!("--color-accent-tint: {v};"));
    }
    if let Some(ref v) = t.link {
        decls.push(format!("--color-link: {v};"));
    }
    if let Some(ref v) = t.font_sans {
        decls.push(format!("--font-sans: {v};"));
    }
    if let Some(ref v) = t.font_mono {
        decls.push(format!("--font-mono: {v};"));
    }
    decls
}

pub fn theme_profile_html_css(profile: Option<&ThemeProfile>) -> String {
    let Some(profile) = profile else {
        return String::new();
    };
    if profile.light.is_none() && profile.dark.is_none() {
        return String::new();
    }
    let mut lines = Vec::new();
    let light_decls = html_vars_block(profile.light.as_ref());
    if !light_decls.is_empty() {
        lines.push(format!(
            ":root, :root[data-theme=\"light\"] {{ {} }}",
            light_decls.join(" ")
        ));
    }
    let dark_decls = html_vars_block(profile.dark.as_ref());
    if !dark_decls.is_empty() {
        let joined = dark_decls.join(" ");
        lines.push(format!(
            "@media (prefers-color-scheme: dark) {{ :root:not([data-theme=\"light\"]) {{ {joined} }} }}"
        ));
        lines.push(format!(":root[data-theme=\"dark\"] {{ {joined} }}"));
    }
    lines.join("\n    ")
}
