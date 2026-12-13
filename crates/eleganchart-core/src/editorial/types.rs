use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[serde(rename = "LR")]
    #[default]
    LR,
    #[serde(rename = "TD")]
    TD,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EditorialTone {
    #[default]
    Default,
    Muted,
    Focal,
    Warn,
    Link,
    Closed,
}

impl EditorialTone {
    pub fn as_str(self) -> &'static str {
        match self {
            EditorialTone::Default => "default",
            EditorialTone::Muted => "muted",
            EditorialTone::Focal => "focal",
            EditorialTone::Warn => "warn",
            EditorialTone::Link => "link",
            EditorialTone::Closed => "closed",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "muted" => Some(Self::Muted),
            "focal" => Some(Self::Focal),
            "warn" => Some(Self::Warn),
            "link" => Some(Self::Link),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }

    pub fn parse_alias(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" => Some(Self::Default),
            "muted" => Some(Self::Muted),
            "focal" | "critical" | "danger" => Some(Self::Focal),
            "warn" | "warning" => Some(Self::Warn),
            "link" | "info" => Some(Self::Link),
            "closed" | "success" | "ok" => Some(Self::Closed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditorialPhaseColor {
    Blue,
    Teal,
    Tan,
    Purple,
    Yellow,
    Orange,
    Pink,
}

impl EditorialPhaseColor {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Teal => "teal",
            Self::Tan => "tan",
            Self::Purple => "purple",
            Self::Yellow => "yellow",
            Self::Orange => "orange",
            Self::Pink => "pink",
        }
    }

    pub fn title_str(self) -> &'static str {
        match self {
            Self::Blue => "Blue",
            Self::Teal => "Teal",
            Self::Tan => "Tan",
            Self::Purple => "Purple",
            Self::Yellow => "Yellow",
            Self::Orange => "Orange",
            Self::Pink => "Pink",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "blue" => Some(Self::Blue),
            "teal" => Some(Self::Teal),
            "tan" => Some(Self::Tan),
            "purple" => Some(Self::Purple),
            "yellow" => Some(Self::Yellow),
            "orange" => Some(Self::Orange),
            "pink" => Some(Self::Pink),
            _ => None,
        }
    }

    pub fn parse_alias(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "blue" => Some(Self::Blue),
            "teal" | "cyan" => Some(Self::Teal),
            "tan" | "brown" => Some(Self::Tan),
            "purple" | "violet" => Some(Self::Purple),
            "yellow" | "gold" => Some(Self::Yellow),
            "orange" => Some(Self::Orange),
            "pink" | "magenta" => Some(Self::Pink),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EditorialNodeShape {
    #[default]
    Box,
    Person,
    Database,
    Queue,
    Diamond,
    Hexagon,
    Subroutine,
    Circle,
    External,
    Plain,
}

impl EditorialNodeShape {
    pub fn as_str(self) -> &'static str {
        match self {
            EditorialNodeShape::Box => "box",
            EditorialNodeShape::Person => "person",
            EditorialNodeShape::Database => "database",
            EditorialNodeShape::Queue => "queue",
            EditorialNodeShape::Diamond => "diamond",
            EditorialNodeShape::Hexagon => "hexagon",
            EditorialNodeShape::Subroutine => "subroutine",
            EditorialNodeShape::Circle => "circle",
            EditorialNodeShape::External => "external",
            EditorialNodeShape::Plain => "plain",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EditorialNode {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sublabel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sublabel_lines: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badges: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<EditorialNodeShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dotted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank_hint: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EditorialEdge {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badges: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dotted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thick: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bidirectional: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cross_link: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum EditorialDiagramKind {
    #[default]
    Graph,
    #[serde(rename = "patternmap")]
    PatternMap,
    Mindmap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LegendKind {
    #[default]
    Swatch,
    Start,
    End,
    Edge,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialLegendItem {
    pub label: String,
    pub tone: EditorialTone,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<LegendKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dotted: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thick: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialSection {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub direction: Direction,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagram_kind: Option<EditorialDiagramKind>,
    pub nodes: Vec<EditorialNode>,
    pub edges: Vec<EditorialEdge>,
    #[serde(default)]
    pub legend: Vec<EditorialLegendItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialMetric {
    pub label: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focal: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialCard {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialLedgerEntry {
    pub index: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statement: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub given: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uses: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tactics: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorialPage {
    pub title: String,
    pub eyebrow: String,
    pub subtitle: String,
    pub metrics: Vec<EditorialMetric>,
    pub sections: Vec<EditorialSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards_heading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards_meta: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards: Option<Vec<EditorialCard>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger_heading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger_meta: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger: Option<Vec<EditorialLedgerEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_heading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transitions_heading: Option<String>,
    pub footer_left: String,
    pub footer_right: String,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Seg {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Debug, Clone)]
pub struct LayoutNode {
    pub raw: EditorialNode,
    pub title_lines: Vec<String>,
    pub sub_lines: Vec<String>,
    pub rank: usize,
    pub order: usize,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub cx: f64,
    pub cy: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    SelfLoop,
    SameRankAdjacent,
    SameRankNonAdjacent,
    Adjacent,
    Bus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongDir {
    Right,
    Left,
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LEdgeMode {
    ExitCross,
    EnterCross,
}

#[derive(Debug, Clone)]
pub struct ClassEdge {
    pub idx: usize,
    pub edge: EditorialEdge,
    pub u_id: String,
    pub v_id: String,
    pub kind: EdgeKind,
    pub short_label: Option<String>,
    pub label_text: Option<String>,
    pub pill_lines: Option<Vec<String>>,
    pub badge_list: Vec<String>,
    pub pill_w: f64,
    pub pill_h: f64,
    pub bus_side: Option<Side>,
    pub bus_track: Option<usize>,
    pub bus_axis_coord: Option<f64>,
    pub bus_direct_from: bool,
    pub bus_direct_to: bool,
    pub bus_color_idx: Option<usize>,
    pub is_long_edge: bool,
    pub long_dir: Option<LongDir>,
    pub l_edge_mode: Option<LEdgeMode>,
    pub l_cross_side: Option<Side>,
    pub min_r: usize,
    pub max_r: usize,
    pub gutter_idx: Option<usize>,
    pub same_rank_offset: Option<usize>,
    pub pair_order: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct TickLine {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Debug, Clone)]
pub struct LabelBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub tx: f64,
    pub ty: f64,
    pub bg: &'static str,
    pub inside_zone: bool,
    pub tick: Option<TickLine>,
}

#[derive(Debug, Clone)]
pub struct EdgeRoute {
    pub ce: ClassEdge,
    pub pts: Vec<Point>,
    pub path_d: String,
    pub segments: Vec<Seg>,
    pub label_box: Option<LabelBox>,
}

#[derive(Debug, Clone, Copy)]
pub struct PaletteEntry {
    pub fill: &'static str,
    pub stroke: &'static str,
    pub text: &'static str,
    pub accent: &'static str,
    pub sub_text: &'static str,
    pub pill_fill: &'static str,
    pub tag_stroke: &'static str,
    pub css_class: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionTopology {
    pub node_count: usize,
    pub edge_count: usize,
    pub max_rank: usize,
    pub zone_count: usize,
    pub max_zone_depth: usize,
    pub back_edge_count: usize,
}

#[derive(Debug, Clone)]
pub struct ZoneFrame {
    pub title: String,
    pub full_path: String,
    pub depth: usize,
    pub rect: Rect,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlDiagramBlock {
    pub title: String,
    pub meta: String,
    pub svg: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlShellPage {
    pub title: String,
    pub eyebrow: String,
    pub subtitle: String,
    pub metrics: Vec<EditorialMetric>,
    pub blocks: Vec<HtmlDiagramBlock>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards_heading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards_meta: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards: Option<Vec<EditorialCard>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger_heading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger_meta: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ledger: Option<Vec<EditorialLedgerEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_heading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_heading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_headers: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_rows: Option<Vec<Vec<String>>>,
    pub footer_left: String,
    pub footer_right: String,
}
