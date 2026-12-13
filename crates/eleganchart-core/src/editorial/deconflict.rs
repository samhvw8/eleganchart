use std::collections::HashMap;

use super::geometry::{round4, segments_of};
pub(super) use super::layout_util::{
    is_horiz_seg, is_vert_seg, node_rect, seg_eq, seg_len, segs_collinear_overlap, segs_cross,
};
use super::route_polish::segments_of_into;
use super::layout_util::{
    build_node_index_and_rects, changed_segs_bbox, route_endpoint_indices, segs_bbox, GridIndex,
    SegGrid,
};
use super::types::{EdgeRoute, LayoutNode, Point, Rect, Seg};

pub(super) fn clean_points_into(points: &[Point], pts: &mut Vec<Point>) {
    pts.clear();
    pts.reserve(points.len());
    for &p in points {
        let rp = Point {
            x: round4(p.x),
            y: round4(p.y),
        };
        if let Some(&prev) = pts.last() {
            if (prev.x - rp.x).abs() < 0.05 && (prev.y - rp.y).abs() < 0.05 {
                continue;
            }
        }
        if pts.len() >= 2 {
            let a = pts[pts.len() - 2];
            let b = pts[pts.len() - 1];
            let same_x = (a.x - b.x).abs() < 0.05 && (b.x - rp.x).abs() < 0.05;
            let same_y = (a.y - b.y).abs() < 0.05 && (b.y - rp.y).abs() < 0.05;
            let mono_x = (b.x - a.x) * (rp.x - b.x) >= -1e-6;
            let mono_y = (b.y - a.y) * (rp.y - b.y) >= -1e-6;
            if (same_x && mono_y) || (same_y && mono_x) {
                let last = pts.len() - 1;
                pts[last] = rp;
                continue;
            }
        }
        pts.push(rp);
    }
}

pub(super) fn clean_points(points: &[Point]) -> Vec<Point> {
    let mut pts = Vec::new();
    clean_points_into(points, &mut pts);
    pts
}

fn build_shifted_segment_pts_into(
    pts: &[Point],
    seg_k: usize,
    delta: f64,
    scratch: &mut Vec<Point>,
    out_clean: &mut Vec<Point>,
) -> bool {
    if seg_k + 1 >= pts.len() {
        return false;
    }
    let a = pts[seg_k];
    let b = pts[seg_k + 1];
    let horiz = (a.y - b.y).abs() < 0.25 && (a.x - b.x).abs() > 0.5;
    let vert = (a.x - b.x).abs() < 0.25 && (a.y - b.y).abs() > 0.5;
    if !horiz && !vert {
        return false;
    }

    let is_start = seg_k == 0;
    let is_end = seg_k + 2 == pts.len();
    let len = (b.x - a.x).hypot(b.y - a.y);
    let stub = 3.5_f64.min((len - 1.5).max(0.5) * 0.35);

    scratch.clear();
    if !is_start && !is_end {
        scratch.extend_from_slice(pts);
        if horiz {
            scratch[seg_k].y = round4(a.y + delta);
            scratch[seg_k + 1].y = round4(b.y + delta);
        } else {
            scratch[seg_k].x = round4(a.x + delta);
            scratch[seg_k + 1].x = round4(b.x + delta);
        }
        clean_points_into(scratch, out_clean);
        return true;
    }

    if len <= 4.0 {
        return false;
    }

    scratch.reserve(pts.len() + 4);
    scratch.extend_from_slice(&pts[..seg_k]);
    if horiz {
        let dir = if b.x >= a.x { 1.0 } else { -1.0 };
        let y_shift = round4(a.y + delta);
        scratch.push(a);
        if is_start {
            let sx = round4(a.x + dir * stub);
            scratch.push(Point { x: sx, y: a.y });
            scratch.push(Point { x: sx, y: y_shift });
        } else {
            scratch.push(Point {
                x: a.x,
                y: y_shift,
            });
        }
        if is_end {
            let ex = round4(b.x - dir * stub);
            scratch.push(Point { x: ex, y: y_shift });
            scratch.push(Point { x: ex, y: b.y });
        } else {
            scratch.push(Point {
                x: b.x,
                y: y_shift,
            });
        }
        scratch.push(b);
    } else {
        let dir = if b.y >= a.y { 1.0 } else { -1.0 };
        let x_shift = round4(a.x + delta);
        scratch.push(a);
        if is_start {
            let sy = round4(a.y + dir * stub);
            scratch.push(Point { x: a.x, y: sy });
            scratch.push(Point { x: x_shift, y: sy });
        } else {
            scratch.push(Point {
                x: x_shift,
                y: a.y,
            });
        }
        if is_end {
            let ey = round4(b.y - dir * stub);
            scratch.push(Point { x: x_shift, y: ey });
            scratch.push(Point { x: b.x, y: ey });
        } else {
            scratch.push(Point {
                x: x_shift,
                y: b.y,
            });
        }
        scratch.push(b);
    }
    scratch.extend_from_slice(&pts[(seg_k + 2)..]);
    clean_points_into(scratch, out_clean);
    true
}

pub(crate) fn build_detour_around_hits(
    pts: &[Point],
    seg_k: usize,
    hits: &[Rect],
    u_idx: Option<usize>,
    v_idx: Option<usize>,
    node_rects: &[Rect],
    node_grid: &mut GridIndex,
    pad: f64,
    max_allowed_pierces: usize,
) -> Option<Vec<Point>> {
    if seg_k + 1 >= pts.len() || hits.is_empty() {
        return None;
    }
    let a = pts[seg_k];
    let b = pts[seg_k + 1];
    let horiz = (a.y - b.y).abs() < 0.25 && (a.x - b.x).abs() > 0.5;
    let vert = (a.x - b.x).abs() < 0.25 && (a.y - b.y).abs() > 0.5;
    if !horiz && !vert {
        return None;
    }

    let mut bx1 = f64::INFINITY;
    let mut by1 = f64::INFINITY;
    let mut bx2 = f64::NEG_INFINITY;
    let mut by2 = f64::NEG_INFINITY;
    for r in hits {
        bx1 = bx1.min(r.x);
        by1 = by1.min(r.y);
        bx2 = bx2.max(r.x + r.w);
        by2 = by2.max(r.y + r.h);
    }

    let is_start = seg_k == 0;
    let is_end = seg_k + 2 == pts.len();
    let len = (b.x - a.x).hypot(b.y - a.y);
    let stub = 3.5_f64.min((len - 1.0).max(0.5) * 0.3);

    if horiz {
        let dir = if b.x >= a.x { 1.0 } else { -1.0 };
        let enter_x = if is_start {
            let base = if dir > 0.0 {
                (bx1 - 8.0).max(a.x + stub)
            } else {
                (bx2 + 8.0).min(a.x - stub)
            };
            round4(base)
        } else {
            let base = if dir > 0.0 {
                (bx1 - 8.0).max(a.x)
            } else {
                (bx2 + 8.0).min(a.x)
            };
            round4(base)
        };
        let exit_x = if is_end {
            let base = if dir > 0.0 {
                (bx2 + 8.0).min(b.x - stub)
            } else {
                (bx1 - 8.0).max(b.x + stub)
            };
            round4(base)
        } else {
            let base = if dir > 0.0 {
                (bx2 + 8.0).min(b.x)
            } else {
                (bx1 - 8.0).max(b.x)
            };
            round4(base)
        };

        let seg_min_x = a.x.min(b.x);
        let seg_max_x = a.x.max(b.x);
        let mut env_y1 = by1;
        let mut env_y2 = by2;
        for (ni, r) in node_rects.iter().enumerate() {
            if Some(ni) == u_idx || Some(ni) == v_idx || r.w <= 0.0 || r.h <= 0.0 {
                continue;
            }
            if r.x + r.w > seg_min_x - 4.0 && r.x < seg_max_x + 4.0 {
                env_y1 = env_y1.min(r.y);
                env_y2 = env_y2.max(r.y + r.h);
            }
        }
        let mut cands = Vec::with_capacity(26);
        for step in [8.0, 16.0, 26.0, 40.0, 60.0, 90.0, 130.0, 180.0, 240.0, 320.0, 420.0] {
            cands.push(round4(by1 - step));
            cands.push(round4(by2 + step));
        }
        cands.push(round4(env_y1 - 16.0));
        cands.push(round4(env_y1 - 32.0));
        cands.push(round4(env_y2 + 16.0));
        cands.push(round4(env_y2 + 32.0));
        cands.sort_by(|y1, y2| (y1 - a.y).abs().total_cmp(&(y2 - a.y).abs()));
        cands.dedup();
        let mut best: Option<(usize, Vec<Point>)> = None;
        for det_y in cands {
            let mut out = Vec::with_capacity(pts.len() + 4);
            out.extend_from_slice(&pts[..=seg_k]);
            out.push(Point { x: enter_x, y: a.y });
            out.push(Point {
                x: enter_x,
                y: det_y,
            });
            out.push(Point {
                x: exit_x,
                y: det_y,
            });
            out.push(Point { x: exit_x, y: b.y });
            out.extend_from_slice(&pts[(seg_k + 1)..]);
            let cleaned = clean_points(&out);
            let pierces =
                node_grid.count_pts_piercing_rects(&cleaned, u_idx, v_idx, node_rects, pad);
            if pierces == 0 {
                return Some(cleaned);
            }
            if pierces <= max_allowed_pierces
                && best.as_ref().is_none_or(|(bp, _)| pierces < *bp)
            {
                best = Some((pierces, cleaned));
            }
        }
        return best.map(|(_, v)| v);
    } else {
        let dir = if b.y >= a.y { 1.0 } else { -1.0 };
        let enter_y = if is_start {
            let base = if dir > 0.0 {
                (by1 - 8.0).max(a.y + stub)
            } else {
                (by2 + 8.0).min(a.y - stub)
            };
            round4(base)
        } else {
            let base = if dir > 0.0 {
                (by1 - 8.0).max(a.y)
            } else {
                (by2 + 8.0).min(a.y)
            };
            round4(base)
        };
        let exit_y = if is_end {
            let base = if dir > 0.0 {
                (by2 + 8.0).min(b.y - stub)
            } else {
                (by1 - 8.0).max(b.y + stub)
            };
            round4(base)
        } else {
            let base = if dir > 0.0 {
                (by2 + 8.0).min(b.y)
            } else {
                (by1 - 8.0).max(b.y)
            };
            round4(base)
        };

        let seg_min_y = a.y.min(b.y);
        let seg_max_y = a.y.max(b.y);
        let mut env_x1 = bx1;
        let mut env_x2 = bx2;
        for (ni, r) in node_rects.iter().enumerate() {
            if Some(ni) == u_idx || Some(ni) == v_idx || r.w <= 0.0 || r.h <= 0.0 {
                continue;
            }
            if r.y + r.h > seg_min_y - 4.0 && r.y < seg_max_y + 4.0 {
                env_x1 = env_x1.min(r.x);
                env_x2 = env_x2.max(r.x + r.w);
            }
        }
        let mut cands = Vec::with_capacity(26);
        for step in [8.0, 16.0, 26.0, 40.0, 60.0, 90.0, 130.0, 180.0, 240.0, 320.0, 420.0] {
            cands.push(round4(bx1 - step));
            cands.push(round4(bx2 + step));
        }
        cands.push(round4(env_x1 - 16.0));
        cands.push(round4(env_x1 - 32.0));
        cands.push(round4(env_x2 + 16.0));
        cands.push(round4(env_x2 + 32.0));
        cands.sort_by(|x1, x2| (x1 - a.x).abs().total_cmp(&(x2 - a.x).abs()));
        cands.dedup();
        let mut best: Option<(usize, Vec<Point>)> = None;
        for det_x in cands {
            let mut out = Vec::with_capacity(pts.len() + 4);
            out.extend_from_slice(&pts[..=seg_k]);
            out.push(Point { x: a.x, y: enter_y });
            out.push(Point {
                x: det_x,
                y: enter_y,
            });
            out.push(Point {
                x: det_x,
                y: exit_y,
            });
            out.push(Point { x: b.x, y: exit_y });
            out.extend_from_slice(&pts[(seg_k + 1)..]);
            let cleaned = clean_points(&out);
            let pierces =
                node_grid.count_pts_piercing_rects(&cleaned, u_idx, v_idx, node_rects, pad);
            if pierces == 0 {
                return Some(cleaned);
            }
            if pierces <= max_allowed_pierces
                && best.as_ref().is_none_or(|(bp, _)| pierces < *bp)
            {
                best = Some((pierces, cleaned));
            }
        }
        return best.map(|(_, v)| v);
    }
}

pub fn deconflict_routes(routes: &mut [EdgeRoute], nodes: &[LayoutNode]) {
    if routes.is_empty() || nodes.is_empty() {
        return;
    }

    let (node_idx, node_rects) = build_node_index_and_rects(nodes);
    let ep_indices = route_endpoint_indices(routes, &node_idx);
    let mut all_segs: Vec<Vec<Seg>> = routes.iter().map(|r| segments_of(&r.pts)).collect();
    let mut route_bboxes: Vec<Rect> = all_segs.iter().map(|s| segs_bbox(s)).collect();
    let mut node_grid = GridIndex::from_rects(&node_rects);
    let mut seg_grid = SegGrid::from_all_segs(&all_segs, &route_bboxes);

    deconflict_routes_with_state(
        routes,
        &node_rects,
        &ep_indices,
        &mut all_segs,
        &mut route_bboxes,
        &mut node_grid,
        &mut seg_grid,
    );
}

pub(super) fn deconflict_routes_with_state(
    routes: &mut [EdgeRoute],
    node_rects: &[Rect],
    ep_indices: &[(Option<usize>, Option<usize>)],
    all_segs: &mut [Vec<Seg>],
    route_bboxes: &mut [Rect],
    node_grid: &mut GridIndex,
    seg_grid: &mut SegGrid,
) {
    if routes.is_empty() || node_rects.is_empty() {
        return;
    }

    let shift_offsets: &[f64] = &[
        6.0, -6.0, 12.0, -12.0, 18.0, -18.0, 24.0, -24.0, 30.0, -30.0, 38.0, -38.0, 46.0, -46.0,
        56.0, -56.0, 68.0, -68.0, 84.0, -84.0, 104.0, -104.0, 128.0, -128.0,
    ];

    let mut ov_cands: Vec<(usize, usize, usize)> = Vec::with_capacity(16);
    let mut cand_scratch: Vec<Point> = Vec::with_capacity(16);
    let mut cand_buf: Vec<Point> = Vec::with_capacity(16);
    let mut dirty_pass_a: Vec<usize> = Vec::new();

    let mut pass_a_any_changed = false;
    let mut hits_buf: Vec<Rect> = Vec::with_capacity(8);
    // Pass A: eliminate all non-endpoint foreign node piercings
    for _pass in 0..12 {
        for ri in dirty_pass_a.drain(..) {
            all_segs[ri] = segments_of(&routes[ri].pts);
            route_bboxes[ri] = segs_bbox(&all_segs[ri]);
            seg_grid.update_route(ri, &all_segs[ri]);
        }
        let mut changed = false;
        for ri in 0..routes.len() {
            let (u_idx, v_idx) = ep_indices[ri];
            let orig_pierces =
                node_grid.count_pts_piercing_rects(&routes[ri].pts, u_idx, v_idx, &node_rects, 0.5);
            if orig_pierces == 0 {
                continue;
            }
            let base_pts = clean_points(&routes[ri].pts);
            let segs = segments_of(&base_pts);
            for (seg_k, &s) in segs.iter().enumerate() {
                node_grid.collect_seg_piercing_rects(s, u_idx, v_idx, &node_rects, 0.5, &mut hits_buf);
                if hits_buf.is_empty() {
                    continue;
                }
                let mut chosen: Option<Vec<Point>> = None;
                let mut best_rank: (usize, usize) = (usize::MAX, usize::MAX);
                for &d in shift_offsets {
                    if !build_shifted_segment_pts_into(
                        &base_pts,
                        seg_k,
                        d,
                        &mut cand_scratch,
                        &mut cand_buf,
                    ) {
                        continue;
                    }
                    let new_pierces = node_grid.count_pts_piercing_rects(
                        &cand_buf,
                        u_idx,
                        v_idx,
                        &node_rects,
                        0.5,
                    );
                    if new_pierces >= orig_pierces {
                        continue;
                    }
                    let ov_pen = if seg_grid.has_overlap_pts(&cand_buf, ri, usize::MAX) {
                        1000
                    } else {
                        0
                    };
                    let cc = ov_pen + seg_grid.cross_count_pts(&cand_buf, ri, usize::MAX);
                    let rank = (new_pierces, cc);
                    if rank < best_rank {
                        best_rank = rank;
                        chosen = Some(cand_buf.clone());
                        if rank == (0, 0) {
                            break;
                        }
                    }
                }
                if chosen.is_none() {
                    let max_p = orig_pierces.saturating_sub(1);
                    chosen = build_detour_around_hits(
                        &base_pts,
                        seg_k,
                        &hits_buf,
                        u_idx,
                        v_idx,
                        node_rects,
                        node_grid,
                        0.5,
                        max_p,
                    )
                    .or_else(|| {
                        build_detour_around_hits(
                            &base_pts,
                            seg_k,
                            &hits_buf,
                            u_idx,
                            v_idx,
                            node_rects,
                            node_grid,
                            -1.5,
                            max_p,
                        )
                    });
                }
                if let Some(new_pts) = chosen {
                    routes[ri].pts = new_pts;
                    dirty_pass_a.push(ri);
                    changed = true;
                    pass_a_any_changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }

    if pass_a_any_changed {
        // Sync cleaned points once before Pass B
        for ri in 0..routes.len() {
            routes[ri].pts = clean_points(&routes[ri].pts);
            all_segs[ri] = segments_of(&routes[ri].pts);
            route_bboxes[ri] = segs_bbox(&all_segs[ri]);
        }
        *seg_grid = SegGrid::from_all_segs(all_segs, route_bboxes);
    }

    let mut route_ver: Vec<u32> = vec![0; routes.len()];
    let mut route_no_ov: Vec<bool> = vec![false; routes.len()];
    let mut route_epoch: Vec<u32> = vec![0; routes.len()];
    let mut route_epoch_valid: Vec<bool> = vec![false; routes.len()];
    let mut last_fail: HashMap<(usize, usize, usize, usize), (u32, u32, u32)> = HashMap::new();

    // Pass B: eliminate all collinear overlaps between distinct routes without restarting at i=0
    for _pass in 0..32 {
        let mut changed = false;
        for i in 0..routes.len() {
            if route_no_ov[i] {
                continue;
            }
            let box_i = route_bboxes[i];
            if box_i.w < 0.0 {
                route_no_ov[i] = true;
                continue;
            }
            seg_grid.collect_collinear_overlaps_for_route(i, &all_segs[i], &mut ov_cands);
            if ov_cands.is_empty() {
                route_no_ov[i] = true;
                continue;
            }
            let mut fixed_this_route = false;
            for idx_pos in 0..ov_cands.len() {
                let (j, sa_k, sb_k) = ov_cands[idx_pos];
                if sa_k >= all_segs[i].len() || sb_k >= all_segs[j].len() {
                    continue;
                }
                let sa = all_segs[i][sa_k];
                let sb = all_segs[j][sb_k];
                if !route_epoch_valid[i] {
                    route_epoch[i] = seg_grid.max_cell_ver(box_i, 132.0);
                    route_epoch_valid[i] = true;
                }
                if !route_epoch_valid[j] {
                    route_epoch[j] = seg_grid.max_cell_ver(route_bboxes[j], 132.0);
                    route_epoch_valid[j] = true;
                }
                let local_epoch = route_epoch[i].max(route_epoch[j]);
                if last_fail.get(&(i, sa_k, j, sb_k))
                    == Some(&(route_ver[i], route_ver[j], local_epoch))
                {
                    continue;
                }

                let i_interior = sa_k > 0 && sa_k + 2 < routes[i].pts.len();
                let j_interior = sb_k > 0 && sb_k + 2 < routes[j].pts.len();
                let la = seg_len(sa);
                let lb = seg_len(sb);

                let order = if i_interior != j_interior {
                    if i_interior {
                        [(i, sa_k), (j, sb_k)]
                    } else {
                        [(j, sb_k), (i, sa_k)]
                    }
                } else if la <= lb {
                    [(i, sa_k), (j, sb_k)]
                } else {
                    [(j, sb_k), (i, sa_k)]
                };

                for (target_idx, seg_k) in order {
                    let (u_idx, v_idx) = ep_indices[target_idx];
                    let mut best_cand: Option<Vec<Point>> = None;
                    let mut best_cross = usize::MAX;
                    let mut cand_segs: Vec<Seg> = Vec::with_capacity(16);
                    let base_segs = &all_segs[target_idx];
                    let u_pref = seg_k.saturating_sub(3);
                    let u_suff_start = (seg_k + 3).min(base_segs.len());
                    let u_suff_len = base_segs.len() - u_suff_start;
                    let has_untouched = base_segs.len() > 5 && (u_pref > 0 || u_suff_len > 0);
                    let mut untouched_segs: Vec<Seg> = Vec::new();
                    if has_untouched {
                        untouched_segs.extend_from_slice(&base_segs[..u_pref]);
                        untouched_segs.extend_from_slice(&base_segs[u_suff_start..]);
                        if node_grid.any_segs_pierce_rect(
                            &untouched_segs,
                            u_idx,
                            v_idx,
                            node_rects,
                            0.5,
                        ) || seg_grid.has_overlap_segs(&untouched_segs, target_idx, usize::MAX)
                        {
                            continue;
                        }
                    }
                    let mut untouched_cross: Option<usize> = None;
                    for &d in shift_offsets {
                        if d.abs() > 24.0 && best_cand.is_some() {
                            break;
                        }
                        if !build_shifted_segment_pts_into(
                            &routes[target_idx].pts,
                            seg_k,
                            d,
                            &mut cand_scratch,
                            &mut cand_buf,
                        ) {
                            continue;
                        }
                        segments_of_into(&cand_buf, &mut cand_segs);
                        let matched_untouched = has_untouched
                            && cand_segs.len() >= u_pref + u_suff_len
                            && cand_segs[..u_pref]
                                .iter()
                                .zip(&base_segs[..u_pref])
                                .all(|(&a, &b)| seg_eq(a, b))
                            && cand_segs[(cand_segs.len() - u_suff_len)..]
                                .iter()
                                .zip(&base_segs[u_suff_start..])
                                .all(|(&a, &b)| seg_eq(a, b));
                        if matched_untouched {
                            let mid = &cand_segs[u_pref..(cand_segs.len() - u_suff_len)];
                            if node_grid.any_segs_pierce_rect(mid, u_idx, v_idx, node_rects, 0.5)
                            {
                                continue;
                            }
                            if seg_grid.has_overlap_segs(mid, target_idx, usize::MAX) {
                                continue;
                            }
                            if best_cross == 0 {
                                break;
                            }
                            let u_cross = *untouched_cross.get_or_insert_with(|| {
                                seg_grid.cross_count_segs(&untouched_segs, target_idx, usize::MAX)
                            });
                            if u_cross >= best_cross {
                                continue;
                            }
                            let diff_cross = seg_grid.cross_count_segs_capped(
                                mid,
                                target_idx,
                                usize::MAX,
                                best_cross - 1 - u_cross,
                            );
                            let cc = u_cross + diff_cross;
                            if cc < best_cross {
                                best_cross = cc;
                                best_cand = Some(cand_buf.clone());
                                if cc == 0 {
                                    break;
                                }
                            }
                        } else {
                            if node_grid.any_segs_pierce_rect(
                                &cand_segs,
                                u_idx,
                                v_idx,
                                node_rects,
                                0.5,
                            ) {
                                continue;
                            }
                            if seg_grid.has_overlap_segs(&cand_segs, target_idx, usize::MAX) {
                                continue;
                            }
                            if best_cross == 0 {
                                break;
                            }
                            let cc = seg_grid.cross_count_segs_capped(
                                &cand_segs,
                                target_idx,
                                usize::MAX,
                                best_cross - 1,
                            );
                            if cc < best_cross {
                                best_cross = cc;
                                best_cand = Some(cand_buf.clone());
                                if cc == 0 {
                                    break;
                                }
                            }
                        }
                    }
                    if let Some(new_pts) = best_cand {
                        let cleaned = clean_points(&new_pts);
                        let new_segs = segments_of(&cleaned);
                        let diff_box = changed_segs_bbox(&all_segs[target_idx], &new_segs);
                        let new_box = segs_bbox(&new_segs);
                        all_segs[target_idx] = new_segs;
                        route_bboxes[target_idx] = new_box;
                        routes[target_idx].pts = cleaned;
                        seg_grid.update_route(target_idx, &all_segs[target_idx]);
                        seg_grid.bump_box(diff_box, 4.0);
                        seg_grid.mark_routes_near_segs(
                            &all_segs[target_idx],
                            3.0,
                            &mut route_no_ov,
                            false,
                        );
                        route_no_ov[target_idx] = false;
                        route_no_ov[i] = false;
                        route_ver[target_idx] += 1;
                        seg_grid.invalidate_valid_near(
                            diff_box,
                            4.0,
                            route_bboxes,
                            132.0,
                            &mut route_epoch_valid,
                        );
                        route_epoch_valid[target_idx] = false;
                        changed = true;
                        fixed_this_route = true;
                        break;
                    }
                }
                if fixed_this_route {
                    break;
                }
                last_fail.insert(
                    (i, sa_k, j, sb_k),
                    (route_ver[i], route_ver[j], local_epoch),
                );
            }
        }
        if !changed {
            break;
        }
    }

    // Pass C: simplify degenerate/collinear midpoints and sync route segments
    for (ri, r) in routes.iter_mut().enumerate() {
        clean_points_into(&r.pts, &mut cand_buf);
        let pts_changed = cand_buf.len() != r.pts.len()
            || r.pts
                .iter()
                .zip(cand_buf.iter())
                .any(|(a, b)| a.x != b.x || a.y != b.y);
        if pts_changed {
            r.pts.clear();
            r.pts.extend_from_slice(&cand_buf);
            all_segs[ri] = segments_of(&r.pts);
            route_bboxes[ri] = segs_bbox(&all_segs[ri]);
            seg_grid.update_route(ri, &all_segs[ri]);
        }
        r.segments.clone_from(&all_segs[ri]);
    }
}
