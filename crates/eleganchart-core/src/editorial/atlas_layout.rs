use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::profiles::{EdgeStyle, MotionMode, ThemeMode};

use super::banded_layout::SectionLayoutOptions;
use super::emit_svg::{BuiltSvg, BusAxis, FinalizedSection};
use super::geometry::{ceil4, esc_xml, fmt_num, text_width, wrap_text, FONT_MONO, FONT_SANS};
use super::theme::svg_motion_css;
use super::types::{
    ClassEdge, Direction, EdgeKind, EdgeRoute, EditorialDiagramKind, EditorialEdge, EditorialNode,
    EditorialNodeShape, EditorialPhaseColor, EditorialSection, LabelBox, LayoutNode, Point, Rect,
    Seg,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtlasStyle {
    Atlas,
    OrganicInk,
}

#[derive(Clone, Copy)]
struct ClusterTone {
    fill: &'static str,
    stroke: &'static str,
    bar: &'static str,
    ink: &'static str,
    sub: &'static str,
}

const LIGHT_CLUSTERS: [ClusterTone; 6] = [
    // Slate-Teal (Core)
    ClusterTone {
        fill: "#eaf2f5",
        stroke: "#4b7a8a",
        bar: "#1f5164",
        ink: "#1c2b33",
        sub: "#4a606b",
    },
    // Terracotta
    ClusterTone {
        fill: "#faede7",
        stroke: "#c06c50",
        bar: "#9c4328",
        ink: "#2b1d18",
        sub: "#6e4e44",
    },
    // Muted Plum
    ClusterTone {
        fill: "#f2ebf8",
        stroke: "#8b6bb0",
        bar: "#62408a",
        ink: "#241c2e",
        sub: "#5e506e",
    },
    // Ochre Amber
    ClusterTone {
        fill: "#faf0dc",
        stroke: "#c28a38",
        bar: "#9a6518",
        ink: "#2c2214",
        sub: "#6b5a42",
    },
    // Sage Forest
    ClusterTone {
        fill: "#e6f3ec",
        stroke: "#3b8768",
        bar: "#1d6347",
        ink: "#162921",
        sub: "#426354",
    },
    // Clean Steel-Blue
    ClusterTone {
        fill: "#eaf1fa",
        stroke: "#4775a8",
        bar: "#255182",
        ink: "#162333",
        sub: "#475c75",
    },
];

const DARK_CLUSTERS: [ClusterTone; 6] = [
    ClusterTone {
        fill: "#13232c",
        stroke: "#4e92a8",
        bar: "#6ec1db",
        ink: "#e6edf3",
        sub: "#9fb5c2",
    },
    ClusterTone {
        fill: "#2b1915",
        stroke: "#d17a5e",
        bar: "#f0997b",
        ink: "#f3e8e4",
        sub: "#c9a79d",
    },
    ClusterTone {
        fill: "#20172b",
        stroke: "#a384cc",
        bar: "#c4a8eb",
        ink: "#efe8f7",
        sub: "#baa8d1",
    },
    ClusterTone {
        fill: "#292011",
        stroke: "#cf9944",
        bar: "#e8b661",
        ink: "#f5eee0",
        sub: "#c7b695",
    },
    ClusterTone {
        fill: "#12261e",
        stroke: "#4ea37e",
        bar: "#6fd1a6",
        ink: "#e4f2eb",
        sub: "#9bc2b0",
    },
    ClusterTone {
        fill: "#142030",
        stroke: "#5b8ec7",
        bar: "#7db2ed",
        ink: "#e6eef7",
        sub: "#9eb4cc",
    },
];

const LIGHT_BOUNDARY: ClusterTone = ClusterTone {
    fill: "#eceae4",
    stroke: "#78716c",
    bar: "#78716c",
    ink: "#3f3b37",
    sub: "#6b655f",
};

const DARK_BOUNDARY: ClusterTone = ClusterTone {
    fill: "#1c2128",
    stroke: "#6e7681",
    bar: "#6e7681",
    ink: "#d0d7de",
    sub: "#8b949e",
};

struct ThemeColors {
    dark: bool,
    paper: &'static str,
    band_alt: &'static str,
    rule: &'static str,
    ink: &'static str,
    muted: &'static str,
    edge: &'static str,
    edge_cross: &'static str,
    pill_bg: &'static str,
    pill_text: &'static str,
    boundary_box_fill: &'static str,
    boundary_box_stroke: &'static str,
    root_pill_fill: &'static str,
    root_pill_text: &'static str,
}

fn theme_colors(theme: ThemeMode, style: AtlasStyle) -> ThemeColors {
    let dark = theme == ThemeMode::Dark;
    match (dark, style) {
        (true, _) => ThemeColors {
            dark: true,
            paper: "#0d1117",
            band_alt: "#131922",
            rule: "#262d36",
            ink: "#e6edf3",
            muted: "#8b949e",
            edge: "#8b949e",
            edge_cross: "#7d8590",
            pill_bg: "#1f242c",
            pill_text: "#c9d1d9",
            boundary_box_fill: "#11161d",
            boundary_box_stroke: "#3b434d",
            root_pill_fill: "#1f5164",
            root_pill_text: "#f0f6fc",
        },
        (false, AtlasStyle::Atlas) => ThemeColors {
            dark: false,
            paper: "#fcfbf9",
            band_alt: "#f5f4f0",
            rule: "#d6d3cd",
            ink: "#1f242c",
            muted: "#57534e",
            edge: "#78716c",
            edge_cross: "#78716c",
            pill_bg: "#f3f1ec",
            pill_text: "#57534e",
            boundary_box_fill: "#faf9f6",
            boundary_box_stroke: "#c7c2b9",
            root_pill_fill: "#1f2937",
            root_pill_text: "#fcfbf9",
        },
        (false, AtlasStyle::OrganicInk) => ThemeColors {
            dark: false,
            paper: "#fcfbf8",
            band_alt: "#fcfbf8",
            rule: "#9aa2ab",
            ink: "#1f2328",
            muted: "#57606a",
            edge: "#2d333b",
            edge_cross: "#57606a",
            pill_bg: "#fcfbf8",
            pill_text: "#57606a",
            boundary_box_fill: "#fcfbf8",
            boundary_box_stroke: "#d0d7de",
            root_pill_fill: "#1f2328",
            root_pill_text: "#fcfbf8",
        },
    }
}

fn cluster_for(dark: bool, idx: usize) -> ClusterTone {
    if dark {
        DARK_CLUSTERS[idx % DARK_CLUSTERS.len()]
    } else {
        LIGHT_CLUSTERS[idx % LIGHT_CLUSTERS.len()]
    }
}

fn phase_to_cluster_idx(pc: EditorialPhaseColor) -> usize {
    match pc {
        EditorialPhaseColor::Blue => 0,
        EditorialPhaseColor::Orange => 1,
        EditorialPhaseColor::Purple => 2,
        EditorialPhaseColor::Yellow | EditorialPhaseColor::Tan => 3,
        EditorialPhaseColor::Teal => 4,
        EditorialPhaseColor::Pink => 5,
    }
}

#[derive(Clone)]
struct AtlasCard {
    node_idx: usize,
    id: String,
    title_lines: Vec<String>,
    subtitle: Option<String>,
    cx: f64,
    cy: f64,
    w: f64,
    h: f64,
    cluster: usize,
    isolated: bool,
    is_root: bool,
    rank: usize,
    side: i32, // -1 left, 1 right, 0 center (for OrganicInk mindmap)
    depth: usize,
}

#[derive(Clone)]
struct AtlasBand {
    title: String,
    index: usize,
    top: f64,
    bottom: f64,
    mid_y: f64,
}

#[derive(Clone)]
struct AtlasEdgeDraw {
    edge_idx: usize,
    from_id: String,
    to_id: String,
    label: Option<String>,
    bidirectional: bool,
    dashed: bool,
    thick: bool,
    cross_link: bool,
    tree_root_stem: bool,
    stroke_color: String,
    path_d: String,
    pts: Vec<Point>,
    label_pos: Option<Point>,
    rank_from: usize,
    rank_to: usize,
}

struct AtlasScene {
    width: f64,
    height: f64,
    cards: Vec<AtlasCard>,
    bands: Vec<AtlasBand>,
    boundary_frame: Option<(String, Rect)>,
    edges: Vec<AtlasEdgeDraw>,
    show_left_rail: bool,
    is_mindmap: bool,
}

fn format_card_subtitle(node: &EditorialNode, style: AtlasStyle) -> Option<String> {
    if let Some(ref sub) = node.sublabel {
        let s = sub.trim();
        if s.is_empty() {
            return None;
        }
        if style == AtlasStyle::Atlas {
            if let Some(inner) = s.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
                if !inner.is_empty() && inner.bytes().all(|b| b.is_ascii_digit()) {
                    return Some(format!("Pattern #{inner}"));
                }
            }
        }
        return Some(s.to_string());
    }
    if style == AtlasStyle::Atlas {
        if let Some(shape) = node.shape {
            let role = match shape {
                EditorialNodeShape::Database => Some("Data store"),
                EditorialNodeShape::Queue => Some("Cache / stream"),
                EditorialNodeShape::Hexagon => Some("Perimeter"),
                EditorialNodeShape::Diamond => Some("Gate / policy"),
                EditorialNodeShape::External => Some("Cache cluster"),
                _ => None,
            };
            if let Some(r) = role {
                return Some(r.to_string());
            }
        }
    }
    None
}

fn make_card(
    node_idx: usize,
    node: &EditorialNode,
    style: AtlasStyle,
    max_chars: usize,
    pad_x_left: f64,
    pad_x_right: f64,
    pad_y: f64,
) -> AtlasCard {
    let title_lines = wrap_text(&node.label, max_chars, 3);
    let subtitle = format_card_subtitle(node, style);
    let title_w = title_lines
        .iter()
        .map(|l| text_width(l, 12.0, false, 0.0))
        .fold(0.0_f64, f64::max);
    let sub_w = subtitle
        .as_deref()
        .map(|s| text_width(s, 10.5, false, 0.0))
        .unwrap_or(0.0);
    let w = ceil4((title_w.max(sub_w) + pad_x_left + pad_x_right).max(68.0));
    let line_h = 15.0;
    let sub_h = if subtitle.is_some() { 15.0 } else { 0.0 };
    let h = ceil4((title_lines.len() as f64 * line_h + sub_h + pad_y * 2.0).max(30.0));
    let cluster = node
        .phase_color
        .map(phase_to_cluster_idx)
        .unwrap_or(0);
    AtlasCard {
        node_idx,
        id: node.id.clone(),
        title_lines,
        subtitle,
        cx: 0.0,
        cy: 0.0,
        w,
        h,
        cluster,
        isolated: false,
        is_root: node.start == Some(true),
        rank: 0,
        side: 0,
        depth: 0,
    }
}

fn anchor_on_rect(card: &AtlasCard, tx: f64, ty: f64, pad: f64) -> Point {
    let dx = tx - card.cx;
    let dy = ty - card.cy;
    if dx.abs() < 1e-6 && dy.abs() < 1e-6 {
        return Point {
            x: card.cx,
            y: card.cy,
        };
    }
    let hw = card.w * 0.5 + pad;
    let hh = card.h * 0.5 + pad;
    let sx = if dx.abs() > 1e-6 {
        hw / dx.abs()
    } else {
        f64::INFINITY
    };
    let sy = if dy.abs() > 1e-6 {
        hh / dy.abs()
    } else {
        f64::INFINITY
    };
    let t = sx.min(sy);
    Point {
        x: ((card.cx + dx * t) * 10.0).round() / 10.0,
        y: ((card.cy + dy * t) * 10.0).round() / 10.0,
    }
}

fn sample_quad(a: Point, ctrl: Point, b: Point) -> Vec<Point> {
    (0..=4)
        .map(|k| {
            let t = k as f64 / 4.0;
            let mt = 1.0 - t;
            Point {
                x: mt * mt * a.x + 2.0 * mt * t * ctrl.x + t * t * b.x,
                y: mt * mt * a.y + 2.0 * mt * t * ctrl.y + t * t * b.y,
            }
        })
        .collect()
}

fn sample_cubic(p0: Point, p1: Point, p2: Point, p3: Point) -> Vec<Point> {
    (0..=4)
        .map(|k| {
            let t = k as f64 / 4.0;
            let mt = 1.0 - t;
            Point {
                x: mt.powi(3) * p0.x
                    + 3.0 * mt * mt * t * p1.x
                    + 3.0 * mt * t * t * p2.x
                    + t.powi(3) * p3.x,
                y: mt.powi(3) * p0.y
                    + 3.0 * mt * mt * t * p1.y
                    + 3.0 * mt * t * t * p2.y
                    + t.powi(3) * p3.y,
            }
        })
        .collect()
}

fn curve_path_avoiding_nodes(
    a: Point,
    b: Point,
    cards: &[AtlasCard],
    src_idx: usize,
    dst_idx: usize,
    default_bow: f64,
    pad: f64,
    max_w: f64,
    max_h: f64,
) -> (String, Point, Vec<Point>) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = dx.hypot(dy).max(1.0);
    let nx = -dy / len;
    let ny = dx / len;
    let mx = (a.x + b.x) * 0.5;
    let my = (a.y + b.y) * 0.5;

    let candidates = [
        0.0,
        default_bow,
        -default_bow,
        24.0,
        -24.0,
        38.0,
        -38.0,
        54.0,
        -54.0,
        72.0,
        -72.0,
        92.0,
        -92.0,
        118.0,
        -118.0,
        148.0,
        -148.0,
    ];
    let mut best_off = default_bow;
    let mut best_score = f64::INFINITY;

    for &off in &candidates {
        let cx = mx + nx * off;
        let cy = my + ny * off;
        let mut penalty = off.abs() * 0.20;
        if cx < 16.0 || cx > max_w - 16.0 || cy < 16.0 || cy > max_h - 16.0 {
            penalty += 2500.0;
        }
        for s in 1..16 {
            let t = s as f64 / 16.0;
            let mt = 1.0 - t;
            let px = mt * mt * a.x + 2.0 * mt * t * cx + t * t * b.x;
            let py = mt * mt * a.y + 2.0 * mt * t * cy + t * t * b.y;
            if px < 10.0 || px > max_w - 10.0 || py < 10.0 || py > max_h - 10.0 {
                penalty += 1500.0;
            }
            for (ci, c) in cards.iter().enumerate() {
                if ci == src_idx || ci == dst_idx {
                    continue;
                }
                let hw = c.w * 0.5 + pad + 4.0;
                let hh = c.h * 0.5 + pad + 4.0;
                let ex = (hw - (px - c.cx).abs()).max(0.0);
                let ey = (hh - (py - c.cy).abs()).max(0.0);
                if ex > 0.0 && ey > 0.0 {
                    penalty += 1400.0 + ex * ey;
                } else {
                    let gx = ((px - c.cx).abs() - hw).max(0.0);
                    let gy = ((py - c.cy).abs() - hh).max(0.0);
                    let dist = gx.hypot(gy);
                    if dist < 14.0 {
                        penalty += (14.0 - dist) * 6.0;
                    }
                }
            }
        }
        if penalty < best_score {
            best_score = penalty;
            best_off = off;
        }
    }

    let cx = ((mx + nx * best_off) * 10.0).round() / 10.0;
    let cy = ((my + ny * best_off) * 10.0).round() / 10.0;
    let ctrl = Point { x: cx, y: cy };
    let d = format!(
        "M {} {} Q {} {} {} {}",
        fmt_num(a.x),
        fmt_num(a.y),
        fmt_num(ctrl.x),
        fmt_num(ctrl.y),
        fmt_num(b.x),
        fmt_num(b.y)
    );
    let mid = Point {
        x: 0.25 * a.x + 0.5 * ctrl.x + 0.25 * b.x,
        y: 0.25 * a.y + 0.5 * ctrl.y + 0.25 * b.y,
    };
    let pts = sample_quad(a, ctrl, b);
    (d, mid, pts)
}

fn separate_aabbs(
    cards: &mut [AtlasCard],
    indices: &[usize],
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
    gap_x: f64,
    gap_y: f64,
    iters: usize,
) {
    for _ in 0..iters {
        let mut moved = false;
        for ii in 0..indices.len() {
            for jj in (ii + 1)..indices.len() {
                let ia = indices[ii];
                let ib = indices[jj];
                let req_x = (cards[ia].w + cards[ib].w) * 0.5 + gap_x;
                let req_y = (cards[ia].h + cards[ib].h) * 0.5 + gap_y;
                let dx = cards[ib].cx - cards[ia].cx;
                let dy = cards[ib].cy - cards[ia].cy;
                let ox = req_x - dx.abs();
                let oy = req_y - dy.abs();
                if ox > 0.0 && oy > 0.0 {
                    moved = true;
                    if ox * 0.85 < oy {
                        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
                        let shift = ox * 0.52;
                        cards[ia].cx -= dir * shift;
                        cards[ib].cx += dir * shift;
                    } else {
                        let dir = if dy >= 0.0 { 1.0 } else { -1.0 };
                        let shift = oy * 0.52;
                        cards[ia].cy -= dir * shift;
                        cards[ib].cy += dir * shift;
                    }
                }
            }
        }
        for &idx in indices {
            let hw = cards[idx].w * 0.5;
            let hh = cards[idx].h * 0.5;
            cards[idx].cx = cards[idx].cx.clamp(min_x + hw, max_x - hw);
            cards[idx].cy = cards[idx].cy.clamp(min_y + hh, max_y - hh);
        }
        if !moved {
            break;
        }
    }
}

// ===========================================================================
// Layout A: Stratified Horizontal Band Map
// ===========================================================================

fn build_stratified_scene(
    section: &EditorialSection,
    style: AtlasStyle,
    tc: &ThemeColors,
) -> AtlasScene {
    let mut cards: Vec<AtlasCard> = section
        .nodes
        .iter()
        .enumerate()
        .map(|(ni, n)| match style {
            AtlasStyle::Atlas => make_card(ni, n, style, 20, 14.0, 11.0, 7.0),
            AtlasStyle::OrganicInk => make_card(ni, n, style, 20, 9.0, 9.0, 4.0),
        })
        .collect();

    let id_to_idx: BTreeMap<&str, usize> = section
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();

    let strata: Vec<usize> = section
        .nodes
        .iter()
        .map(|n| n.rank_hint.unwrap_or(0))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let stratum_to_pos: BTreeMap<usize, usize> =
        strata.iter().enumerate().map(|(i, &s)| (s, i)).collect();

    // Cluster color per stratum
    for (ni, n) in section.nodes.iter().enumerate() {
        let s = n.rank_hint.unwrap_or(0);
        cards[ni].cluster = *stratum_to_pos.get(&s).unwrap_or(&0) % 6;
    }

    // Sub-rank within each stratum (cycle-safe longest path on intra-stratum edges)
    let mut sub_rank = vec![0usize; cards.len()];
    let max_passes = cards.len().min(12);
    for _ in 0..max_passes {
        let mut changed = false;
        for e in &section.edges {
            let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) else {
                continue;
            };
            if u == v {
                continue;
            }
            if section.nodes[u].rank_hint == section.nodes[v].rank_hint
                && sub_rank[v] < sub_rank[u] + 1
                && sub_rank[u] < cards.len()
            {
                sub_rank[v] = sub_rank[u] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    struct RowSpec {
        items: Vec<usize>,
        mid_y: f64,
    }
    let mut rows: Vec<RowSpec> = Vec::new();
    let mut bands: Vec<AtlasBand> = Vec::new();

    let tier_pad_y = if style == AtlasStyle::Atlas { 24.0 } else { 22.0 };
    let sub_row_gap = if style == AtlasStyle::Atlas { 40.0 } else { 42.0 };
    let mut cursor_y = 14.0;
    let mut max_row_natural_w = 1040.0_f64;

    for (si, &st_val) in strata.iter().enumerate() {
        let members: Vec<usize> = section
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.rank_hint.unwrap_or(0) == st_val)
            .map(|(i, _)| i)
            .collect();
        let band_title = members
            .iter()
            .find_map(|&ni| section.nodes[ni].zone.as_deref())
            .filter(|z| !z.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Level {}", si + 1));

        let max_sub = members.iter().map(|&ni| sub_rank[ni]).max().unwrap_or(0);
        let band_top = cursor_y;
        cursor_y += tier_pad_y;

        for sr in 0..=max_sub {
            let row_items: Vec<usize> = members
                .iter()
                .copied()
                .filter(|&ni| sub_rank[ni] == sr)
                .collect();
            if row_items.is_empty() {
                continue;
            }
            let row_h = row_items
                .iter()
                .map(|&ni| cards[ni].h)
                .fold(28.0_f64, f64::max);
            let mid_y = cursor_y + row_h * 0.5;
            let row_nat_w: f64 = row_items.iter().map(|&ni| cards[ni].w).sum::<f64>()
                + row_items.len().saturating_sub(1) as f64 * 16.0;
            max_row_natural_w = max_row_natural_w.max(row_nat_w);

            let global_rank = rows.len();
            for &ni in &row_items {
                cards[ni].cy = mid_y;
                cards[ni].rank = global_rank;
            }
            rows.push(RowSpec {
                items: row_items,
                mid_y,
            });
            cursor_y += row_h + if sr < max_sub { sub_row_gap } else { 0.0 };
        }
        cursor_y += tier_pad_y;
        bands.push(AtlasBand {
            title: band_title,
            index: si,
            top: band_top,
            bottom: cursor_y,
            mid_y: (band_top + cursor_y) * 0.5,
        });
    }

    let left_rail_w = 172.0;
    let pad_right = 28.0;
    let content_x0 = left_rail_w + 18.0;
    let content_w = (max_row_natural_w + 80.0).max(1140.0);
    let total_w = ceil4(content_x0 + content_w + pad_right);
    let content_x1 = total_w - pad_right;
    let total_h = ceil4(cursor_y + 14.0);

    // Uniform initial X distribution
    for row in &rows {
        let sum_w: f64 = row.items.iter().map(|&ni| cards[ni].w).sum();
        let cnt = row.items.len();
        let gap = if cnt > 1 {
            ((content_w - sum_w) / (cnt as f64 + 1.0)).max(14.0)
        } else {
            0.0
        };
        let used = sum_w + gap * cnt.saturating_sub(1) as f64;
        let mut x = content_x0 + ((content_w - used) * 0.5).max(0.0);
        for &ni in &row.items {
            cards[ni].cx = x + cards[ni].w * 0.5;
            x += cards[ni].w + gap;
        }
    }

    // Build undirected neighbor adjacency for barycenter ordering
    let mut neighbors: Vec<Vec<usize>> = vec![Vec::new(); cards.len()];
    for e in &section.edges {
        let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) else {
            continue;
        };
        if u != v {
            neighbors[u].push(v);
            neighbors[v].push(u);
        }
    }

    // 10 barycenter sweeps with strict bounds clamping
    for sweep in 0..10 {
        let row_order: Vec<usize> = if sweep % 2 == 0 {
            (0..rows.len()).collect()
        } else {
            (0..rows.len()).rev().collect()
        };
        for ri in row_order {
            let row_mid_y = rows[ri].mid_y;
            rows[ri].items.sort_by(|&a, &b| {
                let bary = |id: usize| -> f64 {
                    let cross: Vec<f64> = neighbors[id]
                        .iter()
                        .filter(|&&nb| (cards[nb].cy - row_mid_y).abs() > 2.0)
                        .map(|&nb| cards[nb].cx)
                        .collect();
                    if cross.is_empty() {
                        cards[id].cx
                    } else {
                        cross.iter().sum::<f64>() / cross.len() as f64
                    }
                };
                let ba = bary(a);
                let bb = bary(b);
                if (ba - bb).abs() > 4.0 {
                    ba.total_cmp(&bb)
                } else {
                    a.cmp(&b)
                }
            });

            for &ni in &rows[ri].items {
                let cross: Vec<f64> = neighbors[ni]
                    .iter()
                    .filter(|&&nb| (cards[nb].cy - row_mid_y).abs() > 2.0)
                    .map(|&nb| cards[nb].cx)
                    .collect();
                if !cross.is_empty() {
                    let bary = cross.iter().sum::<f64>() / cross.len() as f64;
                    cards[ni].cx = cards[ni].cx * 0.35 + bary * 0.65;
                }
            }

            rows[ri].items.sort_by(|&a, &b| cards[a].cx.total_cmp(&cards[b].cx));
            let sum_w: f64 = rows[ri].items.iter().map(|&ni| cards[ni].w).sum();
            let cnt = rows[ri].items.len();
            let min_gap = if cnt > 1 {
                ((content_w - sum_w) / (cnt - 1) as f64).clamp(6.0, 14.0)
            } else {
                0.0
            };

            let len = cnt;
            for i in 0..len {
                let ni = rows[ri].items[i];
                let hw = cards[ni].w * 0.5;
                cards[ni].cx = cards[ni].cx.clamp(content_x0 + hw, content_x1 - hw);
                if i > 0 {
                    let prev = rows[ri].items[i - 1];
                    let min_x = cards[prev].cx + cards[prev].w * 0.5 + min_gap + hw;
                    if cards[ni].cx < min_x {
                        cards[ni].cx = min_x;
                    }
                }
            }
            if len > 0 {
                let last = rows[ri].items[len - 1];
                if cards[last].cx + cards[last].w * 0.5 > content_x1 {
                    cards[last].cx = content_x1 - cards[last].w * 0.5;
                    for i in (0..len - 1).rev() {
                        let next = rows[ri].items[i + 1];
                        let cur = rows[ri].items[i];
                        let max_x = cards[next].cx
                            - cards[next].w * 0.5
                            - min_gap
                            - cards[cur].w * 0.5;
                        if cards[cur].cx > max_x {
                            cards[cur].cx = max_x;
                        }
                    }
                }
            }
        }
    }

    // Sorted port fanning along top/bottom borders
    let mut out_port_x: BTreeMap<usize, f64> = BTreeMap::new();
    let mut in_port_x: BTreeMap<usize, f64> = BTreeMap::new();
    for ci in 0..cards.len() {
        let mut outs: Vec<(usize, f64)> = section
            .edges
            .iter()
            .enumerate()
            .filter_map(|(ei, e)| {
                let u = *id_to_idx.get(e.from.as_str())?;
                let v = *id_to_idx.get(e.to.as_str())?;
                (u == ci && (cards[v].cy - cards[u].cy).abs() > 4.0).then_some((ei, cards[v].cx))
            })
            .collect();
        outs.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        if outs.len() > 1 {
            let span = (cards[ci].w * 0.65).min((outs.len() - 1) as f64 * 8.0);
            for (k, (ei, _)) in outs.iter().enumerate() {
                let px = cards[ci].cx - span * 0.5 + span * k as f64 / (outs.len() - 1) as f64;
                out_port_x.insert(*ei, px);
            }
        }

        let mut ins: Vec<(usize, f64)> = section
            .edges
            .iter()
            .enumerate()
            .filter_map(|(ei, e)| {
                let u = *id_to_idx.get(e.from.as_str())?;
                let v = *id_to_idx.get(e.to.as_str())?;
                (v == ci && (cards[v].cy - cards[u].cy).abs() > 4.0).then_some((ei, cards[u].cx))
            })
            .collect();
        ins.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        if ins.len() > 1 {
            let span = (cards[ci].w * 0.65).min((ins.len() - 1) as f64 * 8.0);
            for (k, (ei, _)) in ins.iter().enumerate() {
                let px = cards[ci].cx - span * 0.5 + span * k as f64 / (ins.len() - 1) as f64;
                in_port_x.insert(*ei, px);
            }
        }
    }

    let mut edges_draw = Vec::with_capacity(section.edges.len());
    for (ei, e) in section.edges.iter().enumerate() {
        let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) else {
            continue;
        };
        let src = &cards[u];
        let dst = &cards[v];
        let same_row = (src.cy - dst.cy).abs() < 4.0;
        let pad = if style == AtlasStyle::Atlas { 1.5 } else { 3.5 };
        let (path_d, mid, pts) = if same_row {
            let a = anchor_on_rect(src, dst.cx, dst.cy, pad);
            let b = anchor_on_rect(dst, src.cx, src.cy, pad);
            let bow = if ei % 2 == 0 { -20.0 } else { 20.0 };
            curve_path_avoiding_nodes(a, b, &cards, u, v, bow, pad + 2.0, total_w, total_h)
        } else {
            let sx = *out_port_x.get(&ei).unwrap_or(&src.cx);
            let tx = *in_port_x.get(&ei).unwrap_or(&dst.cx);
            let going_down = dst.cy > src.cy;
            let sy = if going_down {
                src.cy + src.h * 0.5 + pad
            } else {
                src.cy - src.h * 0.5 - pad
            };
            let ty = if going_down {
                dst.cy - dst.h * 0.5 - pad - 1.5
            } else {
                dst.cy + dst.h * 0.5 + pad + 1.5
            };
            let dy = ty - sy;
            let p0 = Point { x: sx, y: sy };
            let p1 = Point {
                x: sx,
                y: sy + dy * 0.44,
            };
            let p2 = Point {
                x: tx,
                y: ty - dy * 0.44,
            };
            let p3 = Point { x: tx, y: ty };
            let d = format!(
                "M {} {} C {} {}, {} {}, {} {}",
                fmt_num(p0.x),
                fmt_num(p0.y),
                fmt_num(p1.x),
                fmt_num(p1.y),
                fmt_num(p2.x),
                fmt_num(p2.y),
                fmt_num(p3.x),
                fmt_num(p3.y)
            );
            let mid = Point {
                x: (p0.x + p3.x) * 0.5,
                y: (p0.y + p3.y) * 0.5,
            };
            (d, mid, sample_cubic(p0, p1, p2, p3))
        };

        let _ = rows.get(src.rank);
        edges_draw.push(AtlasEdgeDraw {
            edge_idx: ei,
            from_id: e.from.clone(),
            to_id: e.to.clone(),
            label: e.label.clone().filter(|s| !s.trim().is_empty()),
            bidirectional: e.bidirectional == Some(true),
            dashed: e.dashed == Some(true) || e.dotted == Some(true),
            thick: e.thick == Some(true),
            cross_link: false,
            tree_root_stem: false,
            stroke_color: tc.edge.to_string(),
            path_d,
            pts,
            label_pos: e.label.as_ref().filter(|s| !s.trim().is_empty()).map(|_| mid),
            rank_from: src.rank,
            rank_to: dst.rank,
        });
    }

    AtlasScene {
        width: total_w,
        height: total_h,
        cards,
        bands,
        boundary_frame: None,
        edges: edges_draw,
        show_left_rail: true,
        is_mindmap: false,
    }
}

// ===========================================================================
// Layout B: Mindmap + Cross-Links
// ===========================================================================

fn build_mindmap_scene(
    section: &EditorialSection,
    style: AtlasStyle,
    tc: &ThemeColors,
) -> AtlasScene {
    let mut cards: Vec<AtlasCard> = section
        .nodes
        .iter()
        .enumerate()
        .map(|(ni, n)| match style {
            AtlasStyle::Atlas => make_card(ni, n, style, 22, 14.0, 12.0, 6.0),
            AtlasStyle::OrganicInk => make_card(ni, n, style, 22, 10.0, 10.0, 4.0),
        })
        .collect();

    let id_to_idx: BTreeMap<&str, usize> = section
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();

    // Split tree edges vs cross-links
    let mut tree_adj: Vec<Vec<usize>> = vec![Vec::new(); cards.len()];
    let mut tree_in_deg = vec![0usize; cards.len()];
    let mut is_cross = vec![false; section.edges.len()];

    for (ei, e) in section.edges.iter().enumerate() {
        if e.cross_link == Some(true) {
            is_cross[ei] = true;
            continue;
        }
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) {
            if u != v && !tree_adj[u].contains(&v) {
                tree_adj[u].push(v);
                tree_in_deg[v] += 1;
            }
        }
    }

    let root_idx = section
        .nodes
        .iter()
        .position(|n| n.start == Some(true))
        .or_else(|| (0..cards.len()).find(|&i| tree_in_deg[i] == 0))
        .unwrap_or(0);
    cards[root_idx].is_root = true;

    // Build clean acyclic tree hierarchy + attach detached cross-link targets beside their source
    let mut parent: Vec<Option<usize>> = vec![None; cards.len()];
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); cards.len()];
    let mut visited = vec![false; cards.len()];
    visited[root_idx] = true;

    let mut q = VecDeque::new();
    q.push_back(root_idx);
    while let Some(u) = q.pop_front() {
        for &v in &tree_adj[u] {
            if !visited[v] {
                visited[v] = true;
                parent[v] = Some(u);
                children[u].push(v);
                q.push_back(v);
            }
        }
    }

    // Attach detached nodes reachable via cross-links (e.g. `pg -.-> ch`)
    let mut changed = true;
    while changed {
        changed = false;
        for (ei, e) in section.edges.iter().enumerate() {
            if !is_cross[ei] {
                continue;
            }
            if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) {
                if visited[u] && !visited[v] {
                    visited[v] = true;
                    parent[v] = Some(u);
                    children[u].push(v);
                    changed = true;
                }
            }
        }
    }
    for i in 0..cards.len() {
        if !visited[i] && i != root_idx {
            visited[i] = true;
            parent[i] = Some(root_idx);
            children[root_idx].push(i);
        }
    }

    // Propagate branch cluster colors cleanly from primary children
    for (bi, &child_idx) in children[root_idx].iter().enumerate() {
        let cluster = section.nodes[child_idx]
            .phase_color
            .map(phase_to_cluster_idx)
            .unwrap_or(bi % 6);
        let mut stack = vec![child_idx];
        while let Some(u) = stack.pop() {
            cards[u].cluster = cluster;
            for &v in &children[u] {
                stack.push(v);
            }
        }
    }

    // Compute depths
    fn set_depth(
        u: usize,
        d: usize,
        children: &[Vec<usize>],
        cards: &mut [AtlasCard],
    ) {
        cards[u].depth = d;
        cards[u].rank = d;
        for &v in &children[u] {
            set_depth(v, d + 1, children, cards);
        }
    }
    set_depth(root_idx, 0, &children, &mut cards);

    fn subtree_weight(u: usize, children: &[Vec<usize>], cards: &[AtlasCard]) -> f64 {
        if children[u].is_empty() {
            return cards[u].h + 24.0;
        }
        let sum: f64 = children[u]
            .iter()
            .map(|&v| subtree_weight(v, children, cards))
            .sum();
        sum.max(cards[u].h + 28.0)
    }

    fn assign_y(
        u: usize,
        y_top: f64,
        span: f64,
        children: &[Vec<usize>],
        cards: &mut [AtlasCard],
    ) {
        if children[u].is_empty() {
            cards[u].cy = y_top + span * 0.5;
            return;
        }
        let weights: Vec<f64> = children[u]
            .iter()
            .map(|&v| subtree_weight(v, children, cards))
            .collect();
        let total_w: f64 = weights.iter().sum::<f64>().max(1.0);
        let mut cur = y_top;
        for (idx, &v) in children[u].iter().enumerate() {
            let child_span = span * (weights[idx] / total_w);
            assign_y(v, cur, child_span, children, cards);
            cur += child_span;
        }
        let first_cy = cards[children[u][0]].cy;
        let last_cy = cards[*children[u].last().unwrap()].cy;
        cards[u].cy = (first_cy + last_cy) * 0.5;
    }

    let (total_w, total_h) = if style == AtlasStyle::OrganicInk && children[root_idx].len() >= 2 {
        // Balanced Left-Right Organic Ink Mindmap keeping cross-linked branches on the same side when balanced
        let mut branch_of = vec![usize::MAX; cards.len()];
        for (bi, &b) in children[root_idx].iter().enumerate() {
            let mut st = vec![b];
            while let Some(u) = st.pop() {
                branch_of[u] = bi;
                for &v in &children[u] {
                    st.push(v);
                }
            }
        }
        let nb = children[root_idx].len();
        let mut cross_pair_score = vec![vec![0usize; nb]; nb];
        for (ei, e) in section.edges.iter().enumerate() {
            if !is_cross[ei] {
                continue;
            }
            if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) {
                let bu = branch_of[u];
                let bv = branch_of[v];
                if bu < nb && bv < nb && bu != bv {
                    cross_pair_score[bu][bv] += 1;
                    cross_pair_score[bv][bu] += 1;
                }
            }
        }

        let mut left_branches = Vec::new();
        let mut right_branches = Vec::new();
        let mut left_idx = Vec::new();
        let mut right_idx = Vec::new();
        let mut left_w = 0.0_f64;
        let mut right_w = 0.0_f64;
        for (bi, &b) in children[root_idx].iter().enumerate() {
            let w = subtree_weight(b, &children, &cards);
            let aff_right: usize = right_idx.iter().map(|&ri: &usize| cross_pair_score[bi][ri]).sum();
            let aff_left: usize = left_idx.iter().map(|&li: &usize| cross_pair_score[bi][li]).sum();
            let put_right = if right_branches.is_empty() {
                true
            } else if left_branches.is_empty() {
                false
            } else if aff_right != aff_left {
                aff_right > aff_left
            } else {
                right_w <= left_w
            };
            if put_right {
                right_branches.push(b);
                right_idx.push(bi);
                right_w += w;
            } else {
                left_branches.push(b);
                left_idx.push(bi);
                left_w += w;
            }
        }
        let side_h = left_w.max(right_w).max(280.0);
        let top_pad = 36.0;
        let h = ceil4(side_h + top_pad * 2.0);
        let max_depth_left = left_branches
            .iter()
            .map(|&b| {
                let mut m = 1usize;
                let mut st = vec![b];
                while let Some(u) = st.pop() {
                    m = m.max(cards[u].depth);
                    for &v in &children[u] {
                        st.push(v);
                    }
                }
                m
            })
            .max()
            .unwrap_or(1);
        let max_depth_right = right_branches
            .iter()
            .map(|&b| {
                let mut m = 1usize;
                let mut st = vec![b];
                while let Some(u) = st.pop() {
                    m = m.max(cards[u].depth);
                    for &v in &children[u] {
                        st.push(v);
                    }
                }
                m
            })
            .max()
            .unwrap_or(1);
        let col_step = 215.0;
        let left_margin = 120.0 + max_depth_left as f64 * col_step;
        let root_x = left_margin;
        cards[root_idx].cx = root_x;
        cards[root_idx].cy = h * 0.5;
        cards[root_idx].side = 0;

        let mut assign_side = |branches: &[usize], dir: i32| {
            let bw: Vec<f64> = branches
                .iter()
                .map(|&b| subtree_weight(b, &children, &cards))
                .collect();
            let btot: f64 = bw.iter().sum::<f64>().max(1.0);
            let mut cur = top_pad + (side_h - side_h.min(btot)) * 0.5;
            let span_avail = side_h;
            for (idx, &b) in branches.iter().enumerate() {
                let sp = span_avail * (bw[idx] / btot);
                assign_y(b, cur, sp, &children, &mut cards);
                cur += sp;
                let mut st = vec![b];
                while let Some(u) = st.pop() {
                    cards[u].side = dir;
                    cards[u].cx = root_x + dir as f64 * (cards[u].depth as f64 * col_step);
                    for &v in &children[u] {
                        st.push(v);
                    }
                }
            }
        };
        assign_side(&left_branches, -1);
        assign_side(&right_branches, 1);

        let w = ceil4(root_x + max_depth_right as f64 * col_step + 140.0);
        // Clamp bounds & separate if needed
        let all_idx: Vec<usize> = (0..cards.len()).collect();
        separate_aabbs(&mut cards, &all_idx, 24.0, w - 24.0, 24.0, h - 24.0, 24.0, 18.0, 80);
        (w, h)
    } else {
        // Left-to-Right Structured Concept Atlas Mindmap
        let total_leaf_h = subtree_weight(root_idx, &children, &cards).max(320.0);
        let top_pad = 36.0;
        let h = ceil4(total_leaf_h + top_pad * 2.0);
        assign_y(root_idx, top_pad, total_leaf_h, &children, &mut cards);

        let max_depth = cards.iter().map(|c| c.depth).max().unwrap_or(1);
        let mut col_max_w = vec![0.0_f64; max_depth + 1];
        for c in &cards {
            col_max_w[c.depth] = col_max_w[c.depth].max(c.w);
        }
        let col_gap = 108.0;
        let mut col_cx = vec![0.0_f64; max_depth + 1];
        let mut cur_x = 46.0;
        for d in 0..=max_depth {
            col_cx[d] = cur_x + col_max_w[d] * 0.5;
            cur_x += col_max_w[d] + col_gap;
        }
        for c in &mut cards {
            c.cx = col_cx[c.depth];
            c.side = if c.depth == 0 { 0 } else { 1 };
        }
        let w = ceil4(cur_x - col_gap + 96.0);
        let all_idx: Vec<usize> = (0..cards.len()).collect();
        separate_aabbs(&mut cards, &all_idx, 24.0, w - 24.0, 24.0, h - 24.0, 28.0, 20.0, 80);
        (w, h)
    };

    let mut edges_draw = Vec::with_capacity(section.edges.len());
    for (ei, e) in section.edges.iter().enumerate() {
        let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) else {
            continue;
        };
        let src = &cards[u];
        let dst = &cards[v];
        let cross = is_cross[ei];
        let dir = if dst.cx >= src.cx { 1.0 } else { -1.0 };

        let (path_d, mid, pts, stroke_col, tree_root_stem) = if !cross {
            // Solid organic tree branch
            let x1 = if style == AtlasStyle::OrganicInk && src.depth > 0 {
                src.cx + dir * (src.w * 0.5 - 2.0)
            } else {
                src.cx + dir * (src.w * 0.5)
            };
            let y1 = if style == AtlasStyle::OrganicInk && src.depth > 0 {
                src.cy + 10.0
            } else {
                src.cy
            };
            let x2 = dst.cx - dir * (dst.w * 0.5);
            let y2 = if style == AtlasStyle::OrganicInk {
                dst.cy + 10.0
            } else {
                dst.cy
            };
            let mx = (x1 + x2) * 0.5;
            let p0 = Point { x: x1, y: y1 };
            let p1 = Point { x: mx, y: y1 };
            let p2 = Point { x: mx, y: y2 };
            let p3 = Point { x: x2, y: y2 };
            let d = format!(
                "M {} {} C {} {}, {} {}, {} {}",
                fmt_num(p0.x),
                fmt_num(p0.y),
                fmt_num(p1.x),
                fmt_num(p1.y),
                fmt_num(p2.x),
                fmt_num(p2.y),
                fmt_num(p3.x),
                fmt_num(p3.y)
            );
            let col = if style == AtlasStyle::Atlas {
                cluster_for(tc.dark, dst.cluster).stroke.to_string()
            } else {
                tc.edge.to_string()
            };
            (
                d,
                Point {
                    x: mx,
                    y: (y1 + y2) * 0.5,
                },
                sample_cubic(p0, p1, p2, p3),
                col,
                style == AtlasStyle::OrganicInk && src.is_root,
            )
        } else {
            // Cross-link dashed arc bowing cleanly clear of all cards
            let pad = if style == AtlasStyle::Atlas { 2.0 } else { 4.0 };
            let same_col = (src.cx - dst.cx).abs() < 45.0;
            let (a, b, default_bow) = if same_col && style == AtlasStyle::Atlas {
                let ax = src.cx + src.w * 0.5 + pad;
                let bx = dst.cx + dst.w * 0.5 + pad;
                let p_a = Point { x: ax, y: src.cy };
                let p_b = Point { x: bx, y: dst.cy };
                let span_y = (dst.cy - src.cy).abs();
                let sign = if dst.cy >= src.cy { -1.0 } else { 1.0 };
                let bow = sign * (30.0 + (span_y * 0.14).min(24.0));
                (p_a, p_b, bow)
            } else {
                let p_a = anchor_on_rect(src, dst.cx, dst.cy, pad);
                let p_b = anchor_on_rect(dst, src.cx, src.cy, pad);
                let bow = if ei % 2 == 0 { -34.0 } else { 34.0 };
                (p_a, p_b, bow)
            };
            let (d, mid, pts) =
                curve_path_avoiding_nodes(a, b, &cards, u, v, default_bow, pad + 3.0, total_w, total_h);
            (d, mid, pts, tc.edge_cross.to_string(), false)
        };

        edges_draw.push(AtlasEdgeDraw {
            edge_idx: ei,
            from_id: e.from.clone(),
            to_id: e.to.clone(),
            label: e.label.clone().filter(|s| !s.trim().is_empty()),
            bidirectional: e.bidirectional == Some(true),
            dashed: cross || e.dashed == Some(true) || e.dotted == Some(true),
            thick: e.thick == Some(true),
            cross_link: cross,
            tree_root_stem,
            stroke_color: stroke_col,
            path_d,
            pts,
            label_pos: e.label.as_ref().filter(|s| !s.trim().is_empty()).map(|_| mid),
            rank_from: src.rank,
            rank_to: dst.rank,
        });
    }

    AtlasScene {
        width: total_w,
        height: total_h,
        cards,
        bands: Vec::new(),
        boundary_frame: None,
        edges: edges_draw,
        show_left_rail: false,
        is_mindmap: true,
    }
}

// ===========================================================================
// Layout C: 2D Organic Hub-and-Cluster Semi-Lattice
// ===========================================================================

fn build_organic_semi_lattice_scene(
    section: &EditorialSection,
    style: AtlasStyle,
    tc: &ThemeColors,
) -> AtlasScene {
    let mut cards: Vec<AtlasCard> = section
        .nodes
        .iter()
        .enumerate()
        .map(|(ni, n)| match style {
            AtlasStyle::Atlas => make_card(ni, n, style, 20, 14.0, 12.0, 7.0),
            AtlasStyle::OrganicInk => make_card(ni, n, style, 20, 8.0, 8.0, 4.0),
        })
        .collect();

    let id_to_idx: BTreeMap<&str, usize> = section
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();

    let mut out_adj: Vec<Vec<usize>> = vec![Vec::new(); cards.len()];
    let mut undir_adj: Vec<Vec<usize>> = vec![Vec::new(); cards.len()];
    let mut in_deg = vec![0usize; cards.len()];
    let mut out_deg = vec![0usize; cards.len()];

    for e in &section.edges {
        let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) else {
            continue;
        };
        if u == v {
            continue;
        }
        out_adj[u].push(v);
        out_deg[u] += 1;
        in_deg[v] += 1;
        undir_adj[u].push(v);
        undir_adj[v].push(u);
    }

    let mut connected_idx = Vec::new();
    let mut isolated_idx = Vec::new();
    for i in 0..cards.len() {
        if undir_adj[i].is_empty() {
            cards[i].isolated = true;
            isolated_idx.push(i);
        } else {
            connected_idx.push(i);
        }
    }
    if connected_idx.is_empty() {
        connected_idx = isolated_idx.split_off(0);
        for &i in &connected_idx {
            cards[i].isolated = false;
        }
    }

    // Roots: directed in-degree 0 among connected nodes, or fallback to highest degree
    let mut roots: Vec<usize> = connected_idx
        .iter()
        .copied()
        .filter(|&i| in_deg[i] == 0)
        .collect();
    if roots.is_empty() {
        if let Some(&best) = connected_idx.iter().max_by_key(|&&i| out_deg[i] + in_deg[i]) {
            roots.push(best);
        }
    }

    // Shallow BFS depth along directed + undirected expansion so cyclic webs stay compact (0..4)
    let mut depth = vec![usize::MAX; cards.len()];
    let mut q = VecDeque::new();
    for &r in &roots {
        depth[r] = 0;
        cards[r].is_root = true;
        q.push_back(r);
    }
    while let Some(u) = q.pop_front() {
        let d = depth[u];
        for &v in &out_adj[u] {
            if depth[v] == usize::MAX {
                depth[v] = d + 1;
                q.push_back(v);
            }
        }
    }
    // Also attach any remaining cyclic components via undirected BFS
    for &i in &connected_idx {
        if depth[i] == usize::MAX {
            depth[i] = 1;
            q.push_back(i);
            while let Some(u) = q.pop_front() {
                let d = depth[u];
                for &v in &undir_adj[u] {
                    if depth[v] == usize::MAX {
                        depth[v] = d + 1;
                        q.push_back(v);
                    }
                }
            }
        }
    }

    let max_d = connected_idx
        .iter()
        .map(|&i| depth[i])
        .max()
        .unwrap_or(0)
        .clamp(1, 6);
    for &i in &connected_idx {
        cards[i].depth = depth[i].min(6);
        cards[i].rank = cards[i].depth;
    }

    // Domain cluster assignment: seed from primary hubs/neighbors for coherent pastel grouping
    if section.nodes.iter().all(|n| n.phase_color.is_none()) {
        // Assign hub-based clusters deterministically by degree & depth
        let mut hubs: Vec<usize> = connected_idx.clone();
        hubs.sort_by(|&a, &b| {
            undir_adj[b]
                .len()
                .cmp(&undir_adj[a].len())
                .then(cards[a].depth.cmp(&cards[b].depth))
                .then(a.cmp(&b))
        });
        let num_seeds = (connected_idx.len() / 4).clamp(2, 5).min(hubs.len());
        let seeds: Vec<usize> = hubs.into_iter().take(num_seeds).collect();
        let mut best_dist = vec![usize::MAX; cards.len()];
        for (ci, &s) in seeds.iter().enumerate() {
            let mut bfs = VecDeque::new();
            let mut dist = vec![usize::MAX; cards.len()];
            dist[s] = 0;
            bfs.push_back(s);
            while let Some(u) = bfs.pop_front() {
                if dist[u] < best_dist[u] {
                    best_dist[u] = dist[u];
                    cards[u].cluster = ci;
                }
                for &v in &undir_adj[u] {
                    if dist[v] == usize::MAX {
                        dist[v] = dist[u] + 1;
                        bfs.push_back(v);
                    }
                }
            }
        }
        // Keep true roots distinct in Slate-Teal (0)
        for &r in &roots {
            cards[r].cluster = 0;
        }
    }

    // Size canvas cleanly for connected graph + optional isolated box
    let n_conn = connected_idx.len();
    let reserve_right_box = style == AtlasStyle::Atlas && !isolated_idx.is_empty();
    let reserve_left_margin = style == AtlasStyle::OrganicInk && !isolated_idx.is_empty();

    let base_w = if n_conn > 22 { 1260.0 } else { 1120.0 };
    let iso_col_w = if isolated_idx.is_empty() {
        0.0
    } else {
        isolated_idx
            .iter()
            .map(|&i| cards[i].w)
            .fold(140.0_f64, f64::max)
            + 44.0
    };
    let total_w = ceil4(
        base_w
            + if reserve_right_box || reserve_left_margin {
                iso_col_w + 26.0
            } else {
                0.0
            },
    );
    let tier_h = if style == AtlasStyle::Atlas { 108.0 } else { 94.0 };
    let total_h = ceil4(((max_d + 1) as f64 * tier_h + 76.0).max(560.0));

    let work_x0 = if reserve_left_margin {
        36.0 + iso_col_w + 20.0
    } else {
        34.0
    };
    let work_x1 = if reserve_right_box {
        total_w - 34.0 - iso_col_w - 28.0
    } else {
        total_w - 34.0
    };
    let work_w = (work_x1 - work_x0).max(600.0);

    // Group connected nodes into depth rows and run barycenter X initialization
    let mut tier_rows: Vec<Vec<usize>> = (0..=max_d)
        .map(|d| {
            connected_idx
                .iter()
                .copied()
                .filter(|&i| cards[i].depth == d)
                .collect()
        })
        .collect();

    for (d, row) in tier_rows.iter().enumerate() {
        let sum_w: f64 = row.iter().map(|&i| cards[i].w).sum();
        let cnt = row.len();
        let gap = if cnt > 1 {
            ((work_w - sum_w) / (cnt as f64 + 1.0)).max(24.0)
        } else {
            0.0
        };
        let used = sum_w + gap * cnt.saturating_sub(1) as f64;
        let mut x = work_x0 + ((work_w - used) * 0.5).max(0.0);
        let y = 52.0 + d as f64 * ((total_h - 104.0) / (max_d.max(1) as f64));
        for &ni in row {
            cards[ni].cx = x + cards[ni].w * 0.5;
            cards[ni].cy = y;
            x += cards[ni].w + gap;
        }
    }

    for sweep in 0..6 {
        let seq: Vec<usize> = if sweep % 2 == 0 {
            (0..tier_rows.len()).collect()
        } else {
            (0..tier_rows.len()).rev().collect()
        };
        for d in seq {
            tier_rows[d].sort_by(|&a, &b| {
                let bary = |id: usize| -> f64 {
                    if undir_adj[id].is_empty() {
                        cards[id].cx
                    } else {
                        undir_adj[id].iter().map(|&nb| cards[nb].cx).sum::<f64>()
                            / undir_adj[id].len() as f64
                    }
                };
                bary(a).total_cmp(&bary(b)).then(a.cmp(&b))
            });
            let row_len = tier_rows[d].len();
            if row_len == 0 {
                continue;
            }
            for &ni in &tier_rows[d] {
                if !undir_adj[ni].is_empty() {
                    let avg = undir_adj[ni].iter().map(|&nb| cards[nb].cx).sum::<f64>()
                        / undir_adj[ni].len() as f64;
                    cards[ni].cx = cards[ni].cx * 0.4 + avg * 0.6;
                }
            }
            tier_rows[d].sort_by(|&a, &b| cards[a].cx.total_cmp(&cards[b].cx));
            let gap = 28.0;
            for i in 0..row_len {
                let ni = tier_rows[d][i];
                let hw = cards[ni].w * 0.5;
                cards[ni].cx = cards[ni].cx.clamp(work_x0 + hw, work_x1 - hw);
                if i > 0 {
                    let prev = tier_rows[d][i - 1];
                    let min_x = cards[prev].cx + cards[prev].w * 0.5 + gap + hw;
                    if cards[ni].cx < min_x {
                        cards[ni].cx = min_x;
                    }
                }
            }
            let last = tier_rows[d][row_len - 1];
            if cards[last].cx + cards[last].w * 0.5 > work_x1 {
                cards[last].cx = work_x1 - cards[last].w * 0.5;
                for i in (0..row_len - 1).rev() {
                    let next = tier_rows[d][i + 1];
                    let cur = tier_rows[d][i];
                    let max_x = cards[next].cx - cards[next].w * 0.5 - gap - cards[cur].w * 0.5;
                    if cards[cur].cx > max_x {
                        cards[cur].cx = max_x;
                    }
                }
            }
        }
    }

    // 150 deterministic iterations of constrained 2D spring relaxation around depth targets
    let target_y: Vec<f64> = cards.iter().map(|c| c.cy).collect();
    for _ in 0..150 {
        let mut fx = vec![0.0_f64; cards.len()];
        let mut fy = vec![0.0_f64; cards.len()];

        for e in &section.edges {
            let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) else {
                continue;
            };
            if u == v || cards[u].isolated || cards[v].isolated {
                continue;
            }
            let dx = cards[v].cx - cards[u].cx;
            let dy = cards[v].cy - cards[u].cy;
            let dist = dx.hypot(dy).max(1.0);
            let ideal = 178.0;
            let f = (dist - ideal) * 0.042;
            fx[u] += (dx / dist) * f;
            fy[u] += (dy / dist) * f * 0.35;
            fx[v] -= (dx / dist) * f;
            fy[v] -= (dy / dist) * f * 0.35;
        }

        for ii in 0..connected_idx.len() {
            let a = connected_idx[ii];
            fy[a] += (target_y[a] - cards[a].cy) * 0.18;
            for jj in (ii + 1)..connected_idx.len() {
                let b = connected_idx[jj];
                let dx = cards[b].cx - cards[a].cx;
                let dy = cards[b].cy - cards[a].cy;
                let dist = dx.hypot(dy).max(1.0);
                if dist < 190.0 {
                    let push = ((190.0 - dist) / dist) * 0.44;
                    fx[a] -= dx * push;
                    fy[a] -= dy * push * 0.35;
                    fx[b] += dx * push;
                    fy[b] += dy * push * 0.35;
                }
            }
        }

        for &i in &connected_idx {
            cards[i].cx += fx[i].clamp(-5.5, 5.5);
            cards[i].cy += fy[i].clamp(-4.0, 4.0);
            let hw = cards[i].w * 0.5;
            let hh = cards[i].h * 0.5;
            cards[i].cx = cards[i].cx.clamp(work_x0 + hw, work_x1 - hw);
            cards[i].cy = cards[i].cy.clamp(28.0 + hh, total_h - 28.0 - hh);
        }
    }

    separate_aabbs(
        &mut cards,
        &connected_idx,
        work_x0,
        work_x1,
        24.0,
        total_h - 24.0,
        32.0,
        26.0,
        180,
    );

    // Place isolated nodes cleanly
    let mut boundary_frame = None;
    if !isolated_idx.is_empty() {
        if style == AtlasStyle::Atlas {
            let box_x = total_w - 28.0 - iso_col_w;
            let box_y = 32.0;
            let mut cur_y = box_y + 38.0;
            for &idx in &isolated_idx {
                cards[idx].cx = box_x + iso_col_w * 0.5;
                cards[idx].cy = cur_y + cards[idx].h * 0.5;
                cur_y += cards[idx].h + 22.0;
            }
            let box_h = (cur_y - box_y + 10.0).max(96.0);
            boundary_frame = Some((
                "ISOLATED / BOUNDARY PEERS".to_string(),
                Rect {
                    x: box_x,
                    y: box_y,
                    w: iso_col_w,
                    h: box_h,
                },
            ));
        } else {
            let start_y = total_h * 0.42;
            let mut cur_y = start_y;
            for &idx in &isolated_idx {
                cards[idx].cx = 36.0 + iso_col_w * 0.5;
                cards[idx].cy = cur_y;
                cur_y += cards[idx].h + 28.0;
            }
        }
    }

    // Route edges with perimeter anchoring and anti-piercing bow search
    let mut edges_draw = Vec::with_capacity(section.edges.len());
    for (ei, e) in section.edges.iter().enumerate() {
        let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str())) else {
            continue;
        };
        let pad = if style == AtlasStyle::Atlas { 2.0 } else { 5.0 };
        let a = anchor_on_rect(&cards[u], cards[v].cx, cards[v].cy, pad);
        let b = anchor_on_rect(&cards[v], cards[u].cx, cards[u].cy, pad);
        let bow = if ei % 2 == 0 { 14.0 } else { -14.0 };
        let (path_d, mid, pts) = curve_path_avoiding_nodes(
            a,
            b,
            &cards,
            u,
            v,
            bow,
            pad + 4.0,
            work_x1 + 12.0,
            total_h,
        );
        edges_draw.push(AtlasEdgeDraw {
            edge_idx: ei,
            from_id: e.from.clone(),
            to_id: e.to.clone(),
            label: e.label.clone().filter(|s| !s.trim().is_empty()),
            bidirectional: e.bidirectional == Some(true),
            dashed: e.dashed == Some(true) || e.dotted == Some(true),
            thick: e.thick == Some(true),
            cross_link: false,
            tree_root_stem: false,
            stroke_color: tc.edge.to_string(),
            path_d,
            pts,
            label_pos: e.label.as_ref().filter(|s| !s.trim().is_empty()).map(|_| mid),
            rank_from: cards[u].rank,
            rank_to: cards[v].rank,
        });
    }

    AtlasScene {
        width: total_w,
        height: total_h,
        cards,
        bands: Vec::new(),
        boundary_frame,
        edges: edges_draw,
        show_left_rail: false,
        is_mindmap: false,
    }
}

fn build_scene(
    section: &EditorialSection,
    style: AtlasStyle,
    tc: &ThemeColors,
) -> AtlasScene {
    let has_strata = section.nodes.iter().any(|n| n.rank_hint.is_some());
    if has_strata {
        build_stratified_scene(section, style, tc)
    } else if section.diagram_kind == Some(EditorialDiagramKind::Mindmap) {
        build_mindmap_scene(section, style, tc)
    } else {
        build_organic_semi_lattice_scene(section, style, tc)
    }
}

// ===========================================================================
// SVG + Excalidraw Emitters
// ===========================================================================

fn tapered_stem_path(p0: Point, p1: Point, p2: Point, p3: Point, r_start: f64, r_end: f64) -> String {
    let steps = 18usize;
    let mut top = Vec::with_capacity(steps + 1);
    let mut bot = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f64 / steps as f64;
        let mt = 1.0 - t;
        let x = mt.powi(3) * p0.x
            + 3.0 * mt * mt * t * p1.x
            + 3.0 * mt * t * t * p2.x
            + t.powi(3) * p3.x;
        let y = mt.powi(3) * p0.y
            + 3.0 * mt * mt * t * p1.y
            + 3.0 * mt * t * t * p2.y
            + t.powi(3) * p3.y;
        let tx = 3.0 * mt * mt * (p1.x - p0.x)
            + 6.0 * mt * t * (p2.x - p1.x)
            + 3.0 * t * t * (p3.x - p2.x);
        let ty = 3.0 * mt * mt * (p1.y - p0.y)
            + 6.0 * mt * t * (p2.y - p1.y)
            + 3.0 * t * t * (p3.y - p2.y);
        let tl = tx.hypot(ty).max(1.0);
        let nx = -ty / tl;
        let ny = tx / tl;
        let r = r_start * (1.0 - t) + r_end * t;
        top.push(format!("{},{}", fmt_num(x + nx * r), fmt_num(y + ny * r)));
        bot.push(format!("{},{}", fmt_num(x - nx * r), fmt_num(y - ny * r)));
    }
    bot.reverse();
    format!("M {} L {} Z", top.join(" L "), bot.join(" L "))
}

fn sanitize_marker_suffix(color: &str) -> String {
    color
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn build_atlas_section_svg(
    section: &EditorialSection,
    section_index: usize,
    slug_prefix: &str,
    options: SectionLayoutOptions<'_>,
    style: AtlasStyle,
) -> BuiltSvg {
    let tc = theme_colors(options.theme, style);
    let scene = build_scene(section, style, &tc);
    let root_id = format!("{slug_prefix}-{section_index}-svg");
    let w_s = fmt_num(scene.width);
    let h_s = fmt_num(scene.height);

    let mut out = Vec::<String>::new();
    let title_str = section.title.as_deref().unwrap_or("Diagram");
    let theme_attr = match options.theme {
        ThemeMode::Light => " data-theme=\"light\"",
        ThemeMode::Dark => " data-theme=\"dark\"",
        ThemeMode::Auto => "",
    };
    out.push(format!(
        "<svg id=\"{}\"{theme_attr} viewBox=\"0 0 {w_s} {h_s}\" width=\"{w_s}\" height=\"{h_s}\" style=\"background:{};font-family:{FONT_SANS}\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"{root_id}-title\">",
        esc_xml(&root_id),
        tc.paper
    ));
    out.push(format!(
        "<title id=\"{root_id}-title\">{}</title>",
        esc_xml(title_str)
    ));

    // CSS for hover focus (html_shell + standalone CSS motion)
    let mut css = format!(
        "#{root_id} .node {{ cursor: pointer; transition: opacity 130ms ease; }}\n\
         #{root_id} .edge, #{root_id} .edge-label {{ transition: opacity 130ms ease; }}\n\
         #{root_id}.is-hovering .node.is-dim {{ opacity: 0.22; }}\n\
         #{root_id}.is-hovering .edge.is-dim {{ opacity: 0.1; }}\n\
         #{root_id}.is-hovering .edge-label.is-dim {{ opacity: 0.12; }}"
    );
    if options.motion != MotionMode::Off {
        let layout_nodes: Vec<LayoutNode> = scene
            .cards
            .iter()
            .map(|c| LayoutNode {
                raw: section.nodes[c.node_idx].clone(),
                title_lines: c.title_lines.clone(),
                sub_lines: Vec::new(),
                rank: c.rank,
                order: c.node_idx,
                x: c.cx - c.w * 0.5,
                y: c.cy - c.h * 0.5,
                w: c.w,
                h: c.h,
                cx: c.cx,
                cy: c.cy,
            })
            .collect();
        let dummy_routes: Vec<EdgeRoute> = scene
            .edges
            .iter()
            .map(|ed| EdgeRoute {
                ce: ClassEdge {
                    idx: ed.edge_idx,
                    edge: section.edges[ed.edge_idx].clone(),
                    u_id: ed.from_id.clone(),
                    v_id: ed.to_id.clone(),
                    kind: EdgeKind::Adjacent,
                    short_label: ed.label.clone(),
                    label_text: ed.label.clone(),
                    pill_lines: None,
                    badge_list: Vec::new(),
                    pill_w: 0.0,
                    pill_h: 0.0,
                    bus_side: None,
                    bus_track: None,
                    bus_axis_coord: None,
                    bus_direct_from: false,
                    bus_direct_to: false,
                    bus_color_idx: None,
                    is_long_edge: false,
                    long_dir: None,
                    l_edge_mode: None,
                    l_cross_side: None,
                    min_r: ed.rank_from.min(ed.rank_to),
                    max_r: ed.rank_from.max(ed.rank_to),
                    gutter_idx: None,
                    same_rank_offset: None,
                    pair_order: None,
                },
                edge: EditorialEdge {
                    from: ed.from_id.clone(),
                    to: ed.to_id.clone(),
                    dashed: Some(ed.dashed),
                    ..Default::default()
                },
                short_label: ed.label.clone(),
                label_text: ed.label.clone(),
                pill_lines: None,
                badge_list: Vec::new(),
                pts: ed.pts.clone(),
                path_d: ed.path_d.clone(),
                segments: Vec::new(),
                label_box: None,
            })
            .collect();
        let motion_css = svg_motion_css(&root_id, options.motion, &layout_nodes, &dummy_routes);
        if !motion_css.is_empty() {
            css.push('\n');
            css.push_str(&motion_css);
        }
    }
    out.push(format!("<style>{css}</style>"));

    // Markers + card clipPaths
    let mut marker_colors: BTreeSet<String> = BTreeSet::new();
    for ed in &scene.edges {
        marker_colors.insert(ed.stroke_color.clone());
    }
    if marker_colors.is_empty() {
        marker_colors.insert(tc.edge.to_string());
    }
    out.push("<defs>".to_string());
    for col in &marker_colors {
        let suf = sanitize_marker_suffix(col);
        out.push(format!(
            "<marker id=\"{root_id}-arr-end-{suf}\" viewBox=\"0 0 7 7\" refX=\"6\" refY=\"3.5\" markerWidth=\"6.5\" markerHeight=\"6.5\" orient=\"auto\">\
             <path d=\"M 0 1 L 6.2 3.5 L 0 6 L 1.6 3.5 Z\" fill=\"{col}\" /></marker>"
        ));
        out.push(format!(
            "<marker id=\"{root_id}-arr-start-{suf}\" viewBox=\"0 0 7 7\" refX=\"1\" refY=\"3.5\" markerWidth=\"6.5\" markerHeight=\"6.5\" orient=\"auto\">\
             <path d=\"M 7 1 L 0.8 3.5 L 7 6 L 5.4 3.5 Z\" fill=\"{col}\" /></marker>"
        ));
    }
    if style == AtlasStyle::Atlas {
        for (ci, c) in scene.cards.iter().enumerate() {
            let x = c.cx - c.w * 0.5;
            let y = c.cy - c.h * 0.5;
            out.push(format!(
                "<clipPath id=\"{root_id}-clip-{ci}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" /></clipPath>",
                fmt_num(x),
                fmt_num(y),
                fmt_num(c.w),
                fmt_num(c.h)
            ));
        }
    }
    out.push("</defs>".to_string());

    // 1. Optional Horizontal Strata Bands & Left Rail Labels
    if scene.show_left_rail && !scene.bands.is_empty() {
        for b in &scene.bands {
            if style == AtlasStyle::Atlas {
                let bg = if b.index % 2 == 0 {
                    tc.paper
                } else {
                    tc.band_alt
                };
                out.push(format!(
                    "<rect x=\"0\" y=\"{}\" width=\"{w_s}\" height=\"{}\" fill=\"{bg}\" />",
                    fmt_num(b.top),
                    fmt_num(b.bottom - b.top)
                ));
                if b.index > 0 {
                    out.push(format!(
                        "<line x1=\"16\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 4\" />",
                        fmt_num(b.top),
                        fmt_num(scene.width - 16.0),
                        fmt_num(b.top),
                        tc.rule
                    ));
                }
                let cl = cluster_for(tc.dark, b.index);
                let title_lines = wrap_text(&b.title, 14, 3);
                let start_y = b.mid_y - (title_lines.len().saturating_sub(1) as f64) * 8.0 + 7.0;
                out.push(format!(
                    "<text x=\"20\" y=\"{}\" font-size=\"9.5\" font-weight=\"700\" letter-spacing=\"0.08em\" font-family=\"{FONT_MONO}\" fill=\"{}\">LEVEL {:02}</text>",
                    fmt_num(start_y - 16.0),
                    cl.bar,
                    b.index + 1
                ));
                let tspans: String = title_lines
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        format!(
                            "<tspan x=\"20\" y=\"{}\">{}</tspan>",
                            fmt_num(start_y + i as f64 * 16.0),
                            esc_xml(l)
                        )
                    })
                    .collect();
                out.push(format!(
                    "<text font-size=\"12.5\" font-weight=\"700\" fill=\"{}\">{tspans}</text>",
                    tc.ink
                ));
            } else {
                if b.index > 0 {
                    out.push(format!(
                        "<line x1=\"16\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 4\" />",
                        fmt_num(b.top),
                        fmt_num(scene.width - 16.0),
                        fmt_num(b.top),
                        tc.rule
                    ));
                }
                let title_lines = wrap_text(&b.title, 14, 3);
                let start_y = b.mid_y - (title_lines.len().saturating_sub(1) as f64) * 8.0 + 4.0;
                let tspans: String = title_lines
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        format!(
                            "<tspan x=\"20\" y=\"{}\">{}</tspan>",
                            fmt_num(start_y + i as f64 * 16.0),
                            esc_xml(l)
                        )
                    })
                    .collect();
                out.push(format!(
                    "<text font-size=\"13\" font-weight=\"700\" fill=\"{}\">{tspans}</text>",
                    tc.ink
                ));
            }
        }
    }

    // 2. Optional Boundary Peers Dashed Inset Box
    if let Some((ref label, rect)) = scene.boundary_frame {
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"12\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\" stroke-dasharray=\"4 4\" />",
            fmt_num(rect.x),
            fmt_num(rect.y),
            fmt_num(rect.w),
            fmt_num(rect.h),
            tc.boundary_box_fill,
            tc.boundary_box_stroke
        ));
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"9.5\" font-weight=\"700\" letter-spacing=\"0.08em\" font-family=\"{FONT_MONO}\" fill=\"{}\">{}</text>",
            fmt_num(rect.x + rect.w * 0.5),
            fmt_num(rect.y + 20.0),
            tc.muted,
            esc_xml(label)
        ));
    }

    // 3. Edges (calm direct curves with crossing paper halo)
    for ed in &scene.edges {
        let suf = sanitize_marker_suffix(&ed.stroke_color);
        let needs_arrow = !scene.is_mindmap || ed.cross_link;
        let m_end = if needs_arrow {
            format!(" marker-end=\"url(#{root_id}-arr-end-{suf})\"")
        } else {
            String::new()
        };
        let m_start = if needs_arrow && ed.bidirectional {
            format!(" marker-start=\"url(#{root_id}-arr-start-{suf})\"")
        } else {
            String::new()
        };
        let dash = if ed.dashed {
            " stroke-dasharray=\"4 3.5\""
        } else {
            ""
        };

        out.push(format!(
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\">",
            esc_xml(&ed.from_id),
            esc_xml(&ed.to_id)
        ));
        if ed.tree_root_stem && ed.pts.len() >= 2 {
            let p0 = ed.pts[0];
            let p3 = *ed.pts.last().unwrap();
            let dir = if p3.x >= p0.x { 1.0 } else { -1.0 };
            let stem_d = tapered_stem_path(
                p0,
                Point {
                    x: p0.x + dir * 60.0,
                    y: p0.y,
                },
                Point {
                    x: p3.x - dir * 55.0,
                    y: p3.y,
                },
                p3,
                4.4,
                1.4,
            );
            out.push(format!(
                "<path class=\"edge-stroke\" d=\"{stem_d}\" fill=\"{}\" />",
                ed.stroke_color
            ));
        } else {
            let stroke_w = if ed.thick {
                "2.2"
            } else if scene.is_mindmap && !ed.cross_link {
                "1.85"
            } else if style == AtlasStyle::OrganicInk {
                "1.35"
            } else {
                "1.25"
            };
            let opacity = if scene.show_left_rail && style == AtlasStyle::Atlas {
                "0.86"
            } else {
                "1"
            };
            out.push(format!(
                "<path d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"4\" stroke-linecap=\"round\" opacity=\"0.88\" />",
                ed.path_d, tc.paper
            ));
            out.push(format!(
                "<path class=\"edge-stroke\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{stroke_w}\" stroke-linecap=\"round\"{dash} opacity=\"{opacity}\"{m_end}{m_start} />",
                ed.path_d, ed.stroke_color
            ));
        }
        out.push("</g>".to_string());

        if let (Some(lbl), Some(lp)) = (ed.label.as_deref(), ed.label_pos) {
            let pw = ceil4(text_width(lbl, 10.5, false, 0.0) + 18.0).max(46.0);
            let ph = 20.0;
            let px = lp.x - pw * 0.5;
            let py = lp.y - ph * 0.5;
            out.push(format!(
                "<g class=\"edge-label\" data-from=\"{}\" data-to=\"{}\">",
                esc_xml(&ed.from_id),
                esc_xml(&ed.to_id)
            ));
            out.push(format!(
                "<rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"{}\" />",
                fmt_num(px),
                fmt_num(py),
                fmt_num(pw),
                fmt_num(ph),
                tc.pill_bg
            ));
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"500\" fill=\"{}\">{}</text>",
                fmt_num(lp.x),
                fmt_num(lp.y + 3.5),
                tc.pill_text,
                esc_xml(lbl)
            ));
            out.push("</g>".to_string());
        }
    }

    // 4. Cards / Nodes
    for (ci, c) in scene.cards.iter().enumerate() {
        let x = c.cx - c.w * 0.5;
        let y = c.cy - c.h * 0.5;
        out.push(format!(
            "<g class=\"node\" data-id=\"{}\">",
            esc_xml(&c.id)
        ));

        if style == AtlasStyle::Atlas {
            let cl = if c.isolated {
                if tc.dark {
                    DARK_BOUNDARY
                } else {
                    LIGHT_BOUNDARY
                }
            } else {
                cluster_for(tc.dark, c.cluster)
            };
            let dash = if c.isolated {
                " stroke-dasharray=\"4 3\""
            } else {
                ""
            };
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.15\"{dash} />",
                fmt_num(x),
                fmt_num(y),
                fmt_num(c.w),
                fmt_num(c.h),
                cl.fill,
                cl.stroke
            ));
            out.push(format!(
                "<g clip-path=\"url(#{root_id}-clip-{ci})\"><rect x=\"{}\" y=\"{}\" width=\"4.5\" height=\"{}\" fill=\"{}\" /></g>",
                fmt_num(x),
                fmt_num(y),
                fmt_num(c.h),
                cl.bar
            ));

            let tx = x + 14.0;
            let content_h = c.title_lines.len() as f64 * 15.0
                + if c.subtitle.is_some() { 15.0 } else { 0.0 };
            let first_y = c.cy - content_h * 0.5 + 11.5;
            let tspans: String = c
                .title_lines
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    format!(
                        "<tspan x=\"{}\" y=\"{}\">{}</tspan>",
                        fmt_num(tx),
                        fmt_num(first_y + i as f64 * 15.0),
                        esc_xml(l)
                    )
                })
                .collect();
            out.push(format!(
                "<text font-size=\"12\" font-weight=\"600\" fill=\"{}\">{tspans}</text>",
                cl.ink
            ));
            if let Some(ref sub) = c.subtitle {
                let sy = first_y + c.title_lines.len() as f64 * 15.0 + 1.0;
                out.push(format!(
                    "<text x=\"{}\" y=\"{}\" font-size=\"10.5\" font-weight=\"400\" fill=\"{}\">{}</text>",
                    fmt_num(tx),
                    fmt_num(sy),
                    cl.sub,
                    esc_xml(sub)
                ));
            }
        } else if scene.is_mindmap {
            if c.is_root {
                out.push(format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"20\" fill=\"{}\" />",
                    fmt_num(x),
                    fmt_num(y),
                    fmt_num(c.w),
                    fmt_num(c.h),
                    tc.root_pill_fill
                ));
                out.push(format!(
                    "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"13\" font-weight=\"700\" fill=\"{}\">{}</text>",
                    fmt_num(c.cx),
                    fmt_num(c.cy + 4.5),
                    tc.root_pill_text,
                    esc_xml(&c.title_lines.join(" "))
                ));
            } else {
                let is_branch = c.depth == 1;
                let line_y = c.cy + 10.0;
                out.push(format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"24\" rx=\"3\" fill=\"{}\" fill-opacity=\"0.92\" />",
                    fmt_num(x),
                    fmt_num(c.cy - 12.0),
                    fmt_num(c.w),
                    tc.paper
                ));
                out.push(format!(
                    "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"{}\" font-weight=\"{}\" fill=\"{}\">{}</text>",
                    fmt_num(c.cx),
                    fmt_num(c.cy + 4.0),
                    if is_branch { "12.5" } else { "11.5" },
                    if is_branch { "700" } else { "500" },
                    tc.ink,
                    esc_xml(&c.title_lines.join(" "))
                ));
                out.push(format!(
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" />",
                    fmt_num(x),
                    fmt_num(line_y),
                    fmt_num(x + c.w),
                    fmt_num(line_y),
                    if is_branch { tc.ink } else { tc.rule },
                    if is_branch { "2" } else { "1.2" }
                ));
            }
        } else {
            // OrganicInk frameless typography
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"{}\" fill-opacity=\"0.92\" />",
                fmt_num(x),
                fmt_num(y),
                fmt_num(c.w),
                fmt_num(c.h),
                tc.paper
            ));
            let content_h = c.title_lines.len() as f64 * 14.5
                + if c.subtitle.is_some() { 13.0 } else { 0.0 };
            let first_y = c.cy - content_h * 0.5 + 11.0;
            let tspans: String = c
                .title_lines
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    format!(
                        "<tspan x=\"{}\" y=\"{}\">{}</tspan>",
                        fmt_num(c.cx),
                        fmt_num(first_y + i as f64 * 14.5),
                        esc_xml(l)
                    )
                })
                .collect();
            out.push(format!(
                "<text text-anchor=\"middle\" font-size=\"12\" font-weight=\"600\" fill=\"{}\">{tspans}</text>",
                tc.ink
            ));
            if let Some(ref sub) = c.subtitle {
                let sy = first_y + c.title_lines.len() as f64 * 14.5 + 1.0;
                out.push(format!(
                    "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" font-size=\"10.5\" font-weight=\"400\" fill=\"{}\">{}</text>",
                    fmt_num(c.cx),
                    fmt_num(sy),
                    tc.muted,
                    esc_xml(sub)
                ));
            }
        }

        out.push("</g>".to_string());
    }

    out.push("</svg>".to_string());
    BuiltSvg {
        svg: out.join("\n"),
        width: scene.width,
        height: scene.height,
    }
}

pub fn layout_atlas_section<'a>(
    section: &'a EditorialSection,
    section_index: usize,
    slug_prefix: &'a str,
    options: SectionLayoutOptions<'a>,
    style: AtlasStyle,
) -> FinalizedSection<'a> {
    let tc = theme_colors(options.theme, style);
    let scene = build_scene(section, style, &tc);

    let all_nodes: Vec<LayoutNode> = scene
        .cards
        .iter()
        .map(|c| {
            let mut raw = section.nodes[c.node_idx].clone();
            if style == AtlasStyle::OrganicInk {
                raw.shape = Some(EditorialNodeShape::Plain);
            } else if raw.shape.is_none() || raw.shape == Some(EditorialNodeShape::Plain) {
                raw.shape = Some(EditorialNodeShape::Box);
            }
            if c.isolated && style == AtlasStyle::Atlas {
                raw.dashed = Some(true);
            }
            if raw.phase_color.is_none() {
                raw.phase_color = Some(match c.cluster % 6 {
                    0 => EditorialPhaseColor::Blue,
                    1 => EditorialPhaseColor::Orange,
                    2 => EditorialPhaseColor::Purple,
                    3 => EditorialPhaseColor::Yellow,
                    4 => EditorialPhaseColor::Teal,
                    _ => EditorialPhaseColor::Blue,
                });
            }
            let sub_lines = c
                .subtitle
                .as_ref()
                .map(|s| vec![s.clone()])
                .unwrap_or_default();
            LayoutNode {
                raw,
                title_lines: c.title_lines.clone(),
                sub_lines,
                rank: c.rank,
                order: c.node_idx,
                x: c.cx - c.w * 0.5,
                y: c.cy - c.h * 0.5,
                w: c.w,
                h: c.h,
                cx: c.cx,
                cy: c.cy,
            }
        })
        .collect();

    let mut zone_frames = Vec::new();
    if let Some((ref label, rect)) = scene.boundary_frame {
        zone_frames.push(super::types::ZoneFrame {
            title: label.clone(),
            full_path: label.clone(),
            depth: 0,
            rect,
        });
    }
    for b in &scene.bands {
        zone_frames.push(super::types::ZoneFrame {
            title: b.title.clone(),
            full_path: b.title.clone(),
            depth: 0,
            rect: Rect {
                x: 8.0,
                y: b.top,
                w: scene.width - 16.0,
                h: b.bottom - b.top,
            },
        });
    }

    let routes: Vec<EdgeRoute> = scene
        .edges
        .iter()
        .map(|ed| {
            let mut raw_edge = section.edges[ed.edge_idx].clone();
            if ed.dashed {
                raw_edge.dashed = Some(true);
            }
            let label_box = ed.label.as_deref().and_then(|lbl| {
                ed.label_pos.map(|lp| {
                    let pw = ceil4(text_width(lbl, 10.5, false, 0.0) + 18.0).max(46.0);
                    LabelBox {
                        x: lp.x - pw * 0.5,
                        y: lp.y - 10.0,
                        w: pw,
                        h: 20.0,
                        tx: lp.x,
                        ty: lp.y + 3.5,
                        bg: "pill",
                        inside_zone: false,
                        tick: None,
                    }
                })
            });
            EdgeRoute {
                ce: ClassEdge {
                    idx: ed.edge_idx,
                    edge: raw_edge.clone(),
                    u_id: ed.from_id.clone(),
                    v_id: ed.to_id.clone(),
                    kind: EdgeKind::Adjacent,
                    short_label: ed.label.clone(),
                    label_text: ed.label.clone(),
                    pill_lines: ed.label.as_ref().map(|l| vec![l.clone()]),
                    badge_list: Vec::new(),
                    pill_w: label_box.as_ref().map_or(0.0, |b| b.w),
                    pill_h: label_box.as_ref().map_or(0.0, |b| b.h),
                    bus_side: None,
                    bus_track: None,
                    bus_axis_coord: None,
                    bus_direct_from: false,
                    bus_direct_to: false,
                    bus_color_idx: None,
                    is_long_edge: false,
                    long_dir: None,
                    l_edge_mode: None,
                    l_cross_side: None,
                    min_r: ed.rank_from.min(ed.rank_to),
                    max_r: ed.rank_from.max(ed.rank_to),
                    gutter_idx: None,
                    same_rank_offset: None,
                    pair_order: None,
                },
                edge: raw_edge,
                short_label: ed.label.clone(),
                label_text: ed.label.clone(),
                pill_lines: ed.label.as_ref().map(|l| vec![l.clone()]),
                badge_list: Vec::new(),
                pts: ed.pts.clone(),
                path_d: ed.path_d.clone(),
                segments: Vec::<Seg>::new(),
                label_box,
            }
        })
        .collect();

    FinalizedSection {
        section,
        section_index,
        slug_prefix,
        theme: options.theme,
        profile: options.profile,
        dir: Direction::LR,
        bus_axis: BusAxis::Y,
        density: options.density,
        edge_style: EdgeStyle::Curved,
        motion: options.motion,
        all_nodes,
        zone_frames,
        max_zone_depth: 0,
        routes,
        port_coord: BTreeMap::new(),
        shift_x: 0.0,
        shift_y: 0.0,
        svg_w: scene.width,
        svg_h: scene.height,
        content_bottom: scene.height,
        legend_rows: Vec::new(),
        is_empty: section.nodes.is_empty(),
    }
}
