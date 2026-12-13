use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::editorial::geometry::round4;
use crate::editorial::types::{EditorialPhaseColor, EditorialTone};
use crate::profiles::{paper_mono_stops, ThemeMode, ThemeProfile, ThemeTokens};

const PHASE_ORDER: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Yellow,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Pink,
];

type ToneRow = (&'static str, &'static str, &'static str, &'static str, &'static str);

struct PaletteSpec {
    base: [&'static str; 14],
    bus: [&'static str; 6],
    tones: [ToneRow; 6],
    phases: [(EditorialPhaseColor, ToneRow); 7],
}

const DARK_SPEC: PaletteSpec = PaletteSpec {
    base: [
        "#0f172a", "#334155", "#334155", "#f1f5f9", "#94a3b8", "#94a3b8", "#94a3b8", "#7c8ba1",
        "#1e293b", "#475569", "#e2e8f0", "#162033", "#475569", "#f8fafc",
    ],
    bus: ["#60a5fa", "#2dd4bf", "#a78bfa", "#fb923c", "#f472b6", "#34d399"],
    tones: [
        ("#1e293b", "#64748b", "#f1f5f9", "#94a3b8", "#334155"),
        ("#1e293b", "#64748b", "#f1f5f9", "#94a3b8", "#334155"),
        ("#351419", "#f87171", "#fecaca", "#fecaca", "#450a0a"),
        ("#2d1f0d", "#fbbf24", "#fde68a", "#fde68a", "#451a03"),
        ("#172554", "#60a5fa", "#bfdbfe", "#bfdbfe", "#1e3a8a"),
        ("#0d2b22", "#34d399", "#a7f3d0", "#a7f3d0", "#064e3b"),
    ],
    phases: [
        (EditorialPhaseColor::Tan, ("#27201a", "#d4a373", "#f1f5f9", "#e6ccb2", "#3b2f24")),
        (EditorialPhaseColor::Blue, ("#172542", "#60a5fa", "#f1f5f9", "#93c5fd", "#1e3a5f")),
        (EditorialPhaseColor::Teal, ("#102a27", "#2dd4bf", "#f1f5f9", "#5eead4", "#134e4a")),
        (EditorialPhaseColor::Purple, ("#23193d", "#a78bfa", "#f1f5f9", "#c4b5fd", "#3b2667")),
        (EditorialPhaseColor::Yellow, ("#2b240c", "#facc15", "#f1f5f9", "#fde047", "#423710")),
        (EditorialPhaseColor::Orange, ("#2f1a0d", "#fb923c", "#f1f5f9", "#fdba74", "#4a2610")),
        (EditorialPhaseColor::Pink, ("#301627", "#f472b6", "#f1f5f9", "#f9a8d4", "#4c1d3d")),
    ],
};

const LIGHT_SPEC: PaletteSpec = PaletteSpec {
    base: [
        "#f8fafc", "#e2e8f0", "#cbd5e1", "#0f172a", "#475569", "#64748b", "#64748b", "#94a3b8",
        "#ffffff", "#cbd5e1", "#334155", "#f1f5f9", "#94a3b8", "#0f172a",
    ],
    bus: ["#2563eb", "#0d9488", "#7c3aed", "#c2410c", "#be185d", "#047857"],
    tones: [
        ("#ffffff", "#475569", "#0f172a", "#475569", "#f1f5f9"),
        ("#f8fafc", "#64748b", "#0f172a", "#475569", "#f1f5f9"),
        ("#fef2f2", "#dc2626", "#b91c1c", "#b91c1c", "#fee2e2"),
        ("#fffbeb", "#d97706", "#b45309", "#b45309", "#fef3c7"),
        ("#eff6ff", "#2563eb", "#1d4ed8", "#1d4ed8", "#dbeafe"),
        ("#ecfdf5", "#059669", "#047857", "#047857", "#d1fae5"),
    ],
    phases: [
        (EditorialPhaseColor::Tan, ("#fdfaf5", "#b08968", "#0f172a", "#8b5e3c", "#f5ebe0")),
        (EditorialPhaseColor::Blue, ("#f3f8ff", "#3b82f6", "#0f172a", "#1d4ed8", "#dbeafe")),
        (EditorialPhaseColor::Teal, ("#f0fdf9", "#0f766e", "#0f172a", "#0f766e", "#ccfbf1")),
        (EditorialPhaseColor::Purple, ("#f7f5ff", "#7c3aed", "#0f172a", "#6d28d9", "#ede9fe")),
        (EditorialPhaseColor::Yellow, ("#fefce8", "#ca8a04", "#0f172a", "#854d0e", "#fef9c3")),
        (EditorialPhaseColor::Orange, ("#fff7ed", "#ea580c", "#0f172a", "#c2410c", "#ffedd5")),
        (EditorialPhaseColor::Pink, ("#fdf2f8", "#db2777", "#0f172a", "#be185d", "#fce7f3")),
    ],
};

/// Resolved hex color set for a tone or phase in Excalidraw exports.
#[derive(Debug, Clone)]
pub struct HexTone {
    pub fill: String,
    pub stroke: String,
    pub text: String,
    pub sub_text: String,
    pub pill_fill: String,
}

impl HexTone {
    fn new(fill: &str, stroke: &str, text: &str, sub_text: &str, pill_fill: &str) -> Self {
        Self { fill: fill.into(), stroke: stroke.into(), text: text.into(), sub_text: sub_text.into(), pill_fill: pill_fill.into() }
    }

    fn from_row((f, s, t, st, p): ToneRow) -> Self { Self::new(f, s, t, st, p) }
}

/// Complete resolved hex palette (zero CSS variables) for Excalidraw v2 rendering.
#[derive(Debug, Clone)]
pub struct HexPalette {
    pub paper: String,
    pub paper_border: String,
    pub grid: String,
    pub ink: String,
    pub muted: String,
    pub soft: String,
    pub edge: String,
    pub edge_back: String,
    pub pill_bg: String,
    pub pill_border: String,
    pub pill_text: String,
    pub zone_fill: String,
    pub zone_stroke: String,
    pub start_fill: String,
    pub bus: [String; 6],
    pub tone_default: HexTone,
    pub tone_muted: HexTone,
    pub tone_focal: HexTone,
    pub tone_warn: HexTone,
    pub tone_link: HexTone,
    pub tone_closed: HexTone,
    pub phases: BTreeMap<EditorialPhaseColor, HexTone>,
}

impl HexPalette {
    /// Look up the hex color set for an `EditorialTone`.
    pub fn tone(&self, tone: EditorialTone) -> &HexTone {
        match tone {
            EditorialTone::Default => &self.tone_default,
            EditorialTone::Muted => &self.tone_muted,
            EditorialTone::Focal => &self.tone_focal,
            EditorialTone::Warn => &self.tone_warn,
            EditorialTone::Link => &self.tone_link,
            EditorialTone::Closed => &self.tone_closed,
        }
    }

    /// Look up the hex color set for an `EditorialPhaseColor`.
    pub fn phase(&self, phase: EditorialPhaseColor) -> &HexTone {
        self.phases.get(&phase).unwrap_or(&self.tone_default)
    }

    /// Resolve `(fill, stroke, text)` for an item carrying optional `tone` and `phase_color`.
    pub fn resolve_tone_or_phase(&self, tone: Option<EditorialTone>, phase_color: Option<EditorialPhaseColor>) -> &HexTone {
        match tone {
            Some(EditorialTone::Focal) => &self.tone_focal,
            Some(EditorialTone::Warn) => &self.tone_warn,
            Some(EditorialTone::Link) => &self.tone_link,
            Some(EditorialTone::Closed) => &self.tone_closed,
            _ => phase_color.map(|pc| self.phase(pc)).unwrap_or_else(|| match tone {
                Some(EditorialTone::Muted) => &self.tone_muted,
                _ => &self.tone_default,
            }),
        }
    }
}

fn apply_tokens(pal: &mut HexPalette, t: Option<&ThemeTokens>) {
    let Some(t) = t else { return };
    for (src, dst) in [
        (&t.paper, &mut pal.paper), (&t.paper_border, &mut pal.paper_border),
        (&t.grid, &mut pal.grid), (&t.muted, &mut pal.muted), (&t.soft, &mut pal.soft),
        (&t.edge, &mut pal.edge), (&t.edge_back, &mut pal.edge_back),
        (&t.accent_tint, &mut pal.tone_focal.fill), (&t.pill_bg, &mut pal.pill_bg),
        (&t.pill_border, &mut pal.pill_border), (&t.pill_text, &mut pal.pill_text),
    ] {
        if let Some(v) = src { *dst = v.clone(); }
    }
    if let Some(ref v) = t.ink {
        for d in [&mut pal.ink, &mut pal.start_fill, &mut pal.tone_default.text, &mut pal.tone_muted.text] { *d = v.clone(); }
    }
    if let Some(ref v) = t.accent {
        for d in [&mut pal.tone_focal.stroke, &mut pal.tone_focal.text, &mut pal.tone_focal.sub_text] { *d = v.clone(); }
    }
    if let Some(ref v) = t.link {
        for d in [&mut pal.tone_link.stroke, &mut pal.tone_link.text, &mut pal.tone_link.sub_text] { *d = v.clone(); }
    }
}

/// Resolve a concrete `HexPalette` from a `ThemeMode` and optional `ThemeProfile`.
pub fn resolve_hex_palette(theme: ThemeMode, profile: Option<&ThemeProfile>) -> HexPalette {
    let dark = theme == ThemeMode::Dark;
    let spec = if dark { &DARK_SPEC } else { &LIGHT_SPEC };
    let b = &spec.base;
    let mut pal = HexPalette {
        paper: b[0].into(), paper_border: b[1].into(), grid: b[2].into(), ink: b[3].into(),
        muted: b[4].into(), soft: b[5].into(), edge: b[6].into(), edge_back: b[7].into(),
        pill_bg: b[8].into(), pill_border: b[9].into(), pill_text: b[10].into(),
        zone_fill: b[11].into(), zone_stroke: b[12].into(), start_fill: b[13].into(),
        bus: spec.bus.map(str::to_string),
        tone_default: HexTone::from_row(spec.tones[0]), tone_muted: HexTone::from_row(spec.tones[1]),
        tone_focal: HexTone::from_row(spec.tones[2]), tone_warn: HexTone::from_row(spec.tones[3]),
        tone_link: HexTone::from_row(spec.tones[4]), tone_closed: HexTone::from_row(spec.tones[5]),
        phases: spec.phases.iter().map(|&(pc, row)| (pc, HexTone::from_row(row))).collect(),
    };
    if let Some(p) = profile {
        apply_tokens(&mut pal, if dark { p.dark.as_ref() } else { p.light.as_ref() });
        if p.name == "paper-mono" {
            let (ink, mid, soft, fill, alt, pill) = paper_mono_stops(dark);
            pal.bus = [ink, mid, "#71717a", ink, mid, "#71717a"].map(str::to_string);
            pal.tone_warn = HexTone::new(pill, ink, ink, ink, pill);
            pal.tone_closed = HexTone::new(fill, mid, mid, mid, pill);
            pal.tone_link = HexTone::new(pill, mid, ink, ink, pill);
            for (i, pc) in PHASE_ORDER.iter().enumerate() {
                let (stroke, p_fill) = if i % 2 == 0 { (ink, fill) } else { (mid, alt) };
                pal.phases.insert(*pc, HexTone::new(p_fill, stroke, &pal.ink, soft, pill));
            }
        }
    }
    pal
}

/// Excalidraw v2 roundness descriptor.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawRoundness {
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
}

/// Reference to a bound text or arrow element on a shape.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawBoundRef {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
}

/// Binding of a line or arrow endpoint to a target element.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawBinding {
    pub element_id: String,
    pub focus: f64,
    pub gap: f64,
}

/// Text-specific fields flattened into `ExcalidrawElement`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawTextProps {
    pub text: String,
    pub font_size: f64,
    pub font_family: u8,
    pub text_align: String,
    pub vertical_align: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub baseline: Option<f64>,
    pub container_id: Option<String>,
    pub original_text: String,
    pub auto_resize: bool,
    pub line_height: f64,
}

/// Line/arrow-specific fields flattened into `ExcalidrawElement`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawLinearProps {
    pub points: Vec<[f64; 2]>,
    pub last_committed_point: Option<[f64; 2]>,
    pub start_binding: Option<ExcalidrawBinding>,
    pub end_binding: Option<ExcalidrawBinding>,
    pub start_arrowhead: Option<String>,
    pub end_arrowhead: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elbowed: Option<bool>,
}

/// Type-specific payload flattened onto `ExcalidrawElement`.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ExcalidrawExtra {
    Shape,
    Text(ExcalidrawTextProps),
    Linear(ExcalidrawLinearProps),
}

/// Typed Excalidraw v2 element.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawElement {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub angle: i32,
    pub stroke_color: String,
    pub background_color: String,
    pub fill_style: String,
    pub stroke_width: f64,
    pub stroke_style: String,
    pub roughness: i32,
    pub opacity: u8,
    pub group_ids: Vec<String>,
    pub frame_id: Option<String>,
    pub roundness: Option<ExcalidrawRoundness>,
    pub seed: u64,
    pub version: u32,
    pub version_nonce: u64,
    pub is_deleted: bool,
    pub bound_elements: Option<Vec<ExcalidrawBoundRef>>,
    pub updated: i64,
    pub link: Option<String>,
    pub locked: bool,
    #[serde(flatten)]
    pub extra: ExcalidrawExtra,
}

impl ExcalidrawElement {
    pub fn stroke_width(&mut self, w: f64) -> &mut Self { self.stroke_width = w; self }
    pub fn stroke_style(&mut self, style: &str) -> &mut Self { self.stroke_style = style.into(); self }
    pub fn opacity(&mut self, opacity: u8) -> &mut Self { self.opacity = opacity; self }
    pub fn roundness(&mut self, kind: Option<u8>) -> &mut Self { self.roundness = kind.map(|k| ExcalidrawRoundness { kind: k, value: None }); self }
    pub fn bound(&mut self, refs: Vec<ExcalidrawBoundRef>) -> &mut Self { self.bound_elements = Some(refs); self }
    pub fn bind_text(&mut self, id: impl Into<String>) -> &mut Self {
        self.bound_elements.get_or_insert_with(Vec::new).push(ExcalidrawBoundRef { id: id.into(), kind: "text".into() });
        self
    }
    pub fn groups(&mut self, group_ids: Vec<String>) -> &mut Self { self.group_ids = group_ids; self }
    pub fn elbowed(&mut self, elbowed: bool) -> &mut Self {
        if let ExcalidrawExtra::Linear(ref mut l) = self.extra { l.elbowed = Some(elbowed); }
        self
    }
    pub fn start_binding(&mut self, element_id: Option<String>, gap: f64) -> &mut Self {
        if let ExcalidrawExtra::Linear(ref mut l) = self.extra {
            l.start_binding = element_id.map(|id| ExcalidrawBinding { element_id: id, focus: 0.0, gap });
        }
        self
    }
    pub fn end_binding(&mut self, element_id: Option<String>, gap: f64) -> &mut Self {
        if let ExcalidrawExtra::Linear(ref mut l) = self.extra {
            l.end_binding = element_id.map(|id| ExcalidrawBinding { element_id: id, focus: 0.0, gap });
        }
        self
    }
    pub fn start_arrowhead(&mut self, head: Option<&str>) -> &mut Self {
        if let ExcalidrawExtra::Linear(ref mut l) = self.extra { l.start_arrowhead = head.map(str::to_string); }
        self
    }
    pub fn end_arrowhead(&mut self, head: Option<&str>) -> &mut Self {
        if let ExcalidrawExtra::Linear(ref mut l) = self.extra { l.end_arrowhead = head.map(str::to_string); }
        self
    }
    pub fn baseline(&mut self, baseline: f64) -> &mut Self {
        if let ExcalidrawExtra::Text(ref mut t) = self.extra { t.baseline = Some(baseline); }
        self
    }
}

/// Excalidraw v2 application state.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawAppState {
    pub grid_size: u32,
    pub view_background_color: String,
}

/// Top-level Excalidraw v2 JSON file payload.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcalidrawFile<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub version: u32,
    pub source: &'static str,
    pub elements: &'a [ExcalidrawElement],
    pub app_state: ExcalidrawAppState,
    pub files: BTreeMap<String, serde_json::Value>,
}

fn clean_coord(v: f64) -> f64 { if v.is_finite() { round4(v) } else { 0.0 } }
fn clean_dim(v: f64) -> f64 { if v.is_finite() { round4(v).max(1.0) } else { 1.0 } }

fn points_bounds(points: &[[f64; 2]]) -> (f64, f64) {
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for &[dx, dy] in points {
        min_x = min_x.min(dx);
        max_x = max_x.max(dx);
        min_y = min_y.min(dy);
        max_y = max_y.max(dy);
    }
    ((max_x - min_x).max(1.0), (max_y - min_y).max(1.0))
}

/// Deterministic builder for Excalidraw v2 documents.
pub struct ExcalidrawDoc {
    seed_state: u64,
    background: String,
    elements: Vec<ExcalidrawElement>,
}

impl ExcalidrawDoc {
    /// Create a new document with a deterministic seed and background hex color.
    pub fn new(seed: u64, background: impl Into<String>) -> Self {
        Self { seed_state: seed, background: background.into(), elements: Vec::new() }
    }

    /// Elements inside this Excalidraw document.
    pub fn elements(&self) -> &[ExcalidrawElement] {
        &self.elements
    }

    /// Background color of this Excalidraw document.
    pub fn background(&self) -> &str {
        &self.background
    }

    /// Parse an Excalidraw v2 JSON string leniently into an `ExcalidrawDoc`.
    pub fn from_json(raw: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawFile {
            #[serde(default)]
            elements: Vec<RawEl>,
            #[serde(default)]
            app_state: Option<RawAppState>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawAppState {
            #[serde(default)]
            view_background_color: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawBinding {
            element_id: String,
            #[serde(default)]
            focus: f64,
            #[serde(default)]
            gap: f64,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RawEl {
            id: String,
            #[serde(rename = "type")]
            kind: String,
            #[serde(default)]
            x: f64,
            #[serde(default)]
            y: f64,
            #[serde(default)]
            width: f64,
            #[serde(default)]
            height: f64,
            #[serde(default)]
            angle: Option<f64>,
            #[serde(default)]
            stroke_color: String,
            #[serde(default)]
            background_color: String,
            #[serde(default = "default_raw_stroke_w")]
            stroke_width: f64,
            #[serde(default)]
            stroke_style: String,
            #[serde(default = "default_raw_fill_style")]
            fill_style: String,
            #[serde(default)]
            roughness: Option<f64>,
            #[serde(default = "default_raw_opacity")]
            opacity: f64,
            #[serde(default)]
            roundness: Option<ExcalidrawRoundness>,
            #[serde(default)]
            seed: Option<u64>,
            #[serde(default)]
            group_ids: Vec<String>,
            #[serde(default)]
            frame_id: Option<String>,
            #[serde(default)]
            is_deleted: bool,
            #[serde(default)]
            text: Option<String>,
            #[serde(default)]
            original_text: Option<String>,
            #[serde(default)]
            font_size: Option<f64>,
            #[serde(default)]
            font_family: Option<u8>,
            #[serde(default)]
            text_align: Option<String>,
            #[serde(default)]
            vertical_align: Option<String>,
            #[serde(default)]
            baseline: Option<f64>,
            #[serde(default)]
            auto_resize: Option<bool>,
            #[serde(default)]
            line_height: Option<f64>,
            #[serde(default)]
            container_id: Option<String>,
            #[serde(default)]
            points: Option<Vec<[f64; 2]>>,
            #[serde(default)]
            start_binding: Option<RawBinding>,
            #[serde(default)]
            end_binding: Option<RawBinding>,
            #[serde(default)]
            start_arrowhead: Option<String>,
            #[serde(default)]
            end_arrowhead: Option<String>,
            #[serde(default)]
            elbowed: Option<bool>,
        }
        fn default_raw_stroke_w() -> f64 { 1.5 }
        fn default_raw_fill_style() -> String { "solid".to_string() }
        fn default_raw_opacity() -> f64 { 100.0 }

        let parsed: RawFile =
            serde_json::from_str(raw).map_err(|e| format!("Invalid Excalidraw JSON: {e}"))?;
        let bg = parsed
            .app_state
            .and_then(|s| s.view_background_color)
            .unwrap_or_else(|| "#ffffff".to_string());
        let mut doc = ExcalidrawDoc::new(1, bg);
        doc.elements = parsed
            .elements
            .into_iter()
            .map(|el| {
                let extra = match el.kind.as_str() {
                    "text" => ExcalidrawExtra::Text(ExcalidrawTextProps {
                        text: el.text.unwrap_or_default(),
                        font_size: el.font_size.unwrap_or(0.0),
                        font_family: el.font_family.unwrap_or(2),
                        text_align: el.text_align.unwrap_or_default(),
                        vertical_align: el.vertical_align.unwrap_or_default(),
                        baseline: el.baseline,
                        container_id: el.container_id,
                        original_text: el.original_text.unwrap_or_default(),
                        auto_resize: el.auto_resize.unwrap_or(true),
                        line_height: el.line_height.unwrap_or(1.25),
                    }),
                    "line" | "arrow" => ExcalidrawExtra::Linear(ExcalidrawLinearProps {
                        points: el.points.unwrap_or_default(),
                        last_committed_point: None,
                        start_binding: el.start_binding.map(|b| ExcalidrawBinding {
                            element_id: b.element_id,
                            focus: b.focus,
                            gap: b.gap,
                        }),
                        end_binding: el.end_binding.map(|b| ExcalidrawBinding {
                            element_id: b.element_id,
                            focus: b.focus,
                            gap: b.gap,
                        }),
                        start_arrowhead: el.start_arrowhead,
                        end_arrowhead: el.end_arrowhead,
                        elbowed: el.elbowed,
                    }),
                    _ => ExcalidrawExtra::Shape,
                };
                let r = el.roughness.unwrap_or(0.0);
                let roughness = if !r.is_finite() || r < 0.5 {
                    0
                } else if r < 1.5 {
                    1
                } else if r < 2.75 {
                    2
                } else {
                    3
                };
                let opacity = if el.opacity.is_finite() {
                    el.opacity.clamp(0.0, 100.0).round() as u8
                } else {
                    100
                };
                ExcalidrawElement {
                    id: el.id,
                    kind: el.kind,
                    x: el.x,
                    y: el.y,
                    width: el.width,
                    height: el.height,
                    angle: el.angle.map(|a| a.round() as i32).unwrap_or(0),
                    stroke_color: el.stroke_color,
                    background_color: el.background_color,
                    fill_style: el.fill_style,
                    stroke_width: el.stroke_width,
                    stroke_style: el.stroke_style,
                    roughness,
                    opacity,
                    group_ids: el.group_ids,
                    frame_id: el.frame_id,
                    roundness: el.roundness,
                    seed: el.seed.unwrap_or(0),
                    version: 1,
                    version_nonce: 0,
                    is_deleted: el.is_deleted,
                    bound_elements: None,
                    updated: 1_700_000_000_000,
                    link: None,
                    locked: false,
                    extra,
                }
            })
            .collect();
        Ok(doc)
    }

    fn next_seed(&mut self) -> u64 {
        self.seed_state = self.seed_state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.seed_state >> 32) & 0x7fff_ffff).max(1)
    }

    #[allow(clippy::too_many_arguments)]
    fn base_element(
        &mut self, id: String, kind: &str, x: f64, y: f64, width: f64, height: f64,
        stroke_color: &str, background_color: &str, stroke_width: f64, stroke_style: &str,
        roundness: Option<u8>, bound_elements: Option<Vec<ExcalidrawBoundRef>>, extra: ExcalidrawExtra,
    ) -> &mut ExcalidrawElement {
        let (seed, version_nonce) = (self.next_seed(), self.next_seed());
        self.elements.push(ExcalidrawElement {
            id, kind: kind.into(), x: clean_coord(x), y: clean_coord(y),
            width: clean_dim(width), height: clean_dim(height), angle: 0,
            stroke_color: stroke_color.into(), background_color: background_color.into(),
            fill_style: "solid".into(), stroke_width, stroke_style: stroke_style.into(),
            roughness: 0, opacity: 100, group_ids: Vec::new(), frame_id: None,
            roundness: roundness.map(|k| ExcalidrawRoundness { kind: k, value: None }),
            seed, version: 1, version_nonce, is_deleted: false, bound_elements,
            updated: 1_700_000_000_000, link: None, locked: false, extra,
        });
        self.elements.last_mut().unwrap()
    }

    #[allow(clippy::too_many_arguments)]
    fn shape(&mut self, id: impl Into<String>, kind: &str, x: f64, y: f64, w: f64, h: f64, stroke: &str, bg: &str, stroke_w: f64, round: u8) -> &mut ExcalidrawElement {
        self.base_element(id.into(), kind, x, y, w, h, stroke, bg, stroke_w, "solid", Some(round), Some(Vec::new()), ExcalidrawExtra::Shape)
    }

    #[allow(clippy::too_many_arguments)]
    fn linear(&mut self, id: impl Into<String>, kind: &str, x: f64, y: f64, points: Vec<[f64; 2]>, stroke: &str, stroke_width: f64, stroke_style: &str, roundness: Option<u8>, end_arrowhead: Option<&str>, elbowed: Option<bool>) -> &mut ExcalidrawElement {
        let pts: Vec<[f64; 2]> = points.into_iter().map(|[dx, dy]| [clean_coord(dx), clean_coord(dy)]).collect();
        let (w, h) = points_bounds(&pts);
        self.base_element(
            id.into(), kind, x, y, w, h, stroke, "transparent", stroke_width, stroke_style,
            roundness, Some(Vec::new()),
            ExcalidrawExtra::Linear(ExcalidrawLinearProps {
                points: pts, last_committed_point: None, start_binding: None, end_binding: None,
                start_arrowhead: None, end_arrowhead: end_arrowhead.map(str::to_string), elbowed,
            }),
        )
    }

    /// Add a rectangle element.
    #[allow(clippy::too_many_arguments)]
    pub fn rect(&mut self, id: impl Into<String>, x: f64, y: f64, w: f64, h: f64, stroke: &str, bg: &str) -> &mut ExcalidrawElement {
        self.shape(id, "rectangle", x, y, w, h, stroke, bg, 1.4, 3)
    }

    /// Add a diamond element.
    #[allow(clippy::too_many_arguments)]
    pub fn diamond(&mut self, id: impl Into<String>, x: f64, y: f64, w: f64, h: f64, stroke: &str, bg: &str) -> &mut ExcalidrawElement {
        self.shape(id, "diamond", x, y, w, h, stroke, bg, 1.6, 2)
    }

    /// Add an ellipse element.
    #[allow(clippy::too_many_arguments)]
    pub fn ellipse(&mut self, id: impl Into<String>, x: f64, y: f64, w: f64, h: f64, stroke: &str, bg: &str) -> &mut ExcalidrawElement {
        self.shape(id, "ellipse", x, y, w, h, stroke, bg, 1.5, 2)
    }

    /// Add a text element, optionally bound inside `container_id`.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self, id: impl Into<String>, x: f64, y: f64, w: f64, h: f64, text: impl Into<String>,
        font_size: f64, font_family: u8, text_align: &str, vertical_align: &str, color: &str, container_id: Option<&str>,
    ) -> &mut ExcalidrawElement {
        let text_str = text.into();
        self.base_element(
            id.into(), "text", x, y, w, h, color, "transparent", 1.0, "solid", None, None,
            ExcalidrawExtra::Text(ExcalidrawTextProps {
                original_text: text_str.clone(), text: text_str, font_size, font_family,
                text_align: text_align.into(), vertical_align: vertical_align.into(), baseline: None,
                container_id: container_id.map(str::to_string), auto_resize: true, line_height: 1.25,
            }),
        )
    }

    /// Add a two-point straight line element.
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, id: impl Into<String>, x1: f64, y1: f64, x2: f64, y2: f64, stroke: &str, stroke_width: f64, stroke_style: &str) -> &mut ExcalidrawElement {
        self.polyline(id, x1, y1, vec![[0.0, 0.0], [clean_coord(x2 - x1), clean_coord(y2 - y1)]], stroke, stroke_width, stroke_style)
    }

    /// Add a multi-point line element with relative points from `(x, y)`.
    #[allow(clippy::too_many_arguments)]
    pub fn polyline(&mut self, id: impl Into<String>, x: f64, y: f64, points: Vec<[f64; 2]>, stroke: &str, stroke_width: f64, stroke_style: &str) -> &mut ExcalidrawElement {
        self.linear(id, "line", x, y, points, stroke, stroke_width, stroke_style, None, None, None)
    }

    /// Add an arrow element with relative points from `(x, y)`.
    #[allow(clippy::too_many_arguments)]
    pub fn arrow(&mut self, id: impl Into<String>, x: f64, y: f64, points: Vec<[f64; 2]>, stroke: &str, stroke_width: f64, stroke_style: &str) -> &mut ExcalidrawElement {
        self.linear(id, "arrow", x, y, points, stroke, stroke_width, stroke_style, Some(2), Some("arrow"), Some(true))
    }

    /// Serialize this document as pretty-printed Excalidraw v2 JSON.
    pub fn to_json(&self) -> Result<String, String> {
        let file = ExcalidrawFile {
            kind: "excalidraw", version: 2, source: "eleganchart", elements: &self.elements,
            app_state: ExcalidrawAppState { grid_size: 20, view_background_color: self.background.clone() },
            files: BTreeMap::new(),
        };
        serde_json::to_string_pretty(&file).map_err(|e| format!("Excalidraw serialization error: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::builtin_profile;

    #[test]
    fn hex_palette_resolves_light_dark_and_paper_mono() {
        let light = resolve_hex_palette(ThemeMode::Light, None);
        assert_eq!(light.paper, "#f8fafc");
        assert!(!light.paper.contains("var("));

        let dark = resolve_hex_palette(ThemeMode::Dark, None);
        assert_eq!(dark.paper, "#0f172a");

        let mono_prof = builtin_profile("paper-mono").unwrap();
        let mono = resolve_hex_palette(ThemeMode::Light, Some(&mono_prof));
        assert_eq!(mono.phase(EditorialPhaseColor::Blue).fill, "#fafafa");
        assert_eq!(mono.tone(EditorialTone::Warn).stroke, "#18181b");
    }

    #[test]
    fn excalidraw_doc_produces_valid_v2_json() {
        let mut doc = ExcalidrawDoc::new(0x5343_454e_4532_4431, "#f8fafc");
        doc.rect("r1", 16.0, 20.0, 120.0, 48.0, "#3b82f6", "#f3f8ff").stroke_width(1.5).groups(vec!["g1".into()]);
        doc.text("t1", 24.0, 36.0, 104.0, 16.0, "Node", 12.0, 2, "center", "middle", "#0f172a", Some("r1")).groups(vec!["g1".into()]);
        doc.arrow("a1", 136.0, 44.0, vec![[0.0, 0.0], [64.0, 0.0]], "#64748b", 1.5, "solid").groups(vec!["g1".into()]);
        let raw = doc.to_json().unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!((v["type"].as_str(), v["version"].as_u64(), v["source"].as_str()), (Some("excalidraw"), Some(2), Some("eleganchart")));
        assert_eq!(v["appState"]["viewBackgroundColor"], "#f8fafc");
        let elems = v["elements"].as_array().unwrap();
        assert_eq!((elems.len(), elems[0]["groupIds"][0].as_str(), elems[1]["containerId"].as_str(), elems[2]["endArrowhead"].as_str()),
            (3, Some("g1"), Some("r1"), Some("arrow")));
    }
}
