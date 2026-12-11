use std::collections::BTreeMap;

use crate::profiles::{EdgeStyle, LayoutDensity, MotionMode, ThemeMode, ThemeProfile};

use super::geometry::{
    ceil4, esc_xml, fmt_num, format_edge_path, rects_overlap, round4, seg_intersects_rect,
    segments_of, text_width, wrap_text, FONT_MONO, FONT_SANS,
};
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
    pub port_coord: BTreeMap<String, Point>,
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
    pub port_coord: BTreeMap<String, Point>,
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
        port_coord: BTreeMap::new(),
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

pub fn finalize_and_emit_section_svg(params: EmitParams<'_>) -> BuiltSvg {
    emit_section_svg(finalize_section(params))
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
    let port_coord = params.port_coord;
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
        if routes[ri].short_label.is_none() {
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
                let len = (seg.x2 - seg.x1).hypot(seg.y2 - seg.y1);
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
                    if all_node_rects.iter().any(|&nr| rects_overlap(cand, nr, 10.0)) {
                        continue;
                    }
                    if zone_header_rects
                        .iter()
                        .any(|&zh| rects_overlap(cand, zh, 3.0))
                    {
                        continue;
                    }
                    if placed_masks.iter().any(|&pm| rects_overlap(cand, pm, 6.0)) {
                        continue;
                    }
                    let near_penalty = if all_node_rects.iter().any(|&nr| rects_overlap(cand, nr, 14.0)) {
                        1
                    } else {
                        0
                    };
                    let mut other_edge_hits = 0usize;
                    for (oi, other) in routes.iter().enumerate() {
                        if oi == ri {
                            continue;
                        }
                        if other
                            .segments
                            .iter()
                            .any(|&os| seg_intersects_rect(os, cand, 3.0))
                        {
                            other_edge_hits += 1;
                        }
                    }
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
            let tiers: [(f64, &[f64], Vec<f64>, Vec<f64>); 2] = [
                (
                    8.0,
                    &[0.5, 0.4, 0.6, 0.3, 0.7],
                    vec![-14.0, 14.0, -20.0, 20.0],
                    vec![-half_w8, half_w8, -14.0, 14.0, -22.0, 22.0],
                ),
                (
                    5.0,
                    &[0.5, 0.4, 0.6, 0.3, 0.7, 0.22, 0.78],
                    vec![-14.0, 14.0, -20.0, 20.0, -28.0, 28.0, -36.0, 36.0],
                    vec![
                        -half_w8, half_w8, -14.0, 14.0, -22.0, 22.0, -half_w14, half_w14,
                    ],
                ),
            ];
            'perp_tiers: for (node_pad, t_cands, horiz_perps, vert_perps) in &tiers {
                for item in &sorted_segs {
                    if item.len < 24.0 {
                        continue;
                    }
                    let perps = if item.is_horiz {
                        horiz_perps
                    } else {
                        vert_perps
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
                            if all_node_rects
                                .iter()
                                .any(|&nr| rects_overlap(cand, nr, *node_pad))
                            {
                                continue;
                            }
                            if zone_header_rects
                                .iter()
                                .any(|&zh| rects_overlap(cand, zh, 3.0))
                            {
                                continue;
                            }
                            if placed_masks.iter().any(|&pm| rects_overlap(cand, pm, 5.0)) {
                                continue;
                            }
                            let hits_other = routes.iter().enumerate().any(|(oi, other)| {
                                oi != ri
                                    && other
                                        .segments
                                        .iter()
                                        .any(|&os| seg_intersects_rect(os, cand, 3.0))
                            });
                            if hits_other {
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
                                let tick_blocked = routes.iter().enumerate().any(|(oi, other)| {
                                    oi != ri
                                        && other
                                            .segments
                                            .iter()
                                            .any(|&os| seg_intersects_rect(os, tick_rect, 1.0))
                                });
                                if tick_blocked {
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
                                let tick_blocked = routes.iter().enumerate().any(|(oi, other)| {
                                    oi != ri
                                        && other
                                            .segments
                                            .iter()
                                            .any(|&os| seg_intersects_rect(os, tick_rect, 1.0))
                                });
                                if tick_blocked {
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

        if chosen.is_none() && !relaxed_cands.is_empty() {
            relaxed_cands.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)));
            chosen = Some(relaxed_cands[0].0);
        }

        if chosen.is_none() && !sorted_segs.is_empty() {
            let anchor = sorted_segs[0].seg;
            let ax = round4((anchor.x1 + anchor.x2) / 2.0);
            let ay = round4((anchor.y1 + anchor.y2) / 2.0);
            let dy_cands = [
                0.0, -14.0, 14.0, -26.0, 26.0, -38.0, 38.0, -52.0, 52.0, -68.0, 68.0, -88.0, 88.0,
                -112.0, 112.0, -140.0, 140.0,
            ];
            let dx_cands = [
                0.0, -24.0, 24.0, -48.0, 48.0, -76.0, 76.0, -108.0, 108.0, -140.0, 140.0,
            ];
            'fallback_outer_clean: for &dy in &dy_cands {
                for &dx in &dx_cands {
                    let cand = Rect {
                        x: round4(ax + dx - mw / 2.0),
                        y: round4(ay + dy - mh / 2.0),
                        w: mw,
                        h: mh,
                    };
                    if !all_node_rects.iter().any(|&nr| rects_overlap(cand, nr, 4.0))
                        && !zone_header_rects
                            .iter()
                            .any(|&zh| rects_overlap(cand, zh, 2.0))
                        && !placed_masks.iter().any(|&pm| rects_overlap(cand, pm, 4.0))
                        && !routes.iter().enumerate().any(|(oi, other)| {
                            oi != ri
                                && other
                                    .segments
                                    .iter()
                                    .any(|&os| seg_intersects_rect(os, cand, 3.0))
                        })
                    {
                        chosen = Some(cand);
                        break 'fallback_outer_clean;
                    }
                }
            }
            if chosen.is_none() {
                'fallback_outer: for &dy in &dy_cands {
                    for &dx in &dx_cands {
                        let cand = Rect {
                            x: round4(ax + dx - mw / 2.0),
                            y: round4(ay + dy - mh / 2.0),
                            w: mw,
                            h: mh,
                        };
                        if !all_node_rects.iter().any(|&nr| rects_overlap(cand, nr, 4.0))
                            && !zone_header_rects
                                .iter()
                                .any(|&zh| rects_overlap(cand, zh, 2.0))
                            && !placed_masks.iter().any(|&pm| rects_overlap(cand, pm, 4.0))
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
                        if !all_node_rects.iter().any(|&nr| rects_overlap(cand, nr, 1.5))
                            && !placed_masks.iter().any(|&pm| rects_overlap(cand, pm, 1.5))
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
            placed_masks.push(ch);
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
        port_coord,
        shift_x,
        shift_y,
        svg_w,
        svg_h,
        content_bottom,
        legend_rows,
        is_empty: false,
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
    let port_coord = fin.port_coord;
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
    let theme_attr = match fin.theme {
        ThemeMode::Light => " data-theme=\"light\"",
        ThemeMode::Dark => " data-theme=\"dark\"",
        ThemeMode::Auto => "",
    };

    let mut out: Vec<String> = Vec::new();
    out.push(format!(
        "<svg id=\"{root_id}\"{theme_attr} viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" style=\"min-width:min(100%,{}px)\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"{title_id} {desc_id}\">",
        fmt_num(svg_w),
        fmt_num(svg_h),
        fmt_num(svg_w),
        fmt_num(svg_h),
        fmt_num(svg_w),
    ));
    out.push(format!(
        "<title id=\"{title_id}\">{}</title>",
        esc_xml(section.title.as_deref().unwrap_or("Statechart diagram"))
    ));
    out.push(format!(
        "<desc id=\"{desc_id}\">{}</desc>",
        esc_xml(
            section
                .subtitle
                .as_deref()
                .unwrap_or("Orthogonal editorial diagram generated directly from the verified IR.")
        )
    ));
    out.push("<defs>".to_string());
    let base_css = svg_theme_style(&root_id, fin.profile);
    let motion_css = svg_motion_css(&root_id, fin.motion, &all_nodes, &routes);
    let style_body = if motion_css.is_empty() {
        base_css
    } else {
        format!("{base_css}\n{motion_css}")
    };
    out.push(format!("  <style>{style_body}</style>"));
    out.push(format!(
        "  <pattern id=\"{m_prefix}grid\" width=\"20\" height=\"20\" patternUnits=\"userSpaceOnUse\"><circle cx=\"1\" cy=\"1\" r=\"0.85\" fill=\"var(--sc-grid)\" opacity=\"0.45\"/></pattern>"
    ));
    out.push(format!(
        "  <filter id=\"{m_prefix}shadow\" x=\"-6%\" y=\"-8%\" width=\"112%\" height=\"122%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2.2\" flood-color=\"#000000\" flood-opacity=\"0.10\"/></filter>"
    ));
    out.push(format!(
        "  <marker id=\"{m_prefix}arrow\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-arrow)\"/></marker>"
    ));
    out.push(format!(
        "  <marker id=\"{m_prefix}arrow-back\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-arrow-back)\"/></marker>"
    ));
    out.push(format!(
        "  <marker id=\"{m_prefix}arrow-focal\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-tone-focal-stroke)\"/></marker>"
    ));
    out.push(format!(
        "  <marker id=\"{m_prefix}arrow-link\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-tone-link-stroke)\"/></marker>"
    ));
    out.push(format!(
        "  <marker id=\"{m_prefix}arrow-warn\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-tone-warn-stroke)\"/></marker>"
    ));
    for bi in 0..6 {
        out.push(format!(
            "  <marker id=\"{m_prefix}arrow-bus-{bi}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-bus-{bi})\"/></marker>"
        ));
    }
    if routes.iter().any(|r| r.edge.bidirectional == Some(true)) {
        for (suffix, fill) in [
            ("", "var(--sc-arrow)"),
            ("-back", "var(--sc-arrow-back)"),
            ("-focal", "var(--sc-tone-focal-stroke)"),
            ("-link", "var(--sc-tone-link-stroke)"),
            ("-warn", "var(--sc-tone-warn-stroke)"),
        ] {
            out.push(format!(
                "  <marker id=\"{m_prefix}arrow-start{suffix}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"1.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"8.5 0.5, 0 3.5, 8.5 6.5, 6.5 3.5\" fill=\"{fill}\"/></marker>"
            ));
        }
        for bi in 0..6 {
            out.push(format!(
                "  <marker id=\"{m_prefix}arrow-start-bus-{bi}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"1.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"8.5 0.5, 0 3.5, 8.5 6.5, 6.5 3.5\" fill=\"var(--sc-bus-{bi})\"/></marker>"
            ));
        }
    }
    for (ni, n) in all_nodes.iter().enumerate() {
        out.push(format!(
            "  <clipPath id=\"{m_prefix}clip-{ni}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\"/></clipPath>",
            fmt_num(n.x),
            fmt_num(n.y),
            fmt_num(n.w),
            fmt_num(n.h),
        ));
    }
    out.push("</defs>".to_string());

    out.push("<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>".to_string());
    out.push(format!(
        "<rect width=\"{}\" height=\"{}\" fill=\"url(#{m_prefix}grid)\"/>",
        fmt_num(svg_w),
        fmt_num(content_bottom),
    ));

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
        out.push(format!(
            "<g class=\"zone-frame\" data-depth=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"12\" fill=\"var(--sc-zone-fill)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"{z_sw}\" stroke-dasharray=\"{z_dash}\"/></g>",
            z.depth,
            fmt_num(z.rect.x),
            fmt_num(z.rect.y),
            fmt_num(z.rect.w),
            fmt_num(z.rect.h),
        ));
    }

    // Start dots
    for n in &all_nodes {
        if n.raw.start != Some(true) {
            continue;
        }
        let pt = port_coord.get(&format!("start:{}", n.raw.id));
        if dir == Direction::LR {
            let sy = pt.map(|p| p.y + shift_y).unwrap_or(n.cy);
            let tx = pt.map(|p| p.x + shift_x).unwrap_or(n.x);
            let sx = n.x - 28.0;
            out.push(format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-arrow)\" stroke-width=\"1.5\" marker-end=\"url(#{m_prefix}arrow)\"/>",
                fmt_num(sx + 6.0),
                fmt_num(sy),
                fmt_num(tx - 1.0),
                fmt_num(sy),
            ));
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"8.5\" fill=\"var(--sc-start-ring)\"/>",
                fmt_num(sx),
                fmt_num(sy),
            ));
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"5\" fill=\"var(--sc-start)\"/>",
                fmt_num(sx),
                fmt_num(sy),
            ));
        } else {
            let sx = pt.map(|p| p.x + shift_x).unwrap_or(n.cx);
            let ty = pt.map(|p| p.y + shift_y).unwrap_or(n.y);
            let sy = n.y - 24.0;
            out.push(format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-arrow)\" stroke-width=\"1.5\" marker-end=\"url(#{m_prefix}arrow)\"/>",
                fmt_num(sx),
                fmt_num(sy + 6.0),
                fmt_num(sx),
                fmt_num(ty - 1.0),
            ));
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"8.5\" fill=\"var(--sc-start-ring)\"/>",
                fmt_num(sx),
                fmt_num(sy),
            ));
            out.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"5\" fill=\"var(--sc-start)\"/>",
                fmt_num(sx),
                fmt_num(sy),
            ));
        }
    }

    // Connectors with priority Z-order
    let edge_draw_prio = |r: &EdgeRoute| -> usize {
        let tone = r.edge.tone.unwrap_or(EditorialTone::Muted);
        if matches!(tone, EditorialTone::Link | EditorialTone::Focal | EditorialTone::Warn)
            || r.edge.thick == Some(true)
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
        let tone = r.edge.tone.unwrap_or(EditorialTone::Muted);
        let u_rank = node_rank.get(r.ce.u_id.as_str()).copied().unwrap_or(0);
        let v_rank = node_rank.get(r.ce.v_id.as_str()).copied().unwrap_or(0);
        let is_back_edge = v_rank < u_rank && tone == EditorialTone::Muted;
        let use_bus_hue = r.ce.bus_color_idx.is_some() && tone == EditorialTone::Muted;
        let stroke = match tone {
            EditorialTone::Focal => "var(--sc-tone-focal-stroke)".to_string(),
            EditorialTone::Link => "var(--sc-tone-link-stroke)".to_string(),
            EditorialTone::Warn => "var(--sc-tone-warn-stroke)".to_string(),
            _ if use_bus_hue => format!("var(--sc-bus-{})", r.ce.bus_color_idx.unwrap()),
            _ if is_back_edge => "var(--sc-edge-back)".to_string(),
            _ => "var(--sc-edge)".to_string(),
        };
        let marker = match tone {
            EditorialTone::Focal => format!("{m_prefix}arrow-focal"),
            EditorialTone::Link => format!("{m_prefix}arrow-link"),
            EditorialTone::Warn => format!("{m_prefix}arrow-warn"),
            _ if use_bus_hue => format!("{m_prefix}arrow-bus-{}", r.ce.bus_color_idx.unwrap()),
            _ if is_back_edge => format!("{m_prefix}arrow-back"),
            _ => format!("{m_prefix}arrow"),
        };
        let sw_val: f64 = if r.edge.thick == Some(true) {
            2.2
        } else if r.ce.is_long_edge {
            if is_back_edge || r.edge.dashed == Some(true) {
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
        let dash = if r.edge.dotted == Some(true) {
            " stroke-dasharray=\"3,3\""
        } else if r.edge.dashed == Some(true) {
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
        let rules_attr = r
            .edge
            .rules
            .as_ref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" data-rules=\"{}\"", esc_xml(&v.join(","))))
            .unwrap_or_default();
        let badges_attr = if !r.badge_list.is_empty() {
            format!(" data-badges=\"{}\"", esc_xml(&r.badge_list.join(",")))
        } else {
            String::new()
        };
        let tip = r
            .edge
            .label
            .as_deref()
            .filter(|l| !l.is_empty())
            .map(|l| format!("<title>{}</title>", esc_xml(l)))
            .unwrap_or_default();
        let halo_w = format!("{:.1}", sw_val + if r.ce.is_long_edge { 5.5 } else { 4.5 });
        let back_cls = if is_back_edge { " edge-back" } else { "" };
        let long_cls = if r.ce.is_long_edge { " edge-long" } else { "" };

        let mut origin_svg = String::new();
        let mut chevron_svg = String::new();
        if r.ce.is_long_edge && !r.pts.is_empty() {
            let p0 = r.pts[0];
            origin_svg = format!(
                "<circle class=\"edge-origin\" cx=\"{}\" cy=\"{}\" r=\"3.2\" fill=\"{stroke}\" stroke=\"var(--sc-paper)\" stroke-width=\"1.3\"/>",
                fmt_num(p0.x),
                fmt_num(p0.y),
            );
            for &seg in &r.segments {
                let len = (seg.x2 - seg.x1).hypot(seg.y2 - seg.y1);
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
                        oi != ri
                            && other
                                .segments
                                .iter()
                                .any(|&os| dist_point_to_seg(px, py, os) < 14.0)
                    });
                    if near_other {
                        continue;
                    }
                    let tip_pt = format!("{},{}", fmt_num(round4(px + ux * 3.0)), fmt_num(round4(py + uy * 3.0)));
                    let w1 = format!(
                        "{},{}",
                        fmt_num(round4(px - ux * 2.5 + nx * 3.5)),
                        fmt_num(round4(py - uy * 2.5 + ny * 3.5))
                    );
                    let w2 = format!(
                        "{},{}",
                        fmt_num(round4(px - ux * 2.5 - nx * 3.5)),
                        fmt_num(round4(py - uy * 2.5 - ny * 3.5))
                    );
                    chevron_svg.push_str(&format!(
                        "<polyline class=\"edge-mid-chevron\" points=\"{w1} {tip_pt} {w2}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
                    ));
                }
            }
        }

        let start_marker_attr = if r.edge.bidirectional == Some(true) {
            let sm = match tone {
                EditorialTone::Focal => format!("{m_prefix}arrow-start-focal"),
                EditorialTone::Link => format!("{m_prefix}arrow-start-link"),
                EditorialTone::Warn => format!("{m_prefix}arrow-start-warn"),
                _ if use_bus_hue => {
                    format!("{m_prefix}arrow-start-bus-{}", r.ce.bus_color_idx.unwrap())
                }
                _ if is_back_edge => format!("{m_prefix}arrow-start-back"),
                _ => format!("{m_prefix}arrow-start"),
            };
            format!(" marker-start=\"url(#{sm})\"")
        } else {
            String::new()
        };

        out.push(format!(
            "<g class=\"edge {}{back_cls}{long_cls}\" data-from=\"{}\" data-to=\"{}\"{rules_attr}{badges_attr}>{tip}<path d=\"{}\" fill=\"none\" stroke=\"var(--sc-paper)\" stroke-width=\"{halo_w}\" stroke-linecap=\"round\"/><path d=\"{}\" class=\"edge-stroke\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{sw}\" stroke-linecap=\"round\"{dash}{start_marker_attr} marker-end=\"url(#{marker})\"/>{origin_svg}{chevron_svg}</g>",
            tone_palette(tone).css_class,
            esc_xml(&r.edge.from),
            esc_xml(&r.edge.to),
            r.path_d,
            r.path_d,
        ));
    }

    // Opaque stage & zone header chips above edge strokes
    for z in &zone_frames {
        let meta = build_zone_header_meta(z, max_zone_depth);
        let mut parts: Vec<String> = Vec::new();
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
                parts.push(format!("<g class=\"zone-header\" data-depth=\"{}\">", z.depth));
                parts.push(format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"0.85\"/>",
                    fmt_num(chip_x),
                    fmt_num(chip_y),
                    fmt_num(chip_w),
                    fmt_num(chip_h),
                ));
                parts.push(format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"var(--sc-pill-zone-bg)\"/>",
                    fmt_num(chip_x + 3.0),
                    fmt_num(chip_y + 3.0),
                    fmt_num(badge_w),
                    fmt_num(chip_h - 6.0),
                ));
                parts.push(format!(
                    "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"8.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.06em\">{}</text>",
                    fmt_num(chip_x + 3.0 + round4(badge_w / 2.0)),
                    fmt_num(chip_y + round4(chip_h / 2.0)),
                    esc_xml(&badge),
                ));
                let rest_x = chip_x + badge_w + 10.0;
                if rest_lines.len() == 1 {
                    parts.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"8.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.09em\">{}</text>",
                        fmt_num(rest_x),
                        fmt_num(chip_y + round4(chip_h / 2.0)),
                        esc_xml(&rest_lines[0]),
                    ));
                } else if rest_lines.len() > 1 {
                    parts.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">{}</text>",
                        fmt_num(rest_x),
                        fmt_num(chip_y + 8.0),
                        esc_xml(&rest_lines[0]),
                    ));
                    parts.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">{}</text>",
                        fmt_num(rest_x),
                        fmt_num(chip_y + 18.0),
                        esc_xml(&rest_lines[1]),
                    ));
                }
            }
            HeaderMeta::Zone {
                lines,
                chip_x,
                chip_y,
                chip_w,
                chip_h,
            } => {
                parts.push(format!("<g class=\"zone-header\" data-depth=\"{}\">", z.depth));
                parts.push(format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"0.85\"/>",
                    fmt_num(chip_x),
                    fmt_num(chip_y),
                    fmt_num(chip_w),
                    fmt_num(chip_h),
                ));
                if max_zone_depth >= 2 {
                    parts.push(format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"22\" height=\"14\" rx=\"4\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"0.9\"/>",
                        fmt_num(chip_x + 4.0),
                        fmt_num(chip_y + 3.0),
                    ));
                    parts.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">L{}</text>",
                        fmt_num(chip_x + 15.0),
                        fmt_num(chip_y + 10.0),
                        z.depth + 1,
                    ));
                }
                let title_x = chip_x + if max_zone_depth >= 2 { 32.0 } else { 9.0 };
                if lines.len() > 1 {
                    parts.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">{}</text>",
                        fmt_num(title_x),
                        fmt_num(chip_y + 8.0),
                        esc_xml(&lines[0]),
                    ));
                    parts.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">{}</text>",
                        fmt_num(title_x),
                        fmt_num(chip_y + 18.0),
                        esc_xml(&lines[1]),
                    ));
                } else {
                    parts.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"9\" font-weight=\"700\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\" letter-spacing=\"0.09em\">{}</text>",
                        fmt_num(title_x),
                        fmt_num(chip_y + round4(chip_h / 2.0)),
                        esc_xml(&lines[0]),
                    ));
                }
            }
        }
        parts.push("</g>".to_string());
        out.push(parts.join(""));
    }

    // Edge label pills
    for r in &routes {
        let Some(ref short_lbl) = r.short_label else {
            continue;
        };
        let Some(ref lb) = r.label_box else {
            continue;
        };
        let tone = r.edge.tone.unwrap_or(EditorialTone::Muted);
        let u_rank = node_rank.get(r.ce.u_id.as_str()).copied().unwrap_or(0);
        let v_rank = node_rank.get(r.ce.v_id.as_str()).copied().unwrap_or(0);
        let is_back_edge = v_rank < u_rank && tone == EditorialTone::Muted;
        let use_bus_hue = r.ce.is_long_edge && r.ce.bus_color_idx.is_some() && tone == EditorialTone::Muted;
        let pill_stroke = match tone {
            EditorialTone::Focal => "var(--sc-tone-focal-tag)".to_string(),
            EditorialTone::Link => "var(--sc-tone-link-tag)".to_string(),
            EditorialTone::Warn => "var(--sc-tone-warn-tag)".to_string(),
            _ if use_bus_hue => format!("var(--sc-bus-{})", r.ce.bus_color_idx.unwrap()),
            _ => "var(--sc-pill-border)".to_string(),
        };
        let pill_sw = if use_bus_hue { "1.2" } else { "1" };
        let pill_dash = if (r.edge.dashed == Some(true) || is_back_edge)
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
        let rules_attr = r
            .edge
            .rules
            .as_ref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" data-rules=\"{}\"", esc_xml(&v.join(","))))
            .unwrap_or_default();
        let badges_attr = if !r.badge_list.is_empty() {
            format!(" data-badges=\"{}\"", esc_xml(&r.badge_list.join(",")))
        } else {
            String::new()
        };
        let tick_svg = lb
            .tick
            .map(|t| {
                format!(
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{pill_stroke}\" stroke-width=\"1\" opacity=\"0.65\"{pill_dash}/>",
                    fmt_num(t.x1),
                    fmt_num(t.y1),
                    fmt_num(t.x2),
                    fmt_num(t.y2),
                )
            })
            .unwrap_or_default();
        let rx = if lb.h > 24.0 { 9 } else { 11 };
        let mut parts = vec![
            format!(
                "<g class=\"edge-label\" data-from=\"{}\" data-to=\"{}\"{rules_attr}{badges_attr}>",
                esc_xml(&r.edge.from),
                esc_xml(&r.edge.to),
            ),
            format!(
                "<rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{rx}\" fill=\"{}\" stroke=\"{pill_stroke}\" stroke-width=\"{pill_sw}\"{pill_dash}/>",
                fmt_num(lb.x),
                fmt_num(lb.y),
                fmt_num(lb.w),
                fmt_num(lb.h),
                lb.bg,
            ),
            tick_svg,
        ];
        if !r.badge_list.is_empty() {
            let mut cx = lb.x + 8.0;
            for b in &r.badge_list {
                let bw = ceil4(text_width(b, 7.5, true, 0.06) + 9.0).max(20.0);
                let by = lb.y + 4.0;
                parts.push(format!(
                    "<rect class=\"edge-badge-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"var(--sc-badge-fill)\" stroke=\"var(--sc-badge-stroke)\" stroke-width=\"0.9\"/>",
                    fmt_num(cx),
                    fmt_num(by),
                    fmt_num(bw),
                ));
                parts.push(format!(
                    "<text class=\"edge-badge-text\" x=\"{}\" y=\"{}\" fill=\"var(--sc-badge-text)\" font-size=\"7.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.04em\">{}</text>",
                    fmt_num(cx + round4(bw / 2.0)),
                    fmt_num(by + 7.0),
                    esc_xml(b),
                ));
                cx += bw + 3.0;
            }
            if let Some(ref lt) = r.label_text {
                if !lt.is_empty() {
                    let text_x = cx + 3.0;
                    parts.push(format!(
                        "<text class=\"edge-label-text\" x=\"{}\" y=\"{}\" fill=\"{text_fill}\" font-size=\"10.5\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"start\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(text_x),
                        fmt_num(lb.y + 11.0),
                        esc_xml(lt),
                    ));
                }
            }
        } else if let Some(ref pl) = r.pill_lines {
            if pl.len() > 1 {
                parts.push(format!(
                    "<text class=\"edge-label-text\" x=\"{}\" y=\"{}\" fill=\"{text_fill}\" font-size=\"10\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(lb.tx),
                    fmt_num(lb.y + 9.5),
                    esc_xml(&pl[0]),
                ));
                parts.push(format!(
                    "<text class=\"edge-label-text\" x=\"{}\" y=\"{}\" fill=\"{text_fill}\" font-size=\"10\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(lb.tx),
                    fmt_num(lb.y + 20.5),
                    esc_xml(&pl[1]),
                ));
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
            let dir_pts = match pill_dir {
                LongDir::Right => format!(
                    "{},{} {},{} {},{}",
                    fmt_num(cx - 2.0),
                    fmt_num(cy - 3.0),
                    fmt_num(cx + 2.0),
                    fmt_num(cy),
                    fmt_num(cx - 2.0),
                    fmt_num(cy + 3.0)
                ),
                LongDir::Left => format!(
                    "{},{} {},{} {},{}",
                    fmt_num(cx + 2.0),
                    fmt_num(cy - 3.0),
                    fmt_num(cx - 2.0),
                    fmt_num(cy),
                    fmt_num(cx + 2.0),
                    fmt_num(cy + 3.0)
                ),
                LongDir::Down => format!(
                    "{},{} {},{} {},{}",
                    fmt_num(cx - 3.0),
                    fmt_num(cy - 2.0),
                    fmt_num(cx),
                    fmt_num(cy + 2.0),
                    fmt_num(cx + 3.0),
                    fmt_num(cy - 2.0)
                ),
                LongDir::Up => format!(
                    "{},{} {},{} {},{}",
                    fmt_num(cx - 3.0),
                    fmt_num(cy + 2.0),
                    fmt_num(cx),
                    fmt_num(cy - 2.0),
                    fmt_num(cx + 3.0),
                    fmt_num(cy + 2.0)
                ),
            };
            let dir_color = match tone {
                EditorialTone::Focal => "var(--sc-tone-focal-stroke)".to_string(),
                EditorialTone::Link => "var(--sc-tone-link-stroke)".to_string(),
                EditorialTone::Warn => "var(--sc-tone-warn-stroke)".to_string(),
                _ if use_bus_hue => format!("var(--sc-bus-{})", r.ce.bus_color_idx.unwrap()),
                _ => "var(--sc-muted)".to_string(),
            };
            parts.push(format!(
                "<text class=\"edge-label-text\" x=\"{}\" y=\"{}\" fill=\"{text_fill}\" font-size=\"10.5\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(text_x),
                fmt_num(cy),
                esc_xml(r.label_text.as_deref().unwrap_or(short_lbl)),
            ));
            parts.push(format!(
                "<polyline class=\"pill-dir\" points=\"{dir_pts}\" fill=\"none\" stroke=\"{dir_color}\" stroke-width=\"1.45\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>"
            ));
        } else {
            parts.push(format!(
                "<text class=\"edge-label-text\" x=\"{}\" y=\"{}\" fill=\"{text_fill}\" font-size=\"10.5\" font-weight=\"{font_weight}\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(lb.tx),
                fmt_num(lb.y + 11.0),
                esc_xml(r.label_text.as_deref().unwrap_or(short_lbl)),
            ));
        }
        parts.push("</g>".to_string());
        out.push(parts.join(""));
    }

    // Nodes
    for (ni, n) in all_nodes.iter().enumerate() {
        let tone = n.raw.tone.unwrap_or(EditorialTone::Default);
        let p = resolve_node_palette(&n.raw);
        let shape = n.raw.shape.unwrap_or_default();
        let dash = if n.raw.dotted == Some(true) {
            " stroke-dasharray=\"3,3\""
        } else if n.raw.dashed == Some(true) || shape == super::types::EditorialNodeShape::External {
            " stroke-dasharray=\"5,3.5\""
        } else {
            ""
        };
        let sw = if matches!(tone, EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link) {
            "1.8"
        } else {
            "1.2"
        };
        let rules_attr = n
            .raw
            .rules
            .as_ref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" data-rules=\"{}\"", esc_xml(&v.join(","))))
            .unwrap_or_default();
        let badges_attr = n
            .raw
            .badges
            .as_ref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" data-badges=\"{}\"", esc_xml(&v.join(","))))
            .unwrap_or_default();
        let is_healthy_phase = n.raw.phase_color.is_some()
            && matches!(
                n.raw.tone,
                None | Some(EditorialTone::Default) | Some(EditorialTone::Muted)
            );
        let box_attrs = format!(
            "data-x=\"{}\" data-y=\"{}\" data-w=\"{}\" data-h=\"{}\"",
            fmt_num(n.x),
            fmt_num(n.y),
            fmt_num(n.w),
            fmt_num(n.h),
        );

        out.push(format!(
            "<g class=\"node {}\" data-id=\"{}\" data-shape=\"{}\"{rules_attr}{badges_attr}>",
            p.css_class,
            esc_xml(&n.raw.id),
            shape.as_str(),
        ));
        if n.raw.detail.is_some() || !n.raw.label.is_empty() {
            let tip = match n.raw.detail {
                Some(ref det) if !det.is_empty() => format!("{} — {det}", n.raw.label),
                _ => n.raw.label.clone(),
            };
            out.push(format!("  <title>{}</title>", esc_xml(&tip)));
        }

        use super::types::EditorialNodeShape as S;
        match shape {
            S::Database => {
                let ry = 8.5;
                let top_y = n.y + ry;
                let bot_y = n.y + n.h - ry;
                let rx = round4(n.w / 2.0);
                let d_body = format!(
                    "M {} {} A {} {} 0 0 1 {} {} L {} {} A {} {} 0 0 1 {} {} Z",
                    fmt_num(n.x),
                    fmt_num(top_y),
                    fmt_num(rx),
                    fmt_num(ry),
                    fmt_num(n.x + n.w),
                    fmt_num(top_y),
                    fmt_num(n.x + n.w),
                    fmt_num(bot_y),
                    fmt_num(rx),
                    fmt_num(ry),
                    fmt_num(n.x),
                    fmt_num(bot_y),
                );
                out.push(format!(
                    "  <path class=\"node-bg\" {box_attrs} d=\"{d_body}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    p.fill, p.stroke,
                ));
                out.push(format!(
                    "  <path d=\"M {} {} A {} {} 0 0 0 {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-opacity=\"0.72\"/>",
                    fmt_num(n.x),
                    fmt_num(top_y),
                    fmt_num(rx),
                    fmt_num(ry),
                    fmt_num(n.x + n.w),
                    fmt_num(top_y),
                    p.stroke,
                ));
            }
            S::Queue => {
                let rx = 8.0;
                let left_x = n.x + rx;
                let right_x = n.x + n.w - rx;
                let ry = round4(n.h / 2.0);
                let d_queue = format!(
                    "M {} {} L {} {} A {} {} 0 0 1 {} {} L {} {} A {} {} 0 0 1 {} {} Z",
                    fmt_num(left_x),
                    fmt_num(n.y),
                    fmt_num(right_x),
                    fmt_num(n.y),
                    fmt_num(rx),
                    fmt_num(ry),
                    fmt_num(right_x),
                    fmt_num(n.y + n.h),
                    fmt_num(left_x),
                    fmt_num(n.y + n.h),
                    fmt_num(rx),
                    fmt_num(ry),
                    fmt_num(left_x),
                    fmt_num(n.y),
                );
                out.push(format!(
                    "  <path class=\"node-bg\" {box_attrs} d=\"{d_queue}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    p.fill, p.stroke,
                ));
                out.push(format!(
                    "  <ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-opacity=\"0.82\"/>",
                    fmt_num(right_x),
                    fmt_num(n.cy),
                    fmt_num(rx),
                    fmt_num(ry),
                    p.pill_fill,
                    p.stroke,
                ));
            }
            S::Diamond => {
                let pts = format!(
                    "{},{} {},{} {},{} {},{}",
                    fmt_num(n.cx),
                    fmt_num(n.y),
                    fmt_num(n.x + n.w),
                    fmt_num(n.cy),
                    fmt_num(n.cx),
                    fmt_num(n.y + n.h),
                    fmt_num(n.x),
                    fmt_num(n.cy),
                );
                out.push(format!(
                    "  <polygon class=\"node-bg\" {box_attrs} points=\"{pts}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-linejoin=\"round\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    p.fill, p.stroke,
                ));
            }
            S::Hexagon => {
                let cut = 14.0;
                let pts = format!(
                    "{},{} {},{} {},{} {},{} {},{} {},{}",
                    fmt_num(n.x + cut),
                    fmt_num(n.y),
                    fmt_num(n.x + n.w - cut),
                    fmt_num(n.y),
                    fmt_num(n.x + n.w),
                    fmt_num(n.cy),
                    fmt_num(n.x + n.w - cut),
                    fmt_num(n.y + n.h),
                    fmt_num(n.x + cut),
                    fmt_num(n.y + n.h),
                    fmt_num(n.x),
                    fmt_num(n.cy),
                );
                out.push(format!(
                    "  <polygon class=\"node-bg\" {box_attrs} points=\"{pts}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\" stroke-linejoin=\"round\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    p.fill, p.stroke,
                ));
            }
            S::Plain => {
                out.push(format!(
                    "  <rect class=\"node-bg\" {box_attrs} x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"var(--sc-paper)\" fill-opacity=\"0.92\" stroke=\"none\"/>",
                    fmt_num(n.x),
                    fmt_num(n.y),
                    fmt_num(n.w),
                    fmt_num(n.h),
                ));
            }
            _ => {
                let rx = if shape == S::Circle {
                    round4((n.h / 2.0).min(34.0))
                } else {
                    10.0
                };
                out.push(format!(
                    "  <rect class=\"node-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\"{dash} filter=\"url(#{m_prefix}shadow)\"/>",
                    fmt_num(n.x),
                    fmt_num(n.y),
                    fmt_num(n.w),
                    fmt_num(n.h),
                    fmt_num(rx),
                    p.fill,
                    p.stroke,
                ));
                if shape == S::Subroutine {
                    out.push(format!(
                        "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.15\" stroke-opacity=\"0.72\"/>",
                        fmt_num(n.x + 11.0),
                        fmt_num(n.y + 4.0),
                        fmt_num(n.x + 11.0),
                        fmt_num(n.y + n.h - 4.0),
                        p.stroke,
                    ));
                    out.push(format!(
                        "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.15\" stroke-opacity=\"0.72\"/>",
                        fmt_num(n.x + n.w - 11.0),
                        fmt_num(n.y + 4.0),
                        fmt_num(n.x + n.w - 11.0),
                        fmt_num(n.y + n.h - 4.0),
                        p.stroke,
                    ));
                } else if matches!(shape, S::Box | S::Person) {
                    out.push(format!(
                        "  <rect x=\"{}\" y=\"{}\" width=\"4.5\" height=\"{}\" fill=\"{}\" clip-path=\"url(#{m_prefix}clip-{ni})\"/>",
                        fmt_num(n.x),
                        fmt_num(n.y),
                        fmt_num(n.h),
                        p.accent,
                    ));
                } else if shape == S::External && n.raw.end != Some(true) {
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">↗</text>",
                        fmt_num(n.x + n.w - 12.0),
                        fmt_num(n.y + 14.0),
                        p.sub_text,
                    ));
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
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"3.4\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.25\"/>",
                fmt_num(px),
                fmt_num(py),
                p.stroke,
            ));
            out.push(format!(
                "  <path d=\"M {} {} Q {} {} {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.25\" stroke-linecap=\"round\"/>",
                fmt_num(px - 5.5),
                fmt_num(py + 8.5),
                fmt_num(px),
                fmt_num(py + 3.5),
                fmt_num(px + 5.5),
                fmt_num(py + 8.5),
                p.stroke,
            ));
            tag_start_x = n.x + 28.0;
        }

        if let Some(ref tag) = n.raw.tag {
            if !tag.is_empty() && shape != S::Diamond {
                let tw = ceil4(text_width(tag, 7.5, true, 0.08) + 12.0);
                out.push(format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"var(--sc-tag-bg)\" stroke=\"{}\" stroke-width=\"0.9\"/>",
                    fmt_num(tag_start_x),
                    fmt_num(n.y + 7.0),
                    fmt_num(tw),
                    p.tag_stroke,
                ));
                out.push(format!(
                    "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"7.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">{}</text>",
                    fmt_num(tag_start_x + round4(tw / 2.0)),
                    fmt_num(n.y + 14.0),
                    p.text,
                    esc_xml(tag),
                ));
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
                    out.push(format!(
                        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"{b_fill}\" stroke=\"{b_stroke}\" stroke-width=\"0.9\"/>",
                        fmt_num(bx),
                        fmt_num(badge_y),
                        fmt_num(bw),
                    ));
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"{b_text}\" font-size=\"7.5\" font-family=\"{FONT_MONO}\" font-weight=\"600\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.06em\">{}</text>",
                        fmt_num(bx + round4(bw / 2.0)),
                        fmt_num(badge_y + 7.0),
                        esc_xml(badge),
                    ));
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
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"6.5\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>",
                fmt_num(ex),
                fmt_num(ey),
                p.stroke,
            ));
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"3.5\" fill=\"{}\"/>",
                fmt_num(ex),
                fmt_num(ey),
                p.stroke,
            ));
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
            (n.sub_lines.len() as f64) * 14.0 + if is_healthy_phase { 8.0 } else { 3.0 }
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
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"13\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
                fmt_num(text_center_x),
                fmt_num(ty),
                esc_xml(line),
            ));
            ty += 17.0;
        }
        if !n.sub_lines.is_empty() {
            if is_healthy_phase && n.sub_lines.len() == 1 {
                let sline = &n.sub_lines[0];
                let pw = ceil4(text_width(sline, 9.5, false, 0.02) + 18.0).max(44.0);
                let px = round4(text_center_x - pw / 2.0);
                let py = ty - 9.0;
                out.push(format!(
                    "  <rect class=\"phase-pill\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"17\" rx=\"8.5\" fill=\"{}\"/>",
                    fmt_num(px),
                    fmt_num(py),
                    fmt_num(pw),
                    p.pill_fill,
                ));
                out.push(format!(
                    "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(text_center_x),
                    fmt_num(py + 8.5),
                    p.sub_text,
                    esc_xml(sline),
                ));
            } else {
                ty += 2.0;
                for sline in &n.sub_lines {
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
                        fmt_num(text_center_x),
                        fmt_num(ty),
                        p.sub_text,
                        esc_xml(sline),
                    ));
                    ty += 14.0;
                }
            }
        }
        out.push("</g>".to_string());
    }

    // Bottom footer legend strip
    if !legend_rows.is_empty() {
        let ly = content_bottom;
        out.push(format!(
            "<line x1=\"20\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
            fmt_num(ly),
            fmt_num(svg_w - 20.0),
            fmt_num(ly),
        ));
        out.push(format!(
            "<text x=\"28\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"9\" font-weight=\"600\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.14em\" dominant-baseline=\"central\">LEGEND</text>",
            fmt_num(ly + 24.0),
        ));
        for (item, x, row) in legend_rows {
            let ry = ly + 17.0 + (row as f64) * 26.0;
            let p = resolve_legend_palette(item);
            match item.kind.unwrap_or(LegendKind::Swatch) {
                LegendKind::Start => {
                    out.push(format!(
                        "<circle cx=\"{}\" cy=\"{}\" r=\"7\" fill=\"var(--sc-start-ring)\"/>",
                        fmt_num(x + 11.0),
                        fmt_num(ry + 7.0),
                    ));
                    out.push(format!(
                        "<circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"var(--sc-start)\"/>",
                        fmt_num(x + 11.0),
                        fmt_num(ry + 7.0),
                    ));
                    out.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(x + 26.0),
                        fmt_num(ry + 7.0),
                        esc_xml(&item.label),
                    ));
                }
                LegendKind::End => {
                    out.push(format!(
                        "<circle cx=\"{}\" cy=\"{}\" r=\"6.5\" fill=\"none\" stroke=\"var(--sc-ink)\" stroke-width=\"1.2\"/>",
                        fmt_num(x + 11.0),
                        fmt_num(ry + 7.0),
                    ));
                    out.push(format!(
                        "<circle cx=\"{}\" cy=\"{}\" r=\"3.5\" fill=\"var(--sc-ink)\"/>",
                        fmt_num(x + 11.0),
                        fmt_num(ry + 7.0),
                    ));
                    out.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(x + 26.0),
                        fmt_num(ry + 7.0),
                        esc_xml(&item.label),
                    ));
                }
                LegendKind::Edge => {
                    let stroke = match item.tone {
                        EditorialTone::Focal => "var(--sc-tone-focal-stroke)",
                        EditorialTone::Link => "var(--sc-tone-link-stroke)",
                        EditorialTone::Warn => "var(--sc-tone-warn-stroke)",
                        _ => "var(--sc-edge)",
                    };
                    let marker = match item.tone {
                        EditorialTone::Focal => format!("{m_prefix}arrow-focal"),
                        EditorialTone::Link => format!("{m_prefix}arrow-link"),
                        EditorialTone::Warn => format!("{m_prefix}arrow-warn"),
                        _ => format!("{m_prefix}arrow"),
                    };
                    let dash = if item.dotted == Some(true) {
                        " stroke-dasharray=\"3,3\""
                    } else if item.dashed == Some(true) {
                        " stroke-dasharray=\"5,4\""
                    } else {
                        ""
                    };
                    let lsw = if item.thick == Some(true) { "2.2" } else { "1.5" };
                    out.push(format!(
                        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke}\" stroke-width=\"{lsw}\"{dash} marker-end=\"url(#{marker})\"/>",
                        fmt_num(x),
                        fmt_num(ry + 7.0),
                        fmt_num(x + 20.0),
                        fmt_num(ry + 7.0),
                    ));
                    out.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(x + 28.0),
                        fmt_num(ry + 7.0),
                        p.sub_text,
                        esc_xml(&item.label),
                    ));
                }
                LegendKind::Swatch => {
                    let dash = if item.dotted == Some(true) {
                        " stroke-dasharray=\"3,3\""
                    } else if item.dashed == Some(true) {
                        " stroke-dasharray=\"5,4\""
                    } else {
                        ""
                    };
                    out.push(format!(
                        "<rect x=\"{}\" y=\"{}\" width=\"22\" height=\"14\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\"{dash}/>",
                        fmt_num(x),
                        fmt_num(ry),
                        p.fill,
                        p.stroke,
                    ));
                    out.push(format!(
                        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(x + 28.0),
                        fmt_num(ry + 7.0),
                        esc_xml(&item.label),
                    ));
                }
            }
        }
    }

    out.push("</svg>".to_string());
    BuiltSvg {
        svg: out.join("\n"),
        width: svg_w,
        height: svg_h,
    }
}
