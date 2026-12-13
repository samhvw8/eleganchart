use std::collections::{BTreeMap, BTreeSet};

use crate::profiles::{EdgeStyle, LayoutDensity, LayoutMode, MotionMode, ThemeMode, ThemeProfile};

use super::route_polish::polish_deconflict_and_simplify_routes;
use super::emit_svg::{
    empty_finalized_section, finalize_section, BusAxis, EmitParams, FinalizedSection,
};
use super::geometry::{
    assign_ranks, ceil4, compute_zone_order_with_edges, format_edge_parts, merge_parallel_edges,
    node_size, order_ranks, partition_two_page_intervals, round4,
    seg_intersects_rect, segments_of, text_width, zone_parts_of,
};
use super::layout_util::{is_healthy_phase, node_rect, overlaps_slot, spans_overlap, GridIndex, SpanSlot};
use super::types::{
    ClassEdge, Direction, EdgeKind, EdgeRoute, EditorialSection, LayoutNode, LongDir, Point, Rect,
    Seg, Side, ZoneFrame,
};

#[derive(Clone, Copy)]
pub struct SectionLayoutOptions<'a> {
    pub theme: ThemeMode,
    pub profile: Option<&'a ThemeProfile>,
    pub density: LayoutDensity,
    pub layout: LayoutMode,
    pub layout_explicit: bool,
    pub edge_style: EdgeStyle,
    pub motion: MotionMode,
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
    top_skip_pad: f64,
    left_skip_pad: f64,
    right_skip_pad: f64,
}

#[derive(Clone)]
enum PortReqKind {
    Edge {
        ce_idx: usize,
        role: &'static str,
    },
    Start,
}

#[derive(Clone)]
struct PortReq {
    kind: PortReqKind,
    side: Side,
    peer_pos: f64,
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

pub fn layout_banded_section<'a>(
    section: &'a EditorialSection,
    section_index: usize,
    slug_prefix: &'a str,
    options: SectionLayoutOptions<'a>,
) -> FinalizedSection<'a> {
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

    let (zone_order, _) = compute_zone_order_with_edges(&section.nodes, &merged_edges);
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
            let remaining_stages_needed = target_stages.saturating_sub(stages.len());
            let ideal = (remaining_nodes as f64) / (remaining_stages_needed.max(1) as f64);
            let max_chunk = 6usize.max((ideal * 1.35).ceil() as usize);
            if !cur.is_empty()
                && remaining_stages_needed > 0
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
    let mut stage_grids: Vec<StageGrid> = stages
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

    // Rung 4 (part 1): Exact Serpentine Stage Orientation DP before 2D slice sweeps.
    // For multi-slice stages oriented perpendicular to inter-stage flow (LR inside bands, TD inside columns),
    // choose per-stage slice reversal to minimize inter-stage corridor crossings (unchanged on 0 crossings).
    {
        let mut adj_edges: Vec<(usize, usize)> = Vec::new();
        for edge in &merged_edges {
            if let (Some(&ui), Some(&vi)) =
                (node_idx_by_id.get(&edge.from), node_idx_by_id.get(&edge.to))
            {
                if ui != vi && stage_of[ui].abs_diff(stage_of[vi]) == 1 {
                    adj_edges.push((ui, vi));
                }
            }
        }
        let flip_candidates: Vec<usize> = stage_grids
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, g)| {
                g.slices.len() >= 2
                    && ((is_bands && g.internal_dir == Direction::LR)
                        || (!is_bands && g.internal_dir == Direction::TD))
            })
            .map(|(si, _)| si)
            .collect();

        if !adj_edges.is_empty() && !flip_candidates.is_empty() && flip_candidates.len() <= 8 {
            let eval_flips = |mask: usize| -> (usize, usize) {
                let mut pos_x: Vec<f64> = vec![0.0; nodes.len()];
                let mut pos_y: Vec<f64> = vec![0.0; nodes.len()];
                for (si, grid) in stage_grids.iter().enumerate() {
                    let rev = flip_candidates
                        .iter()
                        .position(|&fs| fs == si)
                        .map(|bit| (mask & (1 << bit)) != 0)
                        .unwrap_or(false);
                    let num_sl = grid.slices.len().max(1);
                    for (raw_sl, slice) in grid.slices.iter().enumerate() {
                        let sl_idx = if rev { num_sl - 1 - raw_sl } else { raw_sl };
                        let m = slice.len().max(1) as f64;
                        let u_sl = (sl_idx as f64 + 0.5) / (num_sl as f64);
                        for (p_idx, &ni) in slice.iter().enumerate() {
                            let u_p = (p_idx as f64 + 0.5) / m;
                            if grid.internal_dir == Direction::TD {
                                pos_x[ni] = u_p;
                                pos_y[ni] = u_sl;
                            } else {
                                pos_x[ni] = u_sl;
                                pos_y[ni] = u_p;
                            }
                        }
                    }
                }
                let mut cross = 0usize;
                let mut span_sum = 0.0_f64;
                for ci in 0..stages.len().saturating_sub(1) {
                    let ce: Vec<(f64, f64)> = adj_edges
                        .iter()
                        .filter_map(|&(u, v)| {
                            let su = stage_of[u];
                            let sv = stage_of[v];
                            if su.min(sv) == ci && su.max(sv) == ci + 1 {
                                let (a, b) = if su == ci { (u, v) } else { (v, u) };
                                let ca = if is_bands { pos_x[a] } else { pos_y[a] };
                                let cb = if is_bands { pos_x[b] } else { pos_y[b] };
                                Some((ca, cb))
                            } else {
                                None
                            }
                        })
                        .collect();
                    for i in 0..ce.len() {
                        span_sum += (ce[i].0 - ce[i].1).abs();
                        for j in (i + 1)..ce.len() {
                            if (ce[i].0 + 1e-6 < ce[j].0 && ce[i].1 > ce[j].1 + 1e-6)
                                || (ce[i].0 > ce[j].0 + 1e-6 && ce[i].1 + 1e-6 < ce[j].1)
                            {
                                cross += 1;
                            }
                        }
                    }
                }
                (cross, (span_sum * 100.0) as usize)
            };

            let (base_cross, base_span) = eval_flips(0);
            if base_cross > 0 {
                let mut best_mask = 0usize;
                let mut best_val = (base_cross, base_span);
                for mask in 1..(1usize << flip_candidates.len()) {
                    let val = eval_flips(mask);
                    if val.0 < best_val.0 || (val.0 == best_val.0 && val.1 < best_val.1) {
                        best_val = val;
                        best_mask = mask;
                    }
                }
                if best_val.0 < base_cross && best_mask != 0 {
                    for (bit, &si) in flip_candidates.iter().enumerate() {
                        if (best_mask & (1 << bit)) != 0 {
                            stage_grids[si].slices.reverse();
                        }
                    }
                }
            }
        }
    }

    // Rung 2: 2D stage-local slice & node-order crossing minimization sweeps.
    // Reorder nodes within each slice along its spatial axis and (for single-rank wrapped stages)
    // adjacent wrapped slices using weighted neighbor barycenters + exact crossing-reducing swaps.
    {
        let mut deg: Vec<usize> = vec![0; nodes.len()];
        let mut raw_edges: Vec<(usize, usize)> = Vec::with_capacity(merged_edges.len());
        for edge in &merged_edges {
            if let (Some(&ui), Some(&vi)) =
                (node_idx_by_id.get(&edge.from), node_idx_by_id.get(&edge.to))
            {
                if ui != vi {
                    raw_edges.push((ui, vi));
                    deg[ui] += 1;
                    deg[vi] += 1;
                }
            }
        }
        let mut adj_off: Vec<usize> = Vec::with_capacity(nodes.len() + 1);
        let mut cur_off = 0usize;
        adj_off.push(0);
        for &d in &deg {
            cur_off += d;
            adj_off.push(cur_off);
        }
        let mut adj_flat: Vec<usize> = vec![0; cur_off];
        let mut fill_off = adj_off[..nodes.len()].to_vec();
        for &(ui, vi) in &raw_edges {
            adj_flat[fill_off[ui]] = vi;
            fill_off[ui] += 1;
            adj_flat[fill_off[vi]] = ui;
            fill_off[vi] += 1;
        }
        let adj_slice = |ni: usize| -> &[usize] { &adj_flat[adj_off[ni]..adj_off[ni + 1]] };

        let update_slice_coords = |si: usize,
                                   sl_idx: usize,
                                   grid: &StageGrid,
                                   out: &mut [(f64, f64, usize, usize)]| {
            let num_sl = grid.slices.len().max(1) as f64;
            let u_sl = (sl_idx as f64 + 0.5) / num_sl;
            let slice = &grid.slices[sl_idx];
            let m = slice.len().max(1) as f64;
            for (p_idx, &ni) in slice.iter().enumerate() {
                let u_p = (p_idx as f64 + 0.5) / m;
                let (nx, ny) = if is_bands {
                    if grid.internal_dir == Direction::TD {
                        (u_p, (si as f64) + u_sl)
                    } else {
                        (u_sl, (si as f64) + u_p)
                    }
                } else if grid.internal_dir == Direction::TD {
                    ((si as f64) + u_p, u_sl)
                } else {
                    ((si as f64) + u_sl, u_p)
                };
                out[ni] = (nx, ny, sl_idx, p_idx);
            }
        };
        let mut coords = vec![(0.0, 0.0, 0, 0); nodes.len()];
        for (si, grid) in stage_grids.iter().enumerate() {
            for sl_idx in 0..grid.slices.len() {
                update_slice_coords(si, sl_idx, grid, &mut coords);
            }
        }

        #[inline(always)]
        fn edge_pair_cross(
            ax: f64,
            ay: f64,
            bx: f64,
            by: f64,
            pax: f64,
            pay: f64,
            psl_a: usize,
            st_pa: usize,
            pbx: f64,
            pby: f64,
            psl_b: usize,
            st_pb: usize,
            si: usize,
            axis_is_x: bool,
            is_bands: bool,
        ) -> usize {
            if axis_is_x {
                let a_up = pay < ay - 1e-6;
                let a_dn = pay > ay + 1e-6;
                let b_up = pby < by - 1e-6;
                let b_dn = pby > by + 1e-6;
                if (a_up && b_up) || (a_dn && b_dn) {
                    if pax > pbx + 1e-6 { 2 } else { 0 }
                } else if !is_bands && st_pa != si && st_pb != si {
                    if pax > bx + 1e-6 && pbx < ax - 1e-6 { 2 } else { 0 }
                } else if st_pa == si && st_pb == si && psl_a == psl_b {
                    if pax > pbx + 1e-6 { 1 } else { 0 }
                } else {
                    0
                }
            } else {
                let a_lt = pax < ax - 1e-6;
                let a_rt = pax > ax + 1e-6;
                let b_lt = pbx < bx - 1e-6;
                let b_rt = pbx > bx + 1e-6;
                if (a_lt && b_lt) || (a_rt && b_rt) {
                    if pay > pby + 1e-6 { 2 } else { 0 }
                } else if is_bands && st_pa != si && st_pb != si {
                    if pay > by + 1e-6 && pby < ay - 1e-6 { 2 } else { 0 }
                } else if st_pa == si && st_pb == si && psl_a == psl_b {
                    if pay > pby + 1e-6 { 1 } else { 0 }
                } else {
                    0
                }
            }
        }

        let mut stage_fwd: Vec<Vec<usize>> = Vec::with_capacity(stage_grids.len());
        let mut stage_bwd: Vec<Vec<usize>> = Vec::with_capacity(stage_grids.len());
        for si in 0..stage_grids.len() {
            let mut fwd = vec![0usize; nodes.len()];
            let mut bwd = vec![0usize; nodes.len()];
            for ni in 0..nodes.len() {
                let mut fc = 0usize;
                let mut bc = 0usize;
                for &p in adj_slice(ni) {
                    if stage_of[p] > si {
                        fc += 1;
                    } else if stage_of[p] < si {
                        bc += 1;
                    }
                }
                fwd[ni] = fc;
                bwd[ni] = bc;
            }
            stage_fwd.push(fwd);
            stage_bwd.push(bwd);
        }

        let slice_pair_crossings = |a: usize,
                                    b: usize,
                                    si: usize,
                                    axis_is_x: bool,
                                    coords: &[(f64, f64, usize, usize)]|
         -> usize {
            let (ax, ay, _, _) = coords[a];
            let (bx, by, _, _) = coords[b];
            let mut cross = 0usize;
            let adj_a = adj_slice(a);
            let adj_b = adj_slice(b);
            if !adj_a.is_empty() && !adj_b.is_empty() {
                for &pa in adj_a {
                    if pa == b {
                        continue;
                    }
                    let (pax, pay, psl_a, _) = coords[pa];
                    let st_pa = stage_of[pa];
                    for &pb in adj_b {
                        if pb == a || pb == pa {
                            continue;
                        }
                        let (pbx, pby, psl_b, _) = coords[pb];
                        cross += edge_pair_cross(
                            ax,
                            ay,
                            bx,
                            by,
                            pax,
                            pay,
                            psl_a,
                            st_pa,
                            pbx,
                            pby,
                            psl_b,
                            stage_of[pb],
                            si,
                            axis_is_x,
                            is_bands,
                        );
                    }
                }
            }
            if (axis_is_x && !is_bands) || (!axis_is_x && is_bands) {
                cross += stage_fwd[si][a] + stage_bwd[si][b];
            }
            cross
        };

        let single_rank_stage: Vec<bool> = stages
            .iter()
            .map(|st| {
                st.first()
                    .map(|&f| st.iter().all(|&ni| nodes[ni].rank == nodes[f].rank))
                    .unwrap_or(false)
            })
            .collect();

        let stage_cut_cost =
            |si: usize, grid: &StageGrid, coords: &[(f64, f64, usize, usize)]| -> usize {
                let axis_is_x = grid.internal_dir == Direction::TD;
                let mut cost = 0usize;
                for slice in &grid.slices {
                    for i in 0..slice.len() {
                        for j in (i + 1)..slice.len() {
                            cost += slice_pair_crossings(slice[i], slice[j], si, axis_is_x, coords);
                        }
                    }
                }
                // Cross-slice distance cost inside the stage + adjacent-stage delta
                for sl_idx in 0..grid.slices.len() {
                    for &ni in &grid.slices[sl_idx] {
                        for &peer in adj_slice(ni) {
                            let (nx, ny, _, _) = coords[ni];
                            let (px, py, _, _) = coords[peer];
                            if is_bands {
                                cost += (((nx - px).abs() * 4.0) as usize)
                                    + if stage_of[peer] == si {
                                        ((ny - py).abs() * 2.0) as usize
                                    } else {
                                        0
                                    };
                            } else {
                                cost += (((ny - py).abs() * 4.0) as usize)
                                    + if stage_of[peer] == si {
                                        ((nx - px).abs() * 2.0) as usize
                                    } else {
                                        0
                                    };
                            }
                        }
                    }
                }
                cost
            };

        let sum_node_cross_in_slice = |a: usize,
                                       p_a: usize,
                                       slice: &[usize],
                                       si: usize,
                                       axis_is_x: bool,
                                       coords: &[(f64, f64, usize, usize)],
                                       budget: usize|
         -> usize {
            let mut sum = 0usize;
            let (ax, ay, _, _) = coords[a];
            let adj_a = adj_slice(a);
            let passthrough = (axis_is_x && !is_bands) || (!axis_is_x && is_bands);
            if adj_a.is_empty() {
                if passthrough {
                    for (q, &other) in slice.iter().enumerate() {
                        if q == p_a {
                            continue;
                        }
                        if p_a < q {
                            sum += stage_fwd[si][a] + stage_bwd[si][other];
                        } else {
                            sum += stage_fwd[si][other] + stage_bwd[si][a];
                        }
                        if sum >= budget {
                            return sum;
                        }
                    }
                }
                return sum;
            }
            if adj_a.len() <= 16 {
                let mut a_buf = [(0.0_f64, 0.0_f64, 0usize, 0usize, 0usize); 16];
                for (k, &pa) in adj_a.iter().enumerate() {
                    let (pax, pay, psl_a, _) = coords[pa];
                    a_buf[k] = (pax, pay, psl_a, stage_of[pa], pa);
                }
                let a_info = &a_buf[..adj_a.len()];
                for (q, &other) in slice.iter().enumerate() {
                    if q == p_a {
                        continue;
                    }
                    let a_first = p_a < q;
                    let adj_b = adj_slice(other);
                    if !adj_b.is_empty() {
                        let (bx, by, _, _) = coords[other];
                        if a_first {
                            for &(pax, pay, psl_a, st_pa, pa) in a_info {
                                if pa == other {
                                    continue;
                                }
                                for &pb in adj_b {
                                    if pb == a || pb == pa {
                                        continue;
                                    }
                                    let (pbx, pby, psl_b, _) = coords[pb];
                                    sum += edge_pair_cross(
                                        ax,
                                        ay,
                                        bx,
                                        by,
                                        pax,
                                        pay,
                                        psl_a,
                                        st_pa,
                                        pbx,
                                        pby,
                                        psl_b,
                                        stage_of[pb],
                                        si,
                                        axis_is_x,
                                        is_bands,
                                    );
                                }
                            }
                        } else {
                            for &pb in adj_b {
                                if pb == a {
                                    continue;
                                }
                                let (pbx, pby, psl_b, _) = coords[pb];
                                let st_pb = stage_of[pb];
                                for &(pax, pay, psl_a, st_pa, pa) in a_info {
                                    if pa == other || pa == pb {
                                        continue;
                                    }
                                    sum += edge_pair_cross(
                                        bx,
                                        by,
                                        ax,
                                        ay,
                                        pbx,
                                        pby,
                                        psl_b,
                                        st_pb,
                                        pax,
                                        pay,
                                        psl_a,
                                        st_pa,
                                        si,
                                        axis_is_x,
                                        is_bands,
                                    );
                                }
                            }
                        }
                    }
                    if passthrough {
                        if a_first {
                            sum += stage_fwd[si][a] + stage_bwd[si][other];
                        } else {
                            sum += stage_fwd[si][other] + stage_bwd[si][a];
                        }
                    }
                    if sum >= budget {
                        return sum;
                    }
                }
                return sum;
            }
            for (q, &other) in slice.iter().enumerate() {
                if q == p_a {
                    continue;
                }
                if p_a < q {
                    sum += slice_pair_crossings(a, other, si, axis_is_x, coords);
                } else {
                    sum += slice_pair_crossings(other, a, si, axis_is_x, coords);
                }
                if sum >= budget {
                    return sum;
                }
            }
            sum
        };

        let mut affected_stamp: Vec<u32> = vec![0; nodes.len()];
        let mut cur_aff_stamp: u32 = 0;
        let mut aff_list: Vec<usize> = Vec::with_capacity(16);
        let mut aff_na_cnt: Vec<usize> = vec![0; nodes.len()];
        let mut aff_nb_cnt: Vec<usize> = vec![0; nodes.len()];
        let mut slice_cross_cache: Vec<usize> = vec![usize::MAX; nodes.len()];

        // Compute exact before vs after comparison for swapping na <-> nb across slices in stage si.
        let swap_pair_improves = |si: usize,
                                  grid: &StageGrid,
                                  coords: &mut [(f64, f64, usize, usize)],
                                  sl_a: usize,
                                  p_a: usize,
                                  sl_b: usize,
                                  p_b: usize,
                                  na: usize,
                                  nb: usize,
                                  aff_stamp: &[u32],
                                  aff_nodes: &[usize],
                                  aff_na_cnt: &[usize],
                                  aff_nb_cnt: &[usize],
                                  stamp: u32,
                                  slice_cross_cache: &mut [usize]|
         -> bool {
            let axis_is_x = grid.internal_dir == Direction::TD;
            let ca = coords[na];
            let cb = coords[nb];

            // 1. Edge distance delta (exact O(deg(na) + deg(nb)))
            let mut before_cost: usize = 0;
            let mut after_cost: usize = 0;
            let dist_term = |c1: (f64, f64, usize, usize),
                             c2: (f64, f64, usize, usize),
                             same_stage: bool|
             -> usize {
                if is_bands {
                    (((c1.0 - c2.0).abs() * 4.0) as usize)
                        + if same_stage {
                            ((c1.1 - c2.1).abs() * 2.0) as usize
                        } else {
                            0
                        }
                } else {
                    (((c1.1 - c2.1).abs() * 4.0) as usize)
                        + if same_stage {
                            ((c1.0 - c2.0).abs() * 2.0) as usize
                        } else {
                            0
                        }
                }
            };
            for &peer in adj_slice(na) {
                let same_st = stage_of[peer] == si;
                let mult = if same_st { 2 } else { 1 };
                let c_peer_after = if peer == nb { ca } else { coords[peer] };
                before_cost += mult * dist_term(ca, coords[peer], same_st);
                after_cost += mult * dist_term(cb, c_peer_after, same_st);
            }
            for &peer in adj_slice(nb) {
                let same_st = stage_of[peer] == si;
                let mult = if same_st { 2 } else { 1 };
                let c_peer_after = if peer == na { cb } else { coords[peer] };
                before_cost += mult * dist_term(cb, coords[peer], same_st);
                after_cost += mult * dist_term(ca, c_peer_after, same_st);
            }

            // 2. Pairs {ax, other} where neither is na/nb and at least one is in aff_nodes \ {na, nb}:
            // Computed BEFORE slice scans so slice scans can early-abort on exact budget.
            if aff_nodes.len() > 2 {
                let moved_edge_cross = |u: usize,
                                        v: usize,
                                        p_u: usize,
                                        p_v: usize,
                                        cnt_u_a: usize,
                                        cnt_u_b: usize,
                                        cnt_v_a: usize,
                                        cnt_v_b: usize|
                 -> (usize, usize) {
                    let (ord_u, ord_v, cua, cub, cva, cvb) = if p_u < p_v {
                        (u, v, cnt_u_a, cnt_u_b, cnt_v_a, cnt_v_b)
                    } else {
                        (v, u, cnt_v_a, cnt_v_b, cnt_u_a, cnt_u_b)
                    };
                    let (ux, uy, _, _) = coords[ord_u];
                    let (vx, vy, _, _) = coords[ord_v];
                    let mut b_sum = 0usize;
                    let mut a_sum = 0usize;
                    if cua > 0 || cub > 0 {
                        for &pb in adj_slice(ord_v) {
                            if pb == ord_u {
                                continue;
                            }
                            let st_pb = stage_of[pb];
                            let (pbx_b, pby_b, pslb_b, _) = coords[pb];
                            let (pbx_a, pby_a, pslb_a, _) = if pb == na {
                                cb
                            } else if pb == nb {
                                ca
                            } else {
                                coords[pb]
                            };
                            if cua > 0 && pb != na {
                                b_sum += cua
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, ca.0, ca.1, ca.2, si, pbx_b, pby_b, pslb_b,
                                        st_pb, si, axis_is_x, is_bands,
                                    );
                                a_sum += cua
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, cb.0, cb.1, cb.2, si, pbx_a, pby_a, pslb_a,
                                        st_pb, si, axis_is_x, is_bands,
                                    );
                            }
                            if cub > 0 && pb != nb {
                                b_sum += cub
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, cb.0, cb.1, cb.2, si, pbx_b, pby_b, pslb_b,
                                        st_pb, si, axis_is_x, is_bands,
                                    );
                                a_sum += cub
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, ca.0, ca.1, ca.2, si, pbx_a, pby_a, pslb_a,
                                        st_pb, si, axis_is_x, is_bands,
                                    );
                            }
                        }
                    }
                    if cva > 0 || cvb > 0 {
                        for &pa in adj_slice(ord_u) {
                            if pa == ord_v || pa == na || pa == nb {
                                continue;
                            }
                            let st_pa = stage_of[pa];
                            let (pax, pay, psla, _) = coords[pa];
                            if cva > 0 {
                                b_sum += cva
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, pax, pay, psla, st_pa, ca.0, ca.1, ca.2, si,
                                        si, axis_is_x, is_bands,
                                    );
                                a_sum += cva
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, pax, pay, psla, st_pa, cb.0, cb.1, cb.2, si,
                                        si, axis_is_x, is_bands,
                                    );
                            }
                            if cvb > 0 {
                                b_sum += cvb
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, pax, pay, psla, st_pa, cb.0, cb.1, cb.2, si,
                                        si, axis_is_x, is_bands,
                                    );
                                a_sum += cvb
                                    * edge_pair_cross(
                                        ux, uy, vx, vy, pax, pay, psla, st_pa, ca.0, ca.1, ca.2, si,
                                        si, axis_is_x, is_bands,
                                    );
                            }
                        }
                    }
                    (b_sum, a_sum)
                };

                for &ax in aff_nodes {
                    if ax == na || ax == nb {
                        continue;
                    }
                    let (_, _, sl, p_ax) = coords[ax];
                    let slice = &grid.slices[sl];
                    let c_ax_a = aff_na_cnt[ax];
                    let c_ax_b = aff_nb_cnt[ax];
                    for (q, &other) in slice.iter().enumerate() {
                        if q == p_ax
                            || other == na
                            || other == nb
                            || adj_slice(other).is_empty()
                            || (aff_stamp[other] == stamp && q < p_ax)
                        {
                            continue;
                        }
                        let (c_ot_a, c_ot_b) = if aff_stamp[other] == stamp {
                            (aff_na_cnt[other], aff_nb_cnt[other])
                        } else {
                            (0, 0)
                        };
                        let (db, da) =
                            moved_edge_cross(ax, other, p_ax, q, c_ax_a, c_ax_b, c_ot_a, c_ot_b);
                        before_cost += db;
                        after_cost += da;
                    }
                }
            }

            // 3. Cached before slice crossings for na (in sl_a) and nb (in sl_b)
            let before_na = if slice_cross_cache[na] != usize::MAX {
                slice_cross_cache[na]
            } else {
                let v = sum_node_cross_in_slice(
                    na,
                    p_a,
                    &grid.slices[sl_a],
                    si,
                    axis_is_x,
                    coords,
                    usize::MAX,
                );
                slice_cross_cache[na] = v;
                v
            };
            let before_nb = if slice_cross_cache[nb] != usize::MAX {
                slice_cross_cache[nb]
            } else {
                let v = sum_node_cross_in_slice(
                    nb,
                    p_b,
                    &grid.slices[sl_b],
                    si,
                    axis_is_x,
                    coords,
                    usize::MAX,
                );
                slice_cross_cache[nb] = v;
                v
            };
            before_cost += before_na + before_nb;
            if after_cost >= before_cost {
                return false;
            }

            // 4. After slice crossings with exact early abort
            coords.swap(na, nb);
            after_cost += sum_node_cross_in_slice(
                nb,
                p_a,
                &grid.slices[sl_a],
                si,
                axis_is_x,
                coords,
                before_cost - after_cost,
            );
            if after_cost < before_cost {
                after_cost += sum_node_cross_in_slice(
                    na,
                    p_b,
                    &grid.slices[sl_b],
                    si,
                    axis_is_x,
                    coords,
                    before_cost - after_cost,
                );
            }
            coords.swap(na, nb);

            after_cost < before_cost
        };

        let mut stage_dirty: Vec<bool> = vec![true; stage_grids.len()];
        let mut next_stage_dirty: Vec<bool> = vec![false; stage_grids.len()];

        for sweep in 0..8 {
            let mut any_stage_changed = false;
            next_stage_dirty.fill(false);
            let stage_order: Vec<usize> = if sweep % 2 == 0 {
                (0..stage_grids.len()).collect()
            } else {
                (0..stage_grids.len()).rev().collect()
            };
            for si in stage_order {
                if !stage_dirty[si] {
                    continue;
                }
                let grid = &mut stage_grids[si];
                let axis_is_x = grid.internal_dir == Direction::TD;
                let mut slice_changed = false;
                for sl_idx in 0..grid.slices.len() {
                    if grid.slices[sl_idx].len() < 2 {
                        continue;
                    }
                    let slice_len = grid.slices[sl_idx].len();
                    let mut keyed: Vec<(f64, usize, usize)> = grid.slices[sl_idx]
                        .iter()
                        .enumerate()
                        .map(|(orig_i, &ni)| {
                            let mut w_sum = 0.0_f64;
                            let mut tot_w = 0.0_f64;
                            let (self_x, self_y, _, _) = coords[ni];
                            let self_axis = if axis_is_x { self_x } else { self_y };
                            for &peer in adj_slice(ni) {
                                let (px, py, psl, _) = coords[peer];
                                let peer_axis = if axis_is_x { px } else { py };
                                let w = if stage_of[peer] != si {
                                    1.5
                                } else if psl != sl_idx {
                                    1.2
                                } else {
                                    0.6
                                };
                                w_sum += peer_axis * w;
                                tot_w += w;
                            }
                            let bary = if tot_w > 0.0 {
                                w_sum / tot_w
                            } else {
                                self_axis
                            };
                            (bary, orig_i, ni)
                        })
                        .collect();
                    keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
                    let candidate: Vec<usize> = keyed.into_iter().map(|(_, _, ni)| ni).collect();
                    if candidate != grid.slices[sl_idx] {
                        let cur_cross: usize = (0..slice_len)
                            .flat_map(|i| ((i + 1)..slice_len).map(move |j| (i, j)))
                            .map(|(i, j)| {
                                slice_pair_crossings(
                                    grid.slices[sl_idx][i],
                                    grid.slices[sl_idx][j],
                                    si,
                                    axis_is_x,
                                    &coords,
                                )
                            })
                            .sum();
                        let cand_cross: usize = (0..slice_len)
                            .flat_map(|i| ((i + 1)..slice_len).map(move |j| (i, j)))
                            .map(|(i, j)| {
                                slice_pair_crossings(
                                    candidate[i],
                                    candidate[j],
                                    si,
                                    axis_is_x,
                                    &coords,
                                )
                            })
                            .sum();
                        if cand_cross < cur_cross {
                            grid.slices[sl_idx] = candidate;
                            slice_changed = true;
                        }
                    }
                    // Adjacent-swap polish on strict crossing improvement
                    for _ in 0..slice_len {
                        let mut swapped = false;
                        for i in 0..(slice_len - 1) {
                            let a = grid.slices[sl_idx][i];
                            let b = grid.slices[sl_idx][i + 1];
                            let c_ab = slice_pair_crossings(a, b, si, axis_is_x, &coords);
                            let c_ba = slice_pair_crossings(b, a, si, axis_is_x, &coords);
                            if c_ba < c_ab {
                                grid.slices[sl_idx].swap(i, i + 1);
                                swapped = true;
                                slice_changed = true;
                            }
                        }
                        if !swapped {
                            break;
                        }
                    }
                }
                if slice_changed {
                    any_stage_changed = true;
                    for sl_idx in 0..stage_grids[si].slices.len() {
                        update_slice_coords(si, sl_idx, &stage_grids[si], &mut coords);
                    }
                }

                // For single-rank wrapped stages, allow adjacent equal-rank slices to swap
                if single_rank_stage[si] && stage_grids[si].slices.len() >= 2 {
                    let num_sl = stage_grids[si].slices.len();
                    let mut cur_cost = stage_cut_cost(si, &stage_grids[si], &coords);
                    for sl_idx in 0..(num_sl - 1) {
                        stage_grids[si].slices.swap(sl_idx, sl_idx + 1);
                        update_slice_coords(si, sl_idx, &stage_grids[si], &mut coords);
                        update_slice_coords(si, sl_idx + 1, &stage_grids[si], &mut coords);
                        let after_cost = stage_cut_cost(si, &stage_grids[si], &coords);
                        if after_cost < cur_cost {
                            cur_cost = after_cost;
                            any_stage_changed = true;
                        } else {
                            stage_grids[si].slices.swap(sl_idx, sl_idx + 1);
                            update_slice_coords(si, sl_idx, &stage_grids[si], &mut coords);
                            update_slice_coords(si, sl_idx + 1, &stage_grids[si], &mut coords);
                        }
                    }
                }

                // Allow same-rank nodes inside multi-slice stages to swap across chunks
                let num_sl = stage_grids[si].slices.len();
                if num_sl >= 2 && (nodes.len() < 100 || num_sl < 4 || sweep < 2) {
                    for sl in &stage_grids[si].slices {
                        for &ni in sl {
                            slice_cross_cache[ni] = usize::MAX;
                        }
                    }
                    for sl_a in 0..num_sl {
                        for p_a in 0..stage_grids[si].slices[sl_a].len() {
                            for sl_b in (sl_a + 1)..num_sl {
                                for p_b in 0..stage_grids[si].slices[sl_b].len() {
                                    let na = stage_grids[si].slices[sl_a][p_a];
                                    let nb = stage_grids[si].slices[sl_b][p_b];
                                    if nodes[na].rank != nodes[nb].rank
                                        || (adj_slice(na).is_empty() && adj_slice(nb).is_empty())
                                    {
                                        continue;
                                    }
                                    cur_aff_stamp += 1;
                                    let st = cur_aff_stamp;
                                    aff_list.clear();
                                    affected_stamp[na] = st;
                                    aff_na_cnt[na] = 0;
                                    aff_nb_cnt[na] = 0;
                                    aff_list.push(na);
                                    if na != nb {
                                        affected_stamp[nb] = st;
                                        aff_na_cnt[nb] = 0;
                                        aff_nb_cnt[nb] = 0;
                                        aff_list.push(nb);
                                    }
                                    for &p in adj_slice(na) {
                                        if stage_of[p] == si {
                                            if affected_stamp[p] != st {
                                                affected_stamp[p] = st;
                                                aff_na_cnt[p] = 0;
                                                aff_nb_cnt[p] = 0;
                                                aff_list.push(p);
                                            }
                                            aff_na_cnt[p] += 1;
                                        }
                                    }
                                    for &p in adj_slice(nb) {
                                        if stage_of[p] == si {
                                            if affected_stamp[p] != st {
                                                affected_stamp[p] = st;
                                                aff_na_cnt[p] = 0;
                                                aff_nb_cnt[p] = 0;
                                                aff_list.push(p);
                                            }
                                            aff_nb_cnt[p] += 1;
                                        }
                                    }
                                    if swap_pair_improves(
                                        si,
                                        &stage_grids[si],
                                        &mut coords,
                                        sl_a,
                                        p_a,
                                        sl_b,
                                        p_b,
                                        na,
                                        nb,
                                        &affected_stamp,
                                        &aff_list,
                                        &aff_na_cnt,
                                        &aff_nb_cnt,
                                        st,
                                        &mut slice_cross_cache,
                                    ) {
                                        stage_grids[si].slices[sl_a][p_a] = nb;
                                        stage_grids[si].slices[sl_b][p_b] = na;
                                        coords.swap(na, nb);
                                        for sl in &stage_grids[si].slices {
                                            for &ni in sl {
                                                slice_cross_cache[ni] = usize::MAX;
                                            }
                                        }
                                        any_stage_changed = true;
                                        slice_changed = true;
                                    }
                                }
                            }
                        }
                    }
                }
                if slice_changed || (single_rank_stage[si] && any_stage_changed) {
                    next_stage_dirty[si] = true;
                    if si > 0 {
                        next_stage_dirty[si - 1] = true;
                    }
                    if si + 1 < next_stage_dirty.len() {
                        next_stage_dirty[si + 1] = true;
                    }
                }
            }
            std::mem::swap(&mut stage_dirty, &mut next_stage_dirty);
            if sweep >= 1 && !any_stage_changed {
                break;
            }
        }
    }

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
    // 2-page partitioning of intra-stage skip edges (bands: Bottom vs Top, columns: Right vs Left)
    let mut same_rank_skip_side: BTreeMap<usize, Side> = BTreeMap::new();
    let mut intra_skip_top_counts: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_bot_counts: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_left_counts: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_right_counts: Vec<usize> = vec![0; stages.len()];
    {
        let mut skips_by_stage: Vec<Vec<usize>> = vec![Vec::new(); stages.len()];
        for (bi, be) in band_edges.iter().enumerate() {
            if be.ce.kind == EdgeKind::SameRankNonAdjacent {
                skips_by_stage[stage_of[be.u_idx]].push(bi);
            }
        }
        for (su, list) in skips_by_stage.into_iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let grid = &stage_grids[su];
            let num_sl = grid.slices.len().max(1) as f64;
            let coord_of = |ni: usize| -> f64 {
                let sl = sub_slice_of[ni];
                let p = pos_in_slice_of[ni];
                let m = grid.slices[sl].len().max(1) as f64;
                if is_bands {
                    if grid.internal_dir == Direction::TD {
                        (p as f64 + 0.5) / m
                    } else {
                        (sl as f64 + 0.5) / num_sl
                    }
                } else if grid.internal_dir == Direction::TD {
                    (sl as f64 + 0.5) / num_sl
                } else {
                    (p as f64 + 0.5) / m
                }
            };
            let intervals: Vec<(f64, f64, f64)> = list
                .iter()
                .map(|&bi| {
                    let ui = band_edges[bi].u_idx;
                    let vi = band_edges[bi].v_idx;
                    let a = coord_of(ui);
                    let b = coord_of(vi);
                    let bias = if is_bands {
                        // side 0 = Top, side 1 = Bottom (prefer Bottom unless conflicts require Top)
                        -0.25
                    } else if grid.internal_dir == Direction::TD
                        && pos_in_slice_of[ui] == 0
                        && pos_in_slice_of[vi] == 0
                        && grid.slices.iter().any(|sl| sl.len() > 1)
                    {
                        // side 0 = Left, side 1 = Right
                        0.25
                    } else {
                        -0.25
                    };
                    (a.min(b), a.max(b), bias)
                })
                .collect();
            let chosen = partition_two_page_intervals(&intervals);
            for (k, &bi) in list.iter().enumerate() {
                let s = if is_bands {
                    if chosen[k] == 0 {
                        intra_skip_top_counts[su] += 1;
                        Side::Top
                    } else {
                        intra_skip_bot_counts[su] += 1;
                        Side::Bottom
                    }
                } else if chosen[k] == 0 {
                    intra_skip_left_counts[su] += 1;
                    Side::Left
                } else {
                    intra_skip_right_counts[su] += 1;
                    Side::Right
                };
                same_rank_skip_side.insert(band_edges[bi].ce.idx, s);
            }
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
            let top_skip_pad = if is_bands && intra_skip_top_counts[si] > 0 {
                (intra_skip_top_counts[si] as f64) * intra_track_step + 14.0
            } else {
                0.0
            };
            let bot_skip_pad = if is_bands && intra_skip_bot_counts[si] > 0 {
                (intra_skip_bot_counts[si] as f64) * intra_track_step + 14.0
            } else {
                0.0
            };
            let skip_pad = if is_bands {
                top_skip_pad + bot_skip_pad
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
                    top_skip_pad,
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
                    top_skip_pad,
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
                let mut ry = rect.y + inner_pad_top + d.top_skip_pad;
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
                let base_y = rect.y
                    + inner_pad_top
                    + d.top_skip_pad
                    + round4((d.content_h - d.skip_pad - raw_h) / 2.0);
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
                    kind: PortReqKind::Start,
                    side: Side::Left,
                    peer_pos: n.cy,
                },
            );
        }
    }

    let mut edge_ports: BTreeMap<usize, (Side, Side)> = BTreeMap::new();
    let stage_mid_x = stage_rects[0].x + stage_rects[0].w / 2.0;
    let stage_mid_y = stage_rects[0].y + stage_rects[0].h / 2.0;
    let stage_span_x = stage_rects[0].w.max(1.0);
    let stage_span_y = stage_rects[0].h.max(1.0);

    // Precompute sorted interval-packed intra-stage skip tracks BEFORE port requests
    let mut intra_skip_track_map: BTreeMap<usize, usize> = BTreeMap::new();
    {
        let mut by_stage_side: BTreeMap<(usize, &'static str), Vec<(usize, f64, usize, usize)>> =
            BTreeMap::new();
        for be in &band_edges {
            if be.ce.kind != EdgeKind::SameRankNonAdjacent {
                continue;
            }
            let su = stage_of[be.u_idx];
            let span = if is_bands {
                (nodes[be.u_idx].cx - nodes[be.v_idx].cx).abs()
            } else {
                (nodes[be.u_idx].cy - nodes[be.v_idx].cy).abs()
            };
            let s = same_rank_skip_side
                .get(&be.ce.idx)
                .copied()
                .unwrap_or(if is_bands { Side::Bottom } else { Side::Right });
            by_stage_side
                .entry((su, side_key(s)))
                .or_default()
                .push((be.ce.idx, span, be.u_idx, be.v_idx));
        }
        for (_, mut items) in by_stage_side {
            items.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
            let mut tracks: Vec<Vec<(f64, f64)>> = Vec::new();
            for (ce_idx, _, ui, vi) in items {
                let (a, b) = if is_bands {
                    (nodes[ui].cx.min(nodes[vi].cx), nodes[ui].cx.max(nodes[vi].cx))
                } else {
                    (nodes[ui].cy.min(nodes[vi].cy), nodes[ui].cy.max(nodes[vi].cy))
                };
                let t = tracks
                    .iter()
                    .position(|spans| !spans.iter().any(|&(sa, sb)| a < sb + 4.0 && sa < b + 4.0))
                    .unwrap_or_else(|| {
                        tracks.push(Vec::new());
                        tracks.len() - 1
                    });
                tracks[t].push((a, b));
                intra_skip_track_map.insert(ce_idx, t);
            }
        }
    }

    // Precompute outer bus sides (via 2-page book embedding) and nested track indices BEFORE port requests
    let can_direct_band_bus = |ni: usize, side: Side| -> bool {
        if !is_bands || (side != Side::Left && side != Side::Right) {
            return false;
        }
        let su = stage_of[ni];
        !stages[su].iter().any(|&s| {
            s != ni
                && nodes[s].y + nodes[s].h > nodes[ni].y - 4.0
                && nodes[s].y < nodes[ni].y + nodes[ni].h + 4.0
                && if side == Side::Left {
                    nodes[s].x < nodes[ni].x
                } else {
                    nodes[s].x + nodes[s].w > nodes[ni].x + nodes[ni].w
                }
        })
    };

    let can_direct_col_bus = |ni: usize, side: Side| -> bool {
        if is_bands || (side != Side::Top && side != Side::Bottom) {
            return false;
        }
        let su = stage_of[ni];
        !stages[su].iter().any(|&s| {
            s != ni
                && nodes[s].x + nodes[s].w > nodes[ni].x - 4.0
                && nodes[s].x < nodes[ni].x + nodes[ni].w + 4.0
                && if side == Side::Top {
                    nodes[s].y < nodes[ni].y
                } else {
                    nodes[s].y + nodes[s].h > nodes[ni].y + nodes[ni].h
                }
        })
    };

    let can_col_horiz_wall = |ni: usize, side: Side| -> bool {
        if is_bands || (side != Side::Left && side != Side::Right) {
            return false;
        }
        let su = stage_of[ni];
        !stages[su].iter().any(|&s| {
            s != ni
                && nodes[s].y + nodes[s].h > nodes[ni].y - 4.0
                && nodes[s].y < nodes[ni].y + nodes[ni].h + 4.0
                && if side == Side::Left {
                    nodes[s].x < nodes[ni].x
                } else {
                    nodes[s].x + nodes[s].w > nodes[ni].x + nodes[ni].w
                }
        })
    };

    if !bus_indices.is_empty() {
        let mut bands_bal: isize = 0;
        let mut cols_bal: isize = 0;
        let bus_intervals: Vec<(f64, f64, f64)> = bus_indices
            .iter()
            .map(|&bi| {
                let ui = band_edges[bi].u_idx;
                let vi = band_edges[bi].v_idx;
                let su = stage_of[ui];
                let sv = stage_of[vi];
                let fwd = sv > su;
                if is_bands {
                    let avg_x = (nodes[ui].cx + nodes[vi].cx) / 2.0;
                    // side 0 = Right, side 1 = Left
                    let def_side = if avg_x < stage_mid_x - 8.0 {
                        Side::Left
                    } else if avg_x > stage_mid_x + 8.0 {
                        Side::Right
                    } else if fwd && bands_bal <= 0 {
                        Side::Right
                    } else if !fwd && bands_bal >= 0 {
                        Side::Left
                    } else if bands_bal <= 0 {
                        Side::Right
                    } else {
                        Side::Left
                    };
                    if def_side == Side::Left {
                        bands_bal -= 1;
                    } else {
                        bands_bal += 1;
                    }
                    let d_r = (can_direct_band_bus(ui, Side::Right) as i32)
                        + (can_direct_band_bus(vi, Side::Right) as i32);
                    let d_l = (can_direct_band_bus(ui, Side::Left) as i32)
                        + (can_direct_band_bus(vi, Side::Left) as i32);
                    let direct_bias = ((d_r - d_l) as f64) * 130.0;
                    let pos_bias = if avg_x < stage_mid_x - 8.0 || avg_x > stage_mid_x + 8.0 {
                        ((avg_x - stage_mid_x) / stage_span_x) * 80.0
                    } else if def_side == Side::Right {
                        0.15
                    } else {
                        -0.15
                    };
                    let raw_bias = direct_bias + pos_bias;
                    let bias = if raw_bias.abs() < 0.05 {
                        if def_side == Side::Right { 0.15 } else { -0.15 }
                    } else {
                        raw_bias
                    };
                    (nodes[ui].cy.min(nodes[vi].cy), nodes[ui].cy.max(nodes[vi].cy), bias)
                } else {
                    let avg_y = (nodes[ui].cy + nodes[vi].cy) / 2.0;
                    // side 0 = Top, side 1 = Bottom
                    let def_side = if avg_y < stage_mid_y - 6.0 {
                        Side::Top
                    } else if avg_y > stage_mid_y + 6.0 {
                        Side::Bottom
                    } else if fwd && cols_bal <= 0 {
                        Side::Top
                    } else if !fwd && cols_bal >= 0 {
                        Side::Bottom
                    } else if cols_bal <= 0 {
                        Side::Top
                    } else {
                        Side::Bottom
                    };
                    if def_side == Side::Top {
                        cols_bal -= 1;
                    } else {
                        cols_bal += 1;
                    }
                    let d_t = (can_direct_col_bus(ui, Side::Top) as i32)
                        + (can_direct_col_bus(vi, Side::Top) as i32);
                    let d_b = (can_direct_col_bus(ui, Side::Bottom) as i32)
                        + (can_direct_col_bus(vi, Side::Bottom) as i32);
                    let direct_bias = ((d_t - d_b) as f64) * 130.0;
                    let pos_bias = if avg_y < stage_mid_y - 6.0 || avg_y > stage_mid_y + 6.0 {
                        ((stage_mid_y - avg_y) / stage_span_y) * 80.0
                    } else if def_side == Side::Top {
                        0.15
                    } else {
                        -0.15
                    };
                    let raw_bias = direct_bias + pos_bias;
                    let bias = if raw_bias.abs() < 0.05 {
                        if def_side == Side::Top { 0.15 } else { -0.15 }
                    } else {
                        raw_bias
                    };
                    (nodes[ui].cx.min(nodes[vi].cx), nodes[ui].cx.max(nodes[vi].cx), bias)
                }
            })
            .collect();

        let bus_sides = partition_two_page_intervals(&bus_intervals);
        for (k, &bi) in bus_indices.iter().enumerate() {
            let s = if is_bands {
                if bus_sides[k] == 0 {
                    Side::Right
                } else {
                    Side::Left
                }
            } else if bus_sides[k] == 0 {
                Side::Top
            } else {
                Side::Bottom
            };
            band_edges[bi].ce.bus_side = Some(s);
            let ui = band_edges[bi].u_idx;
            let vi = band_edges[bi].v_idx;
            if is_bands {
                band_edges[bi].ce.bus_direct_from = can_direct_band_bus(ui, s);
                band_edges[bi].ce.bus_direct_to = can_direct_band_bus(vi, s);
            } else {
                band_edges[bi].ce.bus_direct_from = can_direct_col_bus(ui, s);
                band_edges[bi].ce.bus_direct_to = can_direct_col_bus(vi, s);
            }
        }

        let mut sorted_bus = bus_indices.clone();
        sorted_bus.sort_by(|&a, &b| {
            let ca = &band_edges[a].ce;
            let cb = &band_edges[b].ce;
            let da = if is_bands {
                (nodes[band_edges[a].u_idx].cy - nodes[band_edges[a].v_idx].cy).abs()
            } else {
                (nodes[band_edges[a].u_idx].cx - nodes[band_edges[a].v_idx].cx).abs()
            };
            let db = if is_bands {
                (nodes[band_edges[b].u_idx].cy - nodes[band_edges[b].v_idx].cy).abs()
            } else {
                (nodes[band_edges[b].u_idx].cx - nodes[band_edges[b].v_idx].cx).abs()
            };
            (ca.max_r - ca.min_r)
                .cmp(&(cb.max_r - cb.min_r))
                .then_with(|| da.total_cmp(&db))
                .then_with(|| ca.min_r.cmp(&cb.min_r))
                .then_with(|| ca.idx.cmp(&cb.idx))
        });

        let mut side0_tracks: Vec<Vec<(usize, usize)>> = Vec::new();
        let mut side1_tracks: Vec<Vec<(usize, usize)>> = Vec::new();
        for bi in sorted_bus {
            let side = band_edges[bi].ce.bus_side.unwrap_or(Side::Right);
            let is_s0 = if is_bands {
                side != Side::Left
            } else {
                side != Side::Bottom
            };
            let tracks = if is_s0 { &mut side0_tracks } else { &mut side1_tracks };
            let min_r = band_edges[bi].ce.min_r;
            let max_r = band_edges[bi].ce.max_r;
            let t = tracks
                .iter()
                .position(|spans| !spans.iter().any(|&(a, b)| min_r <= b && a <= max_r))
                .unwrap_or_else(|| {
                    tracks.push(Vec::new());
                    tracks.len() - 1
                });
            tracks[t].push((min_r, max_r));
            band_edges[bi].ce.bus_track = Some(t);
        }
    }

    let mut col_bus_exit_wall: BTreeMap<(usize, &'static str), Side> = BTreeMap::new();
    for be in &mut band_edges {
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
                    let side = be.ce.bus_side.unwrap_or(Side::Right);
                    let f_side = if be.ce.bus_direct_from {
                        side
                    } else if su == 0 {
                        Side::Top
                    } else if su + 1 == stages.len() {
                        Side::Bottom
                    } else if fwd {
                        Side::Bottom
                    } else {
                        Side::Top
                    };
                    let t_side = if be.ce.bus_direct_to {
                        side
                    } else if sv == 0 {
                        Side::Top
                    } else if sv + 1 == stages.len() {
                        Side::Bottom
                    } else if fwd {
                        Side::Top
                    } else {
                        Side::Bottom
                    };
                    (f_side, t_side)
                } else {
                    let side = be.ce.bus_side.unwrap_or(Side::Top);
                    let f_side = if be.ce.bus_direct_from {
                        side
                    } else {
                        let pref = if su == 0 {
                            Side::Left
                        } else if su + 1 == stages.len() {
                            Side::Right
                        } else if fwd {
                            Side::Right
                        } else {
                            Side::Left
                        };
                        let opp = if pref == Side::Right { Side::Left } else { Side::Right };
                        if can_col_horiz_wall(ui, pref) {
                            col_bus_exit_wall.insert((be.ce.idx, "out"), pref);
                            pref
                        } else if can_col_horiz_wall(ui, opp) {
                            col_bus_exit_wall.insert((be.ce.idx, "out"), opp);
                            opp
                        } else {
                            side
                        }
                    };
                    let t_side = if be.ce.bus_direct_to {
                        side
                    } else {
                        let pref = if sv == 0 {
                            Side::Left
                        } else if sv + 1 == stages.len() {
                            Side::Right
                        } else if fwd {
                            Side::Left
                        } else {
                            Side::Right
                        };
                        let opp = if pref == Side::Right { Side::Left } else { Side::Right };
                        if can_col_horiz_wall(vi, pref) {
                            col_bus_exit_wall.insert((be.ce.idx, "in"), pref);
                            pref
                        } else if can_col_horiz_wall(vi, opp) {
                            col_bus_exit_wall.insert((be.ce.idx, "in"), opp);
                            opp
                        } else {
                            side
                        }
                    };
                    (f_side, t_side)
                }
            }
            EdgeKind::SelfLoop => unreachable!(),
        };

        edge_ports.insert(be.ce.idx, (from_side, to_side));
        let (u_peer, v_peer) = if be.ce.kind == EdgeKind::Bus && !is_bands {
            let track_f = be.ce.bus_track.unwrap_or(0) as f64;
            let bus_side = be.ce.bus_side.unwrap_or(Side::Top);
            let up = if col_bus_exit_wall.contains_key(&(be.ce.idx, "out")) {
                if bus_side == Side::Top {
                    -10000.0 - track_f * 10.0
                } else {
                    10000.0 + track_f * 10.0
                }
            } else if sv < su {
                -100000.0 + track_f * 100.0
            } else {
                100000.0 - track_f * 100.0
            };
            let vp = if col_bus_exit_wall.contains_key(&(be.ce.idx, "in")) {
                if bus_side == Side::Top {
                    -10000.0 - track_f * 10.0
                } else {
                    10000.0 + track_f * 10.0
                }
            } else if su < sv {
                -100000.0 + track_f * 100.0
            } else {
                100000.0 - track_f * 100.0
            };
            (up, vp)
        } else if be.ce.kind == EdgeKind::Bus && is_bands {
            let track_f = be.ce.bus_track.unwrap_or(0) as f64;
            let side = be.ce.bus_side.unwrap_or(Side::Right);
            let up = if be.ce.bus_direct_from {
                if sv < su {
                    -100000.0 + track_f * 100.0
                } else {
                    100000.0 - track_f * 100.0
                }
            } else if side == Side::Left {
                -10000.0 - track_f * 10.0
            } else {
                10000.0 + track_f * 10.0
            };
            let vp = if be.ce.bus_direct_to {
                if su < sv {
                    -100000.0 + track_f * 100.0
                } else {
                    100000.0 - track_f * 100.0
                }
            } else if side == Side::Left {
                -10000.0 - track_f * 10.0
            } else {
                10000.0 + track_f * 10.0
            };
            (up, vp)
        } else if be.ce.kind == EdgeKind::SameRankNonAdjacent {
            let track_f = intra_skip_track_map.get(&be.ce.idx).copied().unwrap_or(0) as f64;
            let (u_pos, v_pos) = if is_bands {
                (nodes[ui].cx, nodes[vi].cx)
            } else {
                (nodes[ui].cy, nodes[vi].cy)
            };
            let up = if v_pos < u_pos {
                -100000.0 + track_f * 100.0
            } else {
                100000.0 - track_f * 100.0
            };
            let vp = if u_pos < v_pos {
                -100000.0 + track_f * 100.0
            } else {
                100000.0 - track_f * 100.0
            };
            (up, vp)
        } else {
            let up = if from_side == Side::Left || from_side == Side::Right {
                nodes[vi].cy
            } else {
                nodes[vi].cx
            };
            let vp = if to_side == Side::Left || to_side == Side::Right {
                nodes[ui].cy
            } else {
                nodes[ui].cx
            };
            (up, vp)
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

    let mut edge_pc: Vec<[Option<Point>; 2]> = vec![[None, None]; merged_edges.len()];
    let mut start_pc: Vec<Option<Point>> = vec![None; nodes.len()];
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
                PortReqKind::Start => {
                    start_pc[*ni] = Some(coord);
                }
                PortReqKind::Edge { ce_idx, role, .. } => {
                    let r_idx = if *role == "from" { 0 } else { 1 };
                    edge_pc[*ce_idx][r_idx] = Some(coord);
                }
            }
        }
    }

    let node_rects: Vec<Rect> = nodes.iter().map(node_rect).collect();

    let port_clear_on_side = |ni: usize,
                              side: Side,
                              skip_edges: &[(usize, usize)],
                              coord_pos: f64,
                              epc: &[[Option<Point>; 2]],
                              spc: &[Option<Point>]|
     -> bool {
        let Some(&gi) = port_group_idx.get(&(ni, side)) else {
            return true;
        };
        let reqs = &port_groups[gi].1;
        let is_horiz_side = side == Side::Top || side == Side::Bottom;
        for r in reqs {
            let pt_opt = match &r.kind {
                PortReqKind::Start { .. } => spc[ni],
                PortReqKind::Edge { ce_idx, role, .. } => {
                    let r_idx = if *role == "from" { 0 } else { 1 };
                    if skip_edges.iter().any(|&(sc, sr)| sc == *ce_idx && sr == r_idx) {
                        continue;
                    }
                    epc[*ce_idx][r_idx]
                }
            };
            if let Some(pt) = pt_opt {
                let c = if is_horiz_side { pt.x } else { pt.y };
                if (c - coord_pos).abs() < 14.0 {
                    return false;
                }
            }
        }
        true
    };

    let mut straight_snapped_ids: BTreeSet<usize> = BTreeSet::new();
    let mut node_snap_grid = GridIndex::from_rects(&node_rects);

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
    let mut eligible_by_pair: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (pos, &idx) in eligible_indices.iter().enumerate() {
        let be = &band_edges[idx];
        eligible_by_pair
            .entry((be.u_idx, be.v_idx))
            .or_default()
            .push(pos);
    }

    for i in 0..eligible_indices.len() {
        let idx1 = eligible_indices[i];
        let e1_ce_idx = band_edges[idx1].ce.idx;
        if straight_snapped_ids.contains(&e1_ce_idx) {
            continue;
        }
        let u1 = band_edges[idx1].u_idx;
        let v1 = band_edges[idx1].v_idx;
        let found_j = eligible_by_pair.get(&(v1, u1)).and_then(|cands| {
            cands.iter().copied().find(|&j| {
                j > i && !straight_snapped_ids.contains(&band_edges[eligible_indices[j]].ce.idx)
            })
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
        let Some(pf1) = edge_pc[e1_ce_idx][0] else {
            continue;
        };
        let Some(pt1) = edge_pc[e1_ce_idx][1] else {
            continue;
        };
        let Some(pf2) = edge_pc[e2_ce_idx][0] else {
            continue;
        };
        let Some(pt2) = edge_pc[e2_ce_idx][1] else {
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
                let skip_u = [(e1_ce_idx, 0usize), (e2_ce_idx, 1usize)];
                let skip_v = [(e1_ce_idx, 1usize), (e2_ce_idx, 0usize)];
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
                    let clear_nodes = !node_snap_grid.any_seg_pierces_rect(s1, Some(u1), Some(v1), &node_rects, 6.0)
                        && !node_snap_grid.any_seg_pierces_rect(s2, Some(u1), Some(v1), &node_rects, 6.0);
                    if clear_nodes
                        && port_clear_on_side(u1, fs1, &skip_u, c1, &edge_pc, &start_pc)
                        && port_clear_on_side(u1, ts2, &skip_u, c2, &edge_pc, &start_pc)
                        && port_clear_on_side(v1, ts1, &skip_v, c1, &edge_pc, &start_pc)
                        && port_clear_on_side(v1, fs2, &skip_v, c2, &edge_pc, &start_pc)
                    {
                        edge_pc[e1_ce_idx][0].as_mut().unwrap().x = c1;
                        edge_pc[e1_ce_idx][1].as_mut().unwrap().x = c1;
                        edge_pc[e2_ce_idx][0].as_mut().unwrap().x = c2;
                        edge_pc[e2_ce_idx][1].as_mut().unwrap().x = c2;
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
                let skip_u = [(e1_ce_idx, 0usize), (e2_ce_idx, 1usize)];
                let skip_v = [(e1_ce_idx, 1usize), (e2_ce_idx, 0usize)];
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
                    let clear_nodes = !node_snap_grid.any_seg_pierces_rect(s1, Some(u1), Some(v1), &node_rects, 6.0)
                        && !node_snap_grid.any_seg_pierces_rect(s2, Some(u1), Some(v1), &node_rects, 6.0);
                    if clear_nodes
                        && port_clear_on_side(u1, fs1, &skip_u, c1, &edge_pc, &start_pc)
                        && port_clear_on_side(u1, ts2, &skip_u, c2, &edge_pc, &start_pc)
                        && port_clear_on_side(v1, ts1, &skip_v, c1, &edge_pc, &start_pc)
                        && port_clear_on_side(v1, fs2, &skip_v, c2, &edge_pc, &start_pc)
                    {
                        edge_pc[e1_ce_idx][0].as_mut().unwrap().y = c1;
                        edge_pc[e1_ce_idx][1].as_mut().unwrap().y = c1;
                        edge_pc[e2_ce_idx][0].as_mut().unwrap().y = c2;
                        edge_pc[e2_ce_idx][1].as_mut().unwrap().y = c2;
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
            let delta = match (edge_pc[idx][0], edge_pc[idx][1]) {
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
        let Some(p_from) = edge_pc[ce_idx][0] else {
            continue;
        };
        let Some(p_to) = edge_pc[ce_idx][1] else {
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
        let skip_from = [(ce_idx, 0usize)];
        let skip_to = [(ce_idx, 1usize)];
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
                    let clear_nodes = !node_snap_grid.any_seg_pierces_rect(straight_seg, Some(ui), Some(vi), &node_rects, 6.0);
                    if clear_nodes
                        && port_clear_on_side(ui, from_side, &skip_from, snap_x, &edge_pc, &start_pc)
                        && port_clear_on_side(vi, to_side, &skip_to, snap_x, &edge_pc, &start_pc)
                    {
                        edge_pc[ce_idx][0].as_mut().unwrap().x = snap_x;
                        edge_pc[ce_idx][1].as_mut().unwrap().x = snap_x;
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
                    let clear_nodes = !node_snap_grid.any_seg_pierces_rect(straight_seg, Some(ui), Some(vi), &node_rects, 6.0);
                    if clear_nodes
                        && port_clear_on_side(ui, from_side, &skip_from, snap_y, &edge_pc, &start_pc)
                        && port_clear_on_side(vi, to_side, &skip_to, snap_y, &edge_pc, &start_pc)
                    {
                        edge_pc[ce_idx][0].as_mut().unwrap().y = snap_y;
                        edge_pc[ce_idx][1].as_mut().unwrap().y = snap_y;
                        straight_snapped_ids.insert(ce_idx);
                        break;
                    }
                }
            }
        }
    }

    // Order tracks in a corridor/gutter using exact Manhattan pairwise crossing minimization.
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
        let near_side = if horiz_gutter {
            Side::Bottom
        } else {
            Side::Right
        };
        let far_side = if horiz_gutter { Side::Top } else { Side::Left };
        struct TrackEdgeGeom {
            near_c: Option<f64>,
            far_c: Option<f64>,
            bar_lo: f64,
            bar_hi: f64,
        }
        let geoms: Vec<TrackEdgeGeom> = base
            .iter()
            .map(|&bi| {
                let idx = band_edges[bi].ce.idx;
                let pf = edge_pc[idx][0].unwrap();
                let pt = edge_pc[idx][1].unwrap();
                let (fs, ts) = edge_ports[&idx];
                let cf = if horiz_gutter { pf.x } else { pf.y };
                let ct = if horiz_gutter { pt.x } else { pt.y };
                let near_c = if fs == near_side {
                    Some(cf)
                } else if ts == near_side {
                    Some(ct)
                } else {
                    None
                };
                let far_c = if fs == far_side {
                    Some(cf)
                } else if ts == far_side {
                    Some(ct)
                } else {
                    None
                };
                TrackEdgeGeom {
                    near_c,
                    far_c,
                    bar_lo: cf.min(ct),
                    bar_hi: cf.max(ct),
                }
            })
            .collect();

        // Exact crossing + stem-overlap cost when edge i's track is placed BEFORE (nearer near_side) edge j's track
        let pair_cost = |i: usize, j: usize| -> i64 {
            let mut cost = 0i64;
            let gi = &geoms[i];
            let gj = &geoms[j];
            if let Some(fc) = gi.far_c {
                if fc > gj.bar_lo + 1.0 && fc < gj.bar_hi - 1.0 {
                    cost += 10;
                }
            }
            if let Some(nc) = gj.near_c {
                if nc > gi.bar_lo + 1.0 && nc < gi.bar_hi - 1.0 {
                    cost += 10;
                }
            }
            if let (Some(fi), Some(nj)) = (gi.far_c, gj.near_c) {
                if (fi - nj).abs() < 12.0 {
                    cost += 100;
                }
            }
            if let (Some(ni), Some(fj)) = (gi.near_c, gj.far_c) {
                if (ni - fj).abs() < 12.0 {
                    cost -= 5;
                }
            }
            cost
        };

        // Initial topological ordering respecting near-before-far
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut indeg: Vec<usize> = vec![0; n];
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                if let (Some(nc), Some(fc)) = (geoms[i].near_c, geoms[j].far_c) {
                    if (nc - fc).abs() < 12.0 {
                        adj[i].push(j);
                        indeg[j] += 1;
                    }
                }
            }
        }
        let mut perm = Vec::with_capacity(n);
        let mut used = vec![false; n];
        while perm.len() < n {
            let pick = (0..n)
                .find(|&i| !used[i] && indeg[i] == 0)
                .unwrap_or_else(|| used.iter().position(|&u| !u).unwrap());
            used[pick] = true;
            perm.push(pick);
            for &nxt in &adj[pick] {
                indeg[nxt] -= 1;
            }
        }

        // Adjacent swap refinement minimizing exact total pairwise cost
        for _ in 0..8 {
            let mut improved = false;
            for k in 0..(n - 1) {
                let a = perm[k];
                let b = perm[k + 1];
                if pair_cost(b, a) < pair_cost(a, b) {
                    perm.swap(k, k + 1);
                    improved = true;
                }
            }
            if !improved {
                break;
            }
        }
        perm.into_iter().map(|idx| base[idx]).collect()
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

    // Track-aware port slot permutation on node faces to avoid self-crossing fan-outs
    {
        let mut track_lookup: BTreeMap<usize, f64> = BTreeMap::new();
        for (&k, &v) in &corridor_tracks {
            track_lookup.insert(k, v);
        }
        for (&k, &v) in &intra_gutter_tracks {
            track_lookup.insert(k, v);
        }
        for ((_, side), reqs) in &port_groups {
            let is_horiz_side = *side == Side::Top || *side == Side::Bottom;
            let mut items: Vec<(usize, &'static str, f64, f64, f64)> = Vec::new();
            for req in reqs {
                if let PortReqKind::Edge { ce_idx, role } = req.kind {
                    if straight_snapped_ids.contains(&ce_idx) {
                        continue;
                    }
                    let Some(&tk) = track_lookup.get(&ce_idx) else {
                        continue;
                    };
                    let self_idx = if role == "from" { 0 } else { 1 };
                    let other_idx = 1 - self_idx;
                    let p_self = edge_pc[ce_idx][self_idx].unwrap();
                    let p_other = edge_pc[ce_idx][other_idx].unwrap();
                    let cur_pos = if is_horiz_side { p_self.x } else { p_self.y };
                    let other_pos = if is_horiz_side { p_other.x } else { p_other.y };
                    items.push((ce_idx, role, cur_pos, other_pos, tk));
                }
            }
            if items.len() < 2 {
                continue;
            }
            let slots: Vec<f64> = {
                let mut s: Vec<f64> = items.iter().map(|x| x.2).collect();
                s.sort_by(f64::total_cmp);
                s
            };
            let is_near_wall = *side == Side::Bottom || *side == Side::Right;
            // Count if edge A using slot sA crosses edge B using slot sB just outside the node wall
            let port_pair_cross = |sa: f64, oa: f64, ta: f64, sb: f64, ob: f64, tb: f64| -> i64 {
                let mut cross = 0i64;
                // A's leg from node wall to ta intersects B's bar [min(sb,ob), max(sb,ob)] at tb?
                let a_hits_b = (if is_near_wall { tb < ta } else { tb > ta })
                    && sa > sb.min(ob) + 0.5
                    && sa < sb.max(ob) - 0.5;
                let b_hits_a = (if is_near_wall { ta < tb } else { ta > tb })
                    && sb > sa.min(oa) + 0.5
                    && sb < sa.max(oa) - 0.5;
                if a_hits_b {
                    cross += 1;
                }
                if b_hits_a {
                    cross += 1;
                }
                // Also penalize moving against peer direction
                cross * 10 + if (sa < sb) != (oa < ob) { 1 } else { 0 }
            };
            items.sort_by(|a, b| a.2.total_cmp(&b.2));
            let mut perm: Vec<usize> = (0..items.len()).collect();
            for _ in 0..6 {
                let mut changed = false;
                for i in 0..(perm.len() - 1) {
                    let ia = perm[i];
                    let ib = perm[i + 1];
                    let cur = port_pair_cross(
                        slots[i], items[ia].3, items[ia].4, slots[i + 1], items[ib].3, items[ib].4,
                    );
                    let swp = port_pair_cross(
                        slots[i], items[ib].3, items[ib].4, slots[i + 1], items[ia].3, items[ia].4,
                    );
                    if swp < cur {
                        perm.swap(i, i + 1);
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
            for (slot_idx, &item_idx) in perm.iter().enumerate() {
                let (ce_idx, role, _, _, _) = items[item_idx];
                let r_idx = if role == "from" { 0 } else { 1 };
                if let Some(pt) = edge_pc[ce_idx][r_idx].as_mut() {
                    if is_horiz_side {
                        pt.x = slots[slot_idx];
                    } else {
                        pt.y = slots[slot_idx];
                    }
                }
            }
        }
    }

    let bus_track_step = if density == LayoutDensity::Compact {
        26.0
    } else {
        30.0
    };
    let mut bus_coord_map: BTreeMap<usize, f64> = BTreeMap::new();

    let cmp_bus = |&a: &usize, &b: &usize| -> std::cmp::Ordering {
        let ca = &band_edges[a].ce;
        let cb = &band_edges[b].ce;
        (ca.max_r - ca.min_r)
            .cmp(&(cb.max_r - cb.min_r))
            .then_with(|| ca.min_r.cmp(&cb.min_r))
            .then_with(|| ca.idx.cmp(&cb.idx))
    };

    if is_bands {
        let right_base = stage_rects[0].x + stage_rects[0].w + 28.0;
        let left_base = stage_rects[0].x - 28.0;
        let mut right_bus: Vec<usize> = bus_indices
            .iter()
            .copied()
            .filter(|&bi| band_edges[bi].ce.bus_side != Some(Side::Left))
            .collect();
        let mut left_bus: Vec<usize> = bus_indices
            .iter()
            .copied()
            .filter(|&bi| band_edges[bi].ce.bus_side == Some(Side::Left))
            .collect();
        right_bus.sort_by(cmp_bus);
        left_bus.sort_by(cmp_bus);

        // Use precomputed nested bus tracks when available
        let mut pack_side_tracks = |list: Vec<usize>, base: f64, sign: f64| {
            for bi in list {
                let t = band_edges[bi].ce.bus_track.unwrap_or(0);
                let x_bus = round4(base + sign * (t as f64) * bus_track_step);
                let fwd = stage_of[band_edges[bi].v_idx] > stage_of[band_edges[bi].u_idx];
                let ce = &mut band_edges[bi].ce;
                bus_coord_map.insert(ce.idx, x_bus);
                ce.bus_axis_coord = Some(x_bus);
                ce.long_dir = Some(if fwd { LongDir::Down } else { LongDir::Up });
            }
        };
        pack_side_tracks(right_bus, right_base, 1.0);
        pack_side_tracks(left_bus, left_base, -1.0);
    } else {
        let top_base = stage_rects[0].y - 28.0;
        let bot_base = stage_rects[0].y + stage_rects[0].h + 28.0;
        let mut top_bus: Vec<usize> = bus_indices
            .iter()
            .copied()
            .filter(|&bi| band_edges[bi].ce.bus_side != Some(Side::Bottom))
            .collect();
        let mut bot_bus: Vec<usize> = bus_indices
            .iter()
            .copied()
            .filter(|&bi| band_edges[bi].ce.bus_side == Some(Side::Bottom))
            .collect();
        top_bus.sort_by(cmp_bus);
        bot_bus.sort_by(cmp_bus);

        let mut pack_side_tracks = |list: Vec<usize>, base: f64, sign: f64| {
            for bi in list {
                let t = band_edges[bi].ce.bus_track.unwrap_or(0);
                let y_bus = round4(base + sign * (t as f64) * bus_track_step);
                let fwd = stage_of[band_edges[bi].v_idx] > stage_of[band_edges[bi].u_idx];
                let ce = &mut band_edges[bi].ce;
                bus_coord_map.insert(ce.idx, y_bus);
                ce.bus_axis_coord = Some(y_bus);
                ce.long_dir = Some(if fwd { LongDir::Right } else { LongDir::Left });
            }
        };
        pack_side_tracks(top_bus, top_base, -1.0);
        pack_side_tracks(bot_bus, bot_base, 1.0);
    }

    // Helper to detour around sibling nodes inside a 2D stage grid using 2D span-aware collision intervals
    let mut stage_detour_counter: Vec<usize> = vec![0; stages.len()];
    let mut used_detour_lanes: Vec<Vec<SpanSlot>> = vec![Vec::new(); stages.len()];
    let mut used_detour_gaps: Vec<Vec<SpanSlot>> = vec![Vec::new(); stages.len()];

    for be in &band_edges {
        if let Some(&gp) = intra_gutter_tracks.get(&be.ce.idx) {
            let si = stage_of[be.u_idx];
            let pf = edge_pc[be.ce.idx][0].unwrap();
            let pt = edge_pc[be.ce.idx][1].unwrap();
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
            if let Some(pf) = edge_pc[be.ce.idx][0] {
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
            if let Some(pt) = edge_pc[be.ce.idx][1] {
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
        let stage_members = &stages[stage_idx];
        let grid = &stage_grids[stage_idx];
        let sl_idx = sub_slice_of[node_idx];

        if is_bands {
            let seg = Seg {
                x1: p_start.x,
                y1: p_start.y,
                x2: p_start.x,
                y2: toward_end,
            };
            let blockers: Vec<&LayoutNode> = stage_members
                .iter()
                .copied()
                .filter(|&s| s != node_idx && seg_intersects_rect(seg, node_rects[s], 6.0))
                .map(|s| &nodes[s])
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
                    && !stage_members.iter().any(|&s| {
                        s != node_idx
                            && seg_intersects_rect(
                                Seg {
                                    x1: p_start.x,
                                    y1: p_start.y,
                                    x2: p_start.x,
                                    y2: gy,
                                },
                                node_rects[s],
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
            let mut sorted_blockers: Vec<&LayoutNode> = stage_members
                .iter()
                .copied()
                .filter(|&s| {
                    s != node_idx && (nodes[s].y + nodes[s].h).min(max_y) > nodes[s].y.max(min_y)
                })
                .map(|s| &nodes[s])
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
                !stage_members.iter().any(|&s| {
                    s != node_idx
                        && (seg_intersects_rect(
                            Seg {
                                x1: p_start.x,
                                y1: gy,
                                x2: cx,
                                y2: gy,
                            },
                            node_rects[s],
                            4.0,
                        ) || seg_intersects_rect(
                            Seg {
                                x1: cx,
                                y1: gy,
                                x2: cx,
                                y2: toward_end,
                            },
                            node_rects[s],
                            4.0,
                        ))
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
        let blockers: Vec<&LayoutNode> = stage_members
            .iter()
            .copied()
            .filter(|&s| s != node_idx && seg_intersects_rect(seg, node_rects[s], 6.0))
            .map(|s| &nodes[s])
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
                && !stage_members.iter().any(|&s| {
                    s != node_idx
                        && seg_intersects_rect(
                            Seg {
                                x1: p_start.x,
                                y1: p_start.y,
                                x2: gx,
                                y2: p_start.y,
                            },
                            node_rects[s],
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
        let mut sorted_blockers: Vec<&LayoutNode> = stage_members
            .iter()
            .copied()
            .filter(|&s| {
                s != node_idx && (nodes[s].x + nodes[s].w).min(max_x) > nodes[s].x.max(min_x)
            })
            .map(|s| &nodes[s])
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
            !stage_members.iter().any(|&s| {
                s != node_idx
                    && (seg_intersects_rect(
                        Seg {
                            x1: gx,
                            y1: p_start.y,
                            x2: gx,
                            y2: cy,
                        },
                        node_rects[s],
                        4.0,
                    ) || seg_intersects_rect(
                        Seg {
                            x1: gx,
                            y1: cy,
                            x2: toward_end,
                            y2: cy,
                        },
                        node_rects[s],
                        4.0,
                    ))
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

    // Precompute ordered interval-packed corridor bus stub Y coordinates for non-direct bands buses
    let mut band_bus_stub_y: BTreeMap<(usize, &'static str), f64> = BTreeMap::new();
    if is_bands {
        #[derive(Clone, Copy)]
        struct StubReq {
            ce_idx: usize,
            role: &'static str,
            side: Side,
            bus_track: usize,
            ex_x: f64,
            bus_x: f64,
        }
        let mut strips: BTreeMap<isize, (f64, f64, Vec<StubReq>)> = BTreeMap::new();
        for be in &band_edges {
            if be.ce.kind != EdgeKind::Bus {
                continue;
            }
            let su = stage_of[be.u_idx];
            let sv = stage_of[be.v_idx];
            let fwd = sv > su;
            let bus_side = be.ce.bus_side.unwrap_or(Side::Right);
            let bus_track = be.ce.bus_track.unwrap_or(0);
            let bus_x = bus_coord_map[&be.ce.idx];
            if !be.ce.bus_direct_from {
                let p_from = edge_pc[be.ce.idx][0].unwrap();
                let (strip_id, base_y, dir_sign) = if su == 0 {
                    (-1, stage_rects[0].y - 12.0, -1.0)
                } else if su + 1 == stages.len() {
                    ((stages.len() as isize) * 2, stage_rects[su].y + stage_rects[su].h + 12.0, 1.0)
                } else if fwd {
                    ((su as isize) * 2, stage_rects[su].y + stage_rects[su].h + 12.0, 1.0)
                } else {
                    (((su - 1) as isize) * 2 + 1, stage_rects[su].y - 12.0, -1.0)
                };
                strips
                    .entry(strip_id)
                    .or_insert_with(|| (base_y, dir_sign, Vec::new()))
                    .2
                    .push(StubReq {
                        ce_idx: be.ce.idx,
                        role: "out",
                        side: bus_side,
                        bus_track,
                        ex_x: p_from.x,
                        bus_x,
                    });
            }
            if !be.ce.bus_direct_to {
                let p_to = edge_pc[be.ce.idx][1].unwrap();
                let (strip_id, base_y, dir_sign) = if sv == 0 {
                    (-1, stage_rects[0].y - 12.0, -1.0)
                } else if sv + 1 == stages.len() {
                    ((stages.len() as isize) * 2, stage_rects[sv].y + stage_rects[sv].h + 12.0, 1.0)
                } else if fwd {
                    (((sv - 1) as isize) * 2 + 1, stage_rects[sv].y - 12.0, -1.0)
                } else {
                    ((sv as isize) * 2, stage_rects[sv].y + stage_rects[sv].h + 12.0, 1.0)
                };
                strips
                    .entry(strip_id)
                    .or_insert_with(|| (base_y, dir_sign, Vec::new()))
                    .2
                    .push(StubReq {
                        ce_idx: be.ce.idx,
                        role: "in",
                        side: bus_side,
                        bus_track,
                        ex_x: p_to.x,
                        bus_x,
                    });
            }
        }
        for (_, (base_y, dir_sign, items)) in strips {
            let mut lefts: Vec<StubReq> =
                items.iter().copied().filter(|s| s.side == Side::Left).collect();
            let mut rights: Vec<StubReq> =
                items.iter().copied().filter(|s| s.side != Side::Left).collect();
            lefts.sort_by(|a, b| {
                b.bus_track
                    .cmp(&a.bus_track)
                    .then_with(|| a.ex_x.total_cmp(&b.ex_x))
                    .then_with(|| a.ce_idx.cmp(&b.ce_idx))
            });
            rights.sort_by(|a, b| {
                b.bus_track
                    .cmp(&a.bus_track)
                    .then_with(|| b.ex_x.total_cmp(&a.ex_x))
                    .then_with(|| a.ce_idx.cmp(&b.ce_idx))
            });
            let mut rows: Vec<Vec<(f64, f64)>> = Vec::new();
            for st in lefts.into_iter().chain(rights.into_iter()) {
                let lo = st.ex_x.min(st.bus_x);
                let hi = st.ex_x.max(st.bus_x);
                let r = rows
                    .iter()
                    .position(|spans| !spans.iter().any(|&(a, b)| lo <= b + 6.0 && a <= hi + 6.0))
                    .unwrap_or_else(|| {
                        rows.push(Vec::new());
                        rows.len() - 1
                    });
                rows[r].push((lo, hi));
                band_bus_stub_y.insert(
                    (st.ce_idx, st.role),
                    round4(base_y + dir_sign * (r as f64) * 14.0),
                );
            }
        }
    }

    // Precompute ordered interval-packed vertical bus stub X coordinates for non-direct columns buses
    let mut col_bus_stub_x: BTreeMap<(usize, &'static str), f64> = BTreeMap::new();
    if !is_bands {
        #[derive(Clone, Copy)]
        struct ColStubReq {
            ce_idx: usize,
            role: &'static str,
            bus_side: Side,
            bus_track: usize,
            ex_y: f64,
            bus_y: f64,
        }
        let mut wall_strips: BTreeMap<(usize, &'static str), (f64, f64, Vec<ColStubReq>)> =
            BTreeMap::new();
        for be in &band_edges {
            if be.ce.kind != EdgeKind::Bus {
                continue;
            }
            let su = stage_of[be.u_idx];
            let sv = stage_of[be.v_idx];
            let bus_side = be.ce.bus_side.unwrap_or(Side::Top);
            let bus_track = be.ce.bus_track.unwrap_or(0);
            let bus_y = bus_coord_map[&be.ce.idx];
            if !be.ce.bus_direct_from {
                let p_from = edge_pc[be.ce.idx][0].unwrap();
                let wall = col_bus_exit_wall
                    .get(&(be.ce.idx, "out"))
                    .copied()
                    .unwrap_or(if su == 0 { Side::Left } else { Side::Right });
                let (base_x, sign) = if wall == Side::Left {
                    (stage_rects[su].x - 12.0, -1.0)
                } else {
                    (stage_rects[su].x + stage_rects[su].w + 12.0, 1.0)
                };
                wall_strips
                    .entry((su, side_key(wall)))
                    .or_insert_with(|| (base_x, sign, Vec::new()))
                    .2
                    .push(ColStubReq {
                        ce_idx: be.ce.idx,
                        role: "out",
                        bus_side,
                        bus_track,
                        ex_y: p_from.y,
                        bus_y,
                    });
            }
            if !be.ce.bus_direct_to {
                let p_to = edge_pc[be.ce.idx][1].unwrap();
                let wall = col_bus_exit_wall
                    .get(&(be.ce.idx, "in"))
                    .copied()
                    .unwrap_or(if sv + 1 == stages.len() { Side::Right } else { Side::Left });
                let (base_x, sign) = if wall == Side::Left {
                    (stage_rects[sv].x - 12.0, -1.0)
                } else {
                    (stage_rects[sv].x + stage_rects[sv].w + 12.0, 1.0)
                };
                wall_strips
                    .entry((sv, side_key(wall)))
                    .or_insert_with(|| (base_x, sign, Vec::new()))
                    .2
                    .push(ColStubReq {
                        ce_idx: be.ce.idx,
                        role: "in",
                        bus_side,
                        bus_track,
                        ex_y: p_to.y,
                        bus_y,
                    });
            }
        }
        for (_, (base_x, sign, items)) in wall_strips {
            let mut tops: Vec<ColStubReq> = items
                .iter()
                .copied()
                .filter(|s| s.bus_side == Side::Top)
                .collect();
            let mut bots: Vec<ColStubReq> = items
                .iter()
                .copied()
                .filter(|s| s.bus_side != Side::Top)
                .collect();
            tops.sort_by(|a, b| {
                b.bus_track
                    .cmp(&a.bus_track)
                    .then_with(|| a.ex_y.total_cmp(&b.ex_y))
                    .then_with(|| a.ce_idx.cmp(&b.ce_idx))
            });
            bots.sort_by(|a, b| {
                b.bus_track
                    .cmp(&a.bus_track)
                    .then_with(|| b.ex_y.total_cmp(&a.ex_y))
                    .then_with(|| a.ce_idx.cmp(&b.ce_idx))
            });
            let mut cols: Vec<Vec<(f64, f64)>> = Vec::new();
            for st in tops.into_iter().chain(bots.into_iter()) {
                let lo = st.ex_y.min(st.bus_y);
                let hi = st.ex_y.max(st.bus_y);
                let r = cols
                    .iter()
                    .position(|spans| !spans.iter().any(|&(a, b)| lo <= b + 6.0 && a <= hi + 6.0))
                    .unwrap_or_else(|| {
                        cols.push(Vec::new());
                        cols.len() - 1
                    });
                cols[r].push((lo, hi));
                col_bus_stub_x.insert(
                    (st.ce_idx, st.role),
                    round4(base_x + sign * (r as f64) * 14.0),
                );
            }
        }
    }

    // Unified physical strip counters for bus entry/exit stubs
    let mut corridor_top_stub_used: Vec<usize> = vec![0; num_corridors];
    let mut corridor_bot_stub_used: Vec<usize> = vec![0; num_corridors];
    let mut outer_top_stub_used = 0usize;
    let mut outer_bot_stub_used = 0usize;
    let mut col_right_stub_used: Vec<usize> = vec![0; stages.len()];
    let mut col_left_stub_used: Vec<usize> = vec![0; stages.len()];

    let mut intra_skip_counter: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_top_counter: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_left_counter: Vec<usize> = vec![0; stages.len()];
    let mut intra_skip_right_counter: Vec<usize> = vec![0; stages.len()];
    let stage_bounds: Vec<(f64, f64, f64, f64)> = stages
        .iter()
        .map(|st| {
            let mut min_l = f64::INFINITY;
            let mut min_t = f64::INFINITY;
            let mut max_r = f64::NEG_INFINITY;
            let mut max_b = f64::NEG_INFINITY;
            for &ni in st {
                let r = node_rects[ni];
                min_l = min_l.min(r.x);
                min_t = min_t.min(r.y);
                max_r = max_r.max(r.x + r.w);
                max_b = max_b.max(r.y + r.h);
            }
            (min_l, min_t, max_r, max_b)
        })
        .collect();
    let mut routes: Vec<EdgeRoute> = Vec::with_capacity(band_edges.len());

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
                .find(|&cx| port_clear_on_side(ui, Side::Top, &[], cx, &edge_pc, &start_pc))
                .unwrap_or(sx_cands[0]);
            let ry_cands: Vec<f64> = [12.0, 20.0, 28.0, n.h - 12.0]
                .into_iter()
                .map(|off| round4((n.y + n.h - 10.0).min((n.y + 10.0).max(n.y + off))))
                .collect();
            let ry = ry_cands
                .iter()
                .copied()
                .find(|&cy| port_clear_on_side(ui, Side::Right, &[], cy, &edge_pc, &start_pc))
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
            let p_from = edge_pc[ce.idx][0].unwrap();
            let p_to = edge_pc[ce.idx][1].unwrap();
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
                    let (stage_min_left, stage_min_top, stage_max_right, stage_max_bottom) =
                        stage_bounds[su];

                    if is_bands {
                        let skip_side = same_rank_skip_side
                            .get(&ce.idx)
                            .copied()
                            .unwrap_or(Side::Bottom);
                        let track = intra_skip_track_map
                            .get(&ce.idx)
                            .copied()
                            .unwrap_or_else(|| {
                                if skip_side == Side::Top {
                                    let k = intra_skip_top_counter[su];
                                    intra_skip_top_counter[su] += 1;
                                    k
                                } else {
                                    let k = intra_skip_counter[su];
                                    intra_skip_counter[su] += 1;
                                    k
                                }
                            }) as f64;
                        let lane_y = if skip_side == Side::Top {
                            round4(
                                (sr.y + inner_pad_top - 4.0)
                                    .max(stage_min_top - 16.0 - track * intra_track_step),
                            )
                        } else {
                            round4(
                                (sr.y + sr.h - 6.0)
                                    .min(stage_max_bottom + 16.0 + track * intra_track_step),
                            )
                        };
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
                        let track = intra_skip_track_map
                            .get(&ce.idx)
                            .copied()
                            .unwrap_or_else(|| {
                                let k = intra_skip_left_counter[su];
                                intra_skip_left_counter[su] += 1;
                                k
                            }) as f64;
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
                        let track = intra_skip_track_map
                            .get(&ce.idx)
                            .copied()
                            .unwrap_or_else(|| {
                                let k = intra_skip_right_counter[su];
                                intra_skip_right_counter[su] += 1;
                                k
                            }) as f64;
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
                        let mut out = vec![p_from];
                        if ce.bus_direct_from {
                            out.push(Point {
                                x: bus_coord,
                                y: p_from.y,
                            });
                        } else {
                            let y_out = band_bus_stub_y
                                .get(&(ce.idx, "out"))
                                .copied()
                                .unwrap_or_else(|| {
                                    if fwd {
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
                                    }
                                });
                            let (ex_pts, ex_coord) =
                                clear_stage_exit(ui, p_from, y_out, su, Some(bus_coord));
                            out.extend(ex_pts);
                            out.push(Point {
                                x: ex_coord,
                                y: y_out,
                            });
                            out.push(Point {
                                x: bus_coord,
                                y: y_out,
                            });
                        }

                        if ce.bus_direct_to {
                            out.push(Point {
                                x: bus_coord,
                                y: p_to.y,
                            });
                        } else {
                            let y_in = band_bus_stub_y
                                .get(&(ce.idx, "in"))
                                .copied()
                                .unwrap_or_else(|| {
                                    if fwd {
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
                                    }
                                });
                            let (mut en_pts, en_coord) =
                                clear_stage_exit(vi, p_to, y_in, sv, Some(bus_coord));
                            en_pts.reverse();
                            out.push(Point {
                                x: bus_coord,
                                y: y_in,
                            });
                            out.push(Point {
                                x: en_coord,
                                y: y_in,
                            });
                            out.extend(en_pts);
                        }
                        out.push(p_to);
                        out
                    } else {
                        let out_wall = col_bus_exit_wall.contains_key(&(ce.idx, "out"));
                        let in_wall = col_bus_exit_wall.contains_key(&(ce.idx, "in"));
                        let u_blocked = !ce.bus_direct_from && !out_wall && stages[su].iter().filter(|&&s| s != ui).any(|&s| {
                            seg_intersects_rect(
                                Seg {
                                    x1: p_from.x,
                                    y1: p_from.y,
                                    x2: p_from.x,
                                    y2: bus_coord,
                                },
                                node_rects[s],
                                6.0,
                            )
                        });
                        let v_blocked = !ce.bus_direct_to && !in_wall && stages[sv].iter().filter(|&&s| s != vi).any(|&s| {
                            seg_intersects_rect(
                                Seg {
                                    x1: p_to.x,
                                    y1: p_to.y,
                                    x2: p_to.x,
                                    y2: bus_coord,
                                },
                                node_rects[s],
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
                        let x_u = if ce.bus_direct_from {
                            p_from.x
                        } else if out_wall {
                            col_bus_stub_x
                                .get(&(ce.idx, "out"))
                                .copied()
                                .unwrap_or_else(|| round4(sr_u.x + sr_u.w + 12.0))
                        } else if u_blocked {
                            col_bus_stub_x
                                .get(&(ce.idx, "out"))
                                .copied()
                                .unwrap_or_else(|| round4(sr_u.x + sr_u.w + 12.0 + (out_stub as f64) * 14.0))
                        } else {
                            p_from.x
                        };
                        let x_v = if ce.bus_direct_to {
                            p_to.x
                        } else if in_wall {
                            col_bus_stub_x
                                .get(&(ce.idx, "in"))
                                .copied()
                                .unwrap_or_else(|| round4(sr_v.x - 12.0))
                        } else if v_blocked {
                            col_bus_stub_x
                                .get(&(ce.idx, "in"))
                                .copied()
                                .unwrap_or_else(|| round4(sr_v.x - 12.0 - (in_stub as f64) * 14.0))
                        } else {
                            p_to.x
                        };
                        let step_out_y = fwd_dir_y(p_from.y, bus_coord, u_blocked, out_stub);
                        let step_in_y = fwd_dir_y(p_to.y, bus_coord, v_blocked, in_stub);
                        let mut out = vec![p_from];
                        if out_wall {
                            out.push(Point {
                                x: x_u,
                                y: p_from.y,
                            });
                        } else if u_blocked {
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
                        if in_wall {
                            out.push(Point {
                                x: x_v,
                                y: p_to.y,
                            });
                        } else if v_blocked {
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
        r.ce.is_long_edge = r.ce.kind == EdgeKind::Bus && path_len >= 380.0;
        if r.ce.is_long_edge && r.ce.short_label.is_some() && r.ce.badge_list.is_empty() {
            r.ce.pill_w = ceil4(r.ce.pill_w + 12.0);
        }
    }

    let _ = side_key;
    finalize_section(EmitParams {
        section,
        section_index,
        slug_prefix,
        theme: options.theme,
        profile: options.profile,
        dir: Direction::LR,
        bus_axis: if is_bands { BusAxis::X } else { BusAxis::Y },
        density,
        edge_style,
        motion: options.motion,
        all_nodes: nodes,
        zone_frames,
        max_zone_depth: 0,
        routes,
        start_pc,
        margin_x,
        margin_top,
    })
}
