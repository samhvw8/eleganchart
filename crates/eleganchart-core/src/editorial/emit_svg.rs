use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::profiles::{EdgeStyle, LayoutDensity, MotionMode, ThemeMode, ThemeProfile};

use super::geometry::{
    ceil4, format_edge_path, push_num, rects_overlap, round4, segments_of, text_width, wrap_text,
    FONT_MONO, FONT_SANS,
};
use super::layout_util::{is_healthy_phase, seg_len, segs_bbox, GridIndex, SegGrid};
use super::theme::{
    resolve_legend_palette, resolve_node_palette, svg_motion_css, svg_theme_style, tone_palette,
};
use super::types::{
    Direction, EdgeKind, EdgeRoute, EditorialLegendItem, EditorialSection, EditorialTone,
    LabelBox, LayoutNode, LegendKind, LongDir, Point, Rect, Seg, TickLine, ZoneFrame,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusAxis {
    X,
    Y,
}

pub struct EmitParams<'a> {
    pub section: &'a EditorialSection,
    pub section_index: usize,
    pub slug_prefix: &'a str,
    pub theme: ThemeMode,
    pub profile: Option<&'a ThemeProfile>,
    pub dir: Direction,
    pub bus_axis: BusAxis,
    pub density: LayoutDensity,
    pub edge_style: EdgeStyle,
    pub motion: MotionMode,
    pub all_nodes: Vec<LayoutNode>,
    pub zone_frames: Vec<ZoneFrame>,
    pub max_zone_depth: usize,
    pub routes: Vec<EdgeRoute>,
    pub start_pc: Vec<Option<Point>>,
    pub margin_x: f64,
    pub margin_top: f64,
}

pub struct FinalizedSection<'a> {
    pub section: &'a EditorialSection,
    pub section_index: usize,
    pub slug_prefix: &'a str,
    pub theme: ThemeMode,
    pub profile: Option<&'a ThemeProfile>,
    pub dir: Direction,
    pub bus_axis: BusAxis,
    pub density: LayoutDensity,
    pub edge_style: EdgeStyle,
    pub motion: MotionMode,
    pub all_nodes: Vec<LayoutNode>,
    pub zone_frames: Vec<ZoneFrame>,
    pub max_zone_depth: usize,
    pub routes: Vec<EdgeRoute>,
    pub start_pc: Vec<Option<Point>>,
    pub shift_x: f64,
    pub shift_y: f64,
    pub svg_w: f64,
    pub svg_h: f64,
    pub content_bottom: f64,
    pub legend_rows: Vec<(&'a EditorialLegendItem, f64, usize)>,
    pub is_empty: bool,
}

pub fn empty_finalized_section<'a>(
    section: &'a EditorialSection,
    section_index: usize,
    slug_prefix: &'a str,
    theme: ThemeMode,
    profile: Option<&'a ThemeProfile>,
    density: LayoutDensity,
    edge_style: EdgeStyle,
    motion: MotionMode,
) -> FinalizedSection<'a> {
    FinalizedSection {
        section,
        section_index,
        slug_prefix,
        theme,
        profile,
        dir: section.direction,
        bus_axis: BusAxis::Y,
        density,
        edge_style,
        motion,
        all_nodes: Vec::new(),
        zone_frames: Vec::new(),
        max_zone_depth: 0,
        routes: Vec::new(),
        start_pc: Vec::new(),
        shift_x: 0.0,
        shift_y: 0.0,
        svg_w: 600.0,
        svg_h: 160.0,
        content_bottom: 160.0,
        legend_rows: Vec::new(),
        is_empty: true,
    }
}

pub struct BuiltSvg {
    pub svg: String,
    pub width: f64,
    pub height: f64,
}

enum HeaderMeta {
    Stage {
        badge: String,
        badge_w: f64,
        rest_lines: Vec<String>,
        chip_x: f64,
        chip_y: f64,
        chip_w: f64,
        chip_h: f64,
    },
    Zone {
        lines: Vec<String>,
        chip_x: f64,
        chip_y: f64,
        chip_w: f64,
        chip_h: f64,
    },
}

impl HeaderMeta {
    fn rect(&self) -> Rect {
        match self {
            HeaderMeta::Stage {
                chip_x,
                chip_y,
                chip_w,
                chip_h,
                ..
            }
            | HeaderMeta::Zone {
                chip_x,
                chip_y,
                chip_w,
                chip_h,
                ..
            } => Rect {
                x: *chip_x,
                y: *chip_y,
                w: *chip_w,
                h: *chip_h,
            },
        }
    }
}

fn parse_stage_title(title: &str) -> Option<(String, String)> {
    let bytes = title.as_bytes();
    if bytes.len() < 7 {
        return None;
    }
    if !title[..5].eq_ignore_ascii_case("stage") {
        return None;
    }
    let mut i = 5;
    let ws_start = i;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i == ws_start {
        return None;
    }
    let dig_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == dig_start {
        return None;
    }
    let badge = title[..i].to_uppercase();
    let rest = title[i..].trim();
    if rest.is_empty() {
        return Some((badge, String::new()));
    }
    let mut rest_chars = rest.chars();
    if rest_chars.next() == Some('·') {
        let after = rest_chars.as_str().trim();
        return Some((badge, after.to_string()));
    }
    None
}

fn zone_header_lines(title: &str, rect_w: f64, reserve_px: f64) -> Vec<String> {
    let upper = title.to_uppercase();
    let max_cols = 14usize.max(((rect_w - reserve_px) / 6.2).floor().max(0.0) as usize);
    if upper.chars().count() > max_cols {
        wrap_text(&upper, max_cols, 2)
    } else {
        vec![upper]
    }
}

fn build_zone_header_meta(z: &ZoneFrame, max_zone_depth: usize) -> HeaderMeta {
    let chip_x = z.rect.x + 10.0;
    let chip_y = z.rect.y + 6.0;
    if let Some((badge, rest_raw)) = parse_stage_title(&z.title) {
        let badge_w = ceil4(text_width(&badge, 8.5, true, 0.08) + 12.0);
        let rest_lines = if !rest_raw.is_empty() {
            zone_header_lines(&rest_raw, z.rect.w, badge_w + 40.0)
        } else {
            Vec::new()
        };
        let font_size = if rest_lines.len() > 1 { 8.0 } else { 8.5 };
        let max_rest_w = rest_lines
            .iter()
            .map(|l| text_width(l, font_size, true, 0.09))
            .fold(0.0_f64, f64::max);
        let raw_w = ceil4(
            badge_w
                + if !rest_lines.is_empty() {
                    10.0 + max_rest_w + 10.0
                } else {
                    6.0
                },
        );
        let chip_w = (z.rect.w - 20.0).min(raw_w);
        let chip_h = if rest_lines.len() > 1 { 26.0 } else { 20.0 };
        return HeaderMeta::Stage {
            badge,
            badge_w,
            rest_lines,
            chip_x,
            chip_y,
            chip_w,
            chip_h,
        };
    }
    let reserve = if max_zone_depth >= 2 { 62.0 } else { 36.0 };
    let lines = zone_header_lines(&z.title, z.rect.w, reserve);
    let font_size = if lines.len() > 1 { 8.0 } else { 9.0 };
    let max_lw = lines
        .iter()
        .map(|l| text_width(l, font_size, true, 0.1))
        .fold(0.0_f64, f64::max);
    let raw_w = ceil4(max_lw + if max_zone_depth >= 2 { 42.0 } else { 20.0 });
    let chip_w = (z.rect.w - 20.0).min(raw_w);
    let chip_h = if lines.len() > 1 { 26.0 } else { 20.0 };
    HeaderMeta::Zone {
        lines,
        chip_x,
        chip_y,
        chip_w,
        chip_h,
    }
}

fn dist_point_to_seg(px: f64, py: f64, s: Seg) -> f64 {
    let dx = s.x2 - s.x1;
    let dy = s.y2 - s.y1;
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return (px - s.x1).hypot(py - s.y1);
    }
    let t = (((px - s.x1) * dx + (py - s.y1) * dy) / len2).clamp(0.0, 1.0);
    (px - (s.x1 + t * dx)).hypot(py - (s.y1 + t * dy))
}

pub fn finalize_section<'a>(params: EmitParams<'a>) -> FinalizedSection<'a> {
    let section = params.section;
    let section_index = params.section_index;
    let slug_prefix = params.slug_prefix;
    let dir = params.dir;
    let bus_axis = params.bus_axis;
    let density = params.density;
    let edge_style = params.edge_style;
    let mut all_nodes = params.all_nodes;
    let mut zone_frames = params.zone_frames;
    let max_zone_depth = params.max_zone_depth;
    let mut routes = params.routes;
    let start_pc = params.start_pc;
    let margin_x = params.margin_x;
    let margin_top = params.margin_top;

    let start_count = all_nodes.iter().filter(|n| n.raw.start == Some(true)).count();
    let box_min_x = all_nodes
        .iter()
        .map(|n| n.x)
        .chain(zone_frames.iter().map(|z| z.rect.x))
        .fold(f64::INFINITY, f64::min);
    let box_min_y = all_nodes
        .iter()
        .map(|n| n.y)
        .chain(zone_frames.iter().map(|z| z.rect.y))
        .fold(f64::INFINITY, f64::min);
    let box_max_x = all_nodes
        .iter()
        .map(|n| n.x + n.w)
        .chain(zone_frames.iter().map(|z| z.rect.x + z.rect.w))
        .fold(f64::NEG_INFINITY, f64::max);
    let box_max_y = all_nodes
        .iter()
        .map(|n| n.y + n.h)
        .chain(zone_frames.iter().map(|z| z.rect.y + z.rect.h))
        .fold(f64::NEG_INFINITY, f64::max);

    let mut placed_masks: Vec<Rect> = Vec::new();
    let mut all_node_rects: Vec<Rect> = all_nodes
        .iter()
        .map(|n| Rect {
            x: n.x,
            y: n.y,
            w: n.w,
            h: n.h,
        })
        .collect();
    let zone_header_rects: Vec<Rect> = zone_frames
        .iter()
        .map(|z| {
            let r = build_zone_header_meta(z, max_zone_depth).rect();
            Rect {
                x: r.x - 2.0,
                y: r.y - 2.0,
                w: r.w + 4.0,
                h: r.h + 4.0,
            }
        })
        .collect();

    let route_bboxes: Vec<Rect> = routes.iter().map(|r| segs_bbox(&r.segments)).collect();
    let mut g_min_x = box_min_x;
    let mut g_min_y = box_min_y;
    let mut g_max_x = box_max_x;
    let mut g_max_y = box_max_y;
    for &rb in &route_bboxes {
        if rb.w >= 0.0 {
            g_min_x = g_min_x.min(rb.x);
            g_min_y = g_min_y.min(rb.y);
            g_max_x = g_max_x.max(rb.x + rb.w);
            g_max_y = g_max_y.max(rb.y + rb.h);
        }
    }
    let mut node_grid = GridIndex::from_rects(&all_node_rects);
    let route_segs_vec: Vec<Vec<Seg>> = routes.iter().map(|r| r.segments.clone()).collect();
    let route_seg_grid = SegGrid::from_all_segs(&route_segs_vec, &route_bboxes);
    let mut route_seen_buf: Vec<u32> = Vec::with_capacity(16);
    let mut placed_grid = GridIndex::new(g_min_x, g_min_y, g_max_x, g_max_y, routes.len());

    let is_inside_zone = |r: Rect, frames: &[ZoneFrame]| -> bool {
        frames.iter().any(|z| {
            r.x >= z.rect.x
                && r.y >= z.rect.y
                && r.x + r.w <= z.rect.x + z.rect.w
                && r.y + r.h <= z.rect.y + z.rect.h
        })
    };

    let prio = |k: EdgeKind| -> usize {
        match k {
            EdgeKind::SelfLoop => 0,
            EdgeKind::Bus => 1,
            EdgeKind::SameRankAdjacent => 2,
            EdgeKind::SameRankNonAdjacent | EdgeKind::Adjacent => 3,
        }
    };
    let mut label_order: Vec<usize> = (0..routes.len()).collect();
    label_order.sort_by(|&ai, &bi| {
        let a = &routes[ai];
        let b = &routes[bi];
        prio(a.ce.kind)
            .cmp(&prio(b.ce.kind))
            .then_with(|| b.ce.pill_w.total_cmp(&a.ce.pill_w))
            .then_with(|| ai.cmp(&bi))
    });

    for ri in label_order {
        if routes[ri].ce.short_label.is_none() {
            continue;
        }
        let mw = routes[ri].ce.pill_w;
        let mh = routes[ri].ce.pill_h;
        let kind = routes[ri].ce.kind;
        let bus_axis_coord = routes[ri].ce.bus_axis_coord;

        struct SegCand {
            seg: Seg,
            seg_idx: usize,
            len: f64,
            is_horiz: bool,
            score: f64,
        }

        let mut sorted_segs: Vec<SegCand> = routes[ri]
            .segments
            .iter()
            .enumerate()
            .map(|(seg_idx, &seg)| {
                let is_horiz = seg.y1 == seg.y2;
                let len = seg_len(seg);
                let is_bus_highway = kind == EdgeKind::Bus
                    && bus_axis_coord.is_some_and(|coord| match bus_axis {
                        BusAxis::Y => seg.y1 == seg.y2 && (seg.y1 - coord).abs() < 1.0,
                        BusAxis::X => seg.x1 == seg.x2 && (seg.x1 - coord).abs() < 1.0,
                    });
                let is_self_top = kind == EdgeKind::SelfLoop && seg_idx == 1;
                let fits_horiz = is_horiz && len >= mw + 16.0;
                let score = if is_bus_highway || is_self_top {
                    10000.0
                } else {
                    0.0
                } + if fits_horiz {
                    2000.0
                } else if is_horiz {
                    400.0
                } else {
                    800.0
                } + len;
                SegCand {
                    seg,
                    seg_idx,
                    len,
                    is_horiz,
                    score,
                }
            })
            .collect();
        sorted_segs.sort_by(|a, b| b.score.total_cmp(&a.score));

        let fracs = [0.5, 0.44, 0.56, 0.36, 0.64, 0.28, 0.72, 0.2, 0.8];
        let mut strict_cands: Vec<(Rect, u8)> = Vec::new();
        let mut relaxed_cands: Vec<(Rect, usize, u8)> = Vec::new();
        let seg_count = routes[ri].segments.len();

        for item in &sorted_segs {
            if item.len < 24.0 {
                continue;
            }
            let is_last_seg = item.seg_idx + 1 == seg_count;
            let is_self_bar = kind == EdgeKind::SelfLoop && item.seg_idx == 1;
            let x_shifts: &[f64] = if is_self_bar {
                &[0.0, -12.0, 12.0, -24.0, 24.0, -36.0, 36.0, -48.0, 48.0, -60.0, 60.0]
            } else {
                &[0.0]
            };

            for &raw_t in &fracs {
                let t = if is_last_seg && raw_t > 0.72 {
                    0.72
                } else {
                    raw_t
                };
                for &shift in x_shifts {
                    let cx = round4(item.seg.x1 + (item.seg.x2 - item.seg.x1) * t + shift);
                    let cy = round4(item.seg.y1 + (item.seg.y2 - item.seg.y1) * t);
                    let cand = Rect {
                        x: round4(cx - mw / 2.0),
                        y: round4(cy - mh / 2.0),
                        w: mw,
                        h: mh,
                    };
                    if node_grid.any_rect_overlap(cand, 10.0, &all_node_rects) {
                        continue;
                    }
                    if zone_header_rects
                        .iter()
                        .any(|&zh| rects_overlap(cand, zh, 3.0))
                    {
                        continue;
                    }
                    if placed_grid.any_rect_overlap(cand, 6.0, &placed_masks) {
                        continue;
                    }
                    let near_penalty = if node_grid.any_rect_overlap(cand, 14.0, &all_node_rects) {
                        1
                    } else {
                        0
                    };
                    let other_edge_hits =
                        route_seg_grid.count_route_hits_rect(cand, 3.0, ri, &mut route_seen_buf);
                    if other_edge_hits == 0
                        && (!item.is_horiz || item.len >= mw + 8.0 || kind == EdgeKind::SelfLoop)
                    {
                        strict_cands.push((cand, near_penalty));
                    } else {
                        relaxed_cands.push((cand, other_edge_hits, near_penalty));
                    }
                }
            }
        }

        let mut chosen: Option<Rect> = None;
        let mut chosen_tick: Option<TickLine> = None;
        if !strict_cands.is_empty() {
            strict_cands.sort_by(|a, b| a.1.cmp(&b.1));
            chosen = Some(strict_cands[0].0);
        }

        if chosen.is_none() {
            let half_w8 = round4(mw / 2.0 + 8.0);
            let half_w14 = round4(mw / 2.0 + 14.0);
            let horiz_p0 = [-14.0, 14.0, -20.0, 20.0];
            let horiz_p1 = [-14.0, 14.0, -20.0, 20.0, -28.0, 28.0, -36.0, 36.0];
            let vert_p0 = [-half_w8, half_w8, -14.0, 14.0, -22.0, 22.0];
            let vert_p1 = [-half_w8, half_w8, -14.0, 14.0, -22.0, 22.0, -half_w14, half_w14];
            let tiers: [(f64, &[f64], &[f64], &[f64]); 2] = [
                (8.0, &[0.5, 0.4, 0.6, 0.3, 0.7], &horiz_p0, &vert_p0),
                (5.0, &[0.5, 0.4, 0.6, 0.3, 0.7, 0.22, 0.78, 0.15, 0.85], &horiz_p1, &vert_p1),
            ];
            'perp_tiers: for (node_pad, t_cands, horiz_perps, vert_perps) in &tiers {
                for item in &sorted_segs {
                    if item.len < 24.0 {
                        continue;
                    }
                    let perps = if item.is_horiz {
                        *horiz_perps
                    } else {
                        *vert_perps
                    };
                    for &t in *t_cands {
                        let bx = item.seg.x1 + (item.seg.x2 - item.seg.x1) * t;
                        let by = item.seg.y1 + (item.seg.y2 - item.seg.y1) * t;
                        for &perp in perps {
                            let cx = round4(if item.is_horiz { bx } else { bx + perp });
                            let cy = round4(if item.is_horiz { by + perp } else { by });
                            let cand = Rect {
                                x: round4(cx - mw / 2.0),
                                y: round4(cy - mh / 2.0),
                                w: mw,
                                h: mh,
                            };
                            if node_grid.any_rect_overlap(cand, *node_pad, &all_node_rects) {
                                continue;
                            }
                            if zone_header_rects
                                .iter()
                                .any(|&zh| rects_overlap(cand, zh, 3.0))
                            {
                                continue;
                            }
                            if placed_grid.any_rect_overlap(cand, 5.0, &placed_masks) {
                                continue;
                            }
                            if route_seg_grid.any_route_hit_rect(cand, 3.0, ri) {
                                continue;
                            }
                            let mut tick: Option<TickLine> = None;
                            if !item.is_horiz && (cx - bx).abs() > mw / 2.0 + 1.0 {
                                let near_x = if cx > bx { cand.x } else { cand.x + cand.w };
                                let tick_seg = TickLine {
                                    x1: round4(bx),
                                    y1: round4(cy),
                                    x2: round4(near_x),
                                    y2: round4(cy),
                                };
                                let tick_rect = Rect {
                                    x: tick_seg.x1.min(tick_seg.x2) - 1.0,
                                    y: tick_seg.y1 - 2.0,
                                    w: (tick_seg.x2 - tick_seg.x1).abs() + 2.0,
                                    h: 4.0,
                                };
                                if route_seg_grid.any_route_hit_rect(tick_rect, 1.0, ri) {
                                    continue;
                                }
                                tick = Some(tick_seg);
                            } else if item.is_horiz && (cy - by).abs() > mh / 2.0 + 4.0 {
                                let near_y = if cy > by { cand.y } else { cand.y + cand.h };
                                let tick_seg = TickLine {
                                    x1: round4(bx),
                                    y1: round4(by),
                                    x2: round4(bx),
                                    y2: round4(near_y),
                                };
                                let tick_rect = Rect {
                                    x: tick_seg.x1 - 2.0,
                                    y: tick_seg.y1.min(tick_seg.y2) - 1.0,
                                    w: 4.0,
                                    h: (tick_seg.y2 - tick_seg.y1).abs() + 2.0,
                                };
                                if route_seg_grid.any_route_hit_rect(tick_rect, 1.0, ri) {
                                    continue;
                                }
                                tick = Some(tick_seg);
                            }
                            chosen = Some(cand);
                            chosen_tick = tick;
                            break 'perp_tiers;
                        }
                    }
                }
            }
        }

        if chosen.is_none() && !sorted_segs.is_empty() {
            let anchor = sorted_segs[0].seg;
            let ax = round4((anchor.x1 + anchor.x2) / 2.0);
            let ay = round4((anchor.y1 + anchor.y2) / 2.0);
            let dy_tight = [
                0.0, -14.0, 14.0, -26.0, 26.0, -38.0, 38.0, -52.0, 52.0, -68.0, 68.0, -88.0, 88.0,
            ];
            let dx_tight = [0.0, -24.0, 24.0, -48.0, 48.0, -76.0, 76.0];
            'fallback_tight_clean: for &dy in &dy_tight {
                for &dx in &dx_tight {
                    let cand = Rect {
                        x: round4(ax + dx - mw / 2.0),
                        y: round4(ay + dy - mh / 2.0),
                        w: mw,
                        h: mh,
                    };
                    if !node_grid.any_rect_overlap(cand, 4.0, &all_node_rects)
                        && !zone_header_rects
                            .iter()
                            .any(|&zh| rects_overlap(cand, zh, 2.0))
                        && !placed_grid.any_rect_overlap(cand, 4.0, &placed_masks)
                        && !route_seg_grid.any_route_hit_rect(cand, 3.0, ri)
                    {
                        chosen = Some(cand);
                        break 'fallback_tight_clean;
                    }
                }
            }
        }

        if chosen.is_none() && !relaxed_cands.is_empty() {
            relaxed_cands.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));
            chosen = Some(relaxed_cands[0].0);
        }

        if chosen.is_none() && !sorted_segs.is_empty() {
            let anchor = sorted_segs[0].seg;
            let ax = round4((anchor.x1 + anchor.x2) / 2.0);
            let ay = round4((anchor.y1 + anchor.y2) / 2.0);
            let dy_cands = [
                -112.0, 112.0, -140.0, 140.0, 0.0, -14.0, 14.0, -26.0, 26.0, -38.0, 38.0, -52.0,
                52.0, -68.0, 68.0, -88.0, 88.0,
            ];
            let dx_cands = [
                -108.0, 108.0, -140.0, 140.0, 0.0, -24.0, 24.0, -48.0, 48.0, -76.0, 76.0,
            ];
            'fallback_outer_clean: for &dy in &dy_cands {
                for &dx in &dx_cands {
                    let cand = Rect {
                        x: round4(ax + dx - mw / 2.0),
                        y: round4(ay + dy - mh / 2.0),
                        w: mw,
                        h: mh,
                    };
                    if !node_grid.any_rect_overlap(cand, 4.0, &all_node_rects)
                        && !zone_header_rects
                            .iter()
                            .any(|&zh| rects_overlap(cand, zh, 2.0))
                        && !placed_grid.any_rect_overlap(cand, 4.0, &placed_masks)
                        && !route_seg_grid.any_route_hit_rect(cand, 3.0, ri)
                    {
                        chosen = Some(cand);
                        break 'fallback_outer_clean;
                    }
                }
            }
            if chosen.is_none() {
                let dy_all = [
                    0.0, -14.0, 14.0, -26.0, 26.0, -38.0, 38.0, -52.0, 52.0, -68.0, 68.0, -88.0,
                    88.0, -112.0, 112.0, -140.0, 140.0,
                ];
                let dx_all = [
                    0.0, -24.0, 24.0, -48.0, 48.0, -76.0, 76.0, -108.0, 108.0, -140.0, 140.0,
                ];
                'fallback_outer: for &dy in &dy_all {
                    for &dx in &dx_all {
                        let cand = Rect {
                            x: round4(ax + dx - mw / 2.0),
                            y: round4(ay + dy - mh / 2.0),
                            w: mw,
                            h: mh,
                        };
                        if !node_grid.any_rect_overlap(cand, 4.0, &all_node_rects)
                            && !zone_header_rects
                                .iter()
                                .any(|&zh| rects_overlap(cand, zh, 2.0))
                            && !placed_grid.any_rect_overlap(cand, 4.0, &placed_masks)
                        {
                            chosen = Some(cand);
                            break 'fallback_outer;
                        }
                    }
                }
            }
            if chosen.is_none() {
                let dy_wide = [
                    0.0, -18.0, 18.0, -36.0, 36.0, -56.0, 56.0, -80.0, 80.0, -110.0, 110.0,
                    -145.0, 145.0, -180.0, 180.0,
                ];
                let dx_wide = [
                    0.0, -28.0, 28.0, -56.0, 56.0, -90.0, 90.0, -135.0, 135.0, -180.0, 180.0,
                ];
                'fallback_relaxed: for &dy in &dy_wide {
                    for &dx in &dx_wide {
                        let cand = Rect {
                            x: round4(ax + dx - mw / 2.0),
                            y: round4(ay + dy - mh / 2.0),
                            w: mw,
                            h: mh,
                        };
                        if !node_grid.any_rect_overlap(cand, 1.5, &all_node_rects)
                            && !placed_grid.any_rect_overlap(cand, 1.5, &placed_masks)
                        {
                            chosen = Some(cand);
                            break 'fallback_relaxed;
                        }
                    }
                }
            }
            if chosen.is_none() {
                chosen = Some(Rect {
                    x: round4(ax - mw / 2.0),
                    y: round4(ay - mh / 2.0),
                    w: mw,
                    h: mh,
                });
            }
        }

        if let Some(ch) = chosen {
            let idx = placed_masks.len();
            placed_masks.push(ch);
            placed_grid.insert(idx, ch);
            let in_zone = is_inside_zone(ch, &zone_frames);
            routes[ri].label_box = Some(LabelBox {
                x: ch.x,
                y: ch.y,
                w: ch.w,
                h: ch.h,
                tx: round4(ch.x + ch.w / 2.0),
                ty: ch.y + 14.5,
                bg: if in_zone {
                    "var(--sc-pill-zone-bg)"
                } else {
                    "var(--sc-pill-bg)"
                },
                inside_zone: in_zone,
                tick: chosen_tick,
            });
        }
    }

    let mut min_all_x = box_min_x.min(box_max_x);
    let mut max_all_x = box_min_x.max(box_max_x);
    let mut min_all_y = box_min_y.min(box_max_y);
    let mut max_all_y = box_min_y.max(box_max_y);
    for r in &routes {
        for s in &r.segments {
            min_all_x = min_all_x.min(s.x1).min(s.x2);
            max_all_x = max_all_x.max(s.x1).max(s.x2);
            min_all_y = min_all_y.min(s.y1).min(s.y2);
            max_all_y = max_all_y.max(s.y1).max(s.y2);
        }
    }
    for m in &placed_masks {
        min_all_x = min_all_x.min(m.x).min(m.x + m.w);
        max_all_x = max_all_x.max(m.x).max(m.x + m.w);
        min_all_y = min_all_y.min(m.y).min(m.y + m.h);
        max_all_y = max_all_y.max(m.y).max(m.y + m.h);
    }

    let start_pad_left = if dir == Direction::LR && start_count > 0 {
        34.0
    } else {
        0.0
    };
    let start_pad_top = if dir == Direction::TD && start_count > 0 {
        30.0
    } else {
        0.0
    };

    min_all_x -= start_pad_left;
    min_all_y -= start_pad_top;

    let shift_x = ceil4(margin_x - min_all_x);
    let shift_y = ceil4(margin_top - min_all_y);

    for (n, nr) in all_nodes.iter_mut().zip(all_node_rects.iter_mut()) {
        n.x += shift_x;
        n.y += shift_y;
        n.cx += shift_x;
        n.cy += shift_y;
        nr.x += shift_x;
        nr.y += shift_y;
    }
    for z in &mut zone_frames {
        z.rect.x += shift_x;
        z.rect.y += shift_y;
    }
    for r in &mut routes {
        for p in &mut r.pts {
            p.x += shift_x;
            p.y += shift_y;
        }
        r.segments = segments_of(&r.pts);
        let radius = if r.ce.kind == EdgeKind::Bus {
            8.0 + ((r.ce.bus_track.unwrap_or(0) * 4) as f64).min(8.0)
        } else if r.ce.kind == EdgeKind::SelfLoop {
            12.0
        } else {
            10.0
        };
        r.path_d = format_edge_path(&r.pts, edge_style, radius);
        if let Some(ref mut lb) = r.label_box {
            lb.x += shift_x;
            lb.y += shift_y;
            lb.tx += shift_x;
            lb.ty += shift_y;
            if let Some(ref mut tick) = lb.tick {
                tick.x1 += shift_x;
                tick.y1 += shift_y;
                tick.x2 += shift_x;
                tick.y2 += shift_y;
            }
        }
    }

    let content_right = ceil4(max_all_x + shift_x + margin_x);
    let pad_bottom = match density {
        LayoutDensity::Compact => 20.0,
        LayoutDensity::Spacious => 36.0,
        LayoutDensity::Balanced => 28.0,
    };
    let content_bottom = ceil4(max_all_y + shift_y + pad_bottom);
    let min_w: f64 = if density == LayoutDensity::Compact {
        560.0
    } else {
        760.0
    };
    let svg_w = min_w.max(content_right);

    let legend_pad_x = 28.0;
    let legend_start_x = 96.0;
    let legend_max_x = svg_w - legend_pad_x;
    let mut legend_rows: Vec<(&EditorialLegendItem, f64, usize)> = Vec::new();
    let mut lx = legend_start_x;
    let mut lrow = 0usize;
    for item in &section.legend {
        let lw = ceil4(text_width(&item.label, 10.5, false, 0.0));
        let item_w = 28.0 + lw + 22.0;
        if lx > legend_start_x && lx + item_w > legend_max_x {
            lx = legend_start_x;
            lrow += 1;
        }
        legend_rows.push((item, lx, lrow));
        lx += item_w;
    }
    let legend_row_count = if section.legend.is_empty() {
        0
    } else {
        lrow + 1
    };
    let legend_height = if legend_row_count > 0 {
        22.0 + (legend_row_count as f64) * 26.0 + 12.0
    } else {
        20.0
    };
    let svg_h = content_bottom + legend_height;

    FinalizedSection {
        section,
        section_index,
        slug_prefix,
        theme: params.theme,
        profile: params.profile,
        dir,
        bus_axis,
        density,
        edge_style,
        motion: params.motion,
        all_nodes,
        zone_frames,
        max_zone_depth,
        routes,
        start_pc,
        shift_x,
        shift_y,
        svg_w,
        svg_h,
        content_bottom,
        legend_rows,
        is_empty: false,
    }
}

#[inline]
fn push_esc_xml(out: &mut String, s: &str) {
    let bytes = s.as_bytes();
    let mut last = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        let repl = match b {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            b'\'' => "&#39;",
            _ => continue,
        };
        if i > last {
            out.push_str(&s[last..i]);
        }
        out.push_str(repl);
        last = i + 1;
    }
    if last < s.len() {
        out.push_str(&s[last..]);
    }
}

#[inline]
fn push_esc_joined(out: &mut String, items: &[String], sep: &str) {
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        push_esc_xml(out, item);
    }
}

#[inline]
fn push_box_attrs(out: &mut String, n: &LayoutNode) {
    out.push_str("data-x=\"");
    push_num(out, n.x);
    out.push_str("\" data-y=\"");
    push_num(out, n.y);
    out.push_str("\" data-w=\"");
    push_num(out, n.w);
    out.push_str("\" data-h=\"");
    push_num(out, n.h);
    out.push('"');
}

#[inline]
fn push_tone_stroke(out: &mut String, tone: EditorialTone, use_bus_hue: bool, bus_idx: Option<usize>, is_back_edge: bool) {
    match tone {
        EditorialTone::Focal => out.push_str("var(--sc-tone-focal-stroke)"),
        EditorialTone::Link => out.push_str("var(--sc-tone-link-stroke)"),
        EditorialTone::Warn => out.push_str("var(--sc-tone-warn-stroke)"),
        _ if use_bus_hue => {
            let _ = write!(out, "var(--sc-bus-{})", bus_idx.unwrap());
        }
        _ if is_back_edge => out.push_str("var(--sc-edge-back)"),
        _ => out.push_str("var(--sc-edge)"),
    }
}

#[inline]
fn push_marker_id(out: &mut String, m_prefix: &str, kind: &str, tone: EditorialTone, use_bus_hue: bool, bus_idx: Option<usize>, is_back_edge: bool) {
    out.push_str(m_prefix);
    out.push_str(kind);
    match tone {
        EditorialTone::Focal => out.push_str("-focal"),
        EditorialTone::Link => out.push_str("-link"),
        EditorialTone::Warn => out.push_str("-warn"),
        _ if use_bus_hue => {
            let _ = write!(out, "-bus-{}", bus_idx.unwrap());
        }
        _ if is_back_edge => out.push_str("-back"),
        _ => {}
    }
}

pub fn emit_section_svg(fin: FinalizedSection<'_>) -> BuiltSvg {
    let section = fin.section;
    let section_index = fin.section_index;
    let slug_prefix = fin.slug_prefix;
    if fin.is_empty {
        return BuiltSvg {
            svg: format!(
                "<svg id=\"{slug_prefix}-{section_index}-svg\" viewBox=\"0 0 600 160\" width=\"600\" height=\"160\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\"/></svg>"
            ),
            width: 600.0,
            height: 160.0,
        };
    }

    let dir = fin.dir;
    let all_nodes = fin.all_nodes;
    let zone_frames = fin.zone_frames;
    let max_zone_depth = fin.max_zone_depth;
    let routes = fin.routes;
    let start_pc = fin.start_pc;
    let shift_x = fin.shift_x;
    let shift_y = fin.shift_y;
    let svg_w = fin.svg_w;
    let svg_h = fin.svg_h;
    let content_bottom = fin.content_bottom;
    let legend_rows = fin.legend_rows;

    let mut node_rank: BTreeMap<&str, usize> = BTreeMap::new();
    for n in &all_nodes {
        node_rank.insert(n.raw.id.as_str(), n.rank);
    }

    let root_id = format!("{slug_prefix}-{section_index}-svg");
    let title_id = format!("{slug_prefix}-{section_index}-title");
    let desc_id = format!("{slug_prefix}-{section_index}-desc");
    let m_prefix = format!("{slug_prefix}-{section_index}-");
    let theme_attr = fin.theme.data_theme_attr();

    let est_cap = all_nodes.len() * 768 + routes.len() * 640 + zone_frames.len() * 512 + 8192;
    let mut svg = String::with_capacity(est_cap);

    svg.push_str("<svg id=\"");
    svg.push_str(&root_id);
    svg.push('"');
    svg.push_str(theme_attr);
    svg.push_str(" viewBox=\"0 0 ");
    push_num(&mut svg, svg_w);
    svg.push(' ');
    push_num(&mut svg, svg_h);
    svg.push_str("\" width=\"");
    push_num(&mut svg, svg_w);
    svg.push_str("\" height=\"");
    push_num(&mut svg, svg_h);
    svg.push_str("\" style=\"min-width:min(100%,");
    push_num(&mut svg, svg_w);
    svg.push_str("px)\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"");
    svg.push_str(&title_id);
    svg.push(' ');
    svg.push_str(&desc_id);
    svg.push_str("\">\n<title id=\"");
    svg.push_str(&title_id);
    svg.push_str("\">");
    push_esc_xml(&mut svg, section.title.as_deref().unwrap_or("Statechart diagram"));
    svg.push_str("</title>\n<desc id=\"");
    svg.push_str(&desc_id);
    svg.push_str("\">");
    push_esc_xml(
        &mut svg,
        section
            .subtitle
            .as_deref()
            .unwrap_or("Orthogonal editorial diagram generated directly from the verified IR."),
    );
    svg.push_str("</desc>\n<defs>\n  <style>");
    let base_css = svg_theme_style(&root_id, fin.profile);
    let motion_css = svg_motion_css(
        &root_id,
        fin.motion,
        all_nodes.iter().map(|n| n.raw.id.as_str()),
        routes
            .iter()
            .map(|r| (r.ce.edge.from.as_str(), r.ce.edge.to.as_str())),
    );
    svg.push_str(&base_css);
    if !motion_css.is_empty() {
        svg.push('\n');
        svg.push_str(&motion_css);
    }
    svg.push_str("</style>\n  <pattern id=\"");
    svg.push_str(&m_prefix);
    svg.push_str("grid\" width=\"20\" height=\"20\" patternUnits=\"userSpaceOnUse\"><circle cx=\"1\" cy=\"1\" r=\"0.85\" fill=\"var(--sc-grid)\" opacity=\"0.45\"/></pattern>\n  <filter id=\"");
    svg.push_str(&m_prefix);
    let mut need_arrow = all_nodes.iter().any(|n| n.raw.start == Some(true));
    let mut need_back = false;
    let mut need_focal = false;
    let mut need_link = false;
    let mut need_warn = false;
    let mut need_bus = [false; 6];
    let mut need_start = [false; 5];
    let mut need_start_bus = [false; 6];
    for r in &routes {
        let tone = r.ce.edge.tone.unwrap_or(EditorialTone::Muted);
        let u_rank = node_rank.get(r.ce.u_id.as_str()).copied().unwrap_or(0);
        let v_rank = node_rank.get(r.ce.v_id.as_str()).copied().unwrap_or(0);
        let is_back = v_rank < u_rank && tone == EditorialTone::Muted;
        let use_bus = r.ce.bus_color_idx.is_some() && tone == EditorialTone::Muted;
        let bi_opt = r.ce.bus_color_idx;
        let bidi = r.ce.edge.bidirectional == Some(true);
        match tone {
            EditorialTone::Focal => {
                need_focal = true;
                if bidi { need_start[2] = true; }
            }
            EditorialTone::Link => {
                need_link = true;
                if bidi { need_start[3] = true; }
            }
            EditorialTone::Warn => {
                need_warn = true;
                if bidi { need_start[4] = true; }
            }
            _ if use_bus => {
                if let Some(bi) = bi_opt {
                    if bi < 6 {
                        need_bus[bi] = true;
                        if bidi { need_start_bus[bi] = true; }
                    }
                }
            }
            _ if is_back => {
                need_back = true;
                if bidi { need_start[1] = true; }
            }
            _ => {
                need_arrow = true;
                if bidi { need_start[0] = true; }
            }
        }
    }
    for (item, _, _) in &legend_rows {
        if matches!(item.kind, Some(LegendKind::Edge)) {
            match item.tone {
                EditorialTone::Focal => need_focal = true,
                EditorialTone::Link => need_link = true,
                EditorialTone::Warn => need_warn = true,
                _ => need_arrow = true,
            }
        }
    }

    svg.push_str("shadow\" x=\"-6%\" y=\"-8%\" width=\"112%\" height=\"122%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2.2\" flood-color=\"#000000\" flood-opacity=\"0.10\"/></filter>");
    if need_arrow {
        let _ = write!(svg, "\n  <marker id=\"{m_prefix}arrow\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-arrow)\"/></marker>");
    }
    if need_back {
        let _ = write!(svg, "\n  <marker id=\"{m_prefix}arrow-back\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-arrow-back)\"/></marker>");
    }
    if need_focal {
        let _ = write!(svg, "\n  <marker id=\"{m_prefix}arrow-focal\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-tone-focal-stroke)\"/></marker>");
    }
    if need_link {
        let _ = write!(svg, "\n  <marker id=\"{m_prefix}arrow-link\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-tone-link-stroke)\"/></marker>");
    }
    if need_warn {
        let _ = write!(svg, "\n  <marker id=\"{m_prefix}arrow-warn\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-tone-warn-stroke)\"/></marker>");
    }
    for (bi, &used) in need_bus.iter().enumerate() {
        if used {
            let _ = write!(
                svg,
                "\n  <marker id=\"{m_prefix}arrow-bus-{bi}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-bus-{bi})\"/></marker>"
            );
        }
    }
    for (idx, (suffix, fill)) in [
        ("", "var(--sc-arrow)"),
        ("-back", "var(--sc-arrow-back)"),
        ("-focal", "var(--sc-tone-focal-stroke)"),
        ("-link", "var(--sc-tone-link-stroke)"),
        ("-warn", "var(--sc-tone-warn-stroke)"),
    ]
    .iter()
    .enumerate()
    {
        if need_start[idx] {
            let _ = write!(
                svg,
                "\n  <marker id=\"{m_prefix}arrow-start{suffix}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"1.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"8.5 0.5, 0 3.5, 8.5 6.5, 6.5 3.5\" fill=\"{fill}\"/></marker>"
            );
        }
    }
    for (bi, &used) in need_start_bus.iter().enumerate() {
        if used {
            let _ = write!(
                svg,
                "\n  <marker id=\"{m_prefix}arrow-start-bus-{bi}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"1.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"8.5 0.5, 0 3.5, 8.5 6.5, 6.5 3.5\" fill=\"var(--sc-bus-{bi})\"/></marker>"
            );
        }
    }
    for (ni, n) in all_nodes.iter().enumerate() {
        let _ = write!(svg, "\n  <clipPath id=\"{m_prefix}clip-{ni}\"><rect x=\"");
        push_num(&mut svg, n.x);
        svg.push_str("\" y=\"");
        push_num(&mut svg, n.y);
        svg.push_str("\" width=\"");
        push_num(&mut svg, n.w);
        svg.push_str("\" height=\"");
        push_num(&mut svg, n.h);
        svg.push_str("\" rx=\"10\"/></clipPath>");
    }
    svg.push_str("\n</defs>\n<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>\n<rect width=\"");
    push_num(&mut svg, svg_w);
    svg.push_str("\" height=\"");
    push_num(&mut svg, content_bottom);
    svg.push_str("\" fill=\"url(#");
    svg.push_str(&m_prefix);
    svg.push_str("grid)\"/>");

    // Zone frames
    for z in &zone_frames {
        let z_dash = if z.depth == 0 {
            "6,4"
        } else if z.depth == 1 {
            "4,3"
        } else {
            "2,2"
        };
        let z_sw = if z.depth == 0 { "1.25" } else { "1.05" };
        let _ = write!(svg, "\n<g class=\"zone-frame\" data-depth=\"{}\"><rect x=\"", z.depth);
        push_num(&mut svg, z.rect.x);
        svg.push_str("\" y=\"");
        push_num(&mut svg, z.rect.y);
        svg.push_str("\" width=\"");
        push_num(&mut svg, z.rect.w);
        svg.push_str("\" height=\"");
        push_num(&mut svg, z.rect.h);
        let _ = write!(
            svg,
            "\" rx=\"12\" fill=\"var(--sc-zone-fill)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"{z_sw}\" stroke-dasharray=\"{z_dash}\"/></g>"
        );
    }

    // Start dots
    for (ni, n) in all_nodes.iter().enumerate() {
        if n.raw.start != Some(true) {
            continue;
        }
        let pt = start_pc.get(ni).copied().flatten();
        if dir == Direction::LR {
            let sy = pt.map(|p| p.y + shift_y).unwrap_or(n.cy);
            let tx = pt.map(|p| p.x + shift_x).unwrap_or(n.x);
            let sx = n.x - 28.0;
            svg.push_str("\n<line x1=\"");
            push_num(&mut svg, sx + 6.0);
            svg.push_str("\" y1=\"");
            push_num(&mut svg, sy);
            svg.push_str("\" x2=\"");
            push_num(&mut svg, tx - 1.0);
            svg.push_str("\" y2=\"");
            push_num(&mut svg, sy);
            let _ = write!(svg, "\" stroke=\"var(--sc-arrow)\" stroke-width=\"1.5\" marker-end=\"url(#{m_prefix}arrow)\"/>");
            svg.push_str("\n<circle cx=\"");
            push_num(&mut svg, sx);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, sy);
            svg.push_str("\" r=\"8.5\" fill=\"var(--sc-start-ring)\"/>\n<circle cx=\"");
            push_num(&mut svg, sx);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, sy);
            svg.push_str("\" r=\"5\" fill=\"var(--sc-start)\"/>");
        } else {
            let sx = pt.map(|p| p.x + shift_x).unwrap_or(n.cx);
            let ty = pt.map(|p| p.y + shift_y).unwrap_or(n.y);
            let sy = n.y - 24.0;
            svg.push_str("\n<line x1=\"");
            push_num(&mut svg, sx);
            svg.push_str("\" y1=\"");
            push_num(&mut svg, sy + 6.0);
            svg.push_str("\" x2=\"");
            push_num(&mut svg, sx);
            svg.push_str("\" y2=\"");
            push_num(&mut svg, ty - 1.0);
            let _ = write!(svg, "\" stroke=\"var(--sc-arrow)\" stroke-width=\"1.5\" marker-end=\"url(#{m_prefix}arrow)\"/>");
            svg.push_str("\n<circle cx=\"");
            push_num(&mut svg, sx);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, sy);
            svg.push_str("\" r=\"8.5\" fill=\"var(--sc-start-ring)\"/>\n<circle cx=\"");
            push_num(&mut svg, sx);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, sy);
            svg.push_str("\" r=\"5\" fill=\"var(--sc-start)\"/>");
        }
    }

    let has_long_edge = routes.iter().any(|r| r.ce.is_long_edge);
    let route_bboxes: Vec<Rect> = if has_long_edge {
        routes.iter().map(|r| segs_bbox(&r.segments)).collect()
    } else {
        Vec::new()
    };

    // Connectors with priority Z-order
    let edge_draw_prio = |r: &EdgeRoute| -> usize {
        let tone = r.ce.edge.tone.unwrap_or(EditorialTone::Muted);
        if matches!(tone, EditorialTone::Link | EditorialTone::Focal | EditorialTone::Warn)
            || r.ce.edge.thick == Some(true)
        {
            2
        } else if r.ce.bus_color_idx.is_some() {
            1
        } else {
            0
        }
    };
    let mut draw_order: Vec<usize> = (0..routes.len()).collect();
    draw_order.sort_by(|&ai, &bi| {
        edge_draw_prio(&routes[ai])
            .cmp(&edge_draw_prio(&routes[bi]))
            .then_with(|| routes[ai].ce.idx.cmp(&routes[bi].ce.idx))
    });

    for &ri in &draw_order {
        let r = &routes[ri];
        let tone = r.ce.edge.tone.unwrap_or(EditorialTone::Muted);
        let u_rank = node_rank.get(r.ce.u_id.as_str()).copied().unwrap_or(0);
        let v_rank = node_rank.get(r.ce.v_id.as_str()).copied().unwrap_or(0);
        let is_back_edge = v_rank < u_rank && tone == EditorialTone::Muted;
        let use_bus_hue = r.ce.bus_color_idx.is_some() && tone == EditorialTone::Muted;
        let sw_val: f64 = if r.ce.edge.thick == Some(true) {
            2.2
        } else if r.ce.is_long_edge {
            if is_back_edge || r.ce.edge.dashed == Some(true) {
                1.55
            } else {
                1.75
            }
        } else if tone == EditorialTone::Focal {
            1.7
        } else if is_back_edge {
            1.35
        } else {
            1.5
        };
        let sw = if (sw_val - 1.55).abs() < 1e-6 {
            "1.55"
        } else if (sw_val - 1.75).abs() < 1e-6 {
            "1.75"
        } else if (sw_val - 1.35).abs() < 1e-6 {
            "1.35"
        } else if (sw_val - 2.2).abs() < 1e-6 {
            "2.2"
        } else if (sw_val - 1.7).abs() < 1e-6 {
            "1.7"
        } else {
            "1.5"
        };
        let dash = if r.ce.edge.dotted == Some(true) {
            " stroke-dasharray=\"3,3\""
        } else if r.ce.edge.dashed == Some(true) {
            if r.ce.is_long_edge {
                " stroke-dasharray=\"7,4\""
            } else {
                " stroke-dasharray=\"6,4\""
            }
        } else if is_back_edge {
            if r.ce.is_long_edge {
                " stroke-dasharray=\"7,4\""
            } else {
                " stroke-dasharray=\"5,3.5\""
            }
        } else {
            ""
        };
        let back_cls = if is_back_edge { " edge-back" } else { "" };
        let long_cls = if r.ce.is_long_edge { " edge-long" } else { "" };

        svg.push_str("\n<g class=\"edge ");
        svg.push_str(tone_palette(tone).css_class);
        svg.push_str(back_cls);
        svg.push_str(long_cls);
        svg.push_str("\" data-from=\"");
        push_esc_xml(&mut svg, &r.ce.edge.from);
        svg.push_str("\" data-to=\"");
        push_esc_xml(&mut svg, &r.ce.edge.to);
        svg.push('"');
        if let Some(ref rules) = r.ce.edge.rules {
            if !rules.is_empty() {
                svg.push_str(" data-rules=\"");
                push_esc_joined(&mut svg, rules, ",");
                svg.push('"');
            }
        }
        if !r.ce.badge_list.is_empty() {
            svg.push_str(" data-badges=\"");
            push_esc_joined(&mut svg, &r.ce.badge_list, ",");
            svg.push('"');
        }
        svg.push('>');
        if let Some(ref l) = r.ce.edge.label {
            if !l.is_empty() {
                svg.push_str("<title>");
                push_esc_xml(&mut svg, l);
                svg.push_str("</title>");
            }
        }
        svg.push_str("<path d=\"");
        svg.push_str(&r.path_d);
        let _ = write!(
            svg,
            "\" fill=\"none\" stroke=\"var(--sc-paper)\" stroke-width=\"{:.1}\" stroke-linecap=\"round\"/><path d=\"",
            sw_val + if r.ce.is_long_edge { 5.5 } else { 4.5 }
        );
        svg.push_str(&r.path_d);
        svg.push_str("\" class=\"edge-stroke\" fill=\"none\" stroke=\"");
        push_tone_stroke(&mut svg, tone, use_bus_hue, r.ce.bus_color_idx, is_back_edge);
        svg.push_str("\" stroke-width=\"");
        svg.push_str(sw);
        svg.push_str("\" stroke-linecap=\"round\"");
        svg.push_str(dash);
        if r.ce.edge.bidirectional == Some(true) {
            svg.push_str(" marker-start=\"url(#");
            push_marker_id(
                &mut svg,
                &m_prefix,
                "arrow-start",
                tone,
                use_bus_hue,
                r.ce.bus_color_idx,
                is_back_edge,
            );
            svg.push_str(")\"");
        }
        svg.push_str(" marker-end=\"url(#");
        push_marker_id(
            &mut svg,
            &m_prefix,
            "arrow",
            tone,
            use_bus_hue,
            r.ce.bus_color_idx,
            is_back_edge,
        );
        svg.push_str(")\"/>");

        if r.ce.is_long_edge && !r.pts.is_empty() {
            let p0 = r.pts[0];
            svg.push_str("<circle class=\"edge-origin\" cx=\"");
            push_num(&mut svg, p0.x);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, p0.y);
            svg.push_str("\" r=\"3.2\" fill=\"");
            push_tone_stroke(&mut svg, tone, use_bus_hue, r.ce.bus_color_idx, is_back_edge);
            svg.push_str("\" stroke=\"var(--sc-paper)\" stroke-width=\"1.3\"/>");
            for &seg in &r.segments {
                let len = seg_len(seg);
                if len < 750.0 {
                    continue;
                }
                let ux = (seg.x2 - seg.x1) / len;
                let uy = (seg.y2 - seg.y1) / len;
                let nx = -uy;
                let ny = ux;
                for &t in &[0.22, 0.78] {
                    let px = round4(seg.x1 + ux * len * t);
                    let py = round4(seg.y1 + uy * len * t);
                    if let Some(ref lb) = r.label_box {
                        if px >= lb.x - 24.0
                            && px <= lb.x + lb.w + 24.0
                            && py >= lb.y - 24.0
                            && py <= lb.y + lb.h + 24.0
                        {
                            continue;
                        }
                    }
                    let near_other = routes.iter().enumerate().any(|(oi, other)| {
                        if oi == ri {
                            return false;
                        }
                        let rb = route_bboxes[oi];
                        rb.w >= 0.0
                            && px >= rb.x - 14.0
                            && px <= rb.x + rb.w + 14.0
                            && py >= rb.y - 14.0
                            && py <= rb.y + rb.h + 14.0
                            && other
                                .segments
                                .iter()
                                .any(|&os| dist_point_to_seg(px, py, os) < 14.0)
                    });
                    if near_other {
                        continue;
                    }
                    svg.push_str("<polyline class=\"edge-mid-chevron\" points=\"");
                    push_num(&mut svg, round4(px - ux * 2.5 + nx * 3.5));
                    svg.push(',');
                    push_num(&mut svg, round4(py - uy * 2.5 + ny * 3.5));
                    svg.push(' ');
                    push_num(&mut svg, round4(px + ux * 3.0));
                    svg.push(',');
                    push_num(&mut svg, round4(py + uy * 3.0));
                    svg.push(' ');
                    push_num(&mut svg, round4(px - ux * 2.5 - nx * 3.5));
                    svg.push(',');
                    push_num(&mut svg, round4(py - uy * 2.5 - ny * 3.5));
                    svg.push_str("\" fill=\"none\" stroke=\"");
                    push_tone_stroke(&mut svg, tone, use_bus_hue, r.ce.bus_color_idx, is_back_edge);
                    svg.push_str("\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>");
                }
            }
        }
        svg.push_str("</g>");
    }

    // Opaque stage & zone header chips above edge strokes
    for z in &zone_frames {
        let meta = build_zone_header_meta(z, max_zone_depth);
        match meta {
            HeaderMeta::Stage {
                badge,
                badge_w,
                rest_lines,
                chip_x,
                chip_y,
                chip_w,
                chip_h,
            } => {
                let _ = write!(svg, "\n<g class=\"zone-header\" data-depth=\"{}\"><rect x=\"", z.depth);
                push_num(&mut svg, chip_x);
                svg.push_str("\" y=\"");
                push_num(&mut svg, chip_y);
                svg.push_str("\" width=\"");
                push_num(&mut svg, chip_w);
                svg.push_str("\" height=\"");
                push_num(&mut svg, chip_h);
                svg.push_str("\" rx=\"6\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"0.85\"/><rect x=\"");
                push_num(&mut svg, chip_x + 3.0);
                svg.push_str("\" y=\"");
                push_num(&mut svg, chip_y + 3.0);
                svg.push_str("\" width=\"");
                push_num(&mut svg, badge_w);
                svg.push_str("\" height=\"");
                push_num(&mut svg, chip_h - 6.0);
                svg.push_str("\" rx=\"4\" fill=\"var(--sc-pill-zone-bg)\"/><text x=\"");
                push_num(&mut svg, chip_x + 3.0 + round4(badge_w / 2.0));
                svg.push_str("\" y=\"");
                push_num(&mut svg, chip_y + round4(chip_h / 2.0));
                let _ = write!(
                    svg,
                    "\" fill=\"var(--sc-ink)\" font-size=\"8.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.06em\">"
                );
                push_esc_xml(&mut svg, &badge);
                svg.push_str("</text>");
                let rest_x = chip_x + badge_w + 10.0;
                if rest_lines.len() == 1 {
                    svg.push_str("<text x=\"");
                    push_num(&mut svg, rest_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + round4(chip_h / 2.0));
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-muted)\" font-size=\"8.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.09em\">"
                    );
                    push_esc_xml(&mut svg, &rest_lines[0]);
                    svg.push_str("</text>");
                } else if rest_lines.len() > 1 {
                    svg.push_str("<text x=\"");
                    push_num(&mut svg, rest_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + 8.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">"
                    );
                    push_esc_xml(&mut svg, &rest_lines[0]);
                    svg.push_str("</text><text x=\"");
                    push_num(&mut svg, rest_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + 18.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">"
                    );
                    push_esc_xml(&mut svg, &rest_lines[1]);
                    svg.push_str("</text>");
                }
            }
            HeaderMeta::Zone {
                lines,
                chip_x,
                chip_y,
                chip_w,
                chip_h,
            } => {
                let _ = write!(svg, "\n<g class=\"zone-header\" data-depth=\"{}\"><rect x=\"", z.depth);
                push_num(&mut svg, chip_x);
                svg.push_str("\" y=\"");
                push_num(&mut svg, chip_y);
                svg.push_str("\" width=\"");
                push_num(&mut svg, chip_w);
                svg.push_str("\" height=\"");
                push_num(&mut svg, chip_h);
                svg.push_str("\" rx=\"6\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"0.85\"/>");
                if max_zone_depth >= 2 {
                    svg.push_str("<rect x=\"");
                    push_num(&mut svg, chip_x + 4.0);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + 3.0);
                    svg.push_str("\" width=\"22\" height=\"14\" rx=\"4\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"0.9\"/><text x=\"");
                    push_num(&mut svg, chip_x + 15.0);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + 10.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">L{}</text>",
                        z.depth + 1
                    );
                }
                let title_x = chip_x + if max_zone_depth >= 2 { 32.0 } else { 9.0 };
                if lines.len() > 1 {
                    svg.push_str("<text x=\"");
                    push_num(&mut svg, title_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + 8.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">"
                    );
                    push_esc_xml(&mut svg, &lines[0]);
                    svg.push_str("</text><text x=\"");
                    push_num(&mut svg, title_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + 18.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">"
                    );
                    push_esc_xml(&mut svg, &lines[1]);
                    svg.push_str("</text>");
                } else {
                    svg.push_str("<text x=\"");
                    push_num(&mut svg, title_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, chip_y + round4(chip_h / 2.0));
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-muted)\" font-size=\"9\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.09em\">"
                    );
                    push_esc_xml(&mut svg, &lines[0]);
                    svg.push_str("</text>");
                }
            }
        }
        svg.push_str("</g>");
    }

    // Edge label pills
    for r in &routes {
        let Some(ref short_lbl) = r.ce.short_label else {
            continue;
        };
        let Some(ref lb) = r.label_box else {
            continue;
        };
        let tone = r.ce.edge.tone.unwrap_or(EditorialTone::Muted);
        let u_rank = node_rank.get(r.ce.u_id.as_str()).copied().unwrap_or(0);
        let v_rank = node_rank.get(r.ce.v_id.as_str()).copied().unwrap_or(0);
        let is_back_edge = v_rank < u_rank && tone == EditorialTone::Muted;
        let use_bus_hue =
            r.ce.is_long_edge && r.ce.bus_color_idx.is_some() && tone == EditorialTone::Muted;
        let pill_sw = if use_bus_hue { "1.2" } else { "1" };
        let pill_dash = if (r.ce.edge.dashed == Some(true) || is_back_edge)
            && tone == EditorialTone::Muted
            && !use_bus_hue
        {
            " stroke-dasharray=\"3.5,2.5\""
        } else {
            ""
        };
        let text_fill = match tone {
            EditorialTone::Focal => "var(--sc-tone-focal-text)",
            EditorialTone::Link => "var(--sc-tone-link-text)",
            EditorialTone::Warn => "var(--sc-tone-warn-text)",
            _ => "var(--sc-pill-text)",
        };
        let font_weight = if matches!(tone, EditorialTone::Link | EditorialTone::Focal) {
            "600"
        } else {
            "500"
        };
        let rx = if lb.h > 24.0 { 9 } else { 11 };

        svg.push_str("\n<g class=\"edge-label\" data-from=\"");
        push_esc_xml(&mut svg, &r.ce.edge.from);
        svg.push_str("\" data-to=\"");
        push_esc_xml(&mut svg, &r.ce.edge.to);
        svg.push('"');
        if let Some(ref rules) = r.ce.edge.rules {
            if !rules.is_empty() {
                svg.push_str(" data-rules=\"");
                push_esc_joined(&mut svg, rules, ",");
                svg.push('"');
            }
        }
        if !r.ce.badge_list.is_empty() {
            svg.push_str(" data-badges=\"");
            push_esc_joined(&mut svg, &r.ce.badge_list, ",");
            svg.push('"');
        }
        svg.push_str("><rect class=\"pill-bg\" x=\"");
        push_num(&mut svg, lb.x);
        svg.push_str("\" y=\"");
        push_num(&mut svg, lb.y);
        svg.push_str("\" width=\"");
        push_num(&mut svg, lb.w);
        svg.push_str("\" height=\"");
        push_num(&mut svg, lb.h);
        let _ = write!(svg, "\" rx=\"{rx}\" fill=\"{}\" stroke=\"", lb.bg);
        match tone {
            EditorialTone::Focal => svg.push_str("var(--sc-tone-focal-tag)"),
            EditorialTone::Link => svg.push_str("var(--sc-tone-link-tag)"),
            EditorialTone::Warn => svg.push_str("var(--sc-tone-warn-tag)"),
            _ if use_bus_hue => {
                let _ = write!(svg, "var(--sc-bus-{})", r.ce.bus_color_idx.unwrap());
            }
            _ => svg.push_str("var(--sc-pill-border)"),
        }
        let _ = write!(svg, "\" stroke-width=\"{pill_sw}\"{pill_dash}/>");
        if let Some(t) = lb.tick {
            svg.push_str("<line x1=\"");
            push_num(&mut svg, t.x1);
            svg.push_str("\" y1=\"");
            push_num(&mut svg, t.y1);
            svg.push_str("\" x2=\"");
            push_num(&mut svg, t.x2);
            svg.push_str("\" y2=\"");
            push_num(&mut svg, t.y2);
            svg.push_str("\" stroke=\"");
            match tone {
                EditorialTone::Focal => svg.push_str("var(--sc-tone-focal-tag)"),
                EditorialTone::Link => svg.push_str("var(--sc-tone-link-tag)"),
                EditorialTone::Warn => svg.push_str("var(--sc-tone-warn-tag)"),
                _ if use_bus_hue => {
                    let _ = write!(svg, "var(--sc-bus-{})", r.ce.bus_color_idx.unwrap());
                }
                _ => svg.push_str("var(--sc-pill-border)"),
            }
            let _ = write!(svg, "\" stroke-width=\"1\" opacity=\"0.65\"{pill_dash}/>");
        }
        if !r.ce.badge_list.is_empty() {
            let mut cx = lb.x + 8.0;
            for b in &r.ce.badge_list {
                let bw = ceil4(text_width(b, 7.5, true, 0.06) + 9.0).max(20.0);
                let by = lb.y + 4.0;
                svg.push_str("<rect class=\"edge-badge-bg\" x=\"");
                push_num(&mut svg, cx);
                svg.push_str("\" y=\"");
                push_num(&mut svg, by);
                svg.push_str("\" width=\"");
                push_num(&mut svg, bw);
                svg.push_str("\" height=\"14\" rx=\"4\" fill=\"var(--sc-badge-fill)\" stroke=\"var(--sc-badge-stroke)\" stroke-width=\"0.9\"/><text class=\"edge-badge-text\" x=\"");
                push_num(&mut svg, cx + round4(bw / 2.0));
                svg.push_str("\" y=\"");
                push_num(&mut svg, by + 7.0);
                let _ = write!(
                    svg,
                    "\" fill=\"var(--sc-badge-text)\" font-size=\"7.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.04em\">"
                );
                push_esc_xml(&mut svg, b);
                svg.push_str("</text>");
                cx += bw + 3.0;
            }
            if let Some(ref lt) = r.ce.label_text {
                if !lt.is_empty() {
                    let text_x = cx + 3.0;
                    svg.push_str("<text class=\"edge-label-text\" x=\"");
                    push_num(&mut svg, text_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, lb.y + 11.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"{text_fill}\" font-size=\"10.5\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"start\" dominant-baseline=\"central\">"
                    );
                    push_esc_xml(&mut svg, lt);
                    svg.push_str("</text>");
                }
            }
        } else if let Some(ref pl) = r.ce.pill_lines {
            if pl.len() > 1 {
                svg.push_str("<text class=\"edge-label-text\" x=\"");
                push_num(&mut svg, lb.tx);
                svg.push_str("\" y=\"");
                push_num(&mut svg, lb.y + 9.5);
                let _ = write!(
                    svg,
                    "\" fill=\"{text_fill}\" font-size=\"10\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">"
                );
                push_esc_xml(&mut svg, &pl[0]);
                svg.push_str("</text><text class=\"edge-label-text\" x=\"");
                push_num(&mut svg, lb.tx);
                svg.push_str("\" y=\"");
                push_num(&mut svg, lb.y + 20.5);
                let _ = write!(
                    svg,
                    "\" fill=\"{text_fill}\" font-size=\"10\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">"
                );
                push_esc_xml(&mut svg, &pl[1]);
                svg.push_str("</text>");
            }
        } else if r.ce.is_long_edge {
            let pill_dir = r.ce.long_dir.unwrap_or_else(|| match dir {
                Direction::LR => {
                    if v_rank >= u_rank {
                        LongDir::Right
                    } else {
                        LongDir::Left
                    }
                }
                Direction::TD => {
                    if v_rank >= u_rank {
                        LongDir::Down
                    } else {
                        LongDir::Up
                    }
                }
            });
            let chevron_on_right = matches!(pill_dir, LongDir::Right | LongDir::Down);
            let text_x = lb.tx + if chevron_on_right { -5.0 } else { 5.0 };
            let cx = if chevron_on_right {
                lb.x + lb.w - 10.0
            } else {
                lb.x + 10.0
            };
            let cy = lb.y + 11.0;
            svg.push_str("<text class=\"edge-label-text\" x=\"");
            push_num(&mut svg, text_x);
            svg.push_str("\" y=\"");
            push_num(&mut svg, cy);
            let _ = write!(
                svg,
                "\" fill=\"{text_fill}\" font-size=\"10.5\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">"
            );
            push_esc_xml(&mut svg, r.ce.label_text.as_deref().unwrap_or(short_lbl));
            svg.push_str("</text><polyline class=\"pill-dir\" points=\"");
            match pill_dir {
                LongDir::Right => {
                    push_num(&mut svg, cx - 2.0);
                    svg.push(',');
                    push_num(&mut svg, cy - 3.0);
                    svg.push(' ');
                    push_num(&mut svg, cx + 2.0);
                    svg.push(',');
                    push_num(&mut svg, cy);
                    svg.push(' ');
                    push_num(&mut svg, cx - 2.0);
                    svg.push(',');
                    push_num(&mut svg, cy + 3.0);
                }
                LongDir::Left => {
                    push_num(&mut svg, cx + 2.0);
                    svg.push(',');
                    push_num(&mut svg, cy - 3.0);
                    svg.push(' ');
                    push_num(&mut svg, cx - 2.0);
                    svg.push(',');
                    push_num(&mut svg, cy);
                    svg.push(' ');
                    push_num(&mut svg, cx + 2.0);
                    svg.push(',');
                    push_num(&mut svg, cy + 3.0);
                }
                LongDir::Down => {
                    push_num(&mut svg, cx - 3.0);
                    svg.push(',');
                    push_num(&mut svg, cy - 2.0);
                    svg.push(' ');
                    push_num(&mut svg, cx);
                    svg.push(',');
                    push_num(&mut svg, cy + 2.0);
                    svg.push(' ');
                    push_num(&mut svg, cx + 3.0);
                    svg.push(',');
                    push_num(&mut svg, cy - 2.0);
                }
                LongDir::Up => {
                    push_num(&mut svg, cx - 3.0);
                    svg.push(',');
                    push_num(&mut svg, cy + 2.0);
                    svg.push(' ');
                    push_num(&mut svg, cx);
                    svg.push(',');
                    push_num(&mut svg, cy - 2.0);
                    svg.push(' ');
                    push_num(&mut svg, cx + 3.0);
                    svg.push(',');
                    push_num(&mut svg, cy + 2.0);
                }
            }
            svg.push_str("\" fill=\"none\" stroke=\"");
            match tone {
                EditorialTone::Focal => svg.push_str("var(--sc-tone-focal-stroke)"),
                EditorialTone::Link => svg.push_str("var(--sc-tone-link-stroke)"),
                EditorialTone::Warn => svg.push_str("var(--sc-tone-warn-stroke)"),
                _ if use_bus_hue => {
                    let _ = write!(svg, "var(--sc-bus-{})", r.ce.bus_color_idx.unwrap());
                }
                _ => svg.push_str("var(--sc-muted)"),
            }
            svg.push_str("\" stroke-width=\"1.45\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>");
        } else {
            svg.push_str("<text class=\"edge-label-text\" x=\"");
            push_num(&mut svg, lb.tx);
            svg.push_str("\" y=\"");
            push_num(&mut svg, lb.y + 11.0);
            let _ = write!(
                svg,
                "\" fill=\"{text_fill}\" font-size=\"10.5\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">"
            );
            push_esc_xml(&mut svg, r.ce.label_text.as_deref().unwrap_or(short_lbl));
            svg.push_str("</text>");
        }
        svg.push_str("</g>");
    }

    // Nodes
    let is_focus_profile = fin
        .profile
        .is_some_and(|p| p.focus_mode || p.name == "editorial-focus");
    let auto_focus_node_idx = if is_focus_profile
        && !all_nodes.is_empty()
        && !all_nodes
            .iter()
            .any(|n| n.raw.tone == Some(EditorialTone::Focal))
        && !routes
            .iter()
            .any(|r| r.ce.edge.tone == Some(EditorialTone::Focal))
    {
        let mut best_idx = 0usize;
        let mut best_deg = 0usize;
        for (ni, n) in all_nodes.iter().enumerate() {
            let deg = routes
                .iter()
                .filter(|r| r.ce.u_id == n.raw.id || r.ce.v_id == n.raw.id)
                .count();
            if ni == 0 || deg > best_deg {
                best_idx = ni;
                best_deg = deg;
            }
        }
        Some(best_idx)
    } else {
        None
    };

    for (ni, n) in all_nodes.iter().enumerate() {
        let is_auto_focal = auto_focus_node_idx == Some(ni);
        let tone = if is_auto_focal {
            EditorialTone::Focal
        } else {
            n.raw.tone.unwrap_or(EditorialTone::Default)
        };
        let p = if is_auto_focal {
            tone_palette(EditorialTone::Focal)
        } else {
            resolve_node_palette(&n.raw)
        };
        let shape = n.raw.shape.unwrap_or_default();
        let dash = if n.raw.dotted == Some(true) {
            " stroke-dasharray=\"3,3\""
        } else if n.raw.dashed == Some(true) || shape == super::types::EditorialNodeShape::External
        {
            " stroke-dasharray=\"5,3.5\""
        } else {
            ""
        };
        let sw = if matches!(tone, EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link) {
            "1.8"
        } else {
            "1.2"
        };
        let healthy_phase = is_healthy_phase(&n.raw);

        svg.push_str("\n<g class=\"node ");
        svg.push_str(p.css_class);
        svg.push_str("\" data-id=\"");
        push_esc_xml(&mut svg, &n.raw.id);
        svg.push_str("\" data-shape=\"");
        svg.push_str(shape.as_str());
        svg.push('"');
        if let Some(ref rules) = n.raw.rules {
            if !rules.is_empty() {
                svg.push_str(" data-rules=\"");
                push_esc_joined(&mut svg, rules, ",");
                svg.push('"');
            }
        }
        if let Some(ref badges) = n.raw.badges {
            if !badges.is_empty() {
                svg.push_str(" data-badges=\"");
                push_esc_joined(&mut svg, badges, ",");
                svg.push('"');
            }
        }
        svg.push('>');
        if n.raw.detail.is_some() || !n.raw.label.is_empty() {
            svg.push_str("\n  <title>");
            push_esc_xml(&mut svg, &n.raw.label);
            if let Some(ref det) = n.raw.detail {
                if !det.is_empty() {
                    svg.push_str(" — ");
                    push_esc_xml(&mut svg, det);
                }
            }
            svg.push_str("</title>");
        }

        use super::types::EditorialNodeShape as S;
        match shape {
            S::Database => {
                let ry = 8.5;
                let top_y = n.y + ry;
                let bot_y = n.y + n.h - ry;
                let rx = round4(n.w / 2.0);
                svg.push_str("\n  <path class=\"node-bg\" ");
                push_box_attrs(&mut svg, n);
                svg.push_str(" d=\"M ");
                push_num(&mut svg, n.x);
                svg.push(' ');
                push_num(&mut svg, top_y);
                svg.push_str(" A ");
                push_num(&mut svg, rx);
                svg.push(' ');
                push_num(&mut svg, ry);
                svg.push_str(" 0 0 1 ");
                push_num(&mut svg, n.x + n.w);
                svg.push(' ');
                push_num(&mut svg, top_y);
                svg.push_str(" L ");
                push_num(&mut svg, n.x + n.w);
                svg.push(' ');
                push_num(&mut svg, bot_y);
                svg.push_str(" A ");
                push_num(&mut svg, rx);
                svg.push(' ');
                push_num(&mut svg, ry);
                svg.push_str(" 0 0 1 ");
                push_num(&mut svg, n.x);
                svg.push(' ');
                push_num(&mut svg, bot_y);
                let _ = write!(
                    svg,
                    " Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\"{dash} filter=\"url(#{m_prefix}shadow)\"/>\n  <path d=\"M ",
                    p.fill, p.stroke
                );
                push_num(&mut svg, n.x);
                svg.push(' ');
                push_num(&mut svg, top_y);
                svg.push_str(" A ");
                push_num(&mut svg, rx);
                svg.push(' ');
                push_num(&mut svg, ry);
                svg.push_str(" 0 0 0 ");
                push_num(&mut svg, n.x + n.w);
                svg.push(' ');
                push_num(&mut svg, top_y);
                let _ = write!(
                    svg,
                    "\" fill=\"none\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-opacity=\"0.72\"/>",
                    p.stroke
                );
            }
            S::Queue => {
                let rx = 8.0;
                let left_x = n.x + rx;
                let right_x = n.x + n.w - rx;
                let ry = round4(n.h / 2.0);
                svg.push_str("\n  <path class=\"node-bg\" ");
                push_box_attrs(&mut svg, n);
                svg.push_str(" d=\"M ");
                push_num(&mut svg, left_x);
                svg.push(' ');
                push_num(&mut svg, n.y);
                svg.push_str(" L ");
                push_num(&mut svg, right_x);
                svg.push(' ');
                push_num(&mut svg, n.y);
                svg.push_str(" A ");
                push_num(&mut svg, rx);
                svg.push(' ');
                push_num(&mut svg, ry);
                svg.push_str(" 0 0 1 ");
                push_num(&mut svg, right_x);
                svg.push(' ');
                push_num(&mut svg, n.y + n.h);
                svg.push_str(" L ");
                push_num(&mut svg, left_x);
                svg.push(' ');
                push_num(&mut svg, n.y + n.h);
                svg.push_str(" A ");
                push_num(&mut svg, rx);
                svg.push(' ');
                push_num(&mut svg, ry);
                svg.push_str(" 0 0 1 ");
                push_num(&mut svg, left_x);
                svg.push(' ');
                push_num(&mut svg, n.y);
                let _ = write!(
                    svg,
                    " Z\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\"{dash} filter=\"url(#{m_prefix}shadow)\"/>\n  <ellipse cx=\"",
                    p.fill, p.stroke
                );
                push_num(&mut svg, right_x);
                svg.push_str("\" cy=\"");
                push_num(&mut svg, n.cy);
                svg.push_str("\" rx=\"");
                push_num(&mut svg, rx);
                svg.push_str("\" ry=\"");
                push_num(&mut svg, ry);
                let _ = write!(
                    svg,
                    "\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-opacity=\"0.82\"/>",
                    p.pill_fill, p.stroke
                );
            }
            S::Diamond => {
                svg.push_str("\n  <polygon class=\"node-bg\" ");
                push_box_attrs(&mut svg, n);
                svg.push_str(" points=\"");
                push_num(&mut svg, n.cx);
                svg.push(',');
                push_num(&mut svg, n.y);
                svg.push(' ');
                push_num(&mut svg, n.x + n.w);
                svg.push(',');
                push_num(&mut svg, n.cy);
                svg.push(' ');
                push_num(&mut svg, n.cx);
                svg.push(',');
                push_num(&mut svg, n.y + n.h);
                svg.push(' ');
                push_num(&mut svg, n.x);
                svg.push(',');
                push_num(&mut svg, n.cy);
                let _ = write!(
                    svg,
                    "\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-linejoin=\"round\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    p.fill, p.stroke
                );
            }
            S::Hexagon => {
                let cut = 14.0;
                svg.push_str("\n  <polygon class=\"node-bg\" ");
                push_box_attrs(&mut svg, n);
                svg.push_str(" points=\"");
                push_num(&mut svg, n.x + cut);
                svg.push(',');
                push_num(&mut svg, n.y);
                svg.push(' ');
                push_num(&mut svg, n.x + n.w - cut);
                svg.push(',');
                push_num(&mut svg, n.y);
                svg.push(' ');
                push_num(&mut svg, n.x + n.w);
                svg.push(',');
                push_num(&mut svg, n.cy);
                svg.push(' ');
                push_num(&mut svg, n.x + n.w - cut);
                svg.push(',');
                push_num(&mut svg, n.y + n.h);
                svg.push(' ');
                push_num(&mut svg, n.x + cut);
                svg.push(',');
                push_num(&mut svg, n.y + n.h);
                svg.push(' ');
                push_num(&mut svg, n.x);
                svg.push(',');
                push_num(&mut svg, n.cy);
                let _ = write!(
                    svg,
                    "\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-linejoin=\"round\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    p.fill, p.stroke
                );
            }
            S::Plain => {
                svg.push_str("\n  <rect class=\"node-bg\" ");
                push_box_attrs(&mut svg, n);
                svg.push_str(" x=\"");
                push_num(&mut svg, n.x);
                svg.push_str("\" y=\"");
                push_num(&mut svg, n.y);
                svg.push_str("\" width=\"");
                push_num(&mut svg, n.w);
                svg.push_str("\" height=\"");
                push_num(&mut svg, n.h);
                svg.push_str("\" rx=\"6\" fill=\"var(--sc-paper)\" fill-opacity=\"0.92\" stroke=\"none\"/>");
            }
            _ => {
                let rx = if shape == S::Circle {
                    round4((n.h / 2.0).min(34.0))
                } else {
                    10.0
                };
                svg.push_str("\n  <rect class=\"node-bg\" x=\"");
                push_num(&mut svg, n.x);
                svg.push_str("\" y=\"");
                push_num(&mut svg, n.y);
                svg.push_str("\" width=\"");
                push_num(&mut svg, n.w);
                svg.push_str("\" height=\"");
                push_num(&mut svg, n.h);
                svg.push_str("\" rx=\"");
                push_num(&mut svg, rx);
                let _ = write!(
                    svg,
                    "\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    p.fill, p.stroke
                );
                if shape == S::Subroutine {
                    svg.push_str("\n  <line x1=\"");
                    push_num(&mut svg, n.x + 11.0);
                    svg.push_str("\" y1=\"");
                    push_num(&mut svg, n.y + 4.0);
                    svg.push_str("\" x2=\"");
                    push_num(&mut svg, n.x + 11.0);
                    svg.push_str("\" y2=\"");
                    push_num(&mut svg, n.y + n.h - 4.0);
                    let _ = write!(svg, "\" stroke=\"{}\" stroke-width=\"1.15\" stroke-opacity=\"0.72\"/>\n  <line x1=\"", p.stroke);
                    push_num(&mut svg, n.x + n.w - 11.0);
                    svg.push_str("\" y1=\"");
                    push_num(&mut svg, n.y + 4.0);
                    svg.push_str("\" x2=\"");
                    push_num(&mut svg, n.x + n.w - 11.0);
                    svg.push_str("\" y2=\"");
                    push_num(&mut svg, n.y + n.h - 4.0);
                    let _ = write!(svg, "\" stroke=\"{}\" stroke-width=\"1.15\" stroke-opacity=\"0.72\"/>", p.stroke);
                } else if matches!(shape, S::Box | S::Person) {
                    svg.push_str("\n  <rect x=\"");
                    push_num(&mut svg, n.x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, n.y);
                    svg.push_str("\" width=\"4.5\" height=\"");
                    push_num(&mut svg, n.h);
                    let _ = write!(
                        svg,
                        "\" fill=\"{}\" clip-path=\"url(#{m_prefix}clip-{ni})\"/>",
                        p.accent
                    );
                } else if shape == S::External && n.raw.end != Some(true) {
                    svg.push_str("\n  <text x=\"");
                    push_num(&mut svg, n.x + n.w - 12.0);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, n.y + 14.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"{}\" font-size=\"10.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">↗</text>",
                        p.sub_text
                    );
                }
            }
        }

        let mut tag_start_x = n.x
            + if matches!(shape, S::Hexagon | S::Subroutine | S::Circle) {
                18.0
            } else {
                11.0
            };
        if shape == S::Person {
            let px = n.x + 17.0;
            let py = n.y + 11.0;
            svg.push_str("\n  <circle cx=\"");
            push_num(&mut svg, px);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, py);
            let _ = write!(
                svg,
                "\" r=\"3.4\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.25\"/>\n  <path d=\"M ",
                p.stroke
            );
            push_num(&mut svg, px - 5.5);
            svg.push(' ');
            push_num(&mut svg, py + 8.5);
            svg.push_str(" Q ");
            push_num(&mut svg, px);
            svg.push(' ');
            push_num(&mut svg, py + 3.5);
            svg.push(' ');
            push_num(&mut svg, px + 5.5);
            svg.push(' ');
            push_num(&mut svg, py + 8.5);
            let _ = write!(
                svg,
                "\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.25\" stroke-linecap=\"round\"/>",
                p.stroke
            );
            tag_start_x = n.x + 28.0;
        }

        if let Some(ref tag) = n.raw.tag {
            if !tag.is_empty() && shape != S::Diamond {
                let tw = ceil4(text_width(tag, 7.5, true, 0.08) + 12.0);
                svg.push_str("\n  <rect x=\"");
                push_num(&mut svg, tag_start_x);
                svg.push_str("\" y=\"");
                push_num(&mut svg, n.y + 7.0);
                svg.push_str("\" width=\"");
                push_num(&mut svg, tw);
                let _ = write!(
                    svg,
                    "\" height=\"14\" rx=\"4\" fill=\"var(--sc-tag-bg)\" stroke=\"{}\" stroke-width=\"0.9\"/>\n  <text x=\"",
                    p.tag_stroke
                );
                push_num(&mut svg, tag_start_x + round4(tw / 2.0));
                svg.push_str("\" y=\"");
                push_num(&mut svg, n.y + 14.0);
                let _ = write!(
                    svg,
                    "\" fill=\"{}\" font-size=\"7.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">",
                    p.text
                );
                push_esc_xml(&mut svg, tag);
                svg.push_str("</text>");
            }
        }

        if let Some(ref badges) = n.raw.badges {
            if !badges.is_empty() {
                let mut rx_cursor = n.x
                    + n.w
                    - if matches!(shape, S::Hexagon | S::Queue | S::Subroutine) {
                        18.0
                    } else if shape == S::Diamond {
                        26.0
                    } else {
                        9.0
                    }
                    - if n.raw.end == Some(true) { 22.0 } else { 0.0 };
                let badge_y = if shape == S::Database {
                    n.y + 17.0
                } else if shape == S::Diamond {
                    n.y + 16.0
                } else {
                    n.y + 7.0
                };
                for badge in badges.iter().rev() {
                    let is_rule_badge = badge.len() >= 2
                        && badge.as_bytes()[0].eq_ignore_ascii_case(&b'r')
                        && badge.as_bytes()[1..].iter().all(|b| b.is_ascii_digit());
                    let bw = ceil4(text_width(badge, 7.5, true, 0.06) + 10.0).max(22.0);
                    let bx = if shape == S::Diamond {
                        round4(n.cx - bw / 2.0)
                    } else {
                        rx_cursor - bw
                    };
                    let b_stroke = if is_rule_badge {
                        "var(--sc-badge-stroke)"
                    } else {
                        p.tag_stroke
                    };
                    let b_fill = if is_rule_badge {
                        "var(--sc-badge-fill)"
                    } else {
                        "var(--sc-badge-neutral-fill)"
                    };
                    let b_text = if is_rule_badge {
                        "var(--sc-badge-text)"
                    } else {
                        p.text
                    };
                    svg.push_str("\n  <rect x=\"");
                    push_num(&mut svg, bx);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, badge_y);
                    svg.push_str("\" width=\"");
                    push_num(&mut svg, bw);
                    let _ = write!(
                        svg,
                        "\" height=\"14\" rx=\"4\" fill=\"{b_fill}\" stroke=\"{b_stroke}\" stroke-width=\"0.9\"/>\n  <text x=\""
                    );
                    push_num(&mut svg, bx + round4(bw / 2.0));
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, badge_y + 7.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"{b_text}\" font-size=\"7.5\" font-family=\"{FONT_MONO}\" font-weight=\"600\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.06em\">"
                    );
                    push_esc_xml(&mut svg, badge);
                    svg.push_str("</text>");
                    rx_cursor = bx - 4.0;
                }
            }
        }

        if n.raw.end == Some(true) {
            let ex = n.x
                + n.w
                - if matches!(shape, S::Queue | S::Circle) {
                    18.0
                } else {
                    15.0
                };
            let ey = if shape == S::Database {
                n.y + 22.0
            } else {
                n.y + 14.0
            };
            svg.push_str("\n  <circle cx=\"");
            push_num(&mut svg, ex);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, ey);
            let _ = write!(
                svg,
                "\" r=\"6.5\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>\n  <circle cx=\"",
                p.stroke
            );
            push_num(&mut svg, ex);
            svg.push_str("\" cy=\"");
            push_num(&mut svg, ey);
            let _ = write!(svg, "\" r=\"3.5\" fill=\"{}\"/>", p.stroke);
        }

        let top_pad = if shape == S::Database {
            18.0
        } else if shape == S::Person {
            26.0
        } else if n.raw.tag.as_deref().is_some_and(|t| !t.is_empty())
            || n.raw.badges.as_ref().is_some_and(|b| !b.is_empty())
        {
            28.0
        } else {
            10.0
        };
        let body_top = n.y + top_pad;
        let sub_h = if !n.sub_lines.is_empty() {
            (n.sub_lines.len() as f64) * 14.0 + if healthy_phase { 8.0 } else { 3.0 }
        } else {
            0.0
        };
        let total_text_h = (n.title_lines.len() as f64) * 17.0 + sub_h;
        let avail_h = n.y + n.h - body_top - if shape == S::Database { 12.0 } else { 6.0 };
        let offset = ((avail_h - total_text_h) / 2.0 + 0.5).floor() + 12.0;
        let mut ty = body_top + offset.max(11.0);
        let text_center_x = if shape == S::Queue {
            n.cx - 4.0
        } else if matches!(shape, S::Box | S::Person) {
            n.cx + 2.0
        } else {
            n.cx
        };

        for line in &n.title_lines {
            svg.push_str("\n  <text x=\"");
            push_num(&mut svg, text_center_x);
            svg.push_str("\" y=\"");
            push_num(&mut svg, ty);
            let _ = write!(
                svg,
                "\" fill=\"var(--sc-ink)\" font-size=\"13\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">"
            );
            push_esc_xml(&mut svg, line);
            svg.push_str("</text>");
            ty += 17.0;
        }
        if !n.sub_lines.is_empty() {
            if healthy_phase && n.sub_lines.len() == 1 {
                let sline = &n.sub_lines[0];
                let pw = ceil4(text_width(sline, 9.5, false, 0.02) + 18.0).max(44.0);
                let px = round4(text_center_x - pw / 2.0);
                let py = ty - 9.0;
                svg.push_str("\n  <rect class=\"phase-pill\" x=\"");
                push_num(&mut svg, px);
                svg.push_str("\" y=\"");
                push_num(&mut svg, py);
                svg.push_str("\" width=\"");
                push_num(&mut svg, pw);
                let _ = write!(
                    svg,
                    "\" height=\"17\" rx=\"8.5\" fill=\"{}\"/>\n  <text x=\"",
                    p.pill_fill
                );
                push_num(&mut svg, text_center_x);
                svg.push_str("\" y=\"");
                push_num(&mut svg, py + 8.5);
                let _ = write!(
                    svg,
                    "\" fill=\"{}\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">",
                    p.sub_text
                );
                push_esc_xml(&mut svg, sline);
                svg.push_str("</text>");
            } else {
                ty += 2.0;
                for sline in &n.sub_lines {
                    svg.push_str("\n  <text x=\"");
                    push_num(&mut svg, text_center_x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, ty);
                    let _ = write!(
                        svg,
                        "\" fill=\"{}\" font-size=\"10\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">",
                        p.sub_text
                    );
                    push_esc_xml(&mut svg, sline);
                    svg.push_str("</text>");
                    ty += 14.0;
                }
            }
        }
        svg.push_str("\n</g>");
    }

    // Bottom footer legend strip
    if !legend_rows.is_empty() {
        let ly = content_bottom;
        svg.push_str("\n<line x1=\"20\" y1=\"");
        push_num(&mut svg, ly);
        svg.push_str("\" x2=\"");
        push_num(&mut svg, svg_w - 20.0);
        svg.push_str("\" y2=\"");
        push_num(&mut svg, ly);
        svg.push_str("\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>\n<text x=\"28\" y=\"");
        push_num(&mut svg, ly + 24.0);
        let _ = write!(
            svg,
            "\" fill=\"var(--sc-soft)\" font-size=\"9\" font-weight=\"600\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.14em\" dominant-baseline=\"central\">LEGEND</text>"
        );
        for (item, x, row) in legend_rows {
            let ry = ly + 17.0 + (row as f64) * 26.0;
            let p = resolve_legend_palette(item);
            match item.kind.unwrap_or(LegendKind::Swatch) {
                LegendKind::Start => {
                    svg.push_str("\n<circle cx=\"");
                    push_num(&mut svg, x + 11.0);
                    svg.push_str("\" cy=\"");
                    push_num(&mut svg, ry + 7.0);
                    svg.push_str("\" r=\"7\" fill=\"var(--sc-start-ring)\"/>\n<circle cx=\"");
                    push_num(&mut svg, x + 11.0);
                    svg.push_str("\" cy=\"");
                    push_num(&mut svg, ry + 7.0);
                    svg.push_str("\" r=\"4\" fill=\"var(--sc-start)\"/>\n<text x=\"");
                    push_num(&mut svg, x + 26.0);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, ry + 7.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">"
                    );
                    push_esc_xml(&mut svg, &item.label);
                    svg.push_str("</text>");
                }
                LegendKind::End => {
                    svg.push_str("\n<circle cx=\"");
                    push_num(&mut svg, x + 11.0);
                    svg.push_str("\" cy=\"");
                    push_num(&mut svg, ry + 7.0);
                    svg.push_str("\" r=\"6.5\" fill=\"none\" stroke=\"var(--sc-ink)\" stroke-width=\"1.2\"/>\n<circle cx=\"");
                    push_num(&mut svg, x + 11.0);
                    svg.push_str("\" cy=\"");
                    push_num(&mut svg, ry + 7.0);
                    svg.push_str("\" r=\"3.5\" fill=\"var(--sc-ink)\"/>\n<text x=\"");
                    push_num(&mut svg, x + 26.0);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, ry + 7.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">"
                    );
                    push_esc_xml(&mut svg, &item.label);
                    svg.push_str("</text>");
                }
                LegendKind::Edge => {
                    let stroke = match item.tone {
                        EditorialTone::Focal => "var(--sc-tone-focal-stroke)",
                        EditorialTone::Link => "var(--sc-tone-link-stroke)",
                        EditorialTone::Warn => "var(--sc-tone-warn-stroke)",
                        _ => "var(--sc-edge)",
                    };
                    let marker_suffix = match item.tone {
                        EditorialTone::Focal => "arrow-focal",
                        EditorialTone::Link => "arrow-link",
                        EditorialTone::Warn => "arrow-warn",
                        _ => "arrow",
                    };
                    let dash = if item.dotted == Some(true) {
                        " stroke-dasharray=\"3,3\""
                    } else if item.dashed == Some(true) {
                        " stroke-dasharray=\"5,4\""
                    } else {
                        ""
                    };
                    let lsw = if item.thick == Some(true) { "2.2" } else { "1.5" };
                    svg.push_str("\n<line x1=\"");
                    push_num(&mut svg, x);
                    svg.push_str("\" y1=\"");
                    push_num(&mut svg, ry + 7.0);
                    svg.push_str("\" x2=\"");
                    push_num(&mut svg, x + 20.0);
                    svg.push_str("\" y2=\"");
                    push_num(&mut svg, ry + 7.0);
                    let _ = write!(
                        svg,
                        "\" stroke=\"{stroke}\" stroke-width=\"{lsw}\"{dash} marker-end=\"url(#{m_prefix}{marker_suffix})\"/>\n<text x=\""
                    );
                    push_num(&mut svg, x + 28.0);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, ry + 7.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"{}\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">",
                        p.sub_text
                    );
                    push_esc_xml(&mut svg, &item.label);
                    svg.push_str("</text>");
                }
                LegendKind::Swatch => {
                    let dash = if item.dotted == Some(true) {
                        " stroke-dasharray=\"3,3\""
                    } else if item.dashed == Some(true) {
                        " stroke-dasharray=\"5,4\""
                    } else {
                        ""
                    };
                    svg.push_str("\n<rect x=\"");
                    push_num(&mut svg, x);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, ry);
                    let _ = write!(
                        svg,
                        "\" width=\"22\" height=\"14\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\"{dash}/>\n<text x=\"",
                        p.fill, p.stroke
                    );
                    push_num(&mut svg, x + 28.0);
                    svg.push_str("\" y=\"");
                    push_num(&mut svg, ry + 7.0);
                    let _ = write!(
                        svg,
                        "\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">"
                    );
                    push_esc_xml(&mut svg, &item.label);
                    svg.push_str("</text>");
                }
            }
        }
    }

    svg.push_str("\n</svg>");
    BuiltSvg {
        svg,
        width: svg_w,
        height: svg_h,
    }
}
