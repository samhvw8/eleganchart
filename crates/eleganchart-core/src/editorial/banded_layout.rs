use std::collections::{BTreeMap, BTreeSet};

use crate::profiles::{EdgeStyle, LayoutDensity, LayoutMode, ThemeMode, ThemeProfile};

use super::emit_svg::{finalize_and_emit_section_svg, BuiltSvg, BusAxis, EmitParams};
use super::geometry::{
    assign_ranks, ceil4, compute_zone_order, format_edge_parts, merge_parallel_edges, node_size,
    order_ranks, round4, seg_intersects_rect, segments_of, text_width, zone_parts_of,
};
use super::types::{
    ClassEdge, Direction, EdgeKind, EdgeRoute, EditorialNode, EditorialSection, EditorialTone,
    LayoutNode, LongDir, Point, Rect, Seg, Side, ZoneFrame,
};

#[derive(Clone, Copy)]
pub struct SectionLayoutOptions<'a> {
    pub theme: ThemeMode,
    pub profile: Option<&'a ThemeProfile>,
    pub density: LayoutDensity,
    pub layout: LayoutMode,
    pub edge_style: EdgeStyle,
}

#[derive(Clone)]
struct StageGrid {
    internal_dir: Direction,
    slices: Vec<Vec<usize>>,
}

struct StageDims {
    internal_dir: Direction,
    slice_sizes: Vec<f64>,
    slice_cross_sizes: Vec<f64>,
    gutters: Vec<f64>,
    content_w: f64,
    content_h: f64,
    skip_pad: f64,
    left_skip_pad: f64,
    right_skip_pad: f64,
}

#[derive(Clone)]
enum PortReqKind {
    Edge {
        ce_idx: usize,
        role: &'static str,
    },
    Start {
        node_id: String,
    },
}

#[derive(Clone)]
struct PortReq {
    kind: PortReqKind,
    side: Side,
    peer_pos: f64,
}

#[derive(Clone, Copy)]
struct SpanSlot {
    pos: f64,
    a: f64,
    b: f64,
}

fn is_healthy_phase(n: &EditorialNode) -> bool {
    n.phase_color.is_some()
        && matches!(
            n.tone,
            None | Some(EditorialTone::Default) | Some(EditorialTone::Muted)
        )
}

fn side_key(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
        Side::Top => "top",
        Side::Bottom => "bottom",
    }
}

fn set_side_count(rec: &mut [usize; 4], side: Side) {
    let idx = match side {
        Side::Left => 0,
        Side::Right => 1,
        Side::Top => 2,
        Side::Bottom => 3,
    };
    rec[idx] += 1;
}

fn node_rect(n: &LayoutNode) -> Rect {
    Rect {
        x: n.x,
        y: n.y,
        w: n.w,
        h: n.h,
    }
}

fn spans_overlap(a1: f64, b1: f64, a2: f64, b2: f64) -> bool {
    a1.min(b1).max(a2.min(b2)) <= a1.max(b1).min(a2.max(b2)) + 6.0
}

fn overlaps_slot(slots: &[SpanSlot], cand: f64, sa: f64, sb: f64, min_sep: f64) -> bool {
    slots
        .iter()
        .any(|s| (s.pos - cand).abs() < min_sep && spans_overlap(s.a, s.b, sa, sb))
}

fn build_offset_cands(val: f64, step: f64, count: usize) -> Vec<f64> {
    let mut res = Vec::with_capacity(count + 1);
    res.push(round4(val));
    for k in 1..=count {
        let dir = if k % 2 == 1 { 1.0 } else { -1.0 };
        let mult = ((k + 1) / 2) as f64;
        res.push(round4(val + dir * mult * step));
    }
    res
}

fn fwd_dir_y(y: f64, target_y: f64, blocked: bool, stub_idx: usize) -> f64 {
    if !blocked {
        return y;
    }
    let step = 10.0 + (stub_idx as f64) * 10.0;
    round4(y + if target_y < y { -step } else { step })
}

pub fn build_banded_section_svg(
    section: &EditorialSection,
    section_index: usize,
    slug_prefix: &str,
    options: SectionLayoutOptions<'_>,
) -> BuiltSvg {
    let is_bands = options.layout != LayoutMode::Columns;
    let density = options.density;
    let edge_style = options.edge_style;
    let merged_edges = merge_parallel_edges(&section.edges);
    let margin_x = match density {
        LayoutDensity::Compact => 20.0,
        LayoutDensity::Spacious => 40.0,
        LayoutDensity::Balanced => 32.0,
    };
    let margin_top = match density {
        LayoutDensity::Compact => 18.0,
        LayoutDensity::Spacious => 36.0,
        LayoutDensity::Balanced => 28.0,
    };

    if section.nodes.is_empty() {
        return BuiltSvg {
            svg: format!(
                "<svg id=\"{slug_prefix}-{section_index}-svg\" viewBox=\"0 0 600 160\" width=\"600\" height=\"160\" xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\"/></svg>"
            ),
            width: 600.0,
            height: 160.0,
        };
    }

    let (zone_order, _) = compute_zone_order(&section.nodes);
    let ranks = assign_ranks(&section.nodes, &merged_edges, Direction::LR);
    let max_rank = ranks.values().copied().max().unwrap_or(0);

    let mut nodes: Vec<LayoutNode> = Vec::with_capacity(section.nodes.len());
    let mut node_idx_by_id: BTreeMap<String, usize> = BTreeMap::new();
    let init_dir = if is_bands { Direction::LR } else { Direction::TD };

    for n in &section.nodes {
        let parts = zone_parts_of(n.zone.as_deref());
        let healthy = is_healthy_phase(n);
        let sized = node_size(n, init_dir, 2, 2, healthy, density);
        let mut raw_clone = n.clone();
        raw_clone.zone = if parts.is_empty() {
            None
        } else {
            Some(parts.join(" / "))
        };
        let idx = nodes.len();
        node_idx_by_id.insert(n.id.clone(), idx);
        nodes.push(LayoutNode {
            raw: raw_clone,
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

    let mut by_rank_nodes: Vec<Vec<LayoutNode>> = vec![Vec::new(); max_rank + 1];
    for n in &nodes {
        by_rank_nodes[n.rank].push(n.clone());
    }
    order_ranks(&mut by_rank_nodes, &merged_edges, &zone_order);

    let mut by_rank: Vec<Vec<usize>> = Vec::with_capacity(by_rank_nodes.len());
    for rank_list in &by_rank_nodes {
        let mut idxs = Vec::with_capacity(rank_list.len());
        for ln in rank_list {
            if let Some(&idx) = node_idx_by_id.get(&ln.raw.id) {
                nodes[idx].order = ln.order;
                nodes[idx].rank = ln.rank;
                idxs.push(idx);
            }
        }
        by_rank.push(idxs);
    }

    // Partition non-empty rank groups into balanced contiguous stage buckets
    let rank_groups: Vec<Vec<usize>> = by_rank.into_iter().filter(|g| !g.is_empty()).collect();
    let total_n = nodes.len();
    let target_stages = if rank_groups.len() <= 1 {
        1
    } else if !is_bands && rank_groups.len() <= 4 && total_n <= 8 {
        rank_groups.len()
    } else {
        let denom = if is_bands { 4.5 } else { 5.0 };
        5.min(rank_groups.len())
            .min((((total_n as f64) / denom).ceil() as usize).max(2))
    };

    let mut stages: Vec<Vec<usize>> = Vec::new();
    if rank_groups.len() <= target_stages {
        for g in &rank_groups {
            stages.push(g.clone());
        }
    } else {
        let mut cur: Vec<usize> = Vec::new();
        let mut remaining_nodes = total_n;
        for (ri, g) in rank_groups.iter().enumerate() {
            let remaining_ranks = rank_groups.len() - ri;
            let remaining_stages_needed = target_stages - stages.len();
            let ideal = (remaining_nodes as f64) / (remaining_stages_needed.max(1) as f64);
            let max_chunk = 6usize.max((ideal * 1.35).ceil() as usize);
            if !cur.is_empty()
                && remaining_ranks >= remaining_stages_needed
                && ((cur.len() as f64) >= ideal
                    || (cur.len() + g.len() > max_chunk && remaining_stages_needed > 1))
            {
                stages.push(cur);
                cur = Vec::new();
            }
            cur.extend_from_slice(g);
            remaining_nodes -= g.len();
        }
        if !cur.is_empty() {
            stages.push(cur);
        }
    }

    let mut stage_of: Vec<usize> = vec![0; nodes.len()];
    for (si, st) in stages.iter().enumerate() {
        for &ni in st {
            stage_of[ni] = si;
        }
    }

    // Derive stage header titles from dominant leaf zone or sublabel
    let mut used_base_titles: BTreeMap<String, usize> = BTreeMap::new();
    let stage_titles: Vec<String> = stages
        .iter()
        .enumerate()
        .map(|(si, st)| {
            let mut counts: Vec<(String, usize)> = Vec::new();
            for &ni in st {
                let n = &nodes[ni].raw;
                let z_parts = zone_parts_of(n.zone.as_deref());
                let raw_tag = if !z_parts.is_empty() {
                    z_parts.last().cloned()
                } else {
                    n.sublabel.as_deref().filter(|s| !s.is_empty()).map(str::to_string)
                };
                if let Some(tag) = raw_tag {
                    if let Some((_, c)) = counts.iter_mut().find(|(k, _)| k == &tag) {
                        *c += 1;
                    } else {
                        counts.push((tag, 1));
                    }
                }
            }
            let mut best = String::new();
            let mut best_c = 0usize;
            for (k, c) in counts {
                if c > best_c {
                    best = k;
                    best_c = c;
                }
            }
            if best.is_empty() {
                format!("STAGE {}", si + 1)
            } else {
                let seen = used_base_titles.get(&best).copied().unwrap_or(0) + 1;
                used_base_titles.insert(best.clone(), seen);
                let suffix = if seen > 1 {
                    format!(" ({seen})")
                } else {
                    String::new()
                };
                format!("STAGE {} · {best}{suffix}", si + 1)
            }
        })
        .collect();

    // Build dynamic 2D internal rank grid for every stage (mixes LR & TD based on content)
    let stage_grids: Vec<StageGrid> = stages
        .iter()
        .map(|st| {
            let mut rank_buckets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for &ni in st {
                rank_buckets.entry(nodes[ni].rank).or_default().push(ni);
            }
            let sub_ranks: Vec<Vec<usize>> = rank_buckets.into_values().collect();
            let num_sub_ranks = sub_ranks.len();
            let max_sub_rank_size = sub_ranks.iter().map(Vec::len).max().unwrap_or(0);

            if is_bands {
                if num_sub_ranks == 1 {
                    let one_row = &sub_ranks[0];
                    let est_sum_w: f64 = one_row.iter().map(|&ni| nodes[ni].w).sum::<f64>()
                        + (one_row.len().saturating_sub(1) as f64) * 44.0;
                    let max_row_w = if density == LayoutDensity::Compact {
                        1140.0
                    } else {
                        1340.0
                    };
                    let by_w = ((est_sum_w / max_row_w).ceil() as usize).max(1);
                    let by_c = if one_row.len() <= 5 && est_sum_w <= max_row_w {
                        1
                    } else {
                        (one_row.len() + 3) / 4
                    };
                    let num_rows = by_w.max(by_c);
                    let per_row = ((one_row.len() as f64) / (num_rows as f64)).ceil() as usize;
                    let rows = one_row.chunks(per_row.max(1)).map(|c| c.to_vec()).collect();
                    return StageGrid {
                        internal_dir: Direction::TD,
                        slices: rows,
                    };
                }
                if num_sub_ranks == 2 && max_sub_rank_size >= 3 {
                    let mut rows: Vec<Vec<usize>> = Vec::new();
                    let max_row_w = if density == LayoutDensity::Compact {
                        1140.0
                    } else {
                        1340.0
                    };
                    for sr in &sub_ranks {
                        let est_w: f64 = sr.iter().map(|&ni| nodes[ni].w).sum::<f64>()
                            + (sr.len().saturating_sub(1) as f64) * 44.0;
                        let by_w = ((est_w / max_row_w).ceil() as usize).max(1);
                        let per_row = ((sr.len() as f64) / (by_w as f64)).ceil() as usize;
                        for chunk in sr.chunks(per_row.max(1)) {
                            rows.push(chunk.to_vec());
                        }
                    }
                    return StageGrid {
                        internal_dir: Direction::TD,
                        slices: rows,
                    };
                }
                let mut cols: Vec<Vec<usize>> = Vec::new();
                for sr in &sub_ranks {
                    let max_per_col = if sr.len() <= 4 {
                        sr.len()
                    } else {
                        (sr.len() + 1) / 2
                    };
                    for chunk in sr.chunks(max_per_col.max(1)) {
                        cols.push(chunk.to_vec());
                    }
                }
                return StageGrid {
                    internal_dir: Direction::LR,
                    slices: cols,
                };
            }

            // Columns mode
            if num_sub_ranks == 1 {
                let one_col = &sub_ranks[0];
                let max_per_col = if one_col.len() <= 5 {
                    one_col.len()
                } else {
                    (one_col.len() + 1) / 2
                };
                let cols = one_col
                    .chunks(max_per_col.max(1))
                    .map(|c| c.to_vec())
                    .collect();
                return StageGrid {
                    internal_dir: Direction::LR,
                    slices: cols,
                };
            }
            let mut rows: Vec<Vec<usize>> = Vec::new();
            for sr in &sub_ranks {
                let per_row = if sr.len() <= 4 { 2 } else { 1 };
                for chunk in sr.chunks(per_row) {
                    rows.push(chunk.to_vec());
                }
            }
            StageGrid {
                internal_dir: Direction::TD,
                slices: rows,
            }
        })
        .collect();

    let mut sub_slice_of: Vec<usize> = vec![0; nodes.len()];
    let mut pos_in_slice_of: Vec<usize> = vec![0; nodes.len()];
    for grid in &stage_grids {
        for (sl_idx, slice) in grid.slices.iter().enumerate() {
            for (p_idx, &ni) in slice.iter().enumerate() {
                sub_slice_of[ni] = sl_idx;
                pos_in_slice_of[ni] = p_idx;
            }
        }
    }

    // Count ports per node side using actual 2D internal + inter-stage roles
    let mut side_counts: Vec<[usize; 4]> = vec![[0; 4]; nodes.len()];
    for (ni, n) in nodes.iter().enumerate() {
        if n.raw.start == Some(true) {
            set_side_count(&mut side_counts[ni], Side::Left);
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
        let su = stage_of[ui];
        let sv = stage_of[vi];
        if su == sv {
            let dir = stage_grids[su].internal_dir;
            let sl_u = sub_slice_of[ui];
            let sl_v = sub_slice_of[vi];
            if dir == Direction::LR {
                if sl_u == sl_v {
                    let p_u = pos_in_slice_of[ui];
                    let p_v = pos_in_slice_of[vi];
                    if p_u.abs_diff(p_v) == 1 {
                        set_side_count(
                            &mut side_counts[ui],
                            if p_u < p_v { Side::Bottom } else { Side::Top },
                        );
                        set_side_count(
                            &mut side_counts[vi],
                            if p_u < p_v { Side::Top } else { Side::Bottom },
                        );
                    } else {
                        set_side_count(&mut side_counts[ui], Side::Right);
                        set_side_count(&mut side_counts[vi], Side::Right);
                    }
                } else {
                    set_side_count(
                        &mut side_counts[ui],
                        if sl_u < sl_v { Side::Right } else { Side::Left },
                    );
                    set_side_count(
                        &mut side_counts[vi],
                        if sl_u < sl_v { Side::Left } else { Side::Right },
                    );
                }
            } else if sl_u == sl_v {
                let p_u = pos_in_slice_of[ui];
                let p_v = pos_in_slice_of[vi];
                if p_u.abs_diff(p_v) == 1 {
                    set_side_count(
                        &mut side_counts[ui],
                        if p_u < p_v { Side::Right } else { Side::Left },
                    );
                    set_side_count(
                        &mut side_counts[vi],
                        if p_u < p_v { Side::Left } else { Side::Right },
                    );
                } else {
                    set_side_count(&mut side_counts[ui], Side::Bottom);
                    set_side_count(&mut side_counts[vi], Side::Bottom);
                }
            } else {
                set_side_count(
                    &mut side_counts[ui],
                    if sl_u < sl_v { Side::Bottom } else { Side::Top },
                );
                set_side_count(
                    &mut side_counts[vi],
                    if sl_u < sl_v { Side::Top } else { Side::Bottom },
                );
            }
        } else if is_bands {
            let fwd = sv > su;
            set_side_count(
                &mut side_counts[ui],
                if fwd { Side::Bottom } else { Side::Top },
            );
            set_side_count(
                &mut side_counts[vi],
                if fwd { Side::Top } else { Side::Bottom },
            );
        } else if sv.abs_diff(su) == 1 {
            let fwd = sv > su;
            set_side_count(
                &mut side_counts[ui],
                if fwd { Side::Right } else { Side::Left },
            );
            set_side_count(
                &mut side_counts[vi],
                if fwd { Side::Left } else { Side::Right },
            );
        } else {
            let fwd = sv > su;
            set_side_count(
                &mut side_counts[ui],
                if fwd { Side::Top } else { Side::Bottom },
            );
            set_side_count(
                &mut side_counts[vi],
                if fwd { Side::Top } else { Side::Bottom },
            );
        }
    }

    for (ni, n) in nodes.iter_mut().enumerate() {
        let rec = side_counts[ni];
        let healthy = is_healthy_phase(&n.raw);
        let sized = node_size(
            &n.raw,
            init_dir,
            rec[0].max(rec[1]),
            rec[2].max(rec[3]),
            healthy,
            density,
        );
        n.title_lines = sized.title_lines;
        n.sub_lines = sized.sub_lines;
        n.w = sized.w;
        n.h = sized.h;
    }

    // Classify edges cleanly BEFORE layout so internal & inter-stage gutters expand proportionally
    struct BandEdge {
        ce: ClassEdge,
        u_idx: usize,
        v_idx: usize,
    }
    let mut band_edges: Vec<BandEdge> = Vec::new();
    let mut intra_skip_counts: Vec<usize> = vec![0; stages.len()];
    let mut intra_gutter_edge_counts: Vec<Vec<usize>> = stage_grids
        .iter()
        .map(|g| vec![0; g.slices.len().saturating_sub(1)])
        .collect();
    let mut corridor_edge_counts: Vec<usize> = vec![0; stages.len().saturating_sub(1)];

    let wrap_edge_cols = if density == LayoutDensity::Compact {
        Some(18)
    } else {
        None
    };

    for (idx, edge) in merged_edges.iter().enumerate() {
        let Some(&ui) = node_idx_by_id.get(&edge.from) else {
            continue;
        };
        let Some(&vi) = node_idx_by_id.get(&edge.to) else {
            continue;
        };
        let su = stage_of[ui];
        let sv = stage_of[vi];
        let parts = format_edge_parts(edge.label.as_deref(), edge.badges.as_deref(), wrap_edge_cols);
        let kind = if ui == vi {
            EdgeKind::SelfLoop
        } else if su == sv {
            let sl_u = sub_slice_of[ui];
            let sl_v = sub_slice_of[vi];
            let p_u = pos_in_slice_of[ui];
            let p_v = pos_in_slice_of[vi];
            if sl_u == sl_v && p_u.abs_diff(p_v) == 1 {
                EdgeKind::SameRankAdjacent
            } else if sl_u.abs_diff(sl_v) == 1 {
                intra_gutter_edge_counts[su][sl_u.min(sl_v)] += 1;
                EdgeKind::SameRankAdjacent
            } else {
                intra_skip_counts[su] += 1;
                EdgeKind::SameRankNonAdjacent
            }
        } else if su.abs_diff(sv) == 1 {
            corridor_edge_counts[su.min(sv)] += 1;
            EdgeKind::Adjacent
        } else {
            EdgeKind::Bus
        };

        band_edges.push(BandEdge {
            ce: ClassEdge {
                idx,
                edge: edge.clone(),
                u_id: nodes[ui].raw.id.clone(),
                v_id: nodes[vi].raw.id.clone(),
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
                min_r: su.min(sv),
                max_r: su.max(sv),
                gutter_idx: None,
                same_rank_offset: None,
                pair_order: None,
            },
            u_idx: ui,
            v_idx: vi,
        });
    }

    let mut bus_bi = 0usize;
    let mut bus_indices: Vec<usize> = Vec::new();
    for (bi, be) in band_edges.iter_mut().enumerate() {
        if be.ce.kind == EdgeKind::Bus {
            be.ce.bus_color_idx = Some(bus_bi % 6);
            bus_bi += 1;
            bus_indices.push(bi);
        }
    }

    // Assign clean left/right sides for intra-stage skips in columns so 2D rows don't wrap across siblings
    let mut same_rank_skip_side: BTreeMap<usize, Side> = BTreeMap::new();
    let mut intra_skip_left_counts: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_right_counts: Vec<usize> = vec![0; stages.len()];
    for be in &band_edges {
        if be.ce.kind != EdgeKind::SameRankNonAdjacent {
            continue;
        }
        let su = stage_of[be.u_idx];
        if is_bands {
            same_rank_skip_side.insert(be.ce.idx, Side::Bottom);
        } else if stage_grids[su].internal_dir == Direction::TD
            && pos_in_slice_of[be.u_idx] == 0
            && pos_in_slice_of[be.v_idx] == 0
            && stage_grids[su].slices.iter().any(|sl| sl.len() > 1)
        {
            same_rank_skip_side.insert(be.ce.idx, Side::Left);
            intra_skip_left_counts[su] += 1;
        } else {
            same_rank_skip_side.insert(be.ce.idx, Side::Right);
            intra_skip_right_counts[su] += 1;
        }
    }

    // Count unified physical bus stub strips per inter-stage corridor (bands) & columns
    let num_corridors = stages.len().saturating_sub(1);
    let mut start_bus_stubs: Vec<usize> = vec![0; num_corridors];
    let mut end_bus_stubs: Vec<usize> = vec![0; num_corridors];
    if is_bands {
        for &bi in &bus_indices {
            let su = stage_of[band_edges[bi].u_idx];
            let sv = stage_of[band_edges[bi].v_idx];
            if sv > su {
                if su < num_corridors {
                    start_bus_stubs[su] += 1;
                }
                if sv > 0 && sv - 1 < num_corridors {
                    end_bus_stubs[sv - 1] += 1;
                }
            } else {
                if su > 0 && su - 1 < num_corridors {
                    end_bus_stubs[su - 1] += 1;
                }
                if sv < num_corridors {
                    start_bus_stubs[sv] += 1;
                }
            }
        }
    } else {
        for &bi in &bus_indices {
            let su = stage_of[band_edges[bi].u_idx];
            let sv = stage_of[band_edges[bi].v_idx];
            if su < num_corridors && stages[su].len() > 2 {
                start_bus_stubs[su] += 1;
            }
            if sv > 0 && sv - 1 < num_corridors && stages[sv].len() > 2 {
                end_bus_stubs[sv - 1] += 1;
            }
        }
    }

    let sib_gap_h = if is_bands {
        match density {
            LayoutDensity::Compact => 34.0,
            LayoutDensity::Spacious => 56.0,
            LayoutDensity::Balanced => 44.0,
        }
    } else {
        match density {
            LayoutDensity::Compact => 48.0,
            LayoutDensity::Spacious => 68.0,
            LayoutDensity::Balanced => 56.0,
        }
    };
    let sib_gap_v = match density {
        LayoutDensity::Compact => 48.0,
        LayoutDensity::Spacious => 68.0,
        LayoutDensity::Balanced => 58.0,
    };
    let inner_pad_x = match density {
        LayoutDensity::Compact => 22.0,
        LayoutDensity::Spacious => 32.0,
        LayoutDensity::Balanced => 26.0,
    };
    let inner_pad_top = 38.0;
    let inner_pad_bottom = match density {
        LayoutDensity::Compact => 20.0,
        LayoutDensity::Spacious => 28.0,
        LayoutDensity::Balanced => 24.0,
    };
    let intra_track_step = 24.0;
    let start_pad_inside = 34.0;

    let track_step = if density == LayoutDensity::Compact {
        26.0
    } else {
        30.0
    };
    let base_corridor: f64 = match density {
        LayoutDensity::Compact => 48.0,
        LayoutDensity::Spacious => 72.0,
        LayoutDensity::Balanced => 58.0,
    };
    let corridor_sizes: Vec<f64> = corridor_edge_counts
        .iter()
        .enumerate()
        .map(|(ci, &cnt)| {
            let stub_space = ((start_bus_stubs[ci] + end_bus_stubs[ci]) as f64) * 16.0;
            base_corridor.max((cnt as f64) * track_step + 28.0 + stub_space)
        })
        .collect();

    // Measure each 2D stage grid symmetrically around centerline
    let stage_dims: Vec<StageDims> = stage_grids
        .iter()
        .enumerate()
        .map(|(si, grid)| {
            let gutter_base: f64 = match density {
                LayoutDensity::Compact => 46.0,
                LayoutDensity::Spacious => 66.0,
                LayoutDensity::Balanced => 56.0,
            };
            let gutters: Vec<f64> = intra_gutter_edge_counts[si]
                .iter()
                .map(|&c| gutter_base.max((c as f64) * 22.0 + 24.0))
                .collect();
            let has_start = stages[si].iter().any(|&ni| nodes[ni].raw.start == Some(true));
            let left_skip_pad = if !is_bands && intra_skip_left_counts[si] > 0 {
                (intra_skip_left_counts[si] as f64) * intra_track_step + 14.0
            } else {
                0.0
            };
            let right_skip_pad = if !is_bands && intra_skip_right_counts[si] > 0 {
                (intra_skip_right_counts[si] as f64) * intra_track_step + 14.0
            } else {
                0.0
            };
            let skip_pad = if is_bands {
                if intra_skip_counts[si] > 0 {
                    (intra_skip_counts[si] as f64) * intra_track_step + 14.0
                } else {
                    0.0
                }
            } else {
                left_skip_pad + right_skip_pad
            };
            let title_w = ceil4(
                text_width(&stage_titles[si].to_uppercase(), 9.0, true, 0.12) + 64.0,
            );

            if grid.internal_dir == Direction::TD {
                let row_widths: Vec<f64> = grid
                    .slices
                    .iter()
                    .map(|r| {
                        r.iter().map(|&ni| nodes[ni].w).sum::<f64>()
                            + (r.len().saturating_sub(1) as f64) * sib_gap_h
                    })
                    .collect();
                let row_heights: Vec<f64> = grid
                    .slices
                    .iter()
                    .map(|r| {
                        r.iter()
                            .map(|&ni| nodes[ni].h)
                            .fold(0.0_f64, f64::max)
                    })
                    .collect();
                let max_row_w = row_widths.iter().copied().fold(200.0_f64, f64::max);
                let content_w = max_row_w
                    + (if has_start { start_pad_inside * 2.0 } else { 0.0 })
                    + (if is_bands { 0.0 } else { skip_pad });
                let content_h = row_heights.iter().sum::<f64>()
                    + gutters.iter().sum::<f64>()
                    + (if is_bands { skip_pad } else { 0.0 });
                StageDims {
                    internal_dir: grid.internal_dir,
                    slice_sizes: row_widths,
                    slice_cross_sizes: row_heights,
                    gutters,
                    content_w: content_w.max(title_w - inner_pad_x * 2.0),
                    content_h,
                    skip_pad,
                    left_skip_pad,
                    right_skip_pad,
                }
            } else {
                let col_widths: Vec<f64> = grid
                    .slices
                    .iter()
                    .map(|c| {
                        c.iter()
                            .map(|&ni| nodes[ni].w)
                            .fold(0.0_f64, f64::max)
                    })
                    .collect();
                let col_heights: Vec<f64> = grid
                    .slices
                    .iter()
                    .map(|c| {
                        c.iter().map(|&ni| nodes[ni].h).sum::<f64>()
                            + (c.len().saturating_sub(1) as f64) * sib_gap_v
                    })
                    .collect();
                let raw_w = col_widths.iter().sum::<f64>() + gutters.iter().sum::<f64>();
                let content_w = raw_w
                    + (if has_start { start_pad_inside * 2.0 } else { 0.0 })
                    + (if is_bands { 0.0 } else { skip_pad });
                let content_h = col_heights.iter().copied().fold(120.0_f64, f64::max)
                    + (if is_bands { skip_pad } else { 0.0 });
                StageDims {
                    internal_dir: grid.internal_dir,
                    slice_sizes: col_heights,
                    slice_cross_sizes: col_widths,
                    gutters,
                    content_w: content_w.max(title_w - inner_pad_x * 2.0),
                    content_h,
                    skip_pad,
                    left_skip_pad,
                    right_skip_pad,
                }
            }
        })
        .collect();

    let mut stage_rects: Vec<Rect> = Vec::with_capacity(stages.len());
    if is_bands {
        let uniform_w = stage_dims
            .iter()
            .map(|d| d.content_w + inner_pad_x * 2.0)
            .fold(480.0_f64, f64::max);
        let mut cur_y = 0.0;
        for si in 0..stages.len() {
            let d = &stage_dims[si];
            let h = inner_pad_top + d.content_h + inner_pad_bottom;
            let rect = Rect {
                x: 0.0,
                y: cur_y,
                w: uniform_w,
                h,
            };
            stage_rects.push(rect);
            let grid = &stage_grids[si];

            if d.internal_dir == Direction::TD {
                let mut ry = rect.y + inner_pad_top;
                for (r_idx, row) in grid.slices.iter().enumerate() {
                    let rw = d.slice_sizes[r_idx];
                    let rh = d.slice_cross_sizes[r_idx];
                    let mut rx = rect.x + round4((rect.w - rw) / 2.0);
                    for &ni in row {
                        let n = &mut nodes[ni];
                        n.x = rx;
                        n.y = ry + round4((rh - n.h) / 2.0);
                        n.cx = n.x + round4(n.w / 2.0);
                        n.cy = n.y + round4(n.h / 2.0);
                        rx += n.w + sib_gap_h;
                    }
                    let g = if r_idx + 1 < grid.slices.len() {
                        d.gutters[r_idx]
                    } else {
                        0.0
                    };
                    ry += rh + g;
                }
            } else {
                let raw_w = d.slice_cross_sizes.iter().sum::<f64>() + d.gutters.iter().sum::<f64>();
                let raw_h = d.content_h - d.skip_pad;
                let mut cx = rect.x + round4((rect.w - raw_w) / 2.0);
                let base_y =
                    rect.y + inner_pad_top + round4((d.content_h - d.skip_pad - raw_h) / 2.0);
                for (c_idx, col) in grid.slices.iter().enumerate() {
                    let cw = d.slice_cross_sizes[c_idx];
                    let ch = d.slice_sizes[c_idx];
                    let mut cy = base_y + round4((raw_h - ch) / 2.0);
                    for &ni in col {
                        let n = &mut nodes[ni];
                        n.x = cx + round4((cw - n.w) / 2.0);
                        n.y = cy;
                        n.cx = n.x + round4(n.w / 2.0);
                        n.cy = n.y + round4(n.h / 2.0);
                        cy += n.h + sib_gap_v;
                    }
                    let g = if c_idx + 1 < grid.slices.len() {
                        d.gutters[c_idx]
                    } else {
                        0.0
                    };
                    cx += cw + g;
                }
            }
            let corr = if si + 1 < stages.len() {
                corridor_sizes[si]
            } else {
                0.0
            };
            cur_y += h + corr;
        }
    } else {
        let uniform_h = stage_dims
            .iter()
            .map(|d| inner_pad_top + d.content_h + inner_pad_bottom)
            .fold(240.0_f64, f64::max);
        let mut cur_x = 0.0;
        for si in 0..stages.len() {
            let d = &stage_dims[si];
            let w = d.content_w + inner_pad_x * 2.0;
            let rect = Rect {
                x: cur_x,
                y: 0.0,
                w,
                h: uniform_h,
            };
            stage_rects.push(rect);
            let grid = &stage_grids[si];
            let inner_avail_h = uniform_h - inner_pad_top - inner_pad_bottom;

            if d.internal_dir == Direction::TD {
                let mut ry =
                    rect.y + inner_pad_top + round4((inner_avail_h - d.content_h) / 2.0).max(0.0);
                for (r_idx, row) in grid.slices.iter().enumerate() {
                    let rw = d.slice_sizes[r_idx];
                    let rh = d.slice_cross_sizes[r_idx];
                    let mut rx = rect.x
                        + d.left_skip_pad
                        + round4((rect.w - d.left_skip_pad - d.right_skip_pad - rw) / 2.0);
                    for &ni in row {
                        let n = &mut nodes[ni];
                        n.x = rx;
                        n.y = ry + round4((rh - n.h) / 2.0);
                        n.cx = n.x + round4(n.w / 2.0);
                        n.cy = n.y + round4(n.h / 2.0);
                        rx += n.w + sib_gap_h;
                    }
                    let g = if r_idx + 1 < grid.slices.len() {
                        d.gutters[r_idx]
                    } else {
                        0.0
                    };
                    ry += rh + g;
                }
            } else {
                let raw_w = d.slice_cross_sizes.iter().sum::<f64>() + d.gutters.iter().sum::<f64>();
                let mut cx = rect.x
                    + d.left_skip_pad
                    + round4((rect.w - d.left_skip_pad - d.right_skip_pad - raw_w) / 2.0);
                for (c_idx, col) in grid.slices.iter().enumerate() {
                    let cw = d.slice_cross_sizes[c_idx];
                    let ch = d.slice_sizes[c_idx];
                    let mut cy =
                        rect.y + inner_pad_top + round4((inner_avail_h - ch) / 2.0).max(0.0);
                    for &ni in col {
                        let n = &mut nodes[ni];
                        n.x = cx + round4((cw - n.w) / 2.0);
                        n.y = cy;
                        n.cx = n.x + round4(n.w / 2.0);
                        n.cy = n.y + round4(n.h / 2.0);
                        cy += n.h + sib_gap_v;
                    }
                    let g = if c_idx + 1 < grid.slices.len() {
                        d.gutters[c_idx]
                    } else {
                        0.0
                    };
                    cx += cw + g;
                }
            }
            let corr = if si + 1 < stages.len() {
                corridor_sizes[si] + 12.0
            } else {
                0.0
            };
            cur_x += w + corr;
        }
    }

    let zone_frames: Vec<ZoneFrame> = stage_rects
        .iter()
        .enumerate()
        .map(|(si, &rect)| ZoneFrame {
            title: stage_titles[si].clone(),
            full_path: stage_titles[si].clone(),
            depth: 0,
            rect,
        })
        .collect();

    // Allocate & spread ports along node boundaries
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
        if n.raw.start == Some(true) {
            add_port_req(
                ni,
                PortReq {
                    kind: PortReqKind::Start {
                        node_id: n.raw.id.clone(),
                    },
                    side: Side::Left,
                    peer_pos: n.cy,
                },
            );
        }
    }

    let mut edge_ports: BTreeMap<usize, (Side, Side)> = BTreeMap::new();
    for be in &band_edges {
        if be.ce.kind == EdgeKind::SelfLoop {
            continue;
        }
        let ui = be.u_idx;
        let vi = be.v_idx;
        let su = stage_of[ui];
        let sv = stage_of[vi];
        let (from_side, to_side) = match be.ce.kind {
            EdgeKind::SameRankAdjacent => {
                let dir = stage_grids[su].internal_dir;
                let sl_u = sub_slice_of[ui];
                let sl_v = sub_slice_of[vi];
                let p_u = pos_in_slice_of[ui];
                let p_v = pos_in_slice_of[vi];
                if sl_u == sl_v {
                    if dir == Direction::LR {
                        if p_u < p_v {
                            (Side::Bottom, Side::Top)
                        } else {
                            (Side::Top, Side::Bottom)
                        }
                    } else if p_u < p_v {
                        (Side::Right, Side::Left)
                    } else {
                        (Side::Left, Side::Right)
                    }
                } else if dir == Direction::LR {
                    if sl_u < sl_v {
                        (Side::Right, Side::Left)
                    } else {
                        (Side::Left, Side::Right)
                    }
                } else if sl_u < sl_v {
                    (Side::Bottom, Side::Top)
                } else {
                    (Side::Top, Side::Bottom)
                }
            }
            EdgeKind::SameRankNonAdjacent => {
                let s = same_rank_skip_side
                    .get(&be.ce.idx)
                    .copied()
                    .unwrap_or(if is_bands { Side::Bottom } else { Side::Right });
                (s, s)
            }
            EdgeKind::Adjacent => {
                let fwd = sv > su;
                if is_bands {
                    if fwd {
                        (Side::Bottom, Side::Top)
                    } else {
                        (Side::Top, Side::Bottom)
                    }
                } else if fwd {
                    (Side::Right, Side::Left)
                } else {
                    (Side::Left, Side::Right)
                }
            }
            EdgeKind::Bus => {
                let fwd = sv > su;
                if is_bands {
                    if fwd {
                        (Side::Bottom, Side::Top)
                    } else {
                        (Side::Top, Side::Bottom)
                    }
                } else if fwd {
                    (Side::Top, Side::Top)
                } else {
                    (Side::Bottom, Side::Bottom)
                }
            }
            EdgeKind::SelfLoop => unreachable!(),
        };

        edge_ports.insert(be.ce.idx, (from_side, to_side));
        let u_peer = if from_side == Side::Left || from_side == Side::Right {
            nodes[vi].cy
        } else {
            nodes[vi].cx
        };
        let v_peer = if to_side == Side::Left || to_side == Side::Right {
            nodes[ui].cy
        } else {
            nodes[ui].cx
        };
        add_port_req(
            ui,
            PortReq {
                kind: PortReqKind::Edge {
                    ce_idx: be.ce.idx,
                    role: "from",
                },
                side: from_side,
                peer_pos: u_peer,
            },
        );
        add_port_req(
            vi,
            PortReq {
                kind: PortReqKind::Edge {
                    ce_idx: be.ce.idx,
                    role: "to",
                },
                side: to_side,
                peer_pos: v_peer,
            },
        );
    }

    let mut port_coord: BTreeMap<String, Point> = BTreeMap::new();
    for ((ni, side), reqs) in &mut port_groups {
        let n = &nodes[*ni];
        reqs.sort_by(|a, b| {
            let cmp = a.peer_pos.total_cmp(&b.peer_pos);
            if cmp != std::cmp::Ordering::Equal {
                return cmp;
            }
            match (&a.kind, &b.kind) {
                (PortReqKind::Edge { ce_idx: ia, .. }, PortReqKind::Edge { ce_idx: ib, .. }) => {
                    ia.cmp(ib)
                }
                _ => std::cmp::Ordering::Equal,
            }
        });
        let is_horiz_side = *side == Side::Top || *side == Side::Bottom;
        let span = if is_horiz_side {
            (n.w - 36.0).max(24.0)
        } else {
            (n.h - 24.0).max(20.0)
        };
        let step = if reqs.len() <= 1 {
            0.0
        } else {
            let cap: f64 = if is_horiz_side { 26.0 } else { 22.0 };
            cap.min(span / ((reqs.len() - 1).max(1) as f64))
        };
        let total = step * (reqs.len().saturating_sub(1) as f64);
        let base = (if is_horiz_side { n.cx } else { n.cy }) - total / 2.0;
        for (ri, req) in reqs.iter().enumerate() {
            let pos = round4(base + (ri as f64) * step);
            let coord = match side {
                Side::Left => Point { x: n.x, y: pos },
                Side::Right => Point {
                    x: n.x + n.w,
                    y: pos,
                },
                Side::Top => Point { x: pos, y: n.y },
                Side::Bottom => Point {
                    x: pos,
                    y: n.y + n.h,
                },
            };
            match &req.kind {
                PortReqKind::Start { node_id } => {
                    port_coord.insert(format!("start:{node_id}"), coord);
                }
                PortReqKind::Edge { ce_idx, role, .. } => {
                    port_coord.insert(format!("{ce_idx}:{role}"), coord);
                }
            }
        }
    }

    let port_clear_on_side = |ni: usize,
                              side: Side,
                              skip_keys: &BTreeSet<String>,
                              coord_pos: f64,
                              port_coord_ref: &BTreeMap<String, Point>|
     -> bool {
        let Some(&gi) = port_group_idx.get(&(ni, side)) else {
            return true;
        };
        let reqs = &port_groups[gi].1;
        let is_horiz_side = side == Side::Top || side == Side::Bottom;
        for r in reqs {
            let k = match &r.kind {
                PortReqKind::Start { node_id } => format!("start:{node_id}"),
                PortReqKind::Edge { ce_idx, role, .. } => format!("{ce_idx}:{role}"),
            };
            if skip_keys.contains(&k) {
                continue;
            }
            if let Some(pt) = port_coord_ref.get(&k) {
                let c = if is_horiz_side { pt.x } else { pt.y };
                if (c - coord_pos).abs() < 14.0 {
                    return false;
                }
            }
        }
        true
    };

    let mut straight_snapped_ids: BTreeSet<usize> = BTreeSet::new();

    // 1. Joint bidirectional opposing-pair alignment snap
    let eligible_indices: Vec<usize> = band_edges
        .iter()
        .enumerate()
        .filter(|(_, be)| {
            matches!(
                be.ce.kind,
                EdgeKind::Adjacent | EdgeKind::SameRankAdjacent
            )
        })
        .map(|(i, _)| i)
        .collect();

    for i in 0..eligible_indices.len() {
        let idx1 = eligible_indices[i];
        let e1_ce_idx = band_edges[idx1].ce.idx;
        if straight_snapped_ids.contains(&e1_ce_idx) {
            continue;
        }
        let u1 = band_edges[idx1].u_idx;
        let v1 = band_edges[idx1].v_idx;
        let found_j = (i + 1..eligible_indices.len()).find(|&j| {
            let idx2 = eligible_indices[j];
            let e2 = &band_edges[idx2];
            !straight_snapped_ids.contains(&e2.ce.idx) && e2.u_idx == v1 && e2.v_idx == u1
        });
        let Some(j) = found_j else {
            continue;
        };
        let idx2 = eligible_indices[j];
        let e2_ce_idx = band_edges[idx2].ce.idx;

        let Some(&(fs1, ts1)) = edge_ports.get(&e1_ce_idx) else {
            continue;
        };
        let Some(&(fs2, ts2)) = edge_ports.get(&e2_ce_idx) else {
            continue;
        };
        let Some(&pf1) = port_coord.get(&format!("{e1_ce_idx}:from")) else {
            continue;
        };
        let Some(&pt1) = port_coord.get(&format!("{e1_ce_idx}:to")) else {
            continue;
        };
        let Some(&pf2) = port_coord.get(&format!("{e2_ce_idx}:from")) else {
            continue;
        };
        let Some(&pt2) = port_coord.get(&format!("{e2_ce_idx}:to")) else {
            continue;
        };

        let vert_both = matches!(
            (fs1, ts1),
            (Side::Bottom, Side::Top) | (Side::Top, Side::Bottom)
        ) && matches!(
            (fs2, ts2),
            (Side::Bottom, Side::Top) | (Side::Top, Side::Bottom)
        );
        let horiz_both = matches!(
            (fs1, ts1),
            (Side::Right, Side::Left) | (Side::Left, Side::Right)
        ) && matches!(
            (fs2, ts2),
            (Side::Right, Side::Left) | (Side::Left, Side::Right)
        );

        let nu = &nodes[u1];
        let nv = &nodes[v1];

        if vert_both {
            let ov_min = (nu.x + 14.0).max(nv.x + 14.0);
            let ov_max = (nu.x + nu.w - 14.0).min(nv.x + nv.w - 14.0);
            if ov_max - ov_min >= 24.0 {
                let mid = (ov_min + ov_max) / 2.0;
                let gap = 28.0_f64.min(20.0_f64.max(round4((ov_max - ov_min) * 0.4)));
                let skip_u: BTreeSet<String> = [
                    format!("{e1_ce_idx}:from"),
                    format!("{e2_ce_idx}:to"),
                ]
                .into_iter()
                .collect();
                let skip_v: BTreeSet<String> = [
                    format!("{e1_ce_idx}:to"),
                    format!("{e2_ce_idx}:from"),
                ]
                .into_iter()
                .collect();
                let e1_left = pf1.x + pt1.x <= pf2.x + pt2.x;
                for shift in [0.0, -12.0, 12.0, -24.0, 24.0] {
                    let c_left = round4(mid + shift - gap / 2.0);
                    let c_right = round4(mid + shift + gap / 2.0);
                    if c_left < ov_min || c_right > ov_max {
                        continue;
                    }
                    let c1 = if e1_left { c_left } else { c_right };
                    let c2 = if e1_left { c_right } else { c_left };
                    let s1 = Seg {
                        x1: c1,
                        y1: pf1.y,
                        x2: c1,
                        y2: pt1.y,
                    };
                    let s2 = Seg {
                        x1: c2,
                        y1: pf2.y,
                        x2: c2,
                        y2: pt2.y,
                    };
                    let clear_nodes = !nodes.iter().enumerate().any(|(k, n)| {
                        k != u1
                            && k != v1
                            && (seg_intersects_rect(s1, node_rect(n), 6.0)
                                || seg_intersects_rect(s2, node_rect(n), 6.0))
                    });
                    if clear_nodes
                        && port_clear_on_side(u1, fs1, &skip_u, c1, &port_coord)
                        && port_clear_on_side(u1, ts2, &skip_u, c2, &port_coord)
                        && port_clear_on_side(v1, ts1, &skip_v, c1, &port_coord)
                        && port_clear_on_side(v1, fs2, &skip_v, c2, &port_coord)
                    {
                        port_coord.get_mut(&format!("{e1_ce_idx}:from")).unwrap().x = c1;
                        port_coord.get_mut(&format!("{e1_ce_idx}:to")).unwrap().x = c1;
                        port_coord.get_mut(&format!("{e2_ce_idx}:from")).unwrap().x = c2;
                        port_coord.get_mut(&format!("{e2_ce_idx}:to")).unwrap().x = c2;
                        straight_snapped_ids.insert(e1_ce_idx);
                        straight_snapped_ids.insert(e2_ce_idx);
                        break;
                    }
                }
            }
        } else if horiz_both {
            let ov_min = (nu.y + 12.0).max(nv.y + 12.0);
            let ov_max = (nu.y + nu.h - 12.0).min(nv.y + nv.h - 12.0);
            if ov_max - ov_min >= 24.0 {
                let mid = (ov_min + ov_max) / 2.0;
                let gap = 26.0_f64.min(18.0_f64.max(round4((ov_max - ov_min) * 0.4)));
                let skip_u: BTreeSet<String> = [
                    format!("{e1_ce_idx}:from"),
                    format!("{e2_ce_idx}:to"),
                ]
                .into_iter()
                .collect();
                let skip_v: BTreeSet<String> = [
                    format!("{e1_ce_idx}:to"),
                    format!("{e2_ce_idx}:from"),
                ]
                .into_iter()
                .collect();
                let e1_top = pf1.y + pt1.y <= pf2.y + pt2.y;
                for shift in [0.0, -10.0, 10.0, -20.0, 20.0] {
                    let c_top = round4(mid + shift - gap / 2.0);
                    let c_bot = round4(mid + shift + gap / 2.0);
                    if c_top < ov_min || c_bot > ov_max {
                        continue;
                    }
                    let c1 = if e1_top { c_top } else { c_bot };
                    let c2 = if e1_top { c_bot } else { c_top };
                    let s1 = Seg {
                        x1: pf1.x,
                        y1: c1,
                        x2: pt1.x,
                        y2: c1,
                    };
                    let s2 = Seg {
                        x1: pf2.x,
                        y1: c2,
                        x2: pt2.x,
                        y2: c2,
                    };
                    let clear_nodes = !nodes.iter().enumerate().any(|(k, n)| {
                        k != u1
                            && k != v1
                            && (seg_intersects_rect(s1, node_rect(n), 6.0)
                                || seg_intersects_rect(s2, node_rect(n), 6.0))
                    });
                    if clear_nodes
                        && port_clear_on_side(u1, fs1, &skip_u, c1, &port_coord)
                        && port_clear_on_side(u1, ts2, &skip_u, c2, &port_coord)
                        && port_clear_on_side(v1, ts1, &skip_v, c1, &port_coord)
                        && port_clear_on_side(v1, fs2, &skip_v, c2, &port_coord)
                    {
                        port_coord.get_mut(&format!("{e1_ce_idx}:from")).unwrap().y = c1;
                        port_coord.get_mut(&format!("{e1_ce_idx}:to")).unwrap().y = c1;
                        port_coord.get_mut(&format!("{e2_ce_idx}:from")).unwrap().y = c2;
                        port_coord.get_mut(&format!("{e2_ce_idx}:to")).unwrap().y = c2;
                        straight_snapped_ids.insert(e1_ce_idx);
                        straight_snapped_ids.insert(e2_ce_idx);
                        break;
                    }
                }
            }
        }
    }

    // 2. Single-edge opposing-port alignment snap across candidates
    let mut snap_candidates: Vec<(usize, f64)> = eligible_indices
        .iter()
        .copied()
        .filter(|&bi| !straight_snapped_ids.contains(&band_edges[bi].ce.idx))
        .map(|bi| {
            let idx = band_edges[bi].ce.idx;
            let delta = match (
                port_coord.get(&format!("{idx}:from")),
                port_coord.get(&format!("{idx}:to")),
            ) {
                (Some(pf), Some(pt)) => (pf.x - pt.x).hypot(pf.y - pt.y),
                _ => 9999.0,
            };
            (bi, delta)
        })
        .collect();
    snap_candidates.sort_by(|a, b| a.1.total_cmp(&b.1));

    for (bi, _) in snap_candidates {
        let ce_idx = band_edges[bi].ce.idx;
        let ui = band_edges[bi].u_idx;
        let vi = band_edges[bi].v_idx;
        let Some(&(from_side, to_side)) = edge_ports.get(&ce_idx) else {
            continue;
        };
        let Some(&p_from) = port_coord.get(&format!("{ce_idx}:from")) else {
            continue;
        };
        let Some(&p_to) = port_coord.get(&format!("{ce_idx}:to")) else {
            continue;
        };
        let vert_opp = matches!(
            (from_side, to_side),
            (Side::Bottom, Side::Top) | (Side::Top, Side::Bottom)
        );
        let horiz_opp = matches!(
            (from_side, to_side),
            (Side::Right, Side::Left) | (Side::Left, Side::Right)
        );
        let skip_from: BTreeSet<String> = [format!("{ce_idx}:from")].into_iter().collect();
        let skip_to: BTreeSet<String> = [format!("{ce_idx}:to")].into_iter().collect();
        let nu = &nodes[ui];
        let nv = &nodes[vi];

        if vert_opp {
            let ov_min = (nu.x + 14.0).max(nv.x + 14.0);
            let ov_max = (nu.x + nu.w - 14.0).min(nv.x + nv.w - 14.0);
            if ov_min <= ov_max && (p_from.x - p_to.x).abs() <= 76.0 {
                let mid = (p_from.x + p_to.x) / 2.0;
                let ov_mid = (ov_min + ov_max) / 2.0;
                let raw_cands = [
                    mid,
                    p_to.x,
                    p_from.x,
                    ov_mid,
                    mid - 8.0,
                    mid + 8.0,
                    mid - 16.0,
                    mid + 16.0,
                ];
                let mut tested: Vec<f64> = Vec::new();
                for rc in raw_cands {
                    let snap_x = round4(ov_max.min(ov_min.max(rc)));
                    if tested.iter().any(|&t| (t - snap_x).abs() < 1e-9) {
                        continue;
                    }
                    tested.push(snap_x);
                    let straight_seg = Seg {
                        x1: snap_x,
                        y1: p_from.y,
                        x2: snap_x,
                        y2: p_to.y,
                    };
                    let clear_nodes = !nodes.iter().enumerate().any(|(k, n)| {
                        k != ui && k != vi && seg_intersects_rect(straight_seg, node_rect(n), 6.0)
                    });
                    if clear_nodes
                        && port_clear_on_side(ui, from_side, &skip_from, snap_x, &port_coord)
                        && port_clear_on_side(vi, to_side, &skip_to, snap_x, &port_coord)
                    {
                        port_coord.get_mut(&format!("{ce_idx}:from")).unwrap().x = snap_x;
                        port_coord.get_mut(&format!("{ce_idx}:to")).unwrap().x = snap_x;
                        straight_snapped_ids.insert(ce_idx);
                        break;
                    }
                }
            }
        } else if horiz_opp {
            let ov_min = (nu.y + 12.0).max(nv.y + 12.0);
            let ov_max = (nu.y + nu.h - 12.0).min(nv.y + nv.h - 12.0);
            if ov_min <= ov_max && (p_from.y - p_to.y).abs() <= 76.0 {
                let mid = (p_from.y + p_to.y) / 2.0;
                let ov_mid = (ov_min + ov_max) / 2.0;
                let raw_cands = [
                    mid,
                    p_to.y,
                    p_from.y,
                    ov_mid,
                    mid - 8.0,
                    mid + 8.0,
                    mid - 16.0,
                    mid + 16.0,
                ];
                let mut tested: Vec<f64> = Vec::new();
                for rc in raw_cands {
                    let snap_y = round4(ov_max.min(ov_min.max(rc)));
                    if tested.iter().any(|&t| (t - snap_y).abs() < 1e-9) {
                        continue;
                    }
                    tested.push(snap_y);
                    let straight_seg = Seg {
                        x1: p_from.x,
                        y1: snap_y,
                        x2: p_to.x,
                        y2: snap_y,
                    };
                    let clear_nodes = !nodes.iter().enumerate().any(|(k, n)| {
                        k != ui && k != vi && seg_intersects_rect(straight_seg, node_rect(n), 6.0)
                    });
                    if clear_nodes
                        && port_clear_on_side(ui, from_side, &skip_from, snap_y, &port_coord)
                        && port_clear_on_side(vi, to_side, &skip_to, snap_y, &port_coord)
                    {
                        port_coord.get_mut(&format!("{ce_idx}:from")).unwrap().y = snap_y;
                        port_coord.get_mut(&format!("{ce_idx}:to")).unwrap().y = snap_y;
                        straight_snapped_ids.insert(ce_idx);
                        break;
                    }
                }
            }
        }
    }

    // Order tracks in a corridor/gutter so an edge leaving the near wall completes its turn
    // before another edge dropping to/from the far wall crosses that same perpendicular line.
    let order_gutter_tracks = |list: &[usize], horiz_gutter: bool| -> Vec<usize> {
        if list.len() <= 1 {
            return list.to_vec();
        }
        let mut base = list.to_vec();
        base.sort_by(|&a, &b| {
            let va = if horiz_gutter {
                nodes[band_edges[a].u_idx].cx + nodes[band_edges[a].v_idx].cx
            } else {
                nodes[band_edges[a].u_idx].cy + nodes[band_edges[a].v_idx].cy
            };
            let vb = if horiz_gutter {
                nodes[band_edges[b].u_idx].cx + nodes[band_edges[b].v_idx].cx
            } else {
                nodes[band_edges[b].u_idx].cy + nodes[band_edges[b].v_idx].cy
            };
            va.total_cmp(&vb)
        });
        let n = base.len();
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut indeg: Vec<usize> = vec![0; n];
        let near_side = if horiz_gutter {
            Side::Bottom
        } else {
            Side::Right
        };
        let far_side = if horiz_gutter { Side::Top } else { Side::Left };
        let legs: Vec<(Option<f64>, Option<f64>)> = base
            .iter()
            .map(|&bi| {
                let idx = band_edges[bi].ce.idx;
                let pf = port_coord[&format!("{idx}:from")];
                let pt = port_coord[&format!("{idx}:to")];
                let (fs, ts) = edge_ports[&idx];
                let near = if fs == near_side {
                    Some(if horiz_gutter { pf.x } else { pf.y })
                } else if ts == near_side {
                    Some(if horiz_gutter { pt.x } else { pt.y })
                } else {
                    None
                };
                let far = if fs == far_side {
                    Some(if horiz_gutter { pf.x } else { pf.y })
                } else if ts == far_side {
                    Some(if horiz_gutter { pt.x } else { pt.y })
                } else {
                    None
                };
                (near, far)
            })
            .collect();
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                if let (Some(nc), Some(fc)) = (legs[i].0, legs[j].1) {
                    if (nc - fc).abs() < 12.0 {
                        adj[i].push(j);
                        indeg[j] += 1;
                    }
                }
            }
        }
        let mut ordered = Vec::with_capacity(n);
        let mut used = vec![false; n];
        while ordered.len() < n {
            let pick = (0..n)
                .find(|&i| !used[i] && indeg[i] == 0)
                .unwrap_or_else(|| used.iter().position(|&u| !u).unwrap());
            used[pick] = true;
            ordered.push(base[pick]);
            for &nxt in &adj[pick] {
                indeg[nxt] -= 1;
            }
        }
        ordered
    };

    // Assign corridor track coordinates (excluding already-straight snapped arrows)
    let mut corridor_tracks: BTreeMap<usize, f64> = BTreeMap::new();
    for c in 0..stages.len().saturating_sub(1) {
        let raw_corridor: Vec<usize> = band_edges
            .iter()
            .enumerate()
            .filter(|(_, be)| {
                be.ce.kind == EdgeKind::Adjacent
                    && be.ce.min_r == c
                    && !straight_snapped_ids.contains(&be.ce.idx)
            })
            .map(|(i, _)| i)
            .collect();
        let bent_in_corridor = order_gutter_tracks(&raw_corridor, is_bands);
        if bent_in_corridor.is_empty() {
            continue;
        }
        let c_start = (if is_bands {
            stage_rects[c].y + stage_rects[c].h
        } else {
            stage_rects[c].x + stage_rects[c].w
        }) + (start_bus_stubs[c] as f64) * 14.0
            + 6.0;
        let c_end = (if is_bands {
            stage_rects[c + 1].y
        } else {
            stage_rects[c + 1].x
        }) - (end_bus_stubs[c] as f64) * 14.0
            - 6.0;
        let usable = (c_end - c_start - 16.0).max(18.0);
        let len = bent_in_corridor.len() as f64;
        for (ti, bi) in bent_in_corridor.into_iter().enumerate() {
            let pos = round4(c_start + 8.0 + (((ti as f64) + 0.5) / len) * usable);
            corridor_tracks.insert(band_edges[bi].ce.idx, pos);
        }
    }

    // Assign internal gutter track coordinates for bent adjacent-slice edges inside stages
    let mut intra_gutter_tracks: BTreeMap<usize, f64> = BTreeMap::new();
    for si in 0..stages.len() {
        let grid = &stage_grids[si];
        for gi in 0..grid.slices.len().saturating_sub(1) {
            let raw_gutter: Vec<usize> = band_edges
                .iter()
                .enumerate()
                .filter(|(_, be)| {
                    if be.ce.kind != EdgeKind::SameRankAdjacent
                        || straight_snapped_ids.contains(&be.ce.idx)
                    {
                        return false;
                    }
                    let su = stage_of[be.u_idx];
                    if su != si {
                        return false;
                    }
                    let sl_u = sub_slice_of[be.u_idx];
                    let sl_v = sub_slice_of[be.v_idx];
                    sl_u != sl_v && sl_u.min(sl_v) == gi
                })
                .map(|(i, _)| i)
                .collect();
            let bent_in_gutter =
                order_gutter_tracks(&raw_gutter, grid.internal_dir == Direction::TD);
            if bent_in_gutter.is_empty() {
                continue;
            }
            let slice_a = &grid.slices[gi];
            let slice_b = &grid.slices[gi + 1];
            let g_start = if grid.internal_dir == Direction::LR {
                slice_a
                    .iter()
                    .map(|&ni| nodes[ni].x + nodes[ni].w)
                    .fold(f64::NEG_INFINITY, f64::max)
            } else {
                slice_a
                    .iter()
                    .map(|&ni| nodes[ni].y + nodes[ni].h)
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            let g_end = if grid.internal_dir == Direction::LR {
                slice_b
                    .iter()
                    .map(|&ni| nodes[ni].x)
                    .fold(f64::INFINITY, f64::min)
            } else {
                slice_b
                    .iter()
                    .map(|&ni| nodes[ni].y)
                    .fold(f64::INFINITY, f64::min)
            };
            let usable = (g_end - g_start - 16.0).max(16.0);
            let len = bent_in_gutter.len() as f64;
            for (ti, bi) in bent_in_gutter.into_iter().enumerate() {
                let pos = round4(g_start + 8.0 + (((ti as f64) + 0.5) / len) * usable);
                intra_gutter_tracks.insert(band_edges[bi].ce.idx, pos);
            }
        }
    }

    let bus_track_step = if density == LayoutDensity::Compact {
        26.0
    } else {
        30.0
    };
    let mut fwd_bus: Vec<usize> = bus_indices
        .iter()
        .copied()
        .filter(|&bi| stage_of[band_edges[bi].v_idx] > stage_of[band_edges[bi].u_idx])
        .collect();
    let mut bwd_bus: Vec<usize> = bus_indices
        .iter()
        .copied()
        .filter(|&bi| stage_of[band_edges[bi].v_idx] < stage_of[band_edges[bi].u_idx])
        .collect();
    let mut bus_coord_map: BTreeMap<usize, f64> = BTreeMap::new();

    let cmp_bus = |&a: &usize, &b: &usize| -> std::cmp::Ordering {
        let ca = &band_edges[a].ce;
        let cb = &band_edges[b].ce;
        (ca.max_r - ca.min_r)
            .cmp(&(cb.max_r - cb.min_r))
            .then_with(|| ca.min_r.cmp(&cb.min_r))
    };
    fwd_bus.sort_by(cmp_bus);
    bwd_bus.sort_by(cmp_bus);

    if is_bands {
        let right_base = stage_rects[0].x + stage_rects[0].w + 28.0;
        let left_base = stage_rects[0].x - 28.0;
        for (i, bi) in fwd_bus.into_iter().enumerate() {
            let x_bus = round4(right_base + (i as f64) * bus_track_step);
            let ce = &mut band_edges[bi].ce;
            bus_coord_map.insert(ce.idx, x_bus);
            ce.bus_axis_coord = Some(x_bus);
            ce.long_dir = Some(LongDir::Down);
        }
        for (i, bi) in bwd_bus.into_iter().enumerate() {
            let x_bus = round4(left_base - (i as f64) * bus_track_step);
            let ce = &mut band_edges[bi].ce;
            bus_coord_map.insert(ce.idx, x_bus);
            ce.bus_axis_coord = Some(x_bus);
            ce.long_dir = Some(LongDir::Up);
        }
    } else {
        let top_base = stage_rects[0].y - 28.0;
        let bot_base = stage_rects[0].y + stage_rects[0].h + 28.0;
        for (i, bi) in fwd_bus.into_iter().enumerate() {
            let y_bus = round4(top_base - (i as f64) * bus_track_step);
            let ce = &mut band_edges[bi].ce;
            bus_coord_map.insert(ce.idx, y_bus);
            ce.bus_axis_coord = Some(y_bus);
            ce.long_dir = Some(LongDir::Right);
        }
        for (i, bi) in bwd_bus.into_iter().enumerate() {
            let y_bus = round4(bot_base + (i as f64) * bus_track_step);
            let ce = &mut band_edges[bi].ce;
            bus_coord_map.insert(ce.idx, y_bus);
            ce.bus_axis_coord = Some(y_bus);
            ce.long_dir = Some(LongDir::Left);
        }
    }

    // Helper to detour around sibling nodes inside a 2D stage grid using 2D span-aware collision intervals
    let mut stage_detour_counter: Vec<usize> = vec![0; stages.len()];
    let mut used_detour_lanes: Vec<Vec<SpanSlot>> = vec![Vec::new(); stages.len()];
    let mut used_detour_gaps: Vec<Vec<SpanSlot>> = vec![Vec::new(); stages.len()];

    for be in &band_edges {
        if let Some(&gp) = intra_gutter_tracks.get(&be.ce.idx) {
            let si = stage_of[be.u_idx];
            let pf = port_coord[&format!("{}:from", be.ce.idx)];
            let pt = port_coord[&format!("{}:to", be.ce.idx)];
            let horiz = stage_grids[si].internal_dir == Direction::TD;
            let is_gap_coord = if is_bands { horiz } else { !horiz };
            let (pa, pb) = if horiz { (pf.x, pt.x) } else { (pf.y, pt.y) };
            let slot = SpanSlot {
                pos: gp,
                a: pa.min(pb),
                b: pa.max(pb),
            };
            if is_gap_coord {
                used_detour_gaps[si].push(slot);
            } else {
                used_detour_lanes[si].push(slot);
            }
        }
        if matches!(
            be.ce.kind,
            EdgeKind::Adjacent | EdgeKind::Bus | EdgeKind::SameRankNonAdjacent
        ) {
            if let Some(pf) = port_coord.get(&format!("{}:from", be.ce.idx)) {
                let su = stage_of[be.u_idx];
                let sr_u = stage_rects[su];
                used_detour_lanes[su].push(SpanSlot {
                    pos: if is_bands { pf.x } else { pf.y },
                    a: if is_bands { sr_u.y } else { sr_u.x },
                    b: if is_bands {
                        sr_u.y + sr_u.h
                    } else {
                        sr_u.x + sr_u.w
                    },
                });
            }
            if let Some(pt) = port_coord.get(&format!("{}:to", be.ce.idx)) {
                let sv = stage_of[be.v_idx];
                let sr_v = stage_rects[sv];
                used_detour_lanes[sv].push(SpanSlot {
                    pos: if is_bands { pt.x } else { pt.y },
                    a: if is_bands { sr_v.y } else { sr_v.x },
                    b: if is_bands {
                        sr_v.y + sr_v.h
                    } else {
                        sr_v.x + sr_v.w
                    },
                });
            }
        }
    }

    let mut clear_stage_exit = |node_idx: usize,
                                p_start: Point,
                                toward_end: f64,
                                stage_idx: usize,
                                target_cross: Option<f64>|
     -> (Vec<Point>, f64) {
        let node = &nodes[node_idx];
        let siblings: Vec<&LayoutNode> = stages[stage_idx]
            .iter()
            .filter(|&&s| s != node_idx)
            .map(|&s| &nodes[s])
            .collect();
        let grid = &stage_grids[stage_idx];
        let sl_idx = sub_slice_of[node_idx];

        if is_bands {
            let seg = Seg {
                x1: p_start.x,
                y1: p_start.y,
                x2: p_start.x,
                y2: toward_end,
            };
            let blockers: Vec<&LayoutNode> = siblings
                .iter()
                .copied()
                .filter(|s| seg_intersects_rect(seg, node_rect(s), 6.0))
                .collect();
            if blockers.is_empty() {
                return (Vec::new(), p_start.x);
            }
            let det_idx = stage_detour_counter[stage_idx];
            stage_detour_counter[stage_idx] += 1;
            let go_down = toward_end > node.cy;
            let in_gutter = (grid.internal_dir == Direction::TD
                && go_down
                && sl_idx + 1 < grid.slices.len())
                || (grid.internal_dir == Direction::TD && !go_down && sl_idx > 0);
            let base_gap_y = if grid.internal_dir == Direction::TD
                && go_down
                && sl_idx + 1 < grid.slices.len()
            {
                let top_max = grid.slices[sl_idx]
                    .iter()
                    .map(|&ni| nodes[ni].y + nodes[ni].h)
                    .fold(f64::NEG_INFINITY, f64::max);
                let bot_min = grid.slices[sl_idx + 1]
                    .iter()
                    .map(|&ni| nodes[ni].y)
                    .fold(f64::INFINITY, f64::min);
                round4((top_max + bot_min) / 2.0)
            } else if grid.internal_dir == Direction::TD && !go_down && sl_idx > 0 {
                let top_max = grid.slices[sl_idx - 1]
                    .iter()
                    .map(|&ni| nodes[ni].y + nodes[ni].h)
                    .fold(f64::NEG_INFINITY, f64::max);
                let bot_min = grid.slices[sl_idx]
                    .iter()
                    .map(|&ni| nodes[ni].y)
                    .fold(f64::INFINITY, f64::min);
                round4((top_max + bot_min) / 2.0)
            } else {
                round4(p_start.y + if go_down { 12.0 } else { -12.0 })
            };
            let valid_gap_y = |gy: f64| -> bool {
                (in_gutter
                    || (if go_down {
                        gy >= p_start.y + 4.0
                    } else {
                        gy <= p_start.y - 4.0
                    }))
                    && !siblings.iter().any(|s| {
                        seg_intersects_rect(
                            Seg {
                                x1: p_start.x,
                                y1: p_start.y,
                                x2: p_start.x,
                                y2: gy,
                            },
                            node_rect(s),
                            4.0,
                        )
                    })
            };
            let sr = stage_rects[stage_idx];
            let det_f = det_idx as f64;
            let mut candidates = vec![sr.x + 14.0 + det_f * 10.0, sr.x + sr.w - 14.0 - det_f * 10.0];
            for b in &blockers {
                candidates.push(b.x - 14.0);
                candidates.push(b.x + b.w + 14.0);
            }
            let min_y = p_start.y.min(toward_end);
            let max_y = p_start.y.max(toward_end);
            let mut sorted_blockers: Vec<&LayoutNode> = siblings
                .iter()
                .copied()
                .filter(|s| (s.y + s.h).min(max_y) > s.y.max(min_y))
                .collect();
            sorted_blockers.sort_by(|a, b| a.x.total_cmp(&b.x));
            for bi in 0..sorted_blockers.len().saturating_sub(1) {
                if sorted_blockers[bi + 1].x - (sorted_blockers[bi].x + sorted_blockers[bi].w)
                    >= 24.0
                {
                    candidates.push(round4(
                        (sorted_blockers[bi].x
                            + sorted_blockers[bi].w
                            + sorted_blockers[bi + 1].x)
                            / 2.0,
                    ));
                }
            }
            candidates.sort_by(|a, b| {
                let da = (a - p_start.x).abs()
                    + target_cross.map(|tc| (a - tc).abs()).unwrap_or(0.0);
                let db = (b - p_start.x).abs()
                    + target_cross.map(|tc| (b - tc).abs()).unwrap_or(0.0);
                da.total_cmp(&db)
            });
            let valid_best_x_at = |gy: f64, cx: f64| -> bool {
                !siblings.iter().any(|s| {
                    seg_intersects_rect(
                        Seg {
                            x1: p_start.x,
                            y1: gy,
                            x2: cx,
                            y2: gy,
                        },
                        node_rect(s),
                        4.0,
                    ) || seg_intersects_rect(
                        Seg {
                            x1: cx,
                            y1: gy,
                            x2: cx,
                            y2: toward_end,
                        },
                        node_rect(s),
                        4.0,
                    )
                })
            };

            let mut chosen: Option<(f64, f64)> = None;
            let mut fallback: Option<(f64, f64, f64)> = None;
            let fallback_x_default = if p_start.x < sr.x + sr.w / 2.0 {
                sr.x + 14.0 + det_f * 10.0
            } else {
                sr.x + sr.w - 14.0 - det_f * 10.0
            };

            for gy in build_offset_cands(base_gap_y, 8.0, 16) {
                if !valid_gap_y(gy) {
                    continue;
                }
                let raw_x = candidates
                    .iter()
                    .copied()
                    .find(|&cx| {
                        !overlaps_slot(&used_detour_lanes[stage_idx], cx, gy, toward_end, 10.0)
                            && valid_best_x_at(gy, cx)
                    })
                    .or_else(|| candidates.iter().copied().find(|&cx| valid_best_x_at(gy, cx)))
                    .unwrap_or(fallback_x_default);
                let bx_cands = build_offset_cands(raw_x, 8.0, 16);
                let bx = bx_cands
                    .iter()
                    .copied()
                    .find(|&cx| {
                        !overlaps_slot(&used_detour_lanes[stage_idx], cx, gy, toward_end, 6.0)
                            && valid_best_x_at(gy, cx)
                    })
                    .or_else(|| bx_cands.iter().copied().find(|&cx| valid_best_x_at(gy, cx)))
                    .unwrap_or(bx_cands[0]);
                let gap_clear = !overlaps_slot(
                    &used_detour_gaps[stage_idx],
                    gy,
                    p_start.x.min(bx),
                    p_start.x.max(bx),
                    6.0,
                );
                let lane_clear = !overlaps_slot(
                    &used_detour_lanes[stage_idx],
                    bx,
                    gy.min(toward_end),
                    gy.max(toward_end),
                    6.0,
                );
                if gap_clear && lane_clear {
                    chosen = Some((gy, bx));
                    break;
                }
                let sa = p_start.x.min(bx);
                let sb = p_start.x.max(bx);
                let sep_dist = used_detour_gaps[stage_idx].iter().fold(999.0_f64, |best, s| {
                    if spans_overlap(s.a, s.b, sa, sb) {
                        best.min((s.pos - gy).abs())
                    } else {
                        best
                    }
                });
                if fallback.map(|fb| sep_dist > fb.2).unwrap_or(true) {
                    fallback = Some((gy, bx, sep_dist));
                }
            }
            let (gap_y, best_x) = chosen
                .or_else(|| fallback.map(|(gy, bx, _)| (gy, bx)))
                .unwrap_or_else(|| (round4(base_gap_y), round4(fallback_x_default)));
            used_detour_gaps[stage_idx].push(SpanSlot {
                pos: gap_y,
                a: p_start.x.min(best_x),
                b: p_start.x.max(best_x),
            });
            used_detour_lanes[stage_idx].push(SpanSlot {
                pos: best_x,
                a: gap_y.min(toward_end),
                b: gap_y.max(toward_end),
            });
            return (
                vec![
                    Point {
                        x: p_start.x,
                        y: gap_y,
                    },
                    Point {
                        x: best_x,
                        y: gap_y,
                    },
                ],
                best_x,
            );
        }

        // Columns mode
        let seg = Seg {
            x1: p_start.x,
            y1: p_start.y,
            x2: toward_end,
            y2: p_start.y,
        };
        let blockers: Vec<&LayoutNode> = siblings
            .iter()
            .copied()
            .filter(|s| seg_intersects_rect(seg, node_rect(s), 6.0))
            .collect();
        if blockers.is_empty() {
            return (Vec::new(), p_start.y);
        }
        let det_idx = stage_detour_counter[stage_idx];
        stage_detour_counter[stage_idx] += 1;
        let go_right = toward_end > node.cx;
        let in_gutter = (grid.internal_dir == Direction::LR
            && go_right
            && sl_idx + 1 < grid.slices.len())
            || (grid.internal_dir == Direction::LR && !go_right && sl_idx > 0);
        let base_gap_x = if grid.internal_dir == Direction::LR
            && go_right
            && sl_idx + 1 < grid.slices.len()
        {
            let left_max = grid.slices[sl_idx]
                .iter()
                .map(|&ni| nodes[ni].x + nodes[ni].w)
                .fold(f64::NEG_INFINITY, f64::max);
            let right_min = grid.slices[sl_idx + 1]
                .iter()
                .map(|&ni| nodes[ni].x)
                .fold(f64::INFINITY, f64::min);
            round4((left_max + right_min) / 2.0)
        } else if grid.internal_dir == Direction::LR && !go_right && sl_idx > 0 {
            let left_max = grid.slices[sl_idx - 1]
                .iter()
                .map(|&ni| nodes[ni].x + nodes[ni].w)
                .fold(f64::NEG_INFINITY, f64::max);
            let right_min = grid.slices[sl_idx]
                .iter()
                .map(|&ni| nodes[ni].x)
                .fold(f64::INFINITY, f64::min);
            round4((left_max + right_min) / 2.0)
        } else {
            round4(p_start.x + if go_right { 12.0 } else { -12.0 })
        };
        let valid_gap_x = |gx: f64| -> bool {
            (in_gutter
                || (if go_right {
                    gx >= p_start.x + 4.0
                } else {
                    gx <= p_start.x - 4.0
                }))
                && !siblings.iter().any(|s| {
                    seg_intersects_rect(
                        Seg {
                            x1: p_start.x,
                            y1: p_start.y,
                            x2: gx,
                            y2: p_start.y,
                        },
                        node_rect(s),
                        4.0,
                    )
                })
        };
        let sr = stage_rects[stage_idx];
        let det_f = det_idx as f64;
        let mut candidates = vec![
            sr.y + inner_pad_top - 6.0,
            sr.y + sr.h - 12.0 - det_f * 10.0,
        ];
        for b in &blockers {
            candidates.push(b.y - 14.0);
            candidates.push(b.y + b.h + 14.0);
        }
        let min_x = p_start.x.min(toward_end);
        let max_x = p_start.x.max(toward_end);
        let mut sorted_blockers: Vec<&LayoutNode> = siblings
            .iter()
            .copied()
            .filter(|s| (s.x + s.w).min(max_x) > s.x.max(min_x))
            .collect();
        sorted_blockers.sort_by(|a, b| a.y.total_cmp(&b.y));
        for bi in 0..sorted_blockers.len().saturating_sub(1) {
            if sorted_blockers[bi + 1].y - (sorted_blockers[bi].y + sorted_blockers[bi].h) >= 24.0
            {
                candidates.push(round4(
                    (sorted_blockers[bi].y
                        + sorted_blockers[bi].h
                        + sorted_blockers[bi + 1].y)
                        / 2.0,
                ));
            }
        }
        candidates.sort_by(|a, b| {
            let da =
                (a - p_start.y).abs() + target_cross.map(|tc| (a - tc).abs()).unwrap_or(0.0);
            let db =
                (b - p_start.y).abs() + target_cross.map(|tc| (b - tc).abs()).unwrap_or(0.0);
            da.total_cmp(&db)
        });
        let valid_best_y_at = |gx: f64, cy: f64| -> bool {
            !siblings.iter().any(|s| {
                seg_intersects_rect(
                    Seg {
                        x1: gx,
                        y1: p_start.y,
                        x2: gx,
                        y2: cy,
                    },
                    node_rect(s),
                    4.0,
                ) || seg_intersects_rect(
                    Seg {
                        x1: gx,
                        y1: cy,
                        x2: toward_end,
                        y2: cy,
                    },
                    node_rect(s),
                    4.0,
                )
            })
        };

        let mut chosen: Option<(f64, f64)> = None;
        let mut fallback: Option<(f64, f64, f64)> = None;
        let default_col_y = round4(sr.y + sr.h - 12.0 - det_f * 10.0);

        for gx in build_offset_cands(base_gap_x, 8.0, 16) {
            if !valid_gap_x(gx) {
                continue;
            }
            let raw_y = candidates
                .iter()
                .copied()
                .find(|&cy| {
                    !overlaps_slot(&used_detour_lanes[stage_idx], cy, gx, toward_end, 10.0)
                        && valid_best_y_at(gx, cy)
                })
                .or_else(|| candidates.iter().copied().find(|&cy| valid_best_y_at(gx, cy)))
                .unwrap_or(default_col_y);
            let by_cands = build_offset_cands(raw_y, 8.0, 16);
            let by = by_cands
                .iter()
                .copied()
                .find(|&cy| {
                    !overlaps_slot(&used_detour_lanes[stage_idx], cy, gx, toward_end, 6.0)
                        && valid_best_y_at(gx, cy)
                })
                .or_else(|| by_cands.iter().copied().find(|&cy| valid_best_y_at(gx, cy)))
                .unwrap_or(by_cands[0]);
            let gap_clear = !overlaps_slot(
                &used_detour_gaps[stage_idx],
                gx,
                p_start.y.min(by),
                p_start.y.max(by),
                6.0,
            );
            let lane_clear = !overlaps_slot(
                &used_detour_lanes[stage_idx],
                by,
                gx.min(toward_end),
                gx.max(toward_end),
                6.0,
            );
            if gap_clear && lane_clear {
                chosen = Some((gx, by));
                break;
            }
            let sa = p_start.y.min(by);
            let sb = p_start.y.max(by);
            let sep_dist = used_detour_gaps[stage_idx].iter().fold(999.0_f64, |best, s| {
                if spans_overlap(s.a, s.b, sa, sb) {
                    best.min((s.pos - gx).abs())
                } else {
                    best
                }
            });
            if fallback.map(|fb| sep_dist > fb.2).unwrap_or(true) {
                fallback = Some((gx, by, sep_dist));
            }
        }
        let (gap_x, best_y) = chosen
            .or_else(|| fallback.map(|(gx, by, _)| (gx, by)))
            .unwrap_or_else(|| (round4(base_gap_x), default_col_y));
        used_detour_gaps[stage_idx].push(SpanSlot {
            pos: gap_x,
            a: p_start.y.min(best_y),
            b: p_start.y.max(best_y),
        });
        used_detour_lanes[stage_idx].push(SpanSlot {
            pos: best_y,
            a: gap_x.min(toward_end),
            b: gap_x.max(toward_end),
        });
        (
            vec![
                Point {
                    x: gap_x,
                    y: p_start.y,
                },
                Point { x: gap_x, y: best_y },
            ],
            best_y,
        )
    };

    // Unified physical strip counters for bus entry/exit stubs
    let mut corridor_top_stub_used: Vec<usize> = vec![0; num_corridors];
    let mut corridor_bot_stub_used: Vec<usize> = vec![0; num_corridors];
    let mut outer_top_stub_used = 0usize;
    let mut outer_bot_stub_used = 0usize;
    let mut col_right_stub_used: Vec<usize> = vec![0; stages.len()];
    let mut col_left_stub_used: Vec<usize> = vec![0; stages.len()];

    let mut intra_skip_counter: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_left_counter: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_right_counter: Vec<usize> = vec![0; stages.len()];
    let mut routes: Vec<EdgeRoute> = Vec::with_capacity(band_edges.len());
    let empty_skip: BTreeSet<String> = BTreeSet::new();

    for be in band_edges {
        let ce = be.ce;
        let ui = be.u_idx;
        let vi = be.v_idx;
        let pts: Vec<Point> = if ce.kind == EdgeKind::SelfLoop {
            let n = &nodes[ui];
            let sx_cands: Vec<f64> = [0.76, 0.84, 0.88, 0.68, 0.60, 0.24]
                .into_iter()
                .map(|f| round4((n.x + n.w - 12.0).min((n.x + 12.0).max(n.x + n.w * f))))
                .collect();
            let sx = sx_cands
                .iter()
                .copied()
                .find(|&cx| port_clear_on_side(ui, Side::Top, &empty_skip, cx, &port_coord))
                .unwrap_or(sx_cands[0]);
            let ry_cands: Vec<f64> = [12.0, 20.0, 28.0, n.h - 12.0]
                .into_iter()
                .map(|off| round4((n.y + n.h - 10.0).min((n.y + 10.0).max(n.y + off))))
                .collect();
            let ry = ry_cands
                .iter()
                .copied()
                .find(|&cy| port_clear_on_side(ui, Side::Right, &empty_skip, cy, &port_coord))
                .unwrap_or(ry_cands[0]);
            let tx = round4(n.x + n.w * 0.88);
            let top_y = round4(n.y - 22.0);
            vec![
                Point { x: sx, y: n.y },
                Point { x: sx, y: top_y },
                Point {
                    x: tx + 14.0,
                    y: top_y,
                },
                Point {
                    x: tx + 14.0,
                    y: ry,
                },
                Point {
                    x: n.x + n.w,
                    y: ry,
                },
            ]
        } else {
            let p_from = port_coord[&format!("{}:from", ce.idx)];
            let p_to = port_coord[&format!("{}:to", ce.idx)];
            let su = stage_of[ui];
            let sv = stage_of[vi];

            match ce.kind {
                EdgeKind::SameRankAdjacent => {
                    let dir = stage_grids[su].internal_dir;
                    let sl_u = sub_slice_of[ui];
                    let sl_v = sub_slice_of[vi];
                    if straight_snapped_ids.contains(&ce.idx) {
                        vec![p_from, p_to]
                    } else if sl_u == sl_v {
                        let aligned = if dir == Direction::LR {
                            (p_from.x - p_to.x).abs() < 1e-9
                        } else {
                            (p_from.y - p_to.y).abs() < 1e-9
                        };
                        if aligned {
                            vec![p_from, p_to]
                        } else if dir == Direction::TD {
                            let mid_x = round4((p_from.x + p_to.x) / 2.0);
                            vec![
                                p_from,
                                Point {
                                    x: mid_x,
                                    y: p_from.y,
                                },
                                Point {
                                    x: mid_x,
                                    y: p_to.y,
                                },
                                p_to,
                            ]
                        } else {
                            let mid_y = round4((p_from.y + p_to.y) / 2.0);
                            vec![
                                p_from,
                                Point {
                                    x: p_from.x,
                                    y: mid_y,
                                },
                                Point {
                                    x: p_to.x,
                                    y: mid_y,
                                },
                                p_to,
                            ]
                        }
                    } else {
                        let g_pos = intra_gutter_tracks[&ce.idx];
                        if dir == Direction::LR {
                            vec![
                                p_from,
                                Point {
                                    x: g_pos,
                                    y: p_from.y,
                                },
                                Point {
                                    x: g_pos,
                                    y: p_to.y,
                                },
                                p_to,
                            ]
                        } else {
                            vec![
                                p_from,
                                Point {
                                    x: p_from.x,
                                    y: g_pos,
                                },
                                Point {
                                    x: p_to.x,
                                    y: g_pos,
                                },
                                p_to,
                            ]
                        }
                    }
                }
                EdgeKind::SameRankNonAdjacent => {
                    let sr = stage_rects[su];
                    let stage_max_bottom = stages[su]
                        .iter()
                        .map(|&ni| nodes[ni].y + nodes[ni].h)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let stage_max_right = stages[su]
                        .iter()
                        .map(|&ni| nodes[ni].x + nodes[ni].w)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let stage_min_left = stages[su]
                        .iter()
                        .map(|&ni| nodes[ni].x)
                        .fold(f64::INFINITY, f64::min);

                    if is_bands {
                        let track = intra_skip_counter[su] as f64;
                        intra_skip_counter[su] += 1;
                        let lane_y = round4(
                            (sr.y + sr.h - 6.0)
                                .min(stage_max_bottom + 16.0 + track * intra_track_step),
                        );
                        let (ex_pts, ex_coord) =
                            clear_stage_exit(ui, p_from, lane_y, su, Some(p_to.x));
                        let (mut en_pts, en_coord) =
                            clear_stage_exit(vi, p_to, lane_y, sv, Some(p_from.x));
                        en_pts.reverse();
                        let mut out = vec![p_from];
                        out.extend(ex_pts);
                        out.push(Point {
                            x: ex_coord,
                            y: lane_y,
                        });
                        out.push(Point {
                            x: en_coord,
                            y: lane_y,
                        });
                        out.extend(en_pts);
                        out.push(p_to);
                        out
                    } else if same_rank_skip_side.get(&ce.idx).copied().unwrap_or(Side::Right)
                        == Side::Left
                    {
                        let track = intra_skip_left_counter[su] as f64;
                        intra_skip_left_counter[su] += 1;
                        let lane_x = round4(
                            (sr.x + 8.0).max(stage_min_left - 16.0 - track * intra_track_step),
                        );
                        let (ex_pts, ex_coord) =
                            clear_stage_exit(ui, p_from, lane_x, su, Some(p_to.y));
                        let (mut en_pts, en_coord) =
                            clear_stage_exit(vi, p_to, lane_x, sv, Some(p_from.y));
                        en_pts.reverse();
                        let mut out = vec![p_from];
                        out.extend(ex_pts);
                        out.push(Point {
                            x: lane_x,
                            y: ex_coord,
                        });
                        out.push(Point {
                            x: lane_x,
                            y: en_coord,
                        });
                        out.extend(en_pts);
                        out.push(p_to);
                        out
                    } else {
                        let track = intra_skip_right_counter[su] as f64;
                        intra_skip_right_counter[su] += 1;
                        let lane_x = round4(
                            (sr.x + sr.w - 8.0)
                                .min(stage_max_right + 16.0 + track * intra_track_step),
                        );
                        let (ex_pts, ex_coord) =
                            clear_stage_exit(ui, p_from, lane_x, su, Some(p_to.y));
                        let (mut en_pts, en_coord) =
                            clear_stage_exit(vi, p_to, lane_x, sv, Some(p_from.y));
                        en_pts.reverse();
                        let mut out = vec![p_from];
                        out.extend(ex_pts);
                        out.push(Point {
                            x: lane_x,
                            y: ex_coord,
                        });
                        out.push(Point {
                            x: lane_x,
                            y: en_coord,
                        });
                        out.extend(en_pts);
                        out.push(p_to);
                        out
                    }
                }
                EdgeKind::Adjacent => {
                    if straight_snapped_ids.contains(&ce.idx) {
                        vec![p_from, p_to]
                    } else {
                        let track = corridor_tracks[&ce.idx];
                        let (ex_pts, ex_coord) = clear_stage_exit(
                            ui,
                            p_from,
                            track,
                            su,
                            Some(if is_bands { p_to.x } else { p_to.y }),
                        );
                        let (mut en_pts, en_coord) = clear_stage_exit(
                            vi,
                            p_to,
                            track,
                            sv,
                            Some(if is_bands { p_from.x } else { p_from.y }),
                        );
                        en_pts.reverse();
                        let mut out = vec![p_from];
                        out.extend(ex_pts);
                        if is_bands {
                            out.push(Point {
                                x: ex_coord,
                                y: track,
                            });
                            out.push(Point {
                                x: en_coord,
                                y: track,
                            });
                        } else {
                            out.push(Point {
                                x: track,
                                y: ex_coord,
                            });
                            out.push(Point {
                                x: track,
                                y: en_coord,
                            });
                        }
                        out.extend(en_pts);
                        out.push(p_to);
                        out
                    }
                }
                EdgeKind::Bus => {
                    let bus_coord = bus_coord_map[&ce.idx];
                    let sr_u = stage_rects[su];
                    let sr_v = stage_rects[sv];
                    if is_bands {
                        let fwd = sv > su;
                        let y_out = if fwd {
                            let k = if su < num_corridors {
                                let k = corridor_top_stub_used[su];
                                corridor_top_stub_used[su] += 1;
                                k
                            } else {
                                let k = outer_bot_stub_used;
                                outer_bot_stub_used += 1;
                                k
                            };
                            round4(
                                stage_rects[su].y
                                    + stage_rects[su].h
                                    + 12.0
                                    + (k as f64) * 14.0,
                            )
                        } else {
                            let k = if su > 0 {
                                let k = corridor_bot_stub_used[su - 1];
                                corridor_bot_stub_used[su - 1] += 1;
                                k
                            } else {
                                let k = outer_top_stub_used;
                                outer_top_stub_used += 1;
                                k
                            };
                            round4(stage_rects[su].y - 12.0 - (k as f64) * 14.0)
                        };
                        let y_in = if fwd {
                            let k = if sv > 0 {
                                let k = corridor_bot_stub_used[sv - 1];
                                corridor_bot_stub_used[sv - 1] += 1;
                                k
                            } else {
                                let k = outer_top_stub_used;
                                outer_top_stub_used += 1;
                                k
                            };
                            round4(stage_rects[sv].y - 12.0 - (k as f64) * 14.0)
                        } else {
                            let k = if sv < num_corridors {
                                let k = corridor_top_stub_used[sv];
                                corridor_top_stub_used[sv] += 1;
                                k
                            } else {
                                let k = outer_bot_stub_used;
                                outer_bot_stub_used += 1;
                                k
                            };
                            round4(
                                stage_rects[sv].y
                                    + stage_rects[sv].h
                                    + 12.0
                                    + (k as f64) * 14.0,
                            )
                        };
                        let (ex_pts, ex_coord) =
                            clear_stage_exit(ui, p_from, y_out, su, Some(bus_coord));
                        let (mut en_pts, en_coord) =
                            clear_stage_exit(vi, p_to, y_in, sv, Some(bus_coord));
                        en_pts.reverse();
                        let mut out = vec![p_from];
                        out.extend(ex_pts);
                        out.push(Point {
                            x: ex_coord,
                            y: y_out,
                        });
                        out.push(Point {
                            x: bus_coord,
                            y: y_out,
                        });
                        out.push(Point {
                            x: bus_coord,
                            y: y_in,
                        });
                        out.push(Point {
                            x: en_coord,
                            y: y_in,
                        });
                        out.extend(en_pts);
                        out.push(p_to);
                        out
                    } else {
                        let u_blocked = stages[su].iter().filter(|&&s| s != ui).any(|&s| {
                            seg_intersects_rect(
                                Seg {
                                    x1: p_from.x,
                                    y1: p_from.y,
                                    x2: p_from.x,
                                    y2: bus_coord,
                                },
                                node_rect(&nodes[s]),
                                6.0,
                            )
                        });
                        let v_blocked = stages[sv].iter().filter(|&&s| s != vi).any(|&s| {
                            seg_intersects_rect(
                                Seg {
                                    x1: p_to.x,
                                    y1: p_to.y,
                                    x2: p_to.x,
                                    y2: bus_coord,
                                },
                                node_rect(&nodes[s]),
                                6.0,
                            )
                        });
                        let out_stub = if u_blocked {
                            let k = col_right_stub_used[su];
                            col_right_stub_used[su] += 1;
                            k
                        } else {
                            0
                        };
                        let in_stub = if v_blocked {
                            let k = col_left_stub_used[sv];
                            col_left_stub_used[sv] += 1;
                            k
                        } else {
                            0
                        };
                        let x_u = if u_blocked {
                            round4(sr_u.x + sr_u.w + 12.0 + (out_stub as f64) * 14.0)
                        } else {
                            p_from.x
                        };
                        let x_v = if v_blocked {
                            round4(sr_v.x - 12.0 - (in_stub as f64) * 14.0)
                        } else {
                            p_to.x
                        };
                        let step_out_y = fwd_dir_y(p_from.y, bus_coord, u_blocked, out_stub);
                        let step_in_y = fwd_dir_y(p_to.y, bus_coord, v_blocked, in_stub);
                        let mut out = vec![p_from];
                        if u_blocked {
                            out.push(Point {
                                x: p_from.x,
                                y: step_out_y,
                            });
                            out.push(Point {
                                x: x_u,
                                y: step_out_y,
                            });
                        }
                        out.push(Point {
                            x: x_u,
                            y: bus_coord,
                        });
                        out.push(Point {
                            x: x_v,
                            y: bus_coord,
                        });
                        if v_blocked {
                            out.push(Point {
                                x: x_v,
                                y: step_in_y,
                            });
                            out.push(Point {
                                x: p_to.x,
                                y: step_in_y,
                            });
                        }
                        out.push(p_to);
                        out
                    }
                }
                EdgeKind::SelfLoop => unreachable!(),
            }
        };

        let segs = segments_of(&pts);
        let short_label = ce.short_label.clone();
        let label_text = ce.label_text.clone();
        let pill_lines = ce.pill_lines.clone();
        let badge_list = ce.badge_list.clone();
        let edge = ce.edge.clone();
        routes.push(EdgeRoute {
            ce,
            edge,
            short_label,
            label_text,
            pill_lines,
            badge_list,
            pts,
            path_d: String::new(),
            segments: segs,
            label_box: None,
        });
    }

    routes.sort_by_key(|r| r.ce.idx);
    for r in &mut routes {
        let path_len: f64 = r
            .segments
            .iter()
            .map(|seg| (seg.x2 - seg.x1).hypot(seg.y2 - seg.y1))
            .sum();
        r.ce.is_long_edge = r.ce.kind == EdgeKind::Bus && path_len >= 380.0;
        if r.ce.is_long_edge && r.short_label.is_some() && r.badge_list.is_empty() {
            r.ce.pill_w = ceil4(r.ce.pill_w + 12.0);
        }
    }

    let _ = side_key;
    finalize_and_emit_section_svg(EmitParams {
        section,
        section_index,
        slug_prefix,
        theme: options.theme,
        profile: options.profile,
        dir: Direction::LR,
        bus_axis: if is_bands { BusAxis::X } else { BusAxis::Y },
        density,
        edge_style,
        all_nodes: nodes,
        zone_frames,
        max_zone_depth: 0,
        routes,
        port_coord,
        margin_x,
        margin_top,
    })
}
