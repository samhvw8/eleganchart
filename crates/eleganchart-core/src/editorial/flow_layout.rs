use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::profiles::{LayoutDensity, LayoutMode};

use super::atlas_layout::{build_atlas_section_svg, layout_atlas_section, AtlasStyle};
use super::banded_layout::{layout_banded_section, SectionLayoutOptions};
use super::route_polish::polish_deconflict_and_simplify_routes;
use super::emit_svg::{
    emit_section_svg, empty_finalized_section, finalize_section, BuiltSvg, BusAxis, EmitParams,
    FinalizedSection,
};
use super::geometry::{
    assign_ranks, ceil4, compute_zone_order_with_edges, format_edge_parts, merge_parallel_edges,
    node_size, order_ranks, partition_two_page_intervals, rects_overlap, round4, segments_of,
    zone_parts_of,
};
use super::layout_util::{is_healthy_phase, node_rect, pts_bbox, GridIndex};
use super::types::{
    ClassEdge, Direction, EdgeKind, EdgeRoute, EditorialDiagramKind, EditorialNodeShape,
    EditorialPhaseColor, EditorialSection, EditorialTone, LEdgeMode, LayoutNode, Point, Rect, Seg,
    Side, ZoneFrame,
};

struct RankSpan {
    min_r: usize,
    max_r: usize,
    parts: Vec<String>,
}

enum ZonePackKind {
    Zone {
        full_path: String,
        tracks: Vec<ZonePackTrack>,
        leaf_bands_present: bool,
        leaf_span: f64,
    },
    Direct {
        rank: usize,
        members: Vec<usize>,
    },
}

struct ZonePackItem {
    kind: ZonePackKind,
    min_r: usize,
    max_r: usize,
    order_key: usize,
    outer_size: f64,
}

struct ZonePackTrack {
    last_max_r: isize,
    items: Vec<ZonePackItem>,
    size: f64,
}

#[derive(Clone)]
enum PortReqKind {
    Edge { ce_idx: usize, node_idx: usize, role: &'static str },
    Start { node_idx: usize },
}

#[derive(Clone)]
struct PortReq {
    kind: PortReqKind,
    side: Side,
    peer_pos: f64,
}

struct PortGroupEntry {
    req: PortReq,
    span: f64,
    start: f64,
    is_vert: bool,
}

fn side_idx(s: Side) -> usize {
    match s {
        Side::Left => 0,
        Side::Right => 1,
        Side::Top => 2,
        Side::Bottom => 3,
    }
}

fn bus_spans_overlap(a: &ClassEdge, b: &ClassEdge) -> bool {
    a.min_r <= b.max_r && b.min_r <= a.max_r
}

fn is_under_prefix(path_str: Option<&str>, prefix: &str) -> bool {
    let Some(ps) = path_str else {
        return false;
    };
    if ps == prefix {
        return true;
    }
    ps.strip_prefix(prefix)
        .is_some_and(|rest| rest.starts_with(" / "))
}

fn resolve_atlas_style(
    section: &EditorialSection,
    options: SectionLayoutOptions<'_>,
) -> Option<AtlasStyle> {
    match options.layout {
        LayoutMode::Atlas => Some(AtlasStyle::Atlas),
        LayoutMode::Organic => Some(AtlasStyle::OrganicInk),
        _ if !options.layout_explicit
            && matches!(
                section.diagram_kind,
                Some(EditorialDiagramKind::PatternMap | EditorialDiagramKind::Mindmap)
            ) =>
        {
            Some(AtlasStyle::Atlas)
        }
        _ => None,
    }
}

pub fn build_section_svg(
    section: &EditorialSection,
    section_index: usize,
    slug_prefix: &str,
    options: SectionLayoutOptions<'_>,
) -> BuiltSvg {
    if let Some(style) = resolve_atlas_style(section, options) {
        return build_atlas_section_svg(section, section_index, slug_prefix, options, style);
    }
    emit_section_svg(layout_section(section, section_index, slug_prefix, options))
}

pub fn layout_section<'a>(
    section: &'a EditorialSection,
    section_index: usize,
    slug_prefix: &'a str,
    options: SectionLayoutOptions<'a>,
) -> FinalizedSection<'a> {
    if let Some(style) = resolve_atlas_style(section, options) {
        return layout_atlas_section(section, section_index, slug_prefix, options, style);
    }
    if options.layout == LayoutMode::Bands || options.layout == LayoutMode::Columns {
        return layout_banded_section(section, section_index, slug_prefix, options);
    }
    let density = options.density;
    let edge_style = options.edge_style;
    let dir = section.direction;

    if section.nodes.is_empty() {
        return empty_finalized_section(
            section,
            section_index,
            slug_prefix,
            options.theme,
            options.profile,
            density,
            edge_style,
            options.motion,
        );
    }

    let merged_edges = merge_parallel_edges(&section.edges);
    let ranks = assign_ranks(&section.nodes, &merged_edges, dir);

    let mut node_idx_by_id: BTreeMap<String, usize> = BTreeMap::new();
    for (i, n) in section.nodes.iter().enumerate() {
        node_idx_by_id.insert(n.id.clone(), i);
    }

    let mut port_counts: Vec<[usize; 4]> = vec![[0; 4]; section.nodes.len()];
    for (ni, n) in section.nodes.iter().enumerate() {
        if n.start == Some(true) {
            let s = if dir == Direction::LR {
                Side::Left
            } else {
                Side::Top
            };
            port_counts[ni][side_idx(s)] += 1;
        }
    }
    for e in &merged_edges {
        if e.from == e.to {
            continue;
        }
        let Some(&ui) = node_idx_by_id.get(&e.from) else {
            continue;
        };
        let Some(&vi) = node_idx_by_id.get(&e.to) else {
            continue;
        };
        let rf = ranks.get(&e.from).copied().unwrap_or(0);
        let rt = ranks.get(&e.to).copied().unwrap_or(0);
        if rf == rt {
            if dir == Direction::LR {
                port_counts[ui][side_idx(Side::Bottom)] += 1;
                port_counts[vi][side_idx(Side::Top)] += 1;
            } else {
                port_counts[ui][side_idx(Side::Right)] += 1;
                port_counts[vi][side_idx(Side::Left)] += 1;
            }
            continue;
        }
        let fwd = rt > rf;
        if dir == Direction::LR {
            port_counts[ui][side_idx(if fwd { Side::Right } else { Side::Left })] += 1;
            port_counts[vi][side_idx(if fwd { Side::Left } else { Side::Right })] += 1;
        } else {
            port_counts[ui][side_idx(if fwd { Side::Bottom } else { Side::Top })] += 1;
            port_counts[vi][side_idx(if fwd { Side::Top } else { Side::Bottom })] += 1;
        }
    }

    let mut nodes: Vec<LayoutNode> = Vec::with_capacity(section.nodes.len());
    for (ni, n) in section.nodes.iter().enumerate() {
        let cnts = port_counts[ni];
        let lr_max = cnts[0].max(cnts[1]);
        let tb_max = cnts[2].max(cnts[3]);
        let sized = node_size(n, dir, lr_max, tb_max, is_healthy_phase(n), density);
        nodes.push(LayoutNode {
            raw: n.clone(),
            title_lines: sized.title_lines,
            sub_lines: sized.sub_lines,
            rank: ranks.get(&n.id).copied().unwrap_or(0),
            order: 0,
            x: 0.0,
            y: 0.0,
            w: sized.w,
            h: sized.h,
            cx: 0.0,
            cy: 0.0,
        });
    }

    let max_rank = nodes.iter().map(|n| n.rank).max().unwrap_or(0);

    let (zone_order, max_zone_depth) = compute_zone_order_with_edges(&section.nodes, &merged_edges);
    let distinct_zoned_count = zone_order.len().saturating_sub(1);

    // Normalize stored n.zone strings identically to " / "-joined paths
    for n in &mut nodes {
        let parts = zone_parts_of(n.raw.zone.as_deref());
        n.raw.zone = if parts.is_empty() {
            None
        } else {
            Some(parts.join(" / "))
        };
    }

    let mut by_rank_nodes: Vec<Vec<LayoutNode>> = vec![Vec::new(); max_rank + 1];
    for n in &nodes {
        by_rank_nodes[n.rank].push(n.clone());
    }
    order_ranks(&mut by_rank_nodes, &merged_edges, &zone_order);

    let mut by_rank: Vec<Vec<usize>> = Vec::with_capacity(by_rank_nodes.len());
    for rank_list in &by_rank_nodes {
        let mut idxs = Vec::with_capacity(rank_list.len());
        for ln in rank_list {
            if let Some(&ni) = node_idx_by_id.get(&ln.raw.id) {
                nodes[ni].order = ln.order;
                nodes[ni].rank = ln.rank;
                idxs.push(ni);
            }
        }
        by_rank.push(idxs);
    }

    // Classify every merged edge
    struct FlowEdge {
        ce: ClassEdge,
        u_idx: usize,
        v_idx: usize,
    }
    let mut flow_edges: Vec<FlowEdge> = Vec::new();
    for (idx, edge) in merged_edges.iter().enumerate() {
        let Some(&ui) = node_idx_by_id.get(&edge.from) else {
            continue;
        };
        let Some(&vi) = node_idx_by_id.get(&edge.to) else {
            continue;
        };
        let parts = format_edge_parts(edge.label.as_deref(), edge.badges.as_deref(), None);
        let nu = &nodes[ui];
        let nv = &nodes[vi];
        let kind = if ui == vi {
            EdgeKind::SelfLoop
        } else if nu.rank == nv.rank {
            if nu.order.abs_diff(nv.order) == 1 {
                EdgeKind::SameRankAdjacent
            } else {
                EdgeKind::SameRankNonAdjacent
            }
        } else if nu.rank.abs_diff(nv.rank) == 1 {
            EdgeKind::Adjacent
        } else {
            EdgeKind::Bus
        };
        let pair_order = if nu.raw.id < nv.raw.id { 0 } else { 1 };
        flow_edges.push(FlowEdge {
            ce: ClassEdge {
                idx,
                edge: edge.clone(),
                u_id: nu.raw.id.clone(),
                v_id: nv.raw.id.clone(),
                kind,
                short_label: parts.short_label,
                label_text: parts.label_text,
                pill_lines: parts.pill_lines,
                badge_list: parts.badge_list,
                pill_w: parts.pill_w,
                pill_h: parts.pill_h,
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
                min_r: nu.rank.min(nv.rank),
                max_r: nu.rank.max(nv.rank),
                gutter_idx: None,
                same_rank_offset: None,
                pair_order: Some(pair_order),
            },
            u_idx: ui,
            v_idx: vi,
        });
    }

    // Phase 1: Cross-axis placement (y/cy in LR, x/cx in TD)
    let has_zones = nodes.iter().any(|n| n.raw.zone.is_some());
    let use_band_zones = has_zones && (distinct_zoned_count >= 2 || max_zone_depth >= 2);
    let zone_pad_x = match density {
        LayoutDensity::Compact => 10.0,
        LayoutDensity::Spacious => 22.0,
        LayoutDensity::Balanced => 18.0,
    };
    let zone_pad_top = match density {
        LayoutDensity::Compact => 28.0,
        LayoutDensity::Spacious => 40.0,
        LayoutDensity::Balanced => 34.0,
    };
    let zone_pad_bottom = match density {
        LayoutDensity::Compact => 10.0,
        LayoutDensity::Spacious => 22.0,
        LayoutDensity::Balanced => 18.0,
    };
    let zone_wall_gap = match density {
        LayoutDensity::Compact => 8.0,
        LayoutDensity::Spacious => 24.0,
        LayoutDensity::Balanced => 16.0,
    };

    let mut prefix_rank_span_list: Vec<(String, RankSpan)> = Vec::new();
    let mut prefix_rank_span_idx: BTreeMap<String, usize> = BTreeMap::new();
    if use_band_zones {
        for n in &nodes {
            let parts = zone_parts_of(n.raw.zone.as_deref());
            for d in 1..=parts.len() {
                let pk = parts[..d].join(" / ");
                if let Some(&pi) = prefix_rank_span_idx.get(&pk) {
                    let sp = &mut prefix_rank_span_list[pi].1;
                    sp.min_r = sp.min_r.min(n.rank);
                    sp.max_r = sp.max_r.max(n.rank);
                } else {
                    let pi = prefix_rank_span_list.len();
                    prefix_rank_span_idx.insert(pk.clone(), pi);
                    prefix_rank_span_list.push((
                        pk,
                        RankSpan {
                            min_r: n.rank,
                            max_r: n.rank,
                            parts: parts[..d].to_vec(),
                        },
                    ));
                }
            }
        }
    }

    let mut same_adj_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
    for fe in &flow_edges {
        if fe.ce.kind == EdgeKind::SameRankAdjacent {
            same_adj_pairs.insert((fe.u_idx.min(fe.v_idx), fe.u_idx.max(fe.v_idx)));
        }
    }
    let has_direct_same_adj = |ai: usize, bi: usize| -> bool {
        same_adj_pairs.contains(&(ai.min(bi), ai.max(bi)))
    };

    let self_loop_nodes: BTreeSet<usize> = flow_edges
        .iter()
        .filter(|fe| fe.ce.kind == EdgeKind::SelfLoop)
        .map(|fe| fe.u_idx)
        .collect();
    let self_loop_count = flow_edges
        .iter()
        .filter(|fe| fe.ce.kind == EdgeKind::SelfLoop)
        .count();

    let (lr_same_edge_gap, lr_node_gap, lr_zoned_same_edge_gap, lr_zoned_node_gap, lr_zone_sep) =
        match density {
            LayoutDensity::Compact => (50.0, 24.0, 46.0, 20.0, 16.0),
            LayoutDensity::Spacious => (76.0, 50.0, 68.0, 40.0, 34.0),
            LayoutDensity::Balanced => (68.0, 40.0, 58.0, 32.0, 28.0),
        };
    let (td_same_edge_gap, td_node_gap, td_zoned_same_edge_gap, td_zoned_node_gap, td_zone_sep) =
        match density {
            LayoutDensity::Compact => (100.0, 24.0, 92.0, 20.0, 18.0),
            LayoutDensity::Spacious => (156.0, 50.0, 136.0, 44.0, 40.0),
            LayoutDensity::Balanced => (140.0, 40.0, 120.0, 34.0, 32.0),
        };
    let track_gap_lr = match density {
        LayoutDensity::Compact => 10.0,
        LayoutDensity::Spacious => 24.0,
        LayoutDensity::Balanced => 16.0,
    };
    let track_gap_td = match density {
        LayoutDensity::Compact => 14.0,
        LayoutDensity::Spacious => 26.0,
        LayoutDensity::Balanced => 18.0,
    };

    if use_band_zones {
        let is_rank_inside_zones = |r: usize| -> bool {
            prefix_rank_span_list
                .iter()
                .any(|(_, sp)| sp.min_r <= r && r <= sp.max_r)
        };

        let member_span_lr =
            |nodes_ref: &[LayoutNode], members: &[usize], same_gap: f64, normal_gap: f64| -> f64 {
                let mut sum = 0.0;
                for (i, &mi) in members.iter().enumerate() {
                    let self_gap = if self_loop_nodes.contains(&mi) {
                        64.0
                    } else {
                        0.0
                    };
                    if i > 0 {
                        let g = if has_direct_same_adj(members[i - 1], mi) {
                            same_gap
                        } else {
                            normal_gap
                        };
                        sum += g.max(self_gap);
                    } else if self_gap > 0.0 {
                        sum += 56.0;
                    }
                    sum += nodes_ref[mi].h;
                }
                sum
            };

        let place_members_cross_lr =
            |members: &[usize], top_y: f64, same_gap: f64, normal_gap: f64, nodes_mut: &mut [LayoutNode]| {
                let mut y = top_y;
                for (i, &mi) in members.iter().enumerate() {
                    let self_gap = if self_loop_nodes.contains(&mi) {
                        64.0
                    } else {
                        0.0
                    };
                    if i > 0 {
                        let g = if has_direct_same_adj(members[i - 1], mi) {
                            same_gap
                        } else {
                            normal_gap
                        };
                        y += g.max(self_gap);
                    } else if self_gap > 0.0 {
                        y += 56.0;
                    }
                    let n = &mut nodes_mut[mi];
                    n.y = y;
                    n.cy = n.y + round4(n.h / 2.0);
                    y += n.h;
                }
            };

        let member_span_td =
            |nodes_ref: &[LayoutNode], members: &[usize], same_gap: f64, normal_gap: f64| -> f64 {
                let mut sum = 0.0;
                for (i, &mi) in members.iter().enumerate() {
                    if i > 0 {
                        sum += if has_direct_same_adj(members[i - 1], mi) {
                            same_gap
                        } else {
                            normal_gap
                        };
                    }
                    sum += nodes_ref[mi].w;
                }
                sum
            };

        let place_members_cross_td =
            |members: &[usize], left_x: f64, same_gap: f64, normal_gap: f64, nodes_mut: &mut [LayoutNode]| {
                let mut x = left_x;
                for (i, &mi) in members.iter().enumerate() {
                    if i > 0 {
                        x += if has_direct_same_adj(members[i - 1], mi) {
                            same_gap
                        } else {
                            normal_gap
                        };
                    }
                    let n = &mut nodes_mut[mi];
                    n.x = x;
                    n.cx = n.x + round4(n.w / 2.0);
                    x += n.w;
                }
            };

        fn pack_into_tracks(
            mut items: Vec<ZonePackItem>,
            gap: f64,
        ) -> (Vec<ZonePackTrack>, f64) {
            items.sort_by(|a, b| {
                a.min_r
                    .cmp(&b.min_r)
                    .then_with(|| a.max_r.cmp(&b.max_r))
                    .then_with(|| a.order_key.cmp(&b.order_key))
            });
            let mut tracks: Vec<ZonePackTrack> = Vec::new();
            for it in items {
                let pos = tracks.iter().position(|t| (it.min_r as isize) > t.last_max_r);
                let ti = match pos {
                    Some(i) => i,
                    None => {
                        tracks.push(ZonePackTrack {
                            last_max_r: -1,
                            items: Vec::new(),
                            size: 0.0,
                        });
                        tracks.len() - 1
                    }
                };
                tracks[ti].last_max_r = tracks[ti].last_max_r.max(it.max_r as isize);
                tracks[ti].size = tracks[ti].size.max(it.outer_size);
                tracks[ti].items.push(it);
            }
            let inner_size = tracks.iter().map(|t| t.size).sum::<f64>()
                + (tracks.len().saturating_sub(1) as f64) * gap;
            (tracks, inner_size)
        }

        let axis_is_lr = dir == Direction::LR;
        let track_gap = if axis_is_lr {
            track_gap_lr
        } else {
            track_gap_td
        };
        let pad_start = if axis_is_lr { zone_pad_top } else { zone_pad_x };
        let pad_end = if axis_is_lr {
            zone_pad_bottom
        } else {
            zone_pad_x
        };

        #[allow(clippy::too_many_arguments)]
        fn build_zone_pack_node(
            pk: &str,
            prefix_rank_span_list: &[(String, RankSpan)],
            prefix_rank_span_idx: &BTreeMap<String, usize>,
            by_rank: &[Vec<usize>],
            nodes: &[LayoutNode],
            zone_order: &BTreeMap<String, usize>,
            axis_is_lr: bool,
            track_gap: f64,
            pad_start: f64,
            pad_end: f64,
            member_span_lr: &dyn Fn(&[LayoutNode], &[usize], f64, f64) -> f64,
            member_span_td: &dyn Fn(&[LayoutNode], &[usize], f64, f64) -> f64,
            lr_zoned_same_edge_gap: f64,
            lr_zoned_node_gap: f64,
            td_zoned_same_edge_gap: f64,
            td_zoned_node_gap: f64,
        ) -> ZonePackItem {
            let depth = zone_parts_of(Some(pk)).len();
            let child_prefixes: Vec<&str> = prefix_rank_span_list
                .iter()
                .filter(|(_, sp)| {
                    sp.parts.len() == depth + 1 && sp.parts[..depth].join(" / ") == pk
                })
                .map(|(ck, _)| ck.as_str())
                .collect();
            let span = &prefix_rank_span_list[prefix_rank_span_idx[pk]].1;

            if child_prefixes.is_empty() {
                let mut leaf_span: f64 = if axis_is_lr { 48.0 } else { 132.0 };
                for r in span.min_r..=span.max_r {
                    let members: Vec<usize> = by_rank[r]
                        .iter()
                        .copied()
                        .filter(|&ni| nodes[ni].raw.zone.as_deref() == Some(pk))
                        .collect();
                    if members.is_empty() {
                        continue;
                    }
                    let s = if axis_is_lr {
                        member_span_lr(nodes, &members, lr_zoned_same_edge_gap, lr_zoned_node_gap)
                    } else {
                        member_span_td(nodes, &members, td_zoned_same_edge_gap, td_zoned_node_gap)
                    };
                    leaf_span = leaf_span.max(s);
                }
                return ZonePackItem {
                    kind: ZonePackKind::Zone {
                        full_path: pk.to_string(),
                        tracks: Vec::new(),
                        leaf_bands_present: true,
                        leaf_span,
                    },
                    min_r: span.min_r,
                    max_r: span.max_r,
                    order_key: zone_order.get(pk).copied().unwrap_or(0),
                    outer_size: pad_start + leaf_span + pad_end,
                };
            }

            let mut sub_items: Vec<ZonePackItem> = child_prefixes
                .into_iter()
                .map(|ck| {
                    build_zone_pack_node(
                        ck,
                        prefix_rank_span_list,
                        prefix_rank_span_idx,
                        by_rank,
                        nodes,
                        zone_order,
                        axis_is_lr,
                        track_gap,
                        pad_start,
                        pad_end,
                        member_span_lr,
                        member_span_td,
                        lr_zoned_same_edge_gap,
                        lr_zoned_node_gap,
                        td_zoned_same_edge_gap,
                        td_zoned_node_gap,
                    )
                })
                .collect();
            for r in span.min_r..=span.max_r {
                let direct_members: Vec<usize> = by_rank[r]
                    .iter()
                    .copied()
                    .filter(|&ni| nodes[ni].raw.zone.as_deref() == Some(pk))
                    .collect();
                if direct_members.is_empty() {
                    continue;
                }
                let ds = if axis_is_lr {
                    member_span_lr(nodes, &direct_members, lr_zoned_same_edge_gap, lr_zoned_node_gap)
                } else {
                    member_span_td(nodes, &direct_members, td_zoned_same_edge_gap, td_zoned_node_gap)
                };
                sub_items.push(ZonePackItem {
                    kind: ZonePackKind::Direct {
                        rank: r,
                        members: direct_members,
                    },
                    min_r: r,
                    max_r: r,
                    order_key: zone_order.get(pk).copied().unwrap_or(0),
                    outer_size: ds,
                });
            }
            let (tracks, inner_size) = pack_into_tracks(sub_items, track_gap);
            let min_inner: f64 = if axis_is_lr { 48.0 } else { 132.0 };
            ZonePackItem {
                kind: ZonePackKind::Zone {
                    full_path: pk.to_string(),
                    tracks,
                    leaf_bands_present: false,
                    leaf_span: 0.0,
                },
                min_r: span.min_r,
                max_r: span.max_r,
                order_key: zone_order.get(pk).copied().unwrap_or(0),
                outer_size: pad_start + min_inner.max(inner_size) + pad_end,
            }
        }

        let top_prefixes: Vec<String> = prefix_rank_span_list
            .iter()
            .filter(|(_, sp)| sp.parts.len() == 1)
            .map(|(pk, _)| pk.clone())
            .collect();
        let top_nodes: Vec<ZonePackItem> = top_prefixes
            .iter()
            .map(|pk| {
                build_zone_pack_node(
                    pk,
                    &prefix_rank_span_list,
                    &prefix_rank_span_idx,
                    &by_rank,
                    &nodes,
                    &zone_order,
                    axis_is_lr,
                    track_gap,
                    pad_start,
                    pad_end,
                    &member_span_lr,
                    &member_span_td,
                    lr_zoned_same_edge_gap,
                    lr_zoned_node_gap,
                    td_zoned_same_edge_gap,
                    td_zoned_node_gap,
                )
            })
            .collect();
        let (root_tracks, root_inner_size) = pack_into_tracks(top_nodes, track_gap);

        let mut leaf_bands: Vec<(String, f64, f64)> = Vec::new();
        let mut direct_placements: Vec<(usize, Vec<usize>, f64)> = Vec::new();

        #[allow(clippy::too_many_arguments)]
        fn assign_pack_coords(
            tracks: &[ZonePackTrack],
            origin: f64,
            track_gap: f64,
            pad_start: f64,
            leaf_bands: &mut Vec<(String, f64, f64)>,
            direct_placements: &mut Vec<(usize, Vec<usize>, f64)>,
        ) {
            let mut cur = origin;
            for tr in tracks {
                for it in &tr.items {
                    let item_start = cur + ceil4((tr.size - it.outer_size) / 2.0);
                    match &it.kind {
                        ZonePackKind::Direct { rank, members } => {
                            direct_placements.push((*rank, members.clone(), item_start));
                        }
                        ZonePackKind::Zone {
                            full_path,
                            tracks: sub_tracks,
                            leaf_bands_present,
                            leaf_span,
                        } => {
                            if *leaf_bands_present {
                                leaf_bands.push((
                                    full_path.clone(),
                                    item_start + pad_start,
                                    *leaf_span,
                                ));
                            } else {
                                assign_pack_coords(
                                    sub_tracks,
                                    item_start + pad_start,
                                    track_gap,
                                    pad_start,
                                    leaf_bands,
                                    direct_placements,
                                );
                            }
                        }
                    }
                }
                cur += tr.size + track_gap;
            }
        }

        assign_pack_coords(
            &root_tracks,
            0.0,
            track_gap,
            pad_start,
            &mut leaf_bands,
            &mut direct_placements,
        );

        if dir == Direction::LR {
            let zoned_bottom = root_inner_size;
            for r in 0..=max_rank {
                let rank_has_zoned = is_rank_inside_zones(r);
                for (zk, b_start, b_size) in &leaf_bands {
                    let members: Vec<usize> = by_rank[r]
                        .iter()
                        .copied()
                        .filter(|&ni| nodes[ni].raw.zone.as_deref() == Some(zk.as_str()))
                        .collect();
                    if members.is_empty() {
                        continue;
                    }
                    let total_h = member_span_lr(&nodes, &members, lr_zoned_same_edge_gap, lr_zoned_node_gap);
                    let y0 = ceil4(b_start + ((b_size - total_h) / 2.0).max(0.0));
                    place_members_cross_lr(
                        &members,
                        y0,
                        lr_zoned_same_edge_gap,
                        lr_zoned_node_gap,
                        &mut nodes,
                    );
                }
                for (dp_rank, dp_members, dp_start) in &direct_placements {
                    if *dp_rank != r {
                        continue;
                    }
                    place_members_cross_lr(
                        dp_members,
                        *dp_start,
                        lr_zoned_same_edge_gap,
                        lr_zoned_node_gap,
                        &mut nodes,
                    );
                }
                let unzoned: Vec<usize> = by_rank[r]
                    .iter()
                    .copied()
                    .filter(|&ni| nodes[ni].raw.zone.is_none())
                    .collect();
                if !unzoned.is_empty() {
                    let total_h = member_span_lr(&nodes, &unzoned, lr_same_edge_gap, lr_node_gap);
                    let y0 = if rank_has_zoned {
                        ceil4(
                            zoned_bottom
                                + if density == LayoutDensity::Compact {
                                    30.0
                                } else {
                                    48.0
                                },
                        )
                    } else {
                        ceil4(((zoned_bottom - total_h) / 2.0).max(0.0))
                    };
                    place_members_cross_lr(&unzoned, y0, lr_same_edge_gap, lr_node_gap, &mut nodes);
                }
            }
        } else {
            let zoned_right = root_inner_size;
            for r in 0..=max_rank {
                let rank_has_zoned = is_rank_inside_zones(r);
                for (zk, b_start, b_size) in &leaf_bands {
                    let members: Vec<usize> = by_rank[r]
                        .iter()
                        .copied()
                        .filter(|&ni| nodes[ni].raw.zone.as_deref() == Some(zk.as_str()))
                        .collect();
                    if members.is_empty() {
                        continue;
                    }
                    let total_w = member_span_td(&nodes, &members, td_zoned_same_edge_gap, td_zoned_node_gap);
                    let x0 = ceil4(b_start + ((b_size - total_w) / 2.0).max(0.0));
                    place_members_cross_td(
                        &members,
                        x0,
                        td_zoned_same_edge_gap,
                        td_zoned_node_gap,
                        &mut nodes,
                    );
                }
                for (dp_rank, dp_members, dp_start) in &direct_placements {
                    if *dp_rank != r {
                        continue;
                    }
                    place_members_cross_td(
                        dp_members,
                        *dp_start,
                        td_zoned_same_edge_gap,
                        td_zoned_node_gap,
                        &mut nodes,
                    );
                }
                let unzoned: Vec<usize> = by_rank[r]
                    .iter()
                    .copied()
                    .filter(|&ni| nodes[ni].raw.zone.is_none())
                    .collect();
                if !unzoned.is_empty() {
                    let total_w = member_span_td(&nodes, &unzoned, td_same_edge_gap, td_node_gap);
                    let x0 = if rank_has_zoned {
                        ceil4(
                            zoned_right
                                + if density == LayoutDensity::Compact {
                                    28.0
                                } else {
                                    40.0
                                },
                        )
                    } else {
                        ceil4(((zoned_right - total_w) / 2.0).max(0.0))
                    };
                    place_members_cross_td(&unzoned, x0, td_same_edge_gap, td_node_gap, &mut nodes);
                }
            }
        }
    } else if dir == Direction::LR {
        let rank_heights: Vec<f64> = by_rank
            .iter()
            .map(|list| {
                let mut total = 0.0;
                for (i, &mi) in list.iter().enumerate() {
                    if i > 0 {
                        let same_edge = has_direct_same_adj(list[i - 1], mi);
                        let extra_zone = if nodes[mi].raw.zone != nodes[list[i - 1]].raw.zone {
                            lr_zone_sep
                        } else {
                            0.0
                        };
                        total += (if same_edge { lr_same_edge_gap } else { lr_node_gap })
                            + extra_zone;
                    }
                    total += nodes[mi].h;
                }
                total
            })
            .collect();
        let max_col_h = rank_heights.iter().copied().fold(88.0_f64, f64::max);

        for (r, list) in by_rank.iter().enumerate() {
            let mut y = ceil4(((max_col_h - rank_heights[r]) / 2.0).max(0.0));
            for (i, &mi) in list.iter().enumerate() {
                if i > 0 {
                    let same_edge = has_direct_same_adj(list[i - 1], mi);
                    let extra_zone = if nodes[mi].raw.zone != nodes[list[i - 1]].raw.zone {
                        lr_zone_sep
                    } else {
                        0.0
                    };
                    y += (if same_edge { lr_same_edge_gap } else { lr_node_gap }) + extra_zone;
                }
                let n = &mut nodes[mi];
                n.y = y;
                n.cy = n.y + round4(n.h / 2.0);
                y += n.h;
            }
        }

        if !has_zones {
            let mut adj_peers: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
            for e in &merged_edges {
                if e.from == e.to {
                    continue;
                }
                if let (Some(&ui), Some(&vi)) =
                    (node_idx_by_id.get(&e.from), node_idx_by_id.get(&e.to))
                {
                    adj_peers[ui].push(vi);
                    adj_peers[vi].push(ui);
                }
            }
            for _v_pass in 0..2 {
                for r in 0..=max_rank {
                    if by_rank[r].len() != 1 {
                        continue;
                    }
                    let ni = by_rank[r][0];
                    let n_rank = nodes[ni].rank;
                    let n_h = nodes[ni].h;
                    let mut w_sum = 0.0;
                    let mut cy_sum = 0.0;
                    for &pi in &adj_peers[ni] {
                        let p_rank = nodes[pi].rank;
                        if p_rank == n_rank {
                            continue;
                        }
                        let w = if p_rank.abs_diff(n_rank) == 1 {
                            2.0
                        } else {
                            1.0
                        };
                        w_sum += w;
                        cy_sum += nodes[pi].cy * w;
                    }
                    if w_sum == 0.0 {
                        continue;
                    }
                    let target_cy = round4(cy_sum / w_sum);
                    let half_h = round4(n_h / 2.0);
                    let clamped_cy = half_h.max((max_col_h - half_h).min(target_cy));
                    nodes[ni].cy = clamped_cy;
                    nodes[ni].y = clamped_cy - half_h;
                }
            }
        }
    } else {
        let rank_widths: Vec<f64> = by_rank
            .iter()
            .map(|list| {
                let mut total = 0.0;
                for (i, &mi) in list.iter().enumerate() {
                    if i > 0 {
                        let same_edge = has_direct_same_adj(list[i - 1], mi);
                        let extra_zone = if nodes[mi].raw.zone != nodes[list[i - 1]].raw.zone {
                            td_zone_sep
                        } else {
                            0.0
                        };
                        total += (if same_edge { td_same_edge_gap } else { td_node_gap })
                            + extra_zone;
                    }
                    total += nodes[mi].w;
                }
                total
            })
            .collect();
        let max_row_w = rank_widths.iter().copied().fold(260.0_f64, f64::max);

        for (r, list) in by_rank.iter().enumerate() {
            let mut x = ceil4(((max_row_w - rank_widths[r]) / 2.0).max(0.0));
            for (i, &mi) in list.iter().enumerate() {
                if i > 0 {
                    let same_edge = has_direct_same_adj(list[i - 1], mi);
                    let extra_zone = if nodes[mi].raw.zone != nodes[list[i - 1]].raw.zone {
                        td_zone_sep
                    } else {
                        0.0
                    };
                    x += (if same_edge { td_same_edge_gap } else { td_node_gap }) + extra_zone;
                }
                let n = &mut nodes[mi];
                n.x = x;
                n.cx = n.x + round4(n.w / 2.0);
                x += n.w;
            }
        }
    }

    // Geometric normalized cross-axis position after Phase 1 placement
    let cross_min = if dir == Direction::LR {
        nodes.iter().map(|n| n.y).fold(f64::INFINITY, f64::min)
    } else {
        nodes.iter().map(|n| n.x).fold(f64::INFINITY, f64::min)
    };
    let cross_max = if dir == Direction::LR {
        nodes
            .iter()
            .map(|n| n.y + n.h)
            .fold(f64::NEG_INFINITY, f64::max)
    } else {
        nodes
            .iter()
            .map(|n| n.x + n.w)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let norm_cross_pos = |ni: usize| -> f64 {
        let c = if dir == Direction::LR {
            nodes[ni].cy
        } else {
            nodes[ni].cx
        };
        (c - cross_min) / (cross_max - cross_min).max(1.0)
    };

    // Assign outer bus sides via 2-page book embedding over rank intervals,
    // preserving default geometric side preference whenever interleavings are zero.
    let mut bus_edge_indices: Vec<usize> = Vec::new();
    let mut pair_order_keys: Vec<(String, String)> = Vec::new();
    let mut pair_groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (fi, fe) in flow_edges.iter().enumerate() {
        if fe.ce.kind != EdgeKind::Bus {
            continue;
        }
        bus_edge_indices.push(fi);
        let u_id = &nodes[fe.u_idx].raw.id;
        let v_id = &nodes[fe.v_idx].raw.id;
        let pair_key = if u_id <= v_id {
            (u_id.clone(), v_id.clone())
        } else {
            (v_id.clone(), u_id.clone())
        };
        if !pair_groups.contains_key(&pair_key) {
            pair_order_keys.push(pair_key.clone());
        }
        pair_groups.entry(pair_key).or_default().push(fi);
    }

    let is_rank_side_clear = |ni: usize, s: Side| -> bool {
        let col = &by_rank[nodes[ni].rank];
        if dir == Direction::LR {
            if s == Side::Top {
                !col.iter().any(|&oi| oi != ni && nodes[oi].y < nodes[ni].y)
                    && !self_loop_nodes.contains(&ni)
            } else {
                !col.iter()
                    .any(|&oi| oi != ni && nodes[oi].y + nodes[oi].h > nodes[ni].y + nodes[ni].h)
            }
        } else if s == Side::Left {
            !col.iter().any(|&oi| oi != ni && nodes[oi].x < nodes[ni].x)
        } else {
            !col.iter()
                .any(|&oi| oi != ni && nodes[oi].x + nodes[oi].w > nodes[ni].x + nodes[ni].w)
        }
    };

    let mut bus_side_counts = [0usize; 4];
    let mut pair_intervals: Vec<(f64, f64, f64)> = Vec::with_capacity(pair_order_keys.len());
    for key in &pair_order_keys {
        let fis = &pair_groups[key];
        let rep = &flow_edges[fis[0]];
        let pos_avg = (norm_cross_pos(rep.u_idx) + norm_cross_pos(rep.v_idx)) / 2.0;
        let min_r = fis.iter().map(|&fi| flow_edges[fi].ce.min_r).min().unwrap_or(0) as f64;
        let max_r = fis.iter().map(|&fi| flow_edges[fi].ce.max_r).max().unwrap_or(0) as f64;
        // side 0 = Top (LR) / Right (TD); side 1 = Bottom (LR) / Left (TD)
        let default_side = if dir == Direction::LR {
            if pos_avg < 0.48 {
                Side::Top
            } else if pos_avg > 0.52 {
                Side::Bottom
            } else if bus_side_counts[side_idx(Side::Top)]
                <= bus_side_counts[side_idx(Side::Bottom)]
            {
                Side::Top
            } else {
                Side::Bottom
            }
        } else if pos_avg < 0.48 {
            Side::Left
        } else if pos_avg > 0.52 {
            Side::Right
        } else if bus_side_counts[side_idx(Side::Right)]
            <= bus_side_counts[side_idx(Side::Left)]
        {
            Side::Right
        } else {
            Side::Left
        };
        bus_side_counts[side_idx(default_side)] += fis.len();
        let is_side0 = if dir == Direction::LR {
            default_side == Side::Top
        } else {
            default_side == Side::Right
        };
        let strength = if dir == Direction::LR {
            if pos_avg < 0.48 || pos_avg > 0.52 {
                (0.5 - pos_avg).abs().clamp(0.15, 0.5)
            } else {
                0.15
            }
        } else if pos_avg < 0.48 || pos_avg > 0.52 {
            (pos_avg - 0.5).abs().clamp(0.15, 0.5)
        } else {
            0.15
        };
        let (s0, s1) = if dir == Direction::LR {
            (Side::Top, Side::Bottom)
        } else {
            (Side::Right, Side::Left)
        };
        let d0 = (is_rank_side_clear(rep.u_idx, s0) as i32)
            + (is_rank_side_clear(rep.v_idx, s0) as i32);
        let d1 = (is_rank_side_clear(rep.u_idx, s1) as i32)
            + (is_rank_side_clear(rep.v_idx, s1) as i32);
        let pos_bias = if is_side0 { strength } else { -strength };
        let direct_bias = ((d0 - d1) as f64) * 120.0;
        let bias = pos_bias + direct_bias;
        pair_intervals.push((min_r, max_r, bias));
    }

    let chosen_sides = if pair_intervals.len() <= 2 {
        pair_intervals
            .iter()
            .map(|&(_, _, bias)| if bias >= 0.0 { 0u8 } else { 1u8 })
            .collect()
    } else {
        partition_two_page_intervals(&pair_intervals)
    };

    bus_side_counts = [0usize; 4];
    for (pi, key) in pair_order_keys.iter().enumerate() {
        let s = if dir == Direction::LR {
            if chosen_sides[pi] == 0 {
                Side::Top
            } else {
                Side::Bottom
            }
        } else if chosen_sides[pi] == 0 {
            Side::Right
        } else {
            Side::Left
        };
        for &fi in &pair_groups[key] {
            flow_edges[fi].ce.bus_side = Some(s);
            bus_side_counts[side_idx(s)] += 1;
        }
    }

    bus_edge_indices.sort_by(|&a, &b| {
        let ca = &flow_edges[a].ce;
        let cb = &flow_edges[b].ce;
        let span_a = ca.max_r - ca.min_r;
        let span_b = cb.max_r - cb.min_r;
        if span_a != span_b {
            return span_a.cmp(&span_b);
        }
        let pa = ca.pair_order.unwrap_or(0);
        let pb = cb.pair_order.unwrap_or(0);
        if pa != pb {
            return pb.cmp(&pa);
        }
        ca.idx.cmp(&cb.idx)
    });

    let mut assigned_by_side: [Vec<usize>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    let mut bus_max_tracks = [0usize; 4];

    let mut self_loop_both_sides_top: BTreeSet<usize> = BTreeSet::new();
    if dir == Direction::LR && !self_loop_nodes.is_empty() {
        let mut top_bus_lr: Vec<(bool, bool)> = vec![(false, false); nodes.len()];
        for &bi in &bus_edge_indices {
            let fe = &flow_edges[bi];
            if fe.ce.bus_side.unwrap_or(Side::Top) != Side::Top {
                continue;
            }
            let ru = nodes[fe.u_idx].rank;
            let rv = nodes[fe.v_idx].rank;
            if rv < ru {
                top_bus_lr[fe.u_idx].0 = true;
                top_bus_lr[fe.v_idx].1 = true;
            } else if rv > ru {
                top_bus_lr[fe.u_idx].1 = true;
                top_bus_lr[fe.v_idx].0 = true;
            }
        }
        for &ni in &self_loop_nodes {
            if top_bus_lr[ni].0 && top_bus_lr[ni].1 {
                self_loop_both_sides_top.insert(ni);
            }
        }
    }

    let node_has_zone_opening: Vec<bool> = if prefix_rank_span_list.is_empty() {
        vec![false; nodes.len()]
    } else {
        nodes
            .iter()
            .map(|n| {
                if n.raw.zone.is_none() {
                    return false;
                }
                let parts = zone_parts_of(n.raw.zone.as_deref());
                for d in 1..=parts.len() {
                    let pk = parts[..d].join(" / ");
                    if let Some(&pi) = prefix_rank_span_idx.get(&pk) {
                        if prefix_rank_span_list[pi].1.min_r == n.rank {
                            return true;
                        }
                    }
                }
                false
            })
            .collect()
    };

    let can_direct_bus = |ni: usize, side: Side| -> bool {
        let node = &nodes[ni];
        let col = &by_rank[node.rank];
        if dir == Direction::LR {
            if side == Side::Top {
                return !col.iter().any(|&oi| oi != ni && nodes[oi].y < node.y)
                    && !self_loop_both_sides_top.contains(&ni)
                    && !node_has_zone_opening[ni];
            }
            if side == Side::Bottom {
                return !col
                    .iter()
                    .any(|&oi| oi != ni && nodes[oi].y + nodes[oi].h > node.y + node.h);
            }
            return false;
        }
        if side == Side::Left {
            return !col.iter().any(|&oi| oi != ni && nodes[oi].x < node.x);
        }
        if side == Side::Right {
            return !col
                .iter()
                .any(|&oi| oi != ni && nodes[oi].x + nodes[oi].w > node.x + node.w);
        }
        false
    };

    let mut direct_bus_sides: BTreeSet<(usize, Side)> = BTreeSet::new();
    let enable_bus_palette = bus_edge_indices.len() >= 3;
    let preferred_bus_color = |fe: &FlowEdge| -> usize {
        let u = &nodes[fe.u_idx].raw;
        if u.tone == Some(EditorialTone::Closed) {
            return 5;
        }
        if u.tone == Some(EditorialTone::Warn) {
            return 3;
        }
        match u.phase_color {
            Some(EditorialPhaseColor::Blue) => 0,
            Some(EditorialPhaseColor::Teal) => 1,
            Some(EditorialPhaseColor::Purple) => 2,
            Some(
                EditorialPhaseColor::Orange | EditorialPhaseColor::Tan | EditorialPhaseColor::Yellow,
            ) => 3,
            Some(EditorialPhaseColor::Pink) => 4,
            None => 0,
        }
    };

    for &bi in &bus_edge_indices {
        let side = flow_edges[bi]
            .ce
            .bus_side
            .unwrap_or(if dir == Direction::LR {
                Side::Top
            } else {
                Side::Right
            });
        let si = side_idx(side);
        let mut max_overlap_track: isize = -1;
        let mut used_colors_mask: u8 = 0;
        for &prev_i in &assigned_by_side[si] {
            if bus_spans_overlap(&flow_edges[bi].ce, &flow_edges[prev_i].ce) {
                max_overlap_track =
                    max_overlap_track.max(flow_edges[prev_i].ce.bus_track.unwrap_or(0) as isize);
                if let Some(c) = flow_edges[prev_i].ce.bus_color_idx {
                    if c < 8 {
                        used_colors_mask |= 1u8 << c;
                    }
                }
            }
        }
        let track = (max_overlap_track + 1) as usize;
        let bus_color = if enable_bus_palette
            && flow_edges[bi].ce.edge.tone.unwrap_or(EditorialTone::Muted) == EditorialTone::Muted
        {
            let pref = preferred_bus_color(&flow_edges[bi]);
            if pref < 8 && (used_colors_mask & (1u8 << pref)) == 0 {
                Some(pref)
            } else {
                Some(
                    (0..6)
                        .find(|&c| (used_colors_mask & (1u8 << c)) == 0)
                        .unwrap_or_else(|| assigned_by_side[si].len() % 6),
                )
            }
        } else {
            None
        };
        let d_from = can_direct_bus(flow_edges[bi].u_idx, side);
        let d_to = can_direct_bus(flow_edges[bi].v_idx, side);
        let u_idx = flow_edges[bi].u_idx;
        let v_idx = flow_edges[bi].v_idx;
        {
            let ce = &mut flow_edges[bi].ce;
            ce.bus_track = Some(track);
            if let Some(bc) = bus_color {
                ce.bus_color_idx = Some(bc);
            }
            ce.bus_direct_from = d_from;
            ce.bus_direct_to = d_to;
        }
        if d_from {
            direct_bus_sides.insert((u_idx, side));
        }
        if d_to {
            direct_bus_sides.insert((v_idx, side));
        }
        assigned_by_side[si].push(bi);
        bus_max_tracks[si] = bus_max_tracks[si].max(track + 1);
    }

    // Detect steep cross-track adjacent edges that can cleanly use a 1-bend L-connector
    let mut same_rank_used_sides: BTreeSet<(usize, Side)> = BTreeSet::new();
    for fe in &flow_edges {
        if fe.ce.kind != EdgeKind::SameRankAdjacent {
            continue;
        }
        if dir == Direction::LR {
            let u_above = nodes[fe.u_idx].y < nodes[fe.v_idx].y;
            same_rank_used_sides.insert((fe.u_idx, if u_above { Side::Bottom } else { Side::Top }));
            same_rank_used_sides.insert((fe.v_idx, if u_above { Side::Top } else { Side::Bottom }));
        } else {
            let u_left = nodes[fe.u_idx].x < nodes[fe.v_idx].x;
            same_rank_used_sides.insert((fe.u_idx, if u_left { Side::Right } else { Side::Left }));
            same_rank_used_sides.insert((fe.v_idx, if u_left { Side::Left } else { Side::Right }));
        }
    }

    let mut l_edge_claims: BTreeMap<(usize, Side), usize> = BTreeMap::new();
    let side_free_for_l_edge = |ni: usize, side: Side, claims: &BTreeMap<(usize, Side), usize>| -> bool {
        if side == Side::Top && self_loop_nodes.contains(&ni) {
            return false;
        }
        if direct_bus_sides.contains(&(ni, side)) {
            return false;
        }
        if same_rank_used_sides.contains(&(ni, side)) {
            return false;
        }
        if side == Side::Top && node_has_zone_opening[ni] {
            return false;
        }
        claims.get(&(ni, side)).copied().unwrap_or(0) < 2
    };
    let column_vertically_clear =
        |rank: usize, y_a: f64, y_b: f64, skip_a: usize, skip_b: usize| -> bool {
            let lo = y_a.min(y_b);
            let hi = y_a.max(y_b);
            !by_rank[rank].iter().any(|&oi| {
                oi != skip_a && oi != skip_b && nodes[oi].y - 8.0 < hi && nodes[oi].y + nodes[oi].h + 8.0 > lo
            })
        };
    let column_horizontally_clear =
        |rank: usize, x_a: f64, x_b: f64, skip_a: usize, skip_b: usize| -> bool {
            let lo = x_a.min(x_b);
            let hi = x_a.max(x_b);
            !by_rank[rank].iter().any(|&oi| {
                oi != skip_a && oi != skip_b && nodes[oi].x - 8.0 < hi && nodes[oi].x + nodes[oi].w + 8.0 > lo
            })
        };

    let mut opposing_adj_pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
    if flow_edges.len() > 10 {
        let mut directed_adj: BTreeSet<(usize, usize)> = BTreeSet::new();
        for fe in &flow_edges {
            if fe.ce.kind == EdgeKind::Adjacent {
                directed_adj.insert((fe.u_idx, fe.v_idx));
            }
        }
        for &(u, v) in &directed_adj {
            if directed_adj.contains(&(v, u)) {
                opposing_adj_pairs.insert((u, v));
            }
        }
    }

    let mut accepted_l_segs: Vec<(usize, usize, Seg, Seg)> = Vec::new();
    let count_l_cross = |_u_i: usize, _v_i: usize, s1: Seg, s2: Seg, existing: &[(usize, usize, Seg, Seg)]| -> usize {
        let hit = |a: Seg, b: Seg| -> bool {
            let a_h = (a.y1 - a.y2).abs() < 0.5 && (a.x1 - a.x2).abs() > 0.5;
            let a_v = (a.x1 - a.x2).abs() < 0.5 && (a.y1 - a.y2).abs() > 0.5;
            let b_h = (b.y1 - b.y2).abs() < 0.5 && (b.x1 - b.x2).abs() > 0.5;
            let b_v = (b.x1 - b.x2).abs() < 0.5 && (b.y1 - b.y2).abs() > 0.5;
            if a_h && b_v {
                b.x1 > a.x1.min(a.x2) + 1.0
                    && b.x1 < a.x1.max(a.x2) - 1.0
                    && a.y1 > b.y1.min(b.y2) + 1.0
                    && a.y1 < b.y1.max(b.y2) - 1.0
            } else if a_v && b_h {
                a.x1 > b.x1.min(b.x2) + 1.0
                    && a.x1 < b.x1.max(b.x2) - 1.0
                    && b.y1 > a.y1.min(a.y2) + 1.0
                    && b.y1 < a.y1.max(a.y2) - 1.0
            } else {
                false
            }
        };
        let mut c = 0usize;
        for &(_eu, _ev, es1, es2) in existing {
            if hit(s1, es1) { c += 1; }
            if hit(s1, es2) { c += 1; }
            if hit(s2, es1) { c += 1; }
            if hit(s2, es2) { c += 1; }
        }
        c
    };

    for fe in &mut flow_edges {
        if fe.ce.kind != EdgeKind::Adjacent || opposing_adj_pairs.contains(&(fe.u_idx, fe.v_idx)) {
            continue;
        }
        let nu = &nodes[fe.u_idx];
        let nv = &nodes[fe.v_idx];
        if dir == Direction::LR {
            if (nv.cy - nu.cy).abs() < (nu.h + nv.h) / 2.0 + 24.0 {
                continue;
            }
            let target_side_from = if nv.cy > nu.cy {
                Side::Bottom
            } else {
                Side::Top
            };
            let target_side_to = if nu.cy < nv.cy {
                Side::Top
            } else {
                Side::Bottom
            };
            let exit_cand = if side_free_for_l_edge(fe.u_idx, target_side_from, &l_edge_claims)
                && column_vertically_clear(nu.rank, nu.cy, nv.cy, fe.u_idx, fe.v_idx)
            {
                let y0 = if target_side_from == Side::Bottom {
                    nu.y + nu.h
                } else {
                    nu.y
                };
                let x1 = if nv.rank > nu.rank { nv.x } else { nv.x + nv.w };
                let s1 = Seg { x1: nu.cx, y1: y0, x2: nu.cx, y2: nv.cy };
                let s2 = Seg { x1: nu.cx, y1: nv.cy, x2: x1, y2: nv.cy };
                Some((LEdgeMode::ExitCross, fe.u_idx, target_side_from, s1, s2))
            } else {
                None
            };
            let enter_cand = if side_free_for_l_edge(fe.v_idx, target_side_to, &l_edge_claims)
                && column_vertically_clear(nv.rank, nu.cy, nv.cy, fe.u_idx, fe.v_idx)
            {
                let x0 = if nv.rank > nu.rank { nu.x + nu.w } else { nu.x };
                let y1 = if target_side_to == Side::Top { nv.y } else { nv.y + nv.h };
                let s1 = Seg { x1: x0, y1: nu.cy, x2: nv.cx, y2: nu.cy };
                let s2 = Seg { x1: nv.cx, y1: nu.cy, x2: nv.cx, y2: y1 };
                Some((LEdgeMode::EnterCross, fe.v_idx, target_side_to, s1, s2))
            } else {
                None
            };
            let chosen = match (exit_cand, enter_cand) {
                (Some(ec), Some(nc)) => {
                    let ce = count_l_cross(fe.u_idx, fe.v_idx, ec.3, ec.4, &accepted_l_segs);
                    let cn = count_l_cross(fe.u_idx, fe.v_idx, nc.3, nc.4, &accepted_l_segs);
                    if ce <= cn && ce == 0 {
                        Some(ec)
                    } else if cn == 0 {
                        Some(nc)
                    } else {
                        None
                    }
                }
                (Some(ec), None) => {
                    if count_l_cross(fe.u_idx, fe.v_idx, ec.3, ec.4, &accepted_l_segs) == 0 {
                        Some(ec)
                    } else {
                        None
                    }
                }
                (None, Some(nc)) => {
                    if count_l_cross(fe.u_idx, fe.v_idx, nc.3, nc.4, &accepted_l_segs) == 0 {
                        Some(nc)
                    } else {
                        None
                    }
                }
                (None, None) => None,
            };
            if let Some((mode, owner, side, s1, s2)) = chosen {
                fe.ce.l_edge_mode = Some(mode);
                fe.ce.l_cross_side = Some(side);
                *l_edge_claims.entry((owner, side)).or_default() += 1;
                accepted_l_segs.push((fe.u_idx, fe.v_idx, s1, s2));
            }
        } else {
            if (nv.cx - nu.cx).abs() < (nu.w + nv.w) / 2.0 + 28.0 {
                continue;
            }
            let target_side_from = if nv.cx > nu.cx {
                Side::Right
            } else {
                Side::Left
            };
            let target_side_to = if nu.cx < nv.cx {
                Side::Left
            } else {
                Side::Right
            };
            let exit_cand = if side_free_for_l_edge(fe.u_idx, target_side_from, &l_edge_claims)
                && column_horizontally_clear(nu.rank, nu.cx, nv.cx, fe.u_idx, fe.v_idx)
            {
                let x0 = if target_side_from == Side::Right {
                    nu.x + nu.w
                } else {
                    nu.x
                };
                let y1 = if nv.rank > nu.rank { nv.y } else { nv.y + nv.h };
                let s1 = Seg { x1: x0, y1: nu.cy, x2: nv.cx, y2: nu.cy };
                let s2 = Seg { x1: nv.cx, y1: nu.cy, x2: nv.cx, y2: y1 };
                Some((LEdgeMode::ExitCross, fe.u_idx, target_side_from, s1, s2))
            } else {
                None
            };
            let enter_cand = if side_free_for_l_edge(fe.v_idx, target_side_to, &l_edge_claims)
                && column_horizontally_clear(nv.rank, nu.cx, nv.cx, fe.u_idx, fe.v_idx)
            {
                let y0 = if nv.rank > nu.rank { nu.y + nu.h } else { nu.y };
                let x1 = if target_side_to == Side::Left { nv.x } else { nv.x + nv.w };
                let s1 = Seg { x1: nu.cx, y1: y0, x2: nu.cx, y2: nv.cy };
                let s2 = Seg { x1: nu.cx, y1: nv.cy, x2: x1, y2: nv.cy };
                Some((LEdgeMode::EnterCross, fe.v_idx, target_side_to, s1, s2))
            } else {
                None
            };
            let chosen = match (exit_cand, enter_cand) {
                (Some(ec), Some(nc)) => {
                    let ce = count_l_cross(fe.u_idx, fe.v_idx, ec.3, ec.4, &accepted_l_segs);
                    let cn = count_l_cross(fe.u_idx, fe.v_idx, nc.3, nc.4, &accepted_l_segs);
                    if ce <= cn && ce == 0 {
                        Some(ec)
                    } else if cn == 0 {
                        Some(nc)
                    } else {
                        None
                    }
                }
                (Some(ec), None) => {
                    if count_l_cross(fe.u_idx, fe.v_idx, ec.3, ec.4, &accepted_l_segs) == 0 {
                        Some(ec)
                    } else {
                        None
                    }
                }
                (None, Some(nc)) => {
                    if count_l_cross(fe.u_idx, fe.v_idx, nc.3, nc.4, &accepted_l_segs) == 0 {
                        Some(nc)
                    } else {
                        None
                    }
                }
                (None, None) => None,
            };
            if let Some((mode, owner, side, s1, s2)) = chosen {
                fe.ce.l_edge_mode = Some(mode);
                fe.ce.l_cross_side = Some(side);
                *l_edge_claims.entry((owner, side)).or_default() += 1;
                accepted_l_segs.push((fe.u_idx, fe.v_idx, s1, s2));
            }
        }
    }

    if density == LayoutDensity::Compact && dir == Direction::LR {
        for fe in &mut flow_edges {
            if !matches!(
                fe.ce.kind,
                EdgeKind::Adjacent | EdgeKind::SameRankNonAdjacent
            ) {
                continue;
            }
            let cols = if fe.ce.l_edge_mode.is_some() { 14 } else { 11 };
            let wrapped = format_edge_parts(
                fe.ce.edge.label.as_deref(),
                fe.ce.edge.badges.as_deref(),
                Some(cols),
            );
            fe.ce.short_label = wrapped.short_label;
            fe.ce.label_text = wrapped.label_text;
            fe.ce.pill_lines = wrapped.pill_lines;
            fe.ce.pill_w = wrapped.pill_w;
            fe.ce.pill_h = wrapped.pill_h;
        }
    }

    // Gutter lanes & label widths
    let mut gutter_lanes: BTreeMap<isize, usize> = BTreeMap::new();
    let mut gutter_max_label: BTreeMap<isize, f64> = BTreeMap::new();
    for r in -1..=(max_rank as isize) {
        gutter_lanes.insert(r, 0);
        gutter_max_label.insert(r, 0.0);
    }
    let bump_gutter = |lanes_map: &mut BTreeMap<isize, usize>,
                       max_label_map: &mut BTreeMap<isize, f64>,
                       g: isize,
                       pill_w: f64,
                       add_lane: bool| {
        if add_lane {
            *lanes_map.entry(g).or_default() += 1;
        }
        let cur = max_label_map.get(&g).copied().unwrap_or(0.0);
        max_label_map.insert(g, cur.max(pill_w));
    };

    for fe in &mut flow_edges {
        if fe.ce.kind == EdgeKind::SameRankNonAdjacent {
            let r = nodes[fe.u_idx].rank as isize;
            let g_right = if (r as usize) < max_rank { r } else { r - 1 };
            let g_left = if r > 0 { r - 1 } else { r };
            let g = if gutter_lanes.get(&g_right).copied().unwrap_or(0)
                <= gutter_lanes.get(&g_left).copied().unwrap_or(0)
            {
                g_right
            } else {
                g_left
            };
            fe.ce.gutter_idx = Some(g.max(0) as usize);
            bump_gutter(&mut gutter_lanes, &mut gutter_max_label, g, fe.ce.pill_w, true);
        } else if fe.ce.kind == EdgeKind::Adjacent {
            let g = nodes[fe.u_idx].rank.min(nodes[fe.v_idx].rank) as isize;
            fe.ce.gutter_idx = Some(g as usize);
            if let Some(l_mode) = fe.ce.l_edge_mode {
                let nu = &nodes[fe.u_idx];
                let nv = &nodes[fe.v_idx];
                if dir == Direction::LR {
                    let vert_drop = (nv.cy - nu.cy).abs() - (nu.h + nv.h) / 2.0;
                    let half_span = (if l_mode == LEdgeMode::ExitCross {
                        nu.w
                    } else {
                        nv.w
                    } / 2.0)
                        .floor();
                    let extra_need = if vert_drop >= 56.0 {
                        0.0
                    } else {
                        (fe.ce.pill_w - half_span + 12.0).max(0.0)
                    };
                    bump_gutter(&mut gutter_lanes, &mut gutter_max_label, g, extra_need, false);
                } else {
                    let horiz_span = (nv.cx - nu.cx).abs() - (nu.w + nv.w) / 2.0;
                    let half_span = (if l_mode == LEdgeMode::ExitCross {
                        nu.h
                    } else {
                        nv.h
                    } / 2.0)
                        .floor();
                    let extra_need = if horiz_span >= 56.0 {
                        0.0
                    } else {
                        (fe.ce.pill_h - half_span + 12.0).max(0.0)
                    };
                    bump_gutter(&mut gutter_lanes, &mut gutter_max_label, g, extra_need, false);
                }
            } else {
                bump_gutter(&mut gutter_lanes, &mut gutter_max_label, g, fe.ce.pill_w, true);
            }
        }
    }

    for &bi in &bus_edge_indices {
        let ru = nodes[flow_edges[bi].u_idx].rank as isize;
        let rv = nodes[flow_edges[bi].v_idx].rank as isize;
        let g_out = if rv > ru { ru } else { ru - 1 };
        let g_in = if rv > ru { rv - 1 } else { rv };
        if !flow_edges[bi].ce.bus_direct_from {
            bump_gutter(&mut gutter_lanes, &mut gutter_max_label, g_out, 0.0, true);
        }
        if !flow_edges[bi].ce.bus_direct_to {
            bump_gutter(&mut gutter_lanes, &mut gutter_max_label, g_in, 0.0, true);
        }
    }

    let mut gutter_left_slots: BTreeMap<isize, Vec<usize>> = BTreeMap::new();
    let mut gutter_right_slots: BTreeMap<isize, Vec<usize>> = BTreeMap::new();
    for &bi in &bus_edge_indices {
        let ru = nodes[flow_edges[bi].u_idx].rank as isize;
        let rv = nodes[flow_edges[bi].v_idx].rank as isize;
        let g_out = if rv > ru { ru } else { ru - 1 };
        let g_in = if rv > ru { rv - 1 } else { rv };
        let d_from = flow_edges[bi].ce.bus_direct_from;
        let d_to = flow_edges[bi].ce.bus_direct_to;
        if rv > ru {
            if !d_from {
                gutter_left_slots.entry(g_out).or_default().push(bi);
            }
            if !d_to {
                gutter_right_slots.entry(g_in).or_default().push(bi);
            }
        } else {
            if !d_from {
                gutter_right_slots.entry(g_out).or_default().push(bi);
            }
            if !d_to {
                gutter_left_slots.entry(g_in).or_default().push(bi);
            }
        }
    }

    let closing_chain_at = |r: isize| -> usize {
        if !use_band_zones || r < 0 || (r as usize) > max_rank {
            return 0;
        }
        let ru = r as usize;
        let mut best = 0usize;
        for (_, span) in &prefix_rank_span_list {
            if span.max_r != ru {
                continue;
            }
            let mut chain = 0usize;
            for d in (1..=span.parts.len()).rev() {
                let pk = span.parts[..d].join(" / ");
                if let Some(&pi) = prefix_rank_span_idx.get(&pk) {
                    if prefix_rank_span_list[pi].1.max_r == ru {
                        chain += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            best = best.max(chain);
        }
        best
    };

    let opening_chain_at = |r: isize| -> usize {
        if !use_band_zones || r < 0 || (r as usize) > max_rank {
            return 0;
        }
        let ru = r as usize;
        let mut best = 0usize;
        for (_, span) in &prefix_rank_span_list {
            if span.min_r != ru {
                continue;
            }
            let mut chain = 0usize;
            for d in (1..=span.parts.len()).rev() {
                let pk = span.parts[..d].join(" / ");
                if let Some(&pi) = prefix_rank_span_idx.get(&pk) {
                    if prefix_rank_span_list[pi].1.min_r == ru {
                        chain += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            best = best.max(chain);
        }
        best
    };

    let (min_gutter_lr, min_gutter_td, label_need_pad, lane_step, lane_base, lane_base_td, wall_empty_pad): (f64, f64, f64, f64, f64, f64, f64) =
        match density {
            LayoutDensity::Compact => (68.0, 52.0, 20.0, 11.0, 36.0, 36.0, 28.0),
            LayoutDensity::Spacious => (152.0, 104.0, 64.0, 18.0, 76.0, 72.0, 48.0),
            LayoutDensity::Balanced => (128.0, 88.0, 52.0, 16.0, 64.0, 60.0, 48.0),
        };

    let gutter_size = |r: isize| -> f64 {
        let lanes = gutter_lanes.get(&r).copied().unwrap_or(0);
        let label_need = gutter_max_label.get(&r).copied().unwrap_or(0.0);
        let closing = closing_chain_at(r) as f64;
        let opening = opening_chain_at(r + 1) as f64;
        let has_wall = closing > 0.0 || opening > 0.0;
        let wall_need = if dir == Direction::LR {
            closing * zone_pad_x + opening * zone_pad_x + if has_wall { zone_wall_gap } else { 0.0 }
        } else {
            closing * zone_pad_bottom
                + opening * zone_pad_top
                + if has_wall { zone_wall_gap } else { 0.0 }
        };
        if r < 0 || (r as usize) >= max_rank {
            let l_part = if lanes > 0 {
                48.0_f64.max(ceil4((lanes as f64) * 14.0 + 24.0))
            } else {
                24.0
            };
            let w_part = if wall_need > 0.0 { wall_need + 8.0 } else { 0.0 };
            return l_part.max(w_part);
        }
        if dir == Direction::LR {
            let pill_need = if label_need > 0.0 {
                label_need + label_need_pad
            } else {
                0.0
            };
            let lane_wall_need = if lanes > 0 {
                (lanes as f64) * lane_step + lane_base + wall_need
            } else if wall_need > 0.0 {
                wall_need + wall_empty_pad
            } else {
                0.0
            };
            return min_gutter_lr.max(ceil4(pill_need.max(lane_wall_need)));
        }
        let td_wall_need = if lanes > 0 {
            (lanes as f64) * lane_step + lane_base_td + wall_need
        } else if wall_need > 0.0 {
            wall_need + wall_empty_pad
        } else {
            0.0
        };
        min_gutter_td.max(ceil4(td_wall_need))
    };

    if dir == Direction::LR && self_loop_count > 0 {
        let mut direct_top_counts: Vec<usize> = vec![0; nodes.len()];
        for &bi in &bus_edge_indices {
            let b = &flow_edges[bi];
            if b.ce.bus_side.unwrap_or(Side::Top) == Side::Top {
                if b.ce.bus_direct_from {
                    direct_top_counts[b.u_idx] += 1;
                }
                if b.ce.bus_direct_to {
                    direct_top_counts[b.v_idx] += 1;
                }
            }
        }
        for fe in &flow_edges {
            if fe.ce.kind != EdgeKind::SelfLoop {
                continue;
            }
            let ui = fe.u_idx;
            let direct_top_count = direct_top_counts[ui];
            let top_bus_span = if direct_top_count > 0 {
                44.0_f64.max(24.0 + ((direct_top_count - 1) as f64) * 18.0)
            } else {
                0.0
            };
            let min_w = if direct_top_count > 0 {
                ceil4(top_bus_span + fe.ce.pill_w - 8.0)
            } else {
                ceil4(fe.ce.pill_w - 24.0)
            };
            if nodes[ui].w < min_w {
                nodes[ui].w = min_w;
            }
        }
    }

    let bus_spacing = match density {
        LayoutDensity::Compact => 20.0,
        LayoutDensity::Spacious => 30.0,
        LayoutDensity::Balanced => 26.0,
    };
    let bus_base_pad = if density == LayoutDensity::Compact {
        18.0
    } else {
        24.0
    };
    let top_bus_tracks = bus_max_tracks[side_idx(Side::Top)];
    let bottom_bus_tracks = bus_max_tracks[side_idx(Side::Bottom)];
    let left_bus_tracks = bus_max_tracks[side_idx(Side::Left)];
    let right_bus_tracks = bus_max_tracks[side_idx(Side::Right)];

    let top_bus_band = if dir == Direction::LR {
        (if self_loop_count > 0 { 64.0_f64 } else { 0.0_f64 }).max(
            (top_bus_tracks as f64) * bus_spacing + if top_bus_tracks > 0 { 14.0 } else { 0.0 },
        )
    } else if self_loop_count > 0 {
        64.0
    } else {
        0.0
    };
    let left_bus_band = if dir == Direction::TD {
        (left_bus_tracks as f64) * bus_spacing + if left_bus_tracks > 0 { 16.0 } else { 0.0 }
    } else {
        0.0
    };
    let _bottom_bus_band = if dir == Direction::LR {
        (bottom_bus_tracks as f64) * bus_spacing
            + if bottom_bus_tracks > 0 { 14.0 } else { 0.0 }
    } else {
        0.0
    };
    let _right_bus_band = if dir == Direction::TD {
        (right_bus_tracks as f64) * bus_spacing + if right_bus_tracks > 0 { 16.0 } else { 0.0 }
    } else {
        0.0
    };

    let start_count = nodes.iter().filter(|n| n.raw.start == Some(true)).count();
    let (margin_x, margin_top) = match density {
        LayoutDensity::Compact => (20.0, 18.0),
        LayoutDensity::Spacious => (44.0, 40.0),
        LayoutDensity::Balanced => (36.0, 32.0),
    };

    let content_left = margin_x
        + left_bus_band
        + if dir == Direction::LR && start_count > 0 {
            36.0
        } else {
            0.0
        }
        + if dir == Direction::LR {
            (gutter_size(-1) - 24.0).max(0.0)
        } else {
            0.0
        }
        + if has_zones {
            zone_pad_x.max((max_zone_depth as f64) * zone_pad_x)
        } else {
            0.0
        };
    let content_top = margin_top
        + top_bus_band
        + if dir == Direction::TD && start_count > 0 {
            28.0
        } else {
            0.0
        }
        + if has_zones {
            24.0_f64.max((max_zone_depth as f64) * zone_pad_top)
        } else {
            0.0
        };

    // Phase 2: Rank-axis placement & cross-axis offset shift
    if dir == Direction::LR {
        let min_rw = if density == LayoutDensity::Compact {
            128.0
        } else {
            148.0
        };
        let rank_max_w: Vec<f64> = by_rank
            .iter()
            .map(|list| list.iter().map(|&ni| nodes[ni].w).fold(min_rw, f64::max))
            .collect();
        let mut x = content_left;
        for r in 0..=max_rank {
            for &ni in &by_rank[r] {
                let n = &mut nodes[ni];
                n.x = x + ceil4((rank_max_w[r] - n.w) / 2.0);
                n.cx = n.x + round4(n.w / 2.0);
                n.y += content_top;
                n.cy += content_top;
            }
            x += rank_max_w[r] + gutter_size(r as isize);
        }
    } else {
        let min_rh = if density == LayoutDensity::Compact {
            48.0
        } else {
            56.0
        };
        let rank_max_h: Vec<f64> = by_rank
            .iter()
            .map(|list| list.iter().map(|&ni| nodes[ni].h).fold(min_rh, f64::max))
            .collect();
        let mut y = content_top;
        for r in 0..=max_rank {
            for &ni in &by_rank[r] {
                let n = &mut nodes[ni];
                n.x += content_left;
                n.cx += content_left;
                n.y = y + ceil4((rank_max_h[r] - n.h) / 2.0);
                n.cy = n.y + round4(n.h / 2.0);
            }
            y += rank_max_h[r] + gutter_size(r as isize);
        }
    }

    let node_rects: Vec<Rect> = nodes.iter().map(node_rect).collect();

    // Compute safe hierarchical zone frames bottom-up
    let mut zone_frames: Vec<ZoneFrame> = Vec::new();
    if has_zones {
        let mut prefix_list: Vec<(String, Vec<String>)> = Vec::new();
        let mut prefix_idx: BTreeMap<String, usize> = BTreeMap::new();
        for n in &nodes {
            let parts = zone_parts_of(n.raw.zone.as_deref());
            for d in 1..=parts.len() {
                let key = parts[..d].join(" / ");
                if !prefix_idx.contains_key(&key) {
                    prefix_idx.insert(key.clone(), prefix_list.len());
                    prefix_list.push((key, parts[..d].to_vec()));
                }
            }
        }
        prefix_list.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

        let mut is_member = vec![false; nodes.len()];
        for (pk, parts) in prefix_list {
            is_member.fill(false);
            let mut member_count = 0usize;
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for (i, n) in nodes.iter().enumerate() {
                if is_under_prefix(n.raw.zone.as_deref(), &pk) {
                    is_member[i] = true;
                    member_count += 1;
                    let r = node_rects[i];
                    min_x = min_x.min(r.x);
                    min_y = min_y.min(r.y);
                    max_x = max_x.max(r.x + r.w);
                    max_y = max_y.max(r.y + r.h);
                }
            }
            if member_count == 0 {
                continue;
            }
            for zf in &zone_frames {
                if zf.depth == parts.len() && is_under_prefix(Some(&zf.full_path), &pk) {
                    min_x = min_x.min(zf.rect.x);
                    min_y = min_y.min(zf.rect.y);
                    max_x = max_x.max(zf.rect.x + zf.rect.w);
                    max_y = max_y.max(zf.rect.y + zf.rect.h);
                }
            }
            let rect = Rect {
                x: min_x - zone_pad_x,
                y: min_y - zone_pad_top,
                w: (max_x + zone_pad_x) - (min_x - zone_pad_x),
                h: (max_y + zone_pad_bottom) - (min_y - zone_pad_top),
            };
            let encloses_foreign = node_rects
                .iter()
                .enumerate()
                .any(|(oi, &nr)| !is_member[oi] && rects_overlap(rect, nr, 2.0));
            let overlaps_non_family = zone_frames.iter().any(|zf| {
                !is_under_prefix(Some(&zf.full_path), &pk)
                    && !is_under_prefix(Some(&pk), &zf.full_path)
                    && rects_overlap(rect, zf.rect, 4.0)
            });
            if !encloses_foreign && !overlaps_non_family {
                zone_frames.push(ZoneFrame {
                    title: parts.last().cloned().unwrap_or_default(),
                    full_path: pk,
                    depth: parts.len() - 1,
                    rect,
                });
            }
        }
        zone_frames.sort_by_key(|a| a.depth);
    }

    let mut box_min_x = nodes.iter().map(|n| n.x).fold(f64::INFINITY, f64::min);
    let mut box_min_y = nodes.iter().map(|n| n.y).fold(f64::INFINITY, f64::min);
    let mut box_max_x = nodes
        .iter()
        .map(|n| n.x + n.w)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut box_max_y = nodes
        .iter()
        .map(|n| n.y + n.h)
        .fold(f64::NEG_INFINITY, f64::max);
    for z in &zone_frames {
        box_min_x = box_min_x.min(z.rect.x);
        box_min_y = box_min_y.min(z.rect.y);
        box_max_x = box_max_x.max(z.rect.x + z.rect.w);
        box_max_y = box_max_y.max(z.rect.y + z.rect.h);
    }

    // Allocate ports along node sides
    let mut port_groups: Vec<((usize, Side), Vec<PortReq>)> = Vec::new();
    let mut port_group_idx: BTreeMap<(usize, Side), usize> = BTreeMap::new();
    let mut add_port_req = |ni: usize, req: PortReq| {
        let key = (ni, req.side);
        if let Some(&gi) = port_group_idx.get(&key) {
            port_groups[gi].1.push(req);
        } else {
            let gi = port_groups.len();
            port_group_idx.insert(key, gi);
            port_groups.push((key, vec![req]));
        }
    };

    for (ni, n) in nodes.iter().enumerate() {
        if n.raw.start != Some(true) {
            continue;
        }
        add_port_req(
            ni,
            PortReq {
                kind: PortReqKind::Start { node_idx: ni },
                side: if dir == Direction::LR {
                    Side::Left
                } else {
                    Side::Top
                },
                peer_pos: if dir == Direction::LR { n.cy } else { n.cx },
            },
        );
    }

    for fe in &flow_edges {
        if fe.ce.kind == EdgeKind::SelfLoop {
            continue;
        }
        let nu = &nodes[fe.u_idx];
        let nv = &nodes[fe.v_idx];
        if fe.ce.kind == EdgeKind::SameRankAdjacent {
            let off = fe.ce.same_rank_offset.unwrap_or(0) as f64;
            if dir == Direction::LR {
                let u_above = nu.y < nv.y;
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if u_above { Side::Bottom } else { Side::Top },
                        peer_pos: nu.cx + off,
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if u_above { Side::Top } else { Side::Bottom },
                        peer_pos: nv.cx + off,
                    },
                );
            } else {
                let u_left = nu.x < nv.x;
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if u_left { Side::Right } else { Side::Left },
                        peer_pos: nu.cy + off,
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if u_left { Side::Left } else { Side::Right },
                        peer_pos: nv.cy + off,
                    },
                );
            }
            continue;
        }

        if fe.ce.kind == EdgeKind::SameRankNonAdjacent {
            let g = fe.ce.gutter_idx.unwrap_or(nu.rank);
            let side = if dir == Direction::LR {
                if g >= nu.rank {
                    Side::Right
                } else {
                    Side::Left
                }
            } else if g >= nu.rank {
                Side::Bottom
            } else {
                Side::Top
            };
            add_port_req(
                fe.u_idx,
                PortReq {
                    kind: PortReqKind::Edge {
                        ce_idx: fe.ce.idx,
                        node_idx: fe.u_idx,
                        role: "from",
                    },
                    side,
                    peer_pos: if dir == Direction::LR { nv.cy } else { nv.cx },
                },
            );
            add_port_req(
                fe.v_idx,
                PortReq {
                    kind: PortReqKind::Edge {
                        ce_idx: fe.ce.idx,
                        node_idx: fe.v_idx,
                        role: "to",
                    },
                    side,
                    peer_pos: if dir == Direction::LR { nu.cy } else { nu.cx },
                },
            );
            continue;
        }

        if fe.ce.kind == EdgeKind::Bus {
            let side = fe.ce.bus_side.unwrap_or(if dir == Direction::LR {
                Side::Top
            } else {
                Side::Right
            });
            let bus_track_f = fe.ce.bus_track.unwrap_or(0) as f64;
            if fe.ce.bus_direct_from {
                let peer_before = nv.rank < nu.rank;
                let peer_pos = if peer_before {
                    -100000.0 + bus_track_f * 1000.0
                } else {
                    100000.0 - bus_track_f * 1000.0
                };
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side,
                        peer_pos,
                    },
                );
            } else if dir == Direction::LR {
                let fwd = nv.rank > nu.rank;
                let bus_bias = if side == Side::Top {
                    -100000.0 - bus_track_f * 1000.0
                } else {
                    100000.0 + bus_track_f * 1000.0
                };
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if fwd { Side::Right } else { Side::Left },
                        peer_pos: nv.cy + bus_bias,
                    },
                );
            } else {
                let fwd = nv.rank > nu.rank;
                let bus_bias = if side == Side::Left {
                    -100000.0 - bus_track_f * 1000.0
                } else {
                    100000.0 + bus_track_f * 1000.0
                };
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if fwd { Side::Bottom } else { Side::Top },
                        peer_pos: nv.cx + bus_bias,
                    },
                );
            }

            if fe.ce.bus_direct_to {
                let peer_before = nu.rank < nv.rank;
                let peer_pos = if peer_before {
                    -100000.0 + bus_track_f * 1000.0
                } else {
                    100000.0 - bus_track_f * 1000.0
                };
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side,
                        peer_pos,
                    },
                );
            } else if dir == Direction::LR {
                let fwd = nv.rank > nu.rank;
                let bus_bias = if side == Side::Top {
                    -100000.0 - bus_track_f * 1000.0
                } else {
                    100000.0 + bus_track_f * 1000.0
                };
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if fwd { Side::Left } else { Side::Right },
                        peer_pos: nu.cy + bus_bias,
                    },
                );
            } else {
                let fwd = nv.rank > nu.rank;
                let bus_bias = if side == Side::Left {
                    -100000.0 - bus_track_f * 1000.0
                } else {
                    100000.0 + bus_track_f * 1000.0
                };
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if fwd { Side::Top } else { Side::Bottom },
                        peer_pos: nu.cx + bus_bias,
                    },
                );
            }
            continue;
        }

        if dir == Direction::LR {
            let fwd = nv.rank > nu.rank;
            if let (Some(LEdgeMode::ExitCross), Some(l_side)) =
                (fe.ce.l_edge_mode, fe.ce.l_cross_side)
            {
                let sign = if fwd { -1.0 } else { 1.0 };
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: l_side,
                        peer_pos: sign * (nv.cy - nu.cy).abs(),
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if fwd { Side::Left } else { Side::Right },
                        peer_pos: nu.cy,
                    },
                );
            } else if let (Some(LEdgeMode::EnterCross), Some(l_side)) =
                (fe.ce.l_edge_mode, fe.ce.l_cross_side)
            {
                let sign = if fwd { 1.0 } else { -1.0 };
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if fwd { Side::Right } else { Side::Left },
                        peer_pos: nv.cy,
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: l_side,
                        peer_pos: sign * (nv.cy - nu.cy).abs(),
                    },
                );
            } else {
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if fwd { Side::Right } else { Side::Left },
                        peer_pos: nv.cy,
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if fwd { Side::Left } else { Side::Right },
                        peer_pos: nu.cy,
                    },
                );
            }
        } else {
            let fwd = nv.rank > nu.rank;
            if let (Some(LEdgeMode::ExitCross), Some(l_side)) =
                (fe.ce.l_edge_mode, fe.ce.l_cross_side)
            {
                let sign = if fwd { -1.0 } else { 1.0 };
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: l_side,
                        peer_pos: sign * (nv.cx - nu.cx).abs(),
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if fwd { Side::Top } else { Side::Bottom },
                        peer_pos: nu.cx,
                    },
                );
            } else if let (Some(LEdgeMode::EnterCross), Some(l_side)) =
                (fe.ce.l_edge_mode, fe.ce.l_cross_side)
            {
                let sign = if fwd { 1.0 } else { -1.0 };
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if fwd { Side::Bottom } else { Side::Top },
                        peer_pos: nv.cx,
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: l_side,
                        peer_pos: sign * (nv.cx - nu.cx).abs(),
                    },
                );
            } else {
                add_port_req(
                    fe.u_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.u_idx,
                            role: "from",
                        },
                        side: if fwd { Side::Bottom } else { Side::Top },
                        peer_pos: nv.cx,
                    },
                );
                add_port_req(
                    fe.v_idx,
                    PortReq {
                        kind: PortReqKind::Edge {
                            ce_idx: fe.ce.idx,
                            node_idx: fe.v_idx,
                            role: "to",
                        },
                        side: if fwd { Side::Top } else { Side::Bottom },
                        peer_pos: nu.cx,
                    },
                );
            }
        }
    }

    let flow_by_ce_idx: BTreeMap<usize, usize> = flow_edges
        .iter()
        .enumerate()
        .map(|(fi, fe)| (fe.ce.idx, fi))
        .collect();

    let mut edge_pc: Vec<[Option<Point>; 2]> = vec![[None, None]; merged_edges.len()];
    let mut start_pc: Vec<Option<Point>> = vec![None; nodes.len()];
    let mut port_order_by_group: Vec<Vec<PortGroupEntry>> = Vec::with_capacity(port_groups.len());
    let mut edge_group_key: Vec<[(usize, usize); 2]> = vec![[(0, 0); 2]; merged_edges.len()];

    let get_req_pt = |req: &PortReq, epc: &[[Option<Point>; 2]], spc: &[Option<Point>]| -> Option<Point> {
        match req.kind {
            PortReqKind::Start { node_idx } => spc[node_idx],
            PortReqKind::Edge { ce_idx, role, .. } => {
                epc[ce_idx][if role == "from" { 0 } else { 1 }]
            }
        }
    };
    let set_req_pt = |req: &PortReq,
                      pt: Point,
                      epc: &mut [[Option<Point>; 2]],
                      spc: &mut [Option<Point>]| {
        match req.kind {
            PortReqKind::Start { node_idx } => {
                spc[node_idx] = Some(pt);
            }
            PortReqKind::Edge { ce_idx, role, .. } => {
                epc[ce_idx][if role == "from" { 0 } else { 1 }] = Some(pt);
            }
        }
    };

    for (gi, ((ni, side), reqs)) in port_groups.iter_mut().enumerate() {
        let node = &nodes[*ni];
        reqs.sort_by(|a, b| {
            let cmp = a.peer_pos.total_cmp(&b.peer_pos);
            if cmp != std::cmp::Ordering::Equal {
                return cmp;
            }
            let pa = match a.kind {
                PortReqKind::Edge { ce_idx, .. } => {
                    flow_edges[flow_by_ce_idx[&ce_idx]].ce.pair_order.unwrap_or(0) as isize
                }
                PortReqKind::Start { .. } => -1,
            };
            let pb = match b.kind {
                PortReqKind::Edge { ce_idx, .. } => {
                    flow_edges[flow_by_ce_idx[&ce_idx]].ce.pair_order.unwrap_or(0) as isize
                }
                PortReqKind::Start { .. } => -1,
            };
            if pa != pb {
                return pa.cmp(&pb);
            }
            let ia = match a.kind {
                PortReqKind::Edge { ce_idx, .. } => ce_idx as isize,
                PortReqKind::Start { .. } => -1,
            };
            let ib = match b.kind {
                PortReqKind::Edge { ce_idx, .. } => ce_idx as isize,
                PortReqKind::Start { .. } => -1,
            };
            ia.cmp(&ib)
        });

        let n = reqs.len();
        let is_vert_edge = *side == Side::Left || *side == Side::Right;
        let mut span = if is_vert_edge { node.h } else { node.w };
        let mut start = if is_vert_edge { node.y } else { node.x };
        if *side == Side::Top
            && dir == Direction::LR
            && self_loop_nodes.contains(ni)
            && reqs.iter().all(|r| match r.kind {
                PortReqKind::Edge { ce_idx, .. } => {
                    flow_edges[flow_by_ce_idx[&ce_idx]].ce.kind == EdgeKind::Bus
                }
                PortReqKind::Start { .. } => false,
            })
        {
            let all_left = reqs.iter().all(|r| r.peer_pos < 0.0);
            let all_right = reqs.iter().all(|r| r.peer_pos > 0.0);
            if all_left {
                start = node.x + 4.0;
                span = 44.0_f64.max(
                    (node.w * 0.36)
                        .floor()
                        .min(24.0 + (n.saturating_sub(1) as f64) * 18.0),
                );
            } else if all_right {
                let right_span = 44.0_f64.max(
                    (node.w * 0.36)
                        .floor()
                        .min(24.0 + (n.saturating_sub(1) as f64) * 18.0),
                );
                start = node.x + node.w - right_span - 4.0;
                span = right_span;
            }
        }
        let usable = (span - 24.0).max(0.0);
        let desired_gap = if n >= 2 {
            22.0_f64.min(12.0_f64.max((usable / ((n - 1) as f64)).floor()))
        } else {
            12.0
        };

        let mut group_list: Vec<PortGroupEntry> = Vec::with_capacity(n);
        for k in 0..n {
            let mut off = round4((span * ((k + 1) as f64)) / ((n + 1) as f64));
            off = 12.0_f64.max((span - 12.0).min(off));
            if k > 0 {
                if let Some(prev) = get_req_pt(&reqs[k - 1], &edge_pc, &start_pc) {
                    let prev_val = if is_vert_edge {
                        prev.y - node.y
                    } else {
                        prev.x - node.x
                    };
                    if off - prev_val < desired_gap {
                        off = (span - 12.0).min(prev_val + desired_gap);
                    }
                }
            }
            let pt = if is_vert_edge {
                Point {
                    x: if *side == Side::Left {
                        node.x
                    } else {
                        node.x + node.w
                    },
                    y: start + off,
                }
            } else {
                Point {
                    x: start + off,
                    y: if *side == Side::Top {
                        node.y
                    } else {
                        node.y + node.h
                    },
                }
            };
            set_req_pt(&reqs[k], pt, &mut edge_pc, &mut start_pc);
            group_list.push(PortGroupEntry {
                req: reqs[k].clone(),
                span,
                start,
                is_vert: is_vert_edge,
            });
            if let PortReqKind::Edge { ce_idx, role, .. } = reqs[k].kind {
                edge_group_key[ce_idx][if role == "from" { 0 } else { 1 }] = (gi, k);
            }
        }

        if n >= 2 {
            for k in (0..=(n - 2)).rev() {
                let mut cur = get_req_pt(&reqs[k], &edge_pc, &start_pc).unwrap();
                let nxt = get_req_pt(&reqs[k + 1], &edge_pc, &start_pc).unwrap();
                let cur_pos = if is_vert_edge { cur.y } else { cur.x };
                let nxt_pos = if is_vert_edge { nxt.y } else { nxt.x };
                if nxt_pos - cur_pos < desired_gap {
                    let pulled = (start + 12.0).max(nxt_pos - desired_gap);
                    if is_vert_edge {
                        cur.y = pulled;
                    } else {
                        cur.x = pulled;
                    }
                    set_req_pt(&reqs[k], cur, &mut edge_pc, &mut start_pc);
                }
            }
        }
        port_order_by_group.push(group_list);
    }

    // Opposing-port alignment pass
    let mut adj_for_align: Vec<usize> = flow_edges
        .iter()
        .enumerate()
        .filter(|(_, fe)| fe.ce.kind == EdgeKind::Adjacent && fe.ce.l_edge_mode.is_none())
        .map(|(i, _)| i)
        .collect();
    adj_for_align.sort_by(|&a, &b| {
        let ia = flow_edges[a].ce.idx;
        let ib = flow_edges[b].ce.idx;
        let pa = edge_pc[ia][0].unwrap();
        let pb = edge_pc[ia][1].unwrap();
        let qa = edge_pc[ib][0].unwrap();
        let qb = edge_pc[ib][1].unwrap();
        let da = if dir == Direction::LR {
            (pa.y - pb.y).abs()
        } else {
            (pa.x - pb.x).abs()
        };
        let db = if dir == Direction::LR {
            (qa.y - qb.y).abs()
        } else {
            (qa.x - qb.x).abs()
        };
        da.total_cmp(&db).then_with(|| ia.cmp(&ib))
    });

    let allowed_port_interval =
        |ce_idx: usize,
         role_idx: usize,
         epc: &[[Option<Point>; 2]],
         spc: &[Option<Point>]|
         -> (f64, f64) {
            let (gi, idx) = edge_group_key[ce_idx][role_idx];
            let list = &port_order_by_group[gi];
            let entry = &list[idx];
            let mut lo = entry.start + 12.0;
            let mut hi = entry.start + entry.span - 12.0;
            let gap = if list.len() >= 2 { 14.0 } else { 12.0 };
            if idx > 0 {
                let prev_pt = get_req_pt(&list[idx - 1].req, epc, spc).unwrap();
                lo = lo.max((if entry.is_vert { prev_pt.y } else { prev_pt.x }) + gap);
            }
            if idx + 1 < list.len() {
                let next_pt = get_req_pt(&list[idx + 1].req, epc, spc).unwrap();
                hi = hi.min((if entry.is_vert { next_pt.y } else { next_pt.x }) - gap);
            }
            (lo, hi)
        };

    for _align_pass in 0..2 {
        for &fi in &adj_for_align {
            let ce_idx = flow_edges[fi].ce.idx;
            let mut p_from = edge_pc[ce_idx][0].unwrap();
            let mut p_to = edge_pc[ce_idx][1].unwrap();
            let cur_from = if dir == Direction::LR {
                p_from.y
            } else {
                p_from.x
            };
            let cur_to = if dir == Direction::LR {
                p_to.y
            } else {
                p_to.x
            };
            if (cur_from - cur_to).abs() > 40.0 {
                continue;
            }
            let (lo_f, hi_f) = allowed_port_interval(ce_idx, 0, &edge_pc, &start_pc);
            let (lo_t, hi_t) = allowed_port_interval(ce_idx, 1, &edge_pc, &start_pc);
            let lo = lo_f.max(lo_t);
            let hi = hi_f.min(hi_t);
            if lo <= hi {
                let snapped = round4(lo.max(hi.min((cur_from + cur_to) / 2.0)));
                if dir == Direction::LR {
                    p_from.y = snapped;
                    p_to.y = snapped;
                } else {
                    p_from.x = snapped;
                    p_to.x = snapped;
                }
                edge_pc[ce_idx][0] = Some(p_from);
                edge_pc[ce_idx][1] = Some(p_to);
            }
        }
    }

    // Project ports on sloped polygons (diamond / hexagon) onto exact perimeter points
    for list in &port_order_by_group {
        for entry in list {
            let req = &entry.req;
            let ni = match req.kind {
                PortReqKind::Start { node_idx } => node_idx,
                PortReqKind::Edge { node_idx, .. } => node_idx,
            };
            let node = &nodes[ni];
            let shape = node.raw.shape.unwrap_or(EditorialNodeShape::Box);
            if shape != EditorialNodeShape::Diamond && shape != EditorialNodeShape::Hexagon {
                continue;
            }
            let Some(mut pt) = get_req_pt(req, &edge_pc, &start_pc) else {
                continue;
            };
            if shape == EditorialNodeShape::Diamond {
                if req.side == Side::Left || req.side == Side::Right {
                    let ratio = 0.85_f64.min((pt.y - node.cy).abs() / (node.h / 2.0).max(1.0));
                    let inset = round4((node.w / 2.0) * ratio);
                    pt.x = if req.side == Side::Left {
                        node.x + inset
                    } else {
                        node.x + node.w - inset
                    };
                } else {
                    let ratio = 0.85_f64.min((pt.x - node.cx).abs() / (node.w / 2.0).max(1.0));
                    let inset = round4((node.h / 2.0) * ratio);
                    pt.y = if req.side == Side::Top {
                        node.y + inset
                    } else {
                        node.y + node.h - inset
                    };
                }
            } else if shape == EditorialNodeShape::Hexagon
                && (req.side == Side::Left || req.side == Side::Right)
            {
                let cut = 14.0;
                let ratio = 1.0_f64.min((pt.y - node.cy).abs() / (node.h / 2.0).max(1.0));
                let inset = round4(cut * ratio);
                pt.x = if req.side == Side::Left {
                    node.x + inset
                } else {
                    node.x + node.w - inset
                };
            }
            set_req_pt(req, pt, &mut edge_pc, &mut start_pc);
        }
    }

    // Precompute rank boundaries for gutter lane placement
    let mut rank_left_edge: BTreeMap<usize, f64> = BTreeMap::new();
    let mut rank_right_edge: BTreeMap<usize, f64> = BTreeMap::new();
    let mut rank_top_edge: BTreeMap<usize, f64> = BTreeMap::new();
    let mut rank_bottom_edge: BTreeMap<usize, f64> = BTreeMap::new();
    for (r, list) in by_rank.iter().enumerate() {
        if list.is_empty() {
            continue;
        }
        rank_left_edge.insert(
            r,
            list.iter().map(|&ni| nodes[ni].x).fold(f64::INFINITY, f64::min),
        );
        rank_right_edge.insert(
            r,
            list.iter()
                .map(|&ni| nodes[ni].x + nodes[ni].w)
                .fold(f64::NEG_INFINITY, f64::max),
        );
        rank_top_edge.insert(
            r,
            list.iter().map(|&ni| nodes[ni].y).fold(f64::INFINITY, f64::min),
        );
        rank_bottom_edge.insert(
            r,
            list.iter()
                .map(|&ni| nodes[ni].y + nodes[ni].h)
                .fold(f64::NEG_INFINITY, f64::max),
        );
    }

    let left_slot_counts: BTreeMap<isize, usize> = gutter_left_slots
        .iter()
        .map(|(&g, v)| (g, v.len()))
        .collect();
    let mut gutter_used: BTreeMap<isize, usize> = BTreeMap::new();
    let mut next_gutter_lane = |g: isize| -> usize {
        let left_reserve = left_slot_counts.get(&g).copied().unwrap_or(0);
        let c = gutter_used.get(&g).copied().unwrap_or(left_reserve);
        gutter_used.insert(g, c + 1);
        c
    };

    let lane_x = |g: isize, lane: usize| -> f64 {
        let total = gutter_lanes.get(&g).copied().unwrap_or(1).max(1) as f64;
        let g_left = if g < 0 {
            rank_left_edge.get(&0).copied().unwrap_or(box_min_x) - gutter_size(g) + 14.0
        } else {
            rank_right_edge
                .get(&(g as usize))
                .copied()
                .unwrap_or(box_max_x)
                + 18.0
        };
        let g_right = if (g as usize) >= max_rank && g >= 0 {
            rank_right_edge
                .get(&max_rank)
                .copied()
                .unwrap_or(box_max_x)
                + gutter_size(g)
                - 14.0
        } else {
            rank_left_edge
                .get(&((g + 1) as usize))
                .copied()
                .unwrap_or(box_min_x)
                - 18.0
        };
        round4(g_left + ((g_right - g_left).max(16.0) * ((lane + 1) as f64)) / (total + 1.0))
    };

    let lane_y = |g: isize, lane: usize| -> f64 {
        let total = gutter_lanes.get(&g).copied().unwrap_or(1).max(1) as f64;
        let g_top = if g < 0 {
            rank_top_edge.get(&0).copied().unwrap_or(box_min_y) - gutter_size(g) + 14.0
        } else {
            rank_bottom_edge
                .get(&(g as usize))
                .copied()
                .unwrap_or(box_max_y)
                + 18.0
        };
        let g_bot = if (g as usize) >= max_rank && g >= 0 {
            rank_bottom_edge
                .get(&max_rank)
                .copied()
                .unwrap_or(box_max_y)
                + gutter_size(g)
                - 14.0
        } else {
            rank_top_edge
                .get(&((g + 1) as usize))
                .copied()
                .unwrap_or(box_min_y)
                - 18.0
        };
        round4(g_top + ((g_bot - g_top).max(16.0) * ((lane + 1) as f64)) / (total + 1.0))
    };

    let mut bus_gutter_lane: BTreeMap<(usize, &'static str), usize> = BTreeMap::new();
    let mut optimize_bus_slots = |g: isize, list: &mut Vec<usize>, is_left_side: bool| {
        let total = gutter_lanes.get(&g).copied().unwrap_or(1).max(1);
        list.sort_by(|&a, &b| {
            let ta = flow_edges[a].ce.bus_track.unwrap_or(0);
            let tb = flow_edges[b].ce.bus_track.unwrap_or(0);
            tb.cmp(&ta)
                .then_with(|| flow_edges[a].ce.idx.cmp(&flow_edges[b].ce.idx))
        });
        let m = list.len();
        if m == 0 {
            return;
        }
        let mut slot_data: Vec<(&'static str, Point, f64)> = Vec::with_capacity(m);
        for &bi in list.iter() {
            let fe = &flow_edges[bi];
            let role = if is_left_side {
                if nodes[fe.v_idx].rank > nodes[fe.u_idx].rank {
                    "out"
                } else {
                    "in"
                }
            } else if nodes[fe.v_idx].rank > nodes[fe.u_idx].rank {
                "in"
            } else {
                "out"
            };
            let pk_role_idx = if role == "out" { 0 } else { 1 };
            let p = edge_pc[fe.ce.idx][pk_role_idx].unwrap();
            let track_f = fe.ce.bus_track.unwrap_or(0) as f64;
            let side = fe.ce.bus_side.unwrap_or(if dir == Direction::LR {
                Side::Top
            } else {
                Side::Right
            });
            let outer = if dir == Direction::LR {
                if side == Side::Top {
                    box_min_y - 24.0 - track_f * 20.0
                } else {
                    box_max_y + 24.0 + track_f * 20.0
                }
            } else if side == Side::Left {
                box_min_x - 24.0 - track_f * 20.0
            } else {
                box_max_x + 24.0 + track_f * 20.0
            };
            slot_data.push((role, p, outer));
        }
        let lane_coords: Vec<f64> = (0..m)
            .map(|idx| {
                let lane = if is_left_side {
                    idx
                } else {
                    total.saturating_sub(1).saturating_sub(idx)
                };
                if dir == Direction::LR {
                    lane_x(g, lane)
                } else {
                    lane_y(g, lane)
                }
            })
            .collect();
        #[derive(Clone, Copy)]
        struct BusStub {
            c0: f64,
            lo0: f64,
            hi0: f64,
            ok0: bool,
            c1: f64,
            lo1: f64,
            hi1: f64,
            ok1: bool,
        }
        let make_stub = |item: (&'static str, Point, f64), slot_idx: usize| -> BusStub {
            let (_, p, outer) = item;
            let coord = lane_coords[slot_idx];
            if dir == Direction::LR {
                let lo0 = p.x.min(coord);
                let hi0 = p.x.max(coord);
                let lo1 = p.y.min(outer);
                let hi1 = p.y.max(outer);
                BusStub {
                    c0: p.y,
                    lo0,
                    hi0,
                    ok0: hi0 - lo0 > 0.5,
                    c1: coord,
                    lo1,
                    hi1,
                    ok1: hi1 - lo1 > 0.5,
                }
            } else {
                let lo0 = p.y.min(coord);
                let hi0 = p.y.max(coord);
                let lo1 = p.x.min(outer);
                let hi1 = p.x.max(outer);
                BusStub {
                    c0: p.x,
                    lo0,
                    hi0,
                    ok0: hi0 - lo0 > 0.5,
                    c1: coord,
                    lo1,
                    hi1,
                    ok1: hi1 - lo1 > 0.5,
                }
            }
        };
        #[inline]
        fn stub_cost(a: &BusStub, b: &BusStub) -> usize {
            let mut score = 0usize;
            if a.ok0
                && b.ok1
                && b.c1 > a.lo0 + 0.5
                && b.c1 < a.hi0 - 0.5
                && a.c0 > b.lo1 + 0.5
                && a.c0 < b.hi1 - 0.5
            {
                score += 100;
            }
            if a.ok1
                && b.ok0
                && a.c1 > b.lo0 + 0.5
                && a.c1 < b.hi0 - 0.5
                && b.c0 > a.lo1 + 0.5
                && b.c0 < a.hi1 - 0.5
            {
                score += 100;
            }
            if a.ok0 && b.ok0 && (a.c0 - b.c0).abs() < 1.5 && a.hi0.min(b.hi0) - a.lo0.max(b.lo0) > 1.5
            {
                score += 10;
            }
            if a.ok1 && b.ok1 && (a.c1 - b.c1).abs() < 1.5 && a.hi1.min(b.hi1) - a.lo1.max(b.lo1) > 1.5
            {
                score += 10;
            }
            score
        }
        if m >= 2 {
            let mut cur_stubs: Vec<BusStub> = (0..m).map(|k| make_stub(slot_data[k], k)).collect();
            let mut pair_mat: Vec<usize> = vec![0; m * m];
            let mut row_sum: Vec<usize> = vec![0; m];
            for i in 0..m {
                for j in (i + 1)..m {
                    let s = stub_cost(&cur_stubs[i], &cur_stubs[j]);
                    if s > 0 {
                        pair_mat[i * m + j] = s;
                        pair_mat[j * m + i] = s;
                        row_sum[i] += s;
                        row_sum[j] += s;
                    }
                }
            }
            let mut tmp_i: Vec<usize> = vec![0; m];
            let mut tmp_j: Vec<usize> = vec![0; m];
            for _pass in 0..4 {
                let mut improved = false;
                for i in 0..m {
                    for j in (i + 1)..m {
                        let before = row_sum[i] + row_sum[j] - pair_mat[i * m + j];
                        if before == 0 {
                            continue;
                        }
                        let si_new = make_stub(slot_data[j], i);
                        let sj_new = make_stub(slot_data[i], j);
                        let new_ij = stub_cost(&si_new, &sj_new);
                        let mut after = new_ij;
                        if after >= before {
                            continue;
                        }
                        let mut aborted = false;
                        for k in 0..m {
                            if k == i || k == j {
                                continue;
                            }
                            let sk = &cur_stubs[k];
                            let nik = stub_cost(&si_new, sk);
                            let njk = stub_cost(&sj_new, sk);
                            tmp_i[k] = nik;
                            tmp_j[k] = njk;
                            after += nik + njk;
                            if after >= before {
                                aborted = true;
                                break;
                            }
                        }
                        if !aborted && after < before {
                            list.swap(i, j);
                            slot_data.swap(i, j);
                            cur_stubs[i] = si_new;
                            cur_stubs[j] = sj_new;
                            let mut sum_i = new_ij;
                            let mut sum_j = new_ij;
                            for k in 0..m {
                                if k == i || k == j {
                                    continue;
                                }
                                let old_ik = pair_mat[i * m + k];
                                let old_jk = pair_mat[j * m + k];
                                let nik = tmp_i[k];
                                let njk = tmp_j[k];
                                row_sum[k] = row_sum[k] - old_ik - old_jk + nik + njk;
                                pair_mat[i * m + k] = nik;
                                pair_mat[k * m + i] = nik;
                                pair_mat[j * m + k] = njk;
                                pair_mat[k * m + j] = njk;
                                sum_i += nik;
                                sum_j += njk;
                            }
                            pair_mat[i * m + j] = new_ij;
                            pair_mat[j * m + i] = new_ij;
                            row_sum[i] = sum_i;
                            row_sum[j] = sum_j;
                            improved = true;
                        }
                    }
                }
                if !improved {
                    break;
                }
            }
        }
        for (idx, &bi) in list.iter().enumerate() {
            let role = slot_data[idx].0;
            let lane = if is_left_side {
                idx
            } else {
                total.saturating_sub(1).saturating_sub(idx)
            };
            bus_gutter_lane.insert((flow_edges[bi].ce.idx, role), lane);
        }
    };
    for (&g, list) in gutter_left_slots.iter_mut() {
        optimize_bus_slots(g, list, true);
    }
    for (&g, list) in gutter_right_slots.iter_mut() {
        optimize_bus_slots(g, list, false);
    }

    let node_grid_cell = RefCell::new(GridIndex::from_rects(&node_rects));
    let hits_foreign_pts = |pts: &[Point], ui: usize, vi: usize| -> bool {
        node_grid_cell
            .borrow_mut()
            .any_pts_pierce_rect(pts, Some(ui), Some(vi), &node_rects, 2.0)
    };

    // Compute exact crossing-minimizing gutter track assignments and port-slot permutations
    // for all gutter-routed non-bus edges (Adjacent & SameRankNonAdjacent).
    let build_non_bus_pts_arr =
        |fi: usize, epc: &[[Option<Point>; 2]], track_map: &BTreeMap<usize, f64>| -> ([Point; 4], usize) {
            let ce = &flow_edges[fi].ce;
            let ce_idx = ce.idx;
            let ui = flow_edges[fi].u_idx;
            let vi = flow_edges[fi].v_idx;
            let p_from = epc[ce_idx][0].unwrap();
            let p_to = epc[ce_idx][1].unwrap();
            let z = Point::default();
            match ce.kind {
                EdgeKind::SameRankAdjacent => ([p_from, p_to, z, z], 2),
                EdgeKind::SameRankNonAdjacent => {
                    if let Some(&t) = track_map.get(&ce_idx) {
                        if dir == Direction::LR {
                            ([p_from, Point { x: t, y: p_from.y }, Point { x: t, y: p_to.y }, p_to], 4)
                        } else {
                            ([p_from, Point { x: p_from.x, y: t }, Point { x: p_to.x, y: t }, p_to], 4)
                        }
                    } else {
                        ([p_from, p_to, z, z], 2)
                    }
                }
                EdgeKind::Adjacent => {
                    if let Some(l_mode) = ce.l_edge_mode {
                        let corner = if dir == Direction::LR {
                            if l_mode == LEdgeMode::ExitCross {
                                Point { x: p_from.x, y: p_to.y }
                            } else {
                                Point { x: p_to.x, y: p_from.y }
                            }
                        } else if l_mode == LEdgeMode::ExitCross {
                            Point { x: p_to.x, y: p_from.y }
                        } else {
                            Point { x: p_from.x, y: p_to.y }
                        };
                        let cand_pts = [p_from, corner, p_to];
                        if !hits_foreign_pts(&cand_pts, ui, vi) {
                            return ([p_from, corner, p_to, z], 3);
                        }
                    } else if dir == Direction::LR && (p_from.y - p_to.y).abs() <= 2.0 {
                        let mid_y = round4((p_from.y + p_to.y) / 2.0);
                        return (
                            [
                                Point { x: p_from.x, y: mid_y },
                                Point { x: p_to.x, y: mid_y },
                                z,
                                z,
                            ],
                            2,
                        );
                    } else if dir != Direction::LR && (p_from.x - p_to.x).abs() <= 2.0 {
                        let mid_x = round4((p_from.x + p_to.x) / 2.0);
                        return (
                            [
                                Point { x: mid_x, y: p_from.y },
                                Point { x: mid_x, y: p_to.y },
                                z,
                                z,
                            ],
                            2,
                        );
                    }
                    if let Some(&t) = track_map.get(&ce_idx) {
                        if dir == Direction::LR {
                            ([p_from, Point { x: t, y: p_from.y }, Point { x: t, y: p_to.y }, p_to], 4)
                        } else {
                            ([p_from, Point { x: p_from.x, y: t }, Point { x: p_to.x, y: t }, p_to], 4)
                        }
                    } else {
                        ([p_from, p_to, z, z], 2)
                    }
                }
                _ => ([p_from, p_to, z, z], 2),
            }
        };

    let ortho_cross_score_boxed = |pts_a: &[Point], box_a: Rect, pts_b: &[Point], box_b: Rect| -> usize {
        if box_a.w < 0.0 || box_b.w < 0.0 || !rects_overlap(box_a, box_b, 1.5) {
            return 0;
        }
        let mut score = 0usize;
        for pa in pts_a.windows(2) {
            if pa[0].x == pa[1].x && pa[0].y == pa[1].y {
                continue;
            }
            let sa = Seg {
                x1: pa[0].x,
                y1: pa[0].y,
                x2: pa[1].x,
                y2: pa[1].y,
            };
            let a_h = (sa.y1 - sa.y2).abs() < 1e-6;
            let a_v = (sa.x1 - sa.x2).abs() < 1e-6;
            for pb in pts_b.windows(2) {
                if pb[0].x == pb[1].x && pb[0].y == pb[1].y {
                    continue;
                }
                let sb = Seg {
                    x1: pb[0].x,
                    y1: pb[0].y,
                    x2: pb[1].x,
                    y2: pb[1].y,
                };
                let b_h = (sb.y1 - sb.y2).abs() < 1e-6;
                let b_v = (sb.x1 - sb.x2).abs() < 1e-6;
                if a_h && b_v {
                    let x = sb.x1;
                    let y = sa.y1;
                    if x > sa.x1.min(sa.x2) + 0.5
                        && x < sa.x1.max(sa.x2) - 0.5
                        && y > sb.y1.min(sb.y2) + 0.5
                        && y < sb.y1.max(sb.y2) - 0.5
                    {
                        score += 100;
                    }
                } else if a_v && b_h {
                    let x = sa.x1;
                    let y = sb.y1;
                    if x > sb.x1.min(sb.x2) + 0.5
                        && x < sb.x1.max(sb.x2) - 0.5
                        && y > sa.y1.min(sa.y2) + 0.5
                        && y < sa.y1.max(sa.y2) - 0.5
                    {
                        score += 100;
                    }
                } else if a_h && b_h && (sa.y1 - sb.y1).abs() < 1.5 {
                    let lo = sa.x1.min(sa.x2).max(sb.x1.min(sb.x2));
                    let hi = sa.x1.max(sa.x2).min(sb.x1.max(sb.x2));
                    if hi - lo > 1.5 {
                        score += 10;
                    }
                } else if a_v && b_v && (sa.x1 - sb.x1).abs() < 1.5 {
                    let lo = sa.y1.min(sa.y2).max(sb.y1.min(sb.y2));
                    let hi = sa.y1.max(sa.y2).min(sb.y1.max(sb.y2));
                    if hi - lo > 1.5 {
                        score += 10;
                    }
                }
            }
        }
        score
    };

    let mut gutter_groups: BTreeMap<isize, Vec<usize>> = BTreeMap::new();
    for (fi, fe) in flow_edges.iter().enumerate() {
        if !matches!(fe.ce.kind, EdgeKind::SameRankNonAdjacent | EdgeKind::Adjacent) {
            continue;
        }
        let ui = fe.u_idx;
        let vi = fe.v_idx;
        let p_from = edge_pc[fe.ce.idx][0].unwrap();
        let p_to = edge_pc[fe.ce.idx][1].unwrap();
        match fe.ce.kind {
            EdgeKind::SameRankNonAdjacent => {
                let g = fe.ce.gutter_idx.unwrap_or(nodes[ui].rank) as isize;
                gutter_groups.entry(g).or_default().push(fi);
            }
            EdgeKind::Adjacent => {
                let mut needs_gutter = true;
                if let Some(l_mode) = fe.ce.l_edge_mode {
                    let corner = if dir == Direction::LR {
                        if l_mode == LEdgeMode::ExitCross {
                            Point { x: p_from.x, y: p_to.y }
                        } else {
                            Point { x: p_to.x, y: p_from.y }
                        }
                    } else if l_mode == LEdgeMode::ExitCross {
                        Point { x: p_to.x, y: p_from.y }
                    } else {
                        Point { x: p_from.x, y: p_to.y }
                    };
                    let cand_pts = [p_from, corner, p_to];
                    if !hits_foreign_pts(&cand_pts, ui, vi) {
                        needs_gutter = false;
                    }
                } else if dir == Direction::LR && (p_from.y - p_to.y).abs() <= 2.0 {
                    needs_gutter = false;
                } else if dir != Direction::LR && (p_from.x - p_to.x).abs() <= 2.0 {
                    needs_gutter = false;
                }
                if needs_gutter {
                    let g = fe
                        .ce
                        .gutter_idx
                        .unwrap_or_else(|| nodes[ui].rank.min(nodes[vi].rank))
                        as isize;
                    gutter_groups.entry(g).or_default().push(fi);
                }
            }
            _ => {}
        }
    }

    let assign_gutter_group = |g: isize,
                               list: &mut Vec<usize>,
                               epc: &[[Option<Point>; 2]],
                               track_map: &mut BTreeMap<usize, f64>| {
        let left_reserve = left_slot_counts.get(&g).copied().unwrap_or(0);
        // Initial sort matching deterministic baseline tie-breaking
        list.sort_by(|&a, &b| {
            let ya = if dir == Direction::LR {
                nodes[flow_edges[a].u_idx].cy + nodes[flow_edges[a].v_idx].cy
            } else {
                nodes[flow_edges[a].u_idx].cx + nodes[flow_edges[a].v_idx].cx
            };
            let yb = if dir == Direction::LR {
                nodes[flow_edges[b].u_idx].cy + nodes[flow_edges[b].v_idx].cy
            } else {
                nodes[flow_edges[b].u_idx].cx + nodes[flow_edges[b].v_idx].cx
            };
            ya.total_cmp(&yb)
                .then_with(|| flow_edges[a].ce.idx.cmp(&flow_edges[b].ce.idx))
        });

        let m = list.len();
        if m == 0 {
            return;
        }
        let lane_coords: Vec<f64> = (0..m)
            .map(|slot| {
                if dir == Direction::LR {
                    lane_x(g, left_reserve + slot)
                } else {
                    lane_y(g, left_reserve + slot)
                }
            })
            .collect();
        let mut end_pts: Vec<(Point, Point)> = list
            .iter()
            .map(|&fi| {
                let ce_idx = flow_edges[fi].ce.idx;
                (epc[ce_idx][0].unwrap(), epc[ce_idx][1].unwrap())
            })
            .collect();
        #[inline]
        fn hv_cross(hy: f64, hx1: f64, hx2: f64, vx: f64, vy1: f64, vy2: f64) -> usize {
            if hx1 != hx2
                && vy1 != vy2
                && vx > hx1.min(hx2) + 0.5
                && vx < hx1.max(hx2) - 0.5
                && hy > vy1.min(vy2) + 0.5
                && hy < vy1.max(vy2) - 0.5
            {
                100
            } else {
                0
            }
        }
        #[inline]
        fn hh_ov(y1: f64, a1: f64, a2: f64, y2: f64, b1: f64, b2: f64) -> usize {
            if a1 != a2 && b1 != b2 && (y1 - y2).abs() < 1.5 {
                let lo = a1.min(a2).max(b1.min(b2));
                let hi = a1.max(a2).min(b1.max(b2));
                if hi - lo > 1.5 {
                    return 10;
                }
            }
            0
        }
        #[inline]
        fn vv_ov(x1: f64, a1: f64, a2: f64, x2: f64, b1: f64, b2: f64) -> usize {
            if a1 != a2 && b1 != b2 && (x1 - x2).abs() < 1.5 {
                let lo = a1.min(a2).max(b1.min(b2));
                let hi = a1.max(a2).min(b1.max(b2));
                if hi - lo > 1.5 {
                    return 10;
                }
            }
            0
        }
        let z_score = |ea: (Point, Point), ta: f64, eb: (Point, Point), tb: f64| -> usize {
            let (pfa, pta) = ea;
            let (pfb, ptb) = eb;
            if dir == Direction::LR {
                let mut s = 0usize;
                s += hv_cross(pfa.y, pfa.x, ta, tb, pfb.y, ptb.y);
                s += hv_cross(pta.y, ta, pta.x, tb, pfb.y, ptb.y);
                s += hv_cross(pfb.y, pfb.x, tb, ta, pfa.y, pta.y);
                s += hv_cross(ptb.y, tb, ptb.x, ta, pfa.y, pta.y);
                s += hh_ov(pfa.y, pfa.x, ta, pfb.y, pfb.x, tb);
                s += hh_ov(pfa.y, pfa.x, ta, ptb.y, tb, ptb.x);
                s += hh_ov(pta.y, ta, pta.x, pfb.y, pfb.x, tb);
                s += hh_ov(pta.y, ta, pta.x, ptb.y, tb, ptb.x);
                s += vv_ov(ta, pfa.y, pta.y, tb, pfb.y, ptb.y);
                s
            } else {
                let mut s = 0usize;
                s += hv_cross(tb, pfb.x, ptb.x, pfa.x, pfa.y, ta);
                s += hv_cross(tb, pfb.x, ptb.x, pta.x, ta, pta.y);
                s += hv_cross(ta, pfa.x, pta.x, pfb.x, pfb.y, tb);
                s += hv_cross(ta, pfa.x, pta.x, ptb.x, tb, ptb.y);
                s += vv_ov(pfa.x, pfa.y, ta, pfb.x, pfb.y, tb);
                s += vv_ov(pfa.x, pfa.y, ta, ptb.x, tb, ptb.y);
                s += vv_ov(pta.x, ta, pta.y, pfb.x, pfb.y, tb);
                s += vv_ov(pta.x, ta, pta.y, ptb.x, tb, ptb.y);
                s += hh_ov(ta, pfa.x, pta.x, tb, pfb.x, ptb.x);
                s
            }
        };
        if m >= 2 {
            let mut cross_spans: Vec<(f64, f64)> = end_pts
                .iter()
                .map(|&(pf, pt)| {
                    if dir == Direction::LR {
                        (pf.y.min(pt.y), pf.y.max(pt.y))
                    } else {
                        (pf.x.min(pt.x), pf.x.max(pt.x))
                    }
                })
                .collect();
            let mut pair_mat: Vec<usize> = vec![0; m * m];
            let mut row_sum: Vec<usize> = vec![0; m];
            for i in 0..m {
                for j in (i + 1)..m {
                    let si = cross_spans[i];
                    let sj = cross_spans[j];
                    if si.1 + 1.5 < sj.0 || sj.1 + 1.5 < si.0 {
                        continue;
                    }
                    let s = z_score(end_pts[i], lane_coords[i], end_pts[j], lane_coords[j]);
                    if s > 0 {
                        pair_mat[i * m + j] = s;
                        pair_mat[j * m + i] = s;
                        row_sum[i] += s;
                        row_sum[j] += s;
                    }
                }
            }
            let mut tmp_i: Vec<usize> = vec![0; m];
            let mut tmp_j: Vec<usize> = vec![0; m];
            for _pass in 0..4 {
                let mut improved = false;
                for i in 0..m {
                    for j in (i + 1)..m {
                        let before = row_sum[i] + row_sum[j] - pair_mat[i * m + j];
                        if before <= 50 {
                            continue;
                        }
                        let ep_in = end_pts[j];
                        let ep_jn = end_pts[i];
                        let ti = lane_coords[i];
                        let tj = lane_coords[j];
                        let si = cross_spans[i];
                        let sj = cross_spans[j];
                        let new_ij = if si.1 + 1.5 < sj.0 || sj.1 + 1.5 < si.0 {
                            0
                        } else {
                            z_score(ep_in, ti, ep_jn, tj)
                        };
                        let mut after = new_ij;
                        if after + 50 >= before {
                            continue;
                        }
                        let mut aborted = false;
                        for k in 0..m {
                            if k == i || k == j {
                                continue;
                            }
                            let sk = cross_spans[k];
                            let ov_j = sk.1 + 1.5 >= sj.0 && sk.0 - 1.5 <= sj.1;
                            let ov_i = sk.1 + 1.5 >= si.0 && sk.0 - 1.5 <= si.1;
                            let ep_k = end_pts[k];
                            let tk = lane_coords[k];
                            let nik = if ov_j { z_score(ep_in, ti, ep_k, tk) } else { 0 };
                            let njk = if ov_i { z_score(ep_jn, tj, ep_k, tk) } else { 0 };
                            tmp_i[k] = nik;
                            tmp_j[k] = njk;
                            after += nik + njk;
                            if after + 50 >= before {
                                aborted = true;
                                break;
                            }
                        }
                        if !aborted && after + 50 < before {
                            list.swap(i, j);
                            end_pts.swap(i, j);
                            cross_spans.swap(i, j);
                            let mut sum_i = new_ij;
                            let mut sum_j = new_ij;
                            for k in 0..m {
                                if k == i || k == j {
                                    continue;
                                }
                                let old_ik = pair_mat[i * m + k];
                                let old_jk = pair_mat[j * m + k];
                                let nik = tmp_i[k];
                                let njk = tmp_j[k];
                                row_sum[k] = row_sum[k] - old_ik - old_jk + nik + njk;
                                pair_mat[i * m + k] = nik;
                                pair_mat[k * m + i] = nik;
                                pair_mat[j * m + k] = njk;
                                pair_mat[k * m + j] = njk;
                                sum_i += nik;
                                sum_j += njk;
                            }
                            pair_mat[i * m + j] = new_ij;
                            pair_mat[j * m + i] = new_ij;
                            row_sum[i] = sum_i;
                            row_sum[j] = sum_j;
                            improved = true;
                        }
                    }
                }
                if !improved {
                    break;
                }
            }
        }
        for (slot, &fi) in list.iter().enumerate() {
            track_map.insert(flow_edges[fi].ce.idx, lane_coords[slot]);
        }
    };

    let mut flow_gutter_track_coord: BTreeMap<usize, f64> = BTreeMap::new();
    for (&g, list) in &mut gutter_groups {
        assign_gutter_group(g, list, &edge_pc, &mut flow_gutter_track_coord);
        for _ in 0..list.len() {
            next_gutter_lane(g);
        }
    }

    // Track-aware port slot permutation on multi-port faces for gutter-routed non-bus edges
    for list in &port_order_by_group {
        if list.len() < 2 {
            continue;
        }
        let candidates: Vec<(usize, usize, usize, usize)> = list
            .iter()
            .enumerate()
            .filter_map(|(k, entry)| match entry.req.kind {
                PortReqKind::Edge { ce_idx, role, .. } => {
                    let fi = flow_by_ce_idx[&ce_idx];
                    if matches!(
                        flow_edges[fi].ce.kind,
                        EdgeKind::Adjacent | EdgeKind::SameRankNonAdjacent
                    ) && flow_gutter_track_coord.contains_key(&ce_idx)
                    {
                        let r_idx = if role == "from" { 0 } else { 1 };
                        Some((k, ce_idx, r_idx, fi))
                    } else {
                        None
                    }
                }
                PortReqKind::Start { .. } => None,
            })
            .collect();
        if candidates.len() < 2 {
            continue;
        }
        let ni = match list[0].req.kind {
            PortReqKind::Start { node_idx } => node_idx,
            PortReqKind::Edge { node_idx, .. } => node_idx,
        };
        let shape = nodes[ni].raw.shape.unwrap_or(EditorialNodeShape::Box);
        if matches!(shape, EditorialNodeShape::Diamond | EditorialNodeShape::Hexagon) {
            continue;
        }
        let group_all_fis: Vec<usize> = list
            .iter()
            .filter_map(|entry| match entry.req.kind {
                PortReqKind::Edge { ce_idx, .. } => {
                    let fi = flow_by_ce_idx[&ce_idx];
                    if matches!(
                        flow_edges[fi].ce.kind,
                        EdgeKind::Adjacent | EdgeKind::SameRankNonAdjacent | EdgeKind::SameRankAdjacent
                    ) {
                        Some(fi)
                    } else {
                        None
                    }
                }
                PortReqKind::Start { .. } => None,
            })
            .collect();
        let mut group_pts: Vec<([Point; 4], usize, Rect)> = group_all_fis
            .iter()
            .map(|&fi_k| {
                let (arr, len) = build_non_bus_pts_arr(fi_k, &edge_pc, &flow_gutter_track_coord);
                let bx = pts_bbox(&arr[..len]);
                (arr, len, bx)
            })
            .collect();
        for _pass in 0..3 {
            let mut improved = false;
            for i in 0..candidates.len() {
                for j in (i + 1)..candidates.len() {
                    let (_, ce_a, role_a, fi_a) = candidates[i];
                    let (_, ce_b, role_b, fi_b) = candidates[j];
                    let mut pos_a = None;
                    let mut pos_b = None;
                    for (idx, &fk) in group_all_fis.iter().enumerate() {
                        if fk == fi_a {
                            pos_a = Some(idx);
                        } else if fk == fi_b {
                            pos_b = Some(idx);
                        }
                    }
                    let pa_old = pos_a.map(|p| group_pts[p]).unwrap_or_else(|| {
                        let (arr, len) =
                            build_non_bus_pts_arr(fi_a, &edge_pc, &flow_gutter_track_coord);
                        (arr, len, pts_bbox(&arr[..len]))
                    });
                    let pb_old = pos_b.map(|p| group_pts[p]).unwrap_or_else(|| {
                        let (arr, len) =
                            build_non_bus_pts_arr(fi_b, &edge_pc, &flow_gutter_track_coord);
                        (arr, len, pts_bbox(&arr[..len]))
                    });

                    let pt_a = edge_pc[ce_a][role_a].unwrap();
                    let pt_b = edge_pc[ce_b][role_b].unwrap();
                    edge_pc[ce_a][role_a] = Some(pt_b);
                    edge_pc[ce_b][role_b] = Some(pt_a);
                    let (arr_an, len_an) =
                        build_non_bus_pts_arr(fi_a, &edge_pc, &flow_gutter_track_coord);
                    let pa_new = (arr_an, len_an, pts_bbox(&arr_an[..len_an]));
                    let (arr_bn, len_bn) =
                        build_non_bus_pts_arr(fi_b, &edge_pc, &flow_gutter_track_coord);
                    let pb_new = (arr_bn, len_bn, pts_bbox(&arr_bn[..len_bn]));

                    let mut before = ortho_cross_score_boxed(
                        &pa_old.0[..pa_old.1],
                        pa_old.2,
                        &pb_old.0[..pb_old.1],
                        pb_old.2,
                    );
                    let mut after = ortho_cross_score_boxed(
                        &pa_new.0[..pa_new.1],
                        pa_new.2,
                        &pb_new.0[..pb_new.1],
                        pb_new.2,
                    );
                    for (idx, &fi_k) in group_all_fis.iter().enumerate() {
                        if fi_k == fi_a || fi_k == fi_b {
                            continue;
                        }
                        let (ref arr_k, len_k, box_k) = group_pts[idx];
                        let pts_k = &arr_k[..len_k];
                        before += ortho_cross_score_boxed(
                            &pa_old.0[..pa_old.1],
                            pa_old.2,
                            pts_k,
                            box_k,
                        ) + ortho_cross_score_boxed(
                            &pb_old.0[..pb_old.1],
                            pb_old.2,
                            pts_k,
                            box_k,
                        );
                        after += ortho_cross_score_boxed(
                            &pa_new.0[..pa_new.1],
                            pa_new.2,
                            pts_k,
                            box_k,
                        ) + ortho_cross_score_boxed(
                            &pb_new.0[..pb_new.1],
                            pb_new.2,
                            pts_k,
                            box_k,
                        );
                    }
                    if after + 50 < before {
                        if let Some(p) = pos_a {
                            group_pts[p] = pa_new;
                        }
                        if let Some(p) = pos_b {
                            group_pts[p] = pb_new;
                        }
                        improved = true;
                    } else {
                        edge_pc[ce_a][role_a] = Some(pt_a);
                        edge_pc[ce_b][role_b] = Some(pt_b);
                    }
                }
            }
            if !improved {
                break;
            }
        }
    }

    // Re-polish gutter track assignments after port slot permutation
    for (&g, list) in &mut gutter_groups {
        assign_gutter_group(g, list, &edge_pc, &mut flow_gutter_track_coord);
    }

    // Order non-bus gutter edges consistently to minimize gutter crossings
    let mut non_bus_indices: Vec<usize> = flow_edges
        .iter()
        .enumerate()
        .filter(|(_, fe)| fe.ce.kind != EdgeKind::Bus)
        .map(|(i, _)| i)
        .collect();
    non_bus_indices.sort_by(|&a, &b| {
        let ya = nodes[flow_edges[a].u_idx].cy + nodes[flow_edges[a].v_idx].cy;
        let yb = nodes[flow_edges[b].u_idx].cy + nodes[flow_edges[b].v_idx].cy;
        ya.total_cmp(&yb)
            .then_with(|| flow_edges[a].ce.idx.cmp(&flow_edges[b].ce.idx))
    });

    let ordered_indices: Vec<usize> = non_bus_indices
        .into_iter()
        .chain(bus_edge_indices.iter().copied())
        .collect();

    let mut rank_min_y_bus: Vec<f64> = vec![f64::INFINITY; max_rank + 1];
    let mut rank_max_y_bus: Vec<f64> = vec![f64::NEG_INFINITY; max_rank + 1];
    let mut rank_min_x_bus: Vec<f64> = vec![f64::INFINITY; max_rank + 1];
    let mut rank_max_x_bus: Vec<f64> = vec![f64::NEG_INFINITY; max_rank + 1];
    if !bus_edge_indices.is_empty() {
        for (ni, n) in nodes.iter().enumerate() {
            let r = n.rank;
            let top_y = n.y - if self_loop_nodes.contains(&ni) { 64.0 } else { 0.0 };
            rank_min_y_bus[r] = rank_min_y_bus[r].min(top_y);
            rank_max_y_bus[r] = rank_max_y_bus[r].max(n.y + n.h);
            rank_min_x_bus[r] = rank_min_x_bus[r].min(n.x);
            rank_max_x_bus[r] = rank_max_x_bus[r].max(n.x + n.w);
        }
    }
    let zone_ranks: Vec<Vec<usize>> = if !bus_edge_indices.is_empty() && !zone_frames.is_empty() {
        zone_frames
            .iter()
            .map(|z| {
                let mut rs: Vec<usize> = nodes
                    .iter()
                    .enumerate()
                    .filter(|&(ni, _)| rects_overlap(z.rect, node_rects[ni], 2.0))
                    .map(|(_, n)| n.rank)
                    .collect();
                rs.sort_unstable();
                rs.dedup();
                rs
            })
            .collect()
    } else {
        Vec::new()
    };

    let mut routes: Vec<EdgeRoute> = Vec::with_capacity(ordered_indices.len());
    for fi in ordered_indices {
        let ui = flow_edges[fi].u_idx;
        let vi = flow_edges[fi].v_idx;
        let kind = flow_edges[fi].ce.kind;
        let ce_idx = flow_edges[fi].ce.idx;

        let pts: Vec<Point> = match kind {
            EdgeKind::SelfLoop => {
                let u = &nodes[ui];
                let bus_top_reqs: Vec<f64> = port_group_idx
                    .get(&(ui, Side::Top))
                    .map(|&gi| {
                        port_groups[gi]
                            .1
                            .iter()
                            .filter_map(|rq| match rq.kind {
                                PortReqKind::Edge { ce_idx: bci, .. } => {
                                    if flow_edges[flow_by_ce_idx[&bci]].ce.kind == EdgeKind::Bus {
                                        Some(rq.peer_pos)
                                    } else {
                                        None
                                    }
                                }
                                PortReqKind::Start { .. } => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut x1 = u.cx - 28.0;
                let mut x2 = u.cx + 28.0;
                if dir == Direction::LR && !bus_top_reqs.is_empty() {
                    if bus_top_reqs.iter().all(|&p| p < 0.0) {
                        x1 = u.x + u.w - 64.0;
                        x2 = u.x + u.w - 16.0;
                    } else if bus_top_reqs.iter().all(|&p| p > 0.0) {
                        x1 = u.x + 16.0;
                        x2 = u.x + 64.0;
                    }
                }
                let y_top = u.y - 36.0;
                vec![
                    Point { x: x1, y: u.y },
                    Point { x: x1, y: y_top },
                    Point { x: x2, y: y_top },
                    Point { x: x2, y: u.y },
                ]
            }
            EdgeKind::SameRankAdjacent => {
                let p_from = edge_pc[ce_idx][0].unwrap();
                let p_to = edge_pc[ce_idx][1].unwrap();
                vec![p_from, p_to]
            }
            EdgeKind::SameRankNonAdjacent => {
                let p_from = edge_pc[ce_idx][0].unwrap();
                let p_to = edge_pc[ce_idx][1].unwrap();
                let g = flow_edges[fi].ce.gutter_idx.unwrap_or(nodes[ui].rank) as isize;
                if dir == Direction::LR {
                    let gx = flow_gutter_track_coord
                        .get(&ce_idx)
                        .copied()
                        .unwrap_or_else(|| lane_x(g, next_gutter_lane(g)));
                    vec![
                        p_from,
                        Point { x: gx, y: p_from.y },
                        Point { x: gx, y: p_to.y },
                        p_to,
                    ]
                } else {
                    let gy = flow_gutter_track_coord
                        .get(&ce_idx)
                        .copied()
                        .unwrap_or_else(|| lane_y(g, next_gutter_lane(g)));
                    vec![
                        p_from,
                        Point { x: p_from.x, y: gy },
                        Point { x: p_to.x, y: gy },
                        p_to,
                    ]
                }
            }
            EdgeKind::Adjacent => {
                let p_from = edge_pc[ce_idx][0].unwrap();
                let p_to = edge_pc[ce_idx][1].unwrap();
                let g = flow_edges[fi]
                    .ce
                    .gutter_idx
                    .unwrap_or_else(|| nodes[ui].rank.min(nodes[vi].rank))
                    as isize;
                if let Some(l_mode) = flow_edges[fi].ce.l_edge_mode {
                    let corner = if dir == Direction::LR {
                        if l_mode == LEdgeMode::ExitCross {
                            Point {
                                x: p_from.x,
                                y: p_to.y,
                            }
                        } else {
                            Point {
                                x: p_to.x,
                                y: p_from.y,
                            }
                        }
                    } else if l_mode == LEdgeMode::ExitCross {
                        Point {
                            x: p_to.x,
                            y: p_from.y,
                        }
                    } else {
                        Point {
                            x: p_from.x,
                            y: p_to.y,
                        }
                    };
                    let cand_pts = [p_from, corner, p_to];
                    if !hits_foreign_pts(&cand_pts, ui, vi) {
                        cand_pts.to_vec()
                    } else if dir == Direction::LR {
                        let gx = flow_gutter_track_coord
                            .get(&ce_idx)
                            .copied()
                            .unwrap_or_else(|| lane_x(g, next_gutter_lane(g)));
                        vec![
                            p_from,
                            Point { x: gx, y: p_from.y },
                            Point { x: gx, y: p_to.y },
                            p_to,
                        ]
                    } else {
                        let gy = flow_gutter_track_coord
                            .get(&ce_idx)
                            .copied()
                            .unwrap_or_else(|| lane_y(g, next_gutter_lane(g)));
                        vec![
                            p_from,
                            Point { x: p_from.x, y: gy },
                            Point { x: p_to.x, y: gy },
                            p_to,
                        ]
                    }
                } else if dir == Direction::LR {
                    if (p_from.y - p_to.y).abs() <= 2.0 {
                        let mid_y = round4((p_from.y + p_to.y) / 2.0);
                        vec![
                            Point {
                                x: p_from.x,
                                y: mid_y,
                            },
                            Point {
                                x: p_to.x,
                                y: mid_y,
                            },
                        ]
                    } else {
                        let gx = flow_gutter_track_coord
                            .get(&ce_idx)
                            .copied()
                            .unwrap_or_else(|| lane_x(g, next_gutter_lane(g)));
                        vec![
                            p_from,
                            Point { x: gx, y: p_from.y },
                            Point { x: gx, y: p_to.y },
                            p_to,
                        ]
                    }
                } else if (p_from.x - p_to.x).abs() <= 2.0 {
                    let mid_x = round4((p_from.x + p_to.x) / 2.0);
                    vec![
                        Point {
                            x: mid_x,
                            y: p_from.y,
                        },
                        Point {
                            x: mid_x,
                            y: p_to.y,
                        },
                    ]
                } else {
                    let gy = flow_gutter_track_coord
                        .get(&ce_idx)
                        .copied()
                        .unwrap_or_else(|| lane_y(g, next_gutter_lane(g)));
                    vec![
                        p_from,
                        Point { x: p_from.x, y: gy },
                        Point { x: p_to.x, y: gy },
                        p_to,
                    ]
                }
            }
            EdgeKind::Bus => {
                let p_from = edge_pc[ce_idx][0].unwrap();
                let p_to = edge_pc[ce_idx][1].unwrap();
                let ru = nodes[ui].rank as isize;
                let rv = nodes[vi].rank as isize;
                let g_out = if rv > ru { ru } else { ru - 1 };
                let g_in = if rv > ru { rv - 1 } else { rv };
                let l_out = bus_gutter_lane
                    .get(&(ce_idx, "out"))
                    .copied()
                    .unwrap_or_else(|| next_gutter_lane(g_out));
                let l_in = bus_gutter_lane
                    .get(&(ce_idx, "in"))
                    .copied()
                    .unwrap_or_else(|| next_gutter_lane(g_in));

                let min_r = flow_edges[fi].ce.min_r;
                let max_r = flow_edges[fi].ce.max_r;
                let cur_bus_track = flow_edges[fi].ce.bus_track.unwrap_or(0);
                let direct_from = flow_edges[fi].ce.bus_direct_from;
                let direct_to = flow_edges[fi].ce.bus_direct_to;

                if dir == Direction::LR {
                    let gx_out = lane_x(g_out, l_out);
                    let gx_in = lane_x(g_in, l_in);
                    let side = flow_edges[fi].ce.bus_side.unwrap_or(Side::Top);
                    let y_bus = if side == Side::Top {
                        let mut local_min_y = f64::INFINITY;
                        for &v in &rank_min_y_bus[min_r..=max_r.min(max_rank)] {
                            local_min_y = local_min_y.min(v);
                        }
                        for (zi, z) in zone_frames.iter().enumerate() {
                            if zone_ranks[zi].iter().any(|&r| r >= min_r && r <= max_r) {
                                local_min_y = local_min_y.min(z.rect.y);
                            }
                        }
                        let mut target = local_min_y - bus_base_pad;
                        for &oi in &assigned_by_side[side_idx(side)] {
                            if oi != fi
                                && flow_edges[oi].ce.bus_track.unwrap_or(0) < cur_bus_track
                                && bus_spans_overlap(&flow_edges[fi].ce, &flow_edges[oi].ce)
                            {
                                if let Some(oy) = flow_edges[oi].ce.bus_axis_coord {
                                    target = target.min(oy - bus_spacing);
                                }
                            }
                        }
                        round4(target)
                    } else {
                        let mut local_max_y = f64::NEG_INFINITY;
                        for &v in &rank_max_y_bus[min_r..=max_r.min(max_rank)] {
                            local_max_y = local_max_y.max(v);
                        }
                        for (zi, z) in zone_frames.iter().enumerate() {
                            if zone_ranks[zi].iter().any(|&r| r >= min_r && r <= max_r) {
                                local_max_y = local_max_y.max(z.rect.y + z.rect.h);
                            }
                        }
                        let mut target = local_max_y + bus_base_pad;
                        for &oi in &assigned_by_side[side_idx(side)] {
                            if oi != fi
                                && flow_edges[oi].ce.bus_track.unwrap_or(0) < cur_bus_track
                                && bus_spans_overlap(&flow_edges[fi].ce, &flow_edges[oi].ce)
                            {
                                if let Some(oy) = flow_edges[oi].ce.bus_axis_coord {
                                    target = target.max(oy + bus_spacing);
                                }
                            }
                        }
                        round4(target)
                    };
                    flow_edges[fi].ce.bus_axis_coord = Some(y_bus);
                    let mut out = vec![p_from];
                    if direct_from {
                        out.push(Point {
                            x: p_from.x,
                            y: y_bus,
                        });
                    } else {
                        out.push(Point {
                            x: gx_out,
                            y: p_from.y,
                        });
                        out.push(Point {
                            x: gx_out,
                            y: y_bus,
                        });
                    }
                    if direct_to {
                        out.push(Point {
                            x: p_to.x,
                            y: y_bus,
                        });
                    } else {
                        out.push(Point {
                            x: gx_in,
                            y: y_bus,
                        });
                        out.push(Point {
                            x: gx_in,
                            y: p_to.y,
                        });
                    }
                    out.push(p_to);
                    out
                } else {
                    let gy_out = lane_y(g_out, l_out);
                    let gy_in = lane_y(g_in, l_in);
                    let side = flow_edges[fi].ce.bus_side.unwrap_or(Side::Right);
                    let x_bus = if side == Side::Left {
                        let mut local_min_x = f64::INFINITY;
                        for &v in &rank_min_x_bus[min_r..=max_r.min(max_rank)] {
                            local_min_x = local_min_x.min(v);
                        }
                        for (zi, z) in zone_frames.iter().enumerate() {
                            if zone_ranks[zi].iter().any(|&r| r >= min_r && r <= max_r) {
                                local_min_x = local_min_x.min(z.rect.x);
                            }
                        }
                        let mut target = local_min_x - bus_base_pad;
                        for &oi in &assigned_by_side[side_idx(side)] {
                            if oi != fi
                                && flow_edges[oi].ce.bus_track.unwrap_or(0) < cur_bus_track
                                && bus_spans_overlap(&flow_edges[fi].ce, &flow_edges[oi].ce)
                            {
                                if let Some(ox) = flow_edges[oi].ce.bus_axis_coord {
                                    target = target.min(ox - bus_spacing);
                                }
                            }
                        }
                        round4(target)
                    } else {
                        let mut local_max_x = f64::NEG_INFINITY;
                        for &v in &rank_max_x_bus[min_r..=max_r.min(max_rank)] {
                            local_max_x = local_max_x.max(v);
                        }
                        for (zi, z) in zone_frames.iter().enumerate() {
                            if zone_ranks[zi].iter().any(|&r| r >= min_r && r <= max_r) {
                                local_max_x = local_max_x.max(z.rect.x + z.rect.w);
                            }
                        }
                        let mut target = local_max_x + bus_base_pad;
                        for &oi in &assigned_by_side[side_idx(side)] {
                            if oi != fi
                                && flow_edges[oi].ce.bus_track.unwrap_or(0) < cur_bus_track
                                && bus_spans_overlap(&flow_edges[fi].ce, &flow_edges[oi].ce)
                            {
                                if let Some(ox) = flow_edges[oi].ce.bus_axis_coord {
                                    target = target.max(ox + bus_spacing);
                                }
                            }
                        }
                        round4(target)
                    };
                    flow_edges[fi].ce.bus_axis_coord = Some(x_bus);
                    let mut out = vec![p_from];
                    if direct_from {
                        out.push(Point {
                            x: x_bus,
                            y: p_from.y,
                        });
                    } else {
                        out.push(Point {
                            x: p_from.x,
                            y: gy_out,
                        });
                        out.push(Point {
                            x: x_bus,
                            y: gy_out,
                        });
                    }
                    if direct_to {
                        out.push(Point {
                            x: x_bus,
                            y: p_to.y,
                        });
                    } else {
                        out.push(Point {
                            x: x_bus,
                            y: gy_in,
                        });
                        out.push(Point {
                            x: p_to.x,
                            y: gy_in,
                        });
                    }
                    out.push(p_to);
                    out
                }
            }
        };

        let segs = segments_of(&pts);
        let ce = flow_edges[fi].ce.clone();
        routes.push(EdgeRoute {
            ce,
            pts,
            path_d: String::new(),
            segments: segs,
            label_box: None,
        });
    }

    routes.sort_by_key(|r| r.ce.idx);
    polish_deconflict_and_simplify_routes(&mut routes, &nodes);

    for r in &mut routes {
        let path_len: f64 = r
            .segments
            .iter()
            .map(|seg| (seg.x2 - seg.x1).hypot(seg.y2 - seg.y1))
            .sum();
        r.ce.is_long_edge = r.ce.kind == EdgeKind::Bus && path_len >= 480.0;
        if r.ce.is_long_edge && r.ce.short_label.is_some() && r.ce.badge_list.is_empty() {
            r.ce.pill_w = ceil4(r.ce.pill_w + 12.0);
        }
    }

    finalize_section(EmitParams {
        section,
        section_index,
        slug_prefix,
        theme: options.theme,
        profile: options.profile,
        dir,
        bus_axis: if dir == Direction::LR {
            BusAxis::Y
        } else {
            BusAxis::X
        },
        density,
        edge_style,
        motion: options.motion,
        all_nodes: nodes,
        zone_frames,
        max_zone_depth,
        routes,
        start_pc,
        margin_x,
        margin_top,
    })
}
