use std::collections::{BTreeMap, HashMap};

use super::deconflict::{clean_points, clean_points_into, is_horiz_seg, is_vert_seg, node_rect, seg_len, segs_collinear_overlap, segs_cross};
use super::geometry::{round4, seg_intersects_rect};
use super::layout_util::{
    bbox_overlaps, build_node_index_and_rects, changed_segs_bbox, route_endpoint_indices,
    seg_eq, segs_bbox, GridIndex, SegGrid,
};
use super::types::{EdgeKind, EdgeRoute, EditorialNodeShape, LayoutNode, Point, Rect, Seg, Side};

#[inline]
fn take_exact_track_seg(segs: &mut Vec<Seg>, horiz: bool, coord: f64, lo: f64, hi: f64) -> Option<Seg> {
    let pos = segs.iter().position(|&s| {
        if horiz {
            s.y1 == s.y2
                && (s.y1 - coord).abs() < 1e-6
                && (s.x1.min(s.x2) - lo).abs() < 1e-6
                && (s.x1.max(s.x2) - hi).abs() < 1e-6
        } else {
            s.x1 == s.x2
                && (s.x1 - coord).abs() < 1e-6
                && (s.y1.min(s.y2) - lo).abs() < 1e-6
                && (s.y1.max(s.y2) - hi).abs() < 1e-6
        }
    })?;
    Some(segs.swap_remove(pos))
}

fn dir_sign(a: Point, b: Point) -> (i8, i8) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let sx = if dx.abs() < 0.25 {
        0
    } else if dx > 0.0 {
        1
    } else {
        -1
    };
    let sy = if dy.abs() < 0.25 {
        0
    } else if dy > 0.0 {
        1
    } else {
        -1
    };
    (sx, sy)
}

fn all_segs_orthogonal(segs: &[Seg]) -> bool {
    if segs.is_empty() {
        return false;
    }
    for i in 0..segs.len() {
        let h = is_horiz_seg(segs[i]);
        let v = is_vert_seg(segs[i]);
        if !h && !v {
            return false;
        }
        if i > 0 {
            let prev_h = is_horiz_seg(segs[i - 1]);
            if h == prev_h {
                return false;
            }
        }
    }
    true
}

fn wire_len(segs: &[Seg]) -> f64 {
    segs.iter().map(|&s| seg_len(s)).sum()
}

fn preserves_terminals(orig: &[Point], cand: &[Point], min_stub: f64) -> bool {
    if orig.len() < 2 || cand.len() < 2 {
        return false;
    }
    let o_last = orig.len() - 1;
    let c_last = cand.len() - 1;
    if dir_sign(cand[0], cand[1]) != dir_sign(orig[0], orig[1]) {
        return false;
    }
    if dir_sign(cand[c_last - 1], cand[c_last]) != dir_sign(orig[o_last - 1], orig[o_last]) {
        return false;
    }
    #[inline(always)]
    fn pt_dist(a: Point, b: Point) -> f64 {
        let dx = (b.x - a.x).abs();
        let dy = (b.y - a.y).abs();
        if dx == 0.0 {
            dy
        } else if dy == 0.0 {
            dx
        } else {
            dx.hypot(dy)
        }
    }
    let start_len = pt_dist(cand[0], cand[1]);
    let end_len = pt_dist(cand[c_last - 1], cand[c_last]);
    start_len >= min_stub && end_len >= min_stub
}

fn interior_pierces_endpoints_segs(segs: &[Seg], u_rect: Rect, v_rect: Rect) -> bool {
    if segs.len() <= 2 {
        return false;
    }
    for &s in &segs[1..(segs.len() - 1)] {
        if (u_rect.w > 0.0 && u_rect.h > 0.0 && seg_intersects_rect(s, u_rect, -0.5))
            || (v_rect.w > 0.0 && v_rect.h > 0.0 && seg_intersects_rect(s, v_rect, -0.5))
        {
            return true;
        }
    }
    false
}

pub(super) fn segments_of_into(pts: &[Point], out: &mut Vec<Seg>) {
    out.clear();
    if pts.len() < 2 {
        return;
    }
    out.reserve(pts.len() - 1);
    for pair in pts.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if (a.x - b.x).abs() > 1e-6 || (a.y - b.y).abs() > 1e-6 {
            out.push(Seg {
                x1: a.x,
                y1: a.y,
                x2: b.x,
                y2: b.y,
            });
        }
    }
}

fn pair_cross_count_boxed(a: &[Seg], a_box: Rect, b: &[Seg], b_box: Rect) -> usize {
    if !bbox_overlaps(a_box, b_box, 0.5) {
        return 0;
    }
    let mut count = 0usize;
    for &sa in a {
        for &sb in b {
            if segs_cross(sa, sb) {
                count += 1;
            }
        }
    }
    count
}

#[cfg(test)]
fn pair_cross_count(a: &[Seg], b: &[Seg]) -> usize {
    pair_cross_count_boxed(a, segs_bbox(a), b, segs_bbox(b))
}

fn pair_has_overlap_boxed(a: &[Seg], a_box: Rect, b: &[Seg], b_box: Rect) -> bool {
    if !bbox_overlaps(a_box, b_box, 3.0) {
        return false;
    }
    for &sa in a {
        for &sb in b {
            if segs_collinear_overlap(sa, sb) {
                return true;
            }
        }
    }
    false
}

fn infer_face_side(n: &LayoutNode, p: Point, adj: Point) -> Option<Side> {
    if matches!(
        n.raw.shape,
        Some(EditorialNodeShape::Diamond) | Some(EditorialNodeShape::Hexagon)
    ) {
        return None;
    }
    let r = node_rect(n);
    let seg = Seg {
        x1: p.x,
        y1: p.y,
        x2: adj.x,
        y2: adj.y,
    };
    let horiz = is_horiz_seg(seg);
    let vert = is_vert_seg(seg);
    if horiz && (p.x - r.x).abs() <= 1.5 && p.y >= r.y - 1.5 && p.y <= r.y + r.h + 1.5 {
        return Some(Side::Left);
    }
    if horiz
        && (p.x - (r.x + r.w)).abs() <= 1.5
        && p.y >= r.y - 1.5
        && p.y <= r.y + r.h + 1.5
    {
        return Some(Side::Right);
    }
    if vert && (p.y - r.y).abs() <= 1.5 && p.x >= r.x - 1.5 && p.x <= r.x + r.w + 1.5 {
        return Some(Side::Top);
    }
    if vert
        && (p.y - (r.y + r.h)).abs() <= 1.5
        && p.x >= r.x - 1.5
        && p.x <= r.x + r.w + 1.5
    {
        return Some(Side::Bottom);
    }
    None
}

fn face_coord(p: Point, side: Side) -> f64 {
    match side {
        Side::Left | Side::Right => p.y,
        Side::Top | Side::Bottom => p.x,
    }
}

fn move_endpoint_coord_into(
    pts: &[Point],
    is_from: bool,
    side: Side,
    new_coord: f64,
    scratch: &mut Vec<Point>,
    out_clean: &mut Vec<Point>,
) -> bool {
    if pts.len() < 3 {
        return false;
    }
    scratch.clear();
    scratch.extend_from_slice(pts);
    let last = scratch.len() - 1;
    let c = round4(new_coord);
    match (is_from, side) {
        (true, Side::Left | Side::Right) => {
            scratch[0].y = c;
            scratch[1].y = c;
        }
        (false, Side::Left | Side::Right) => {
            scratch[last].y = c;
            scratch[last - 1].y = c;
        }
        (true, Side::Top | Side::Bottom) => {
            scratch[0].x = c;
            scratch[1].x = c;
        }
        (false, Side::Top | Side::Bottom) => {
            scratch[last].x = c;
            scratch[last - 1].x = c;
        }
    }
    clean_points_into(scratch, out_clean);
    true
}

fn pts_wire_len(pts: &[Point]) -> f64 {
    pts.windows(2)
        .map(|w| {
            let dx = (w[1].x - w[0].x).abs();
            let dy = (w[1].y - w[0].y).abs();
            if dx == 0.0 {
                dy
            } else if dy == 0.0 {
                dx
            } else {
                dx.hypot(dy)
            }
        })
        .sum()
}

fn endpoint_anchor(pts: &[Point], is_from: bool) -> Point {
    if is_from {
        pts[0]
    } else {
        pts[pts.len() - 1]
    }
}

fn optimize_face_ports(
    routes: &mut [EdgeRoute],
    nodes: &[LayoutNode],
    node_rects: &[Rect],
    ep_indices: &[(Option<usize>, Option<usize>)],
    all_segs: &mut [Vec<Seg>],
    route_bboxes: &mut [Rect],
    node_grid: &mut GridIndex,
    seg_grid: &mut SegGrid,
) {
    let mut groups: BTreeMap<(usize, Side), Vec<(usize, bool)>> = BTreeMap::new();
    for (ri, r) in routes.iter().enumerate() {
        if r.ce.kind == EdgeKind::SelfLoop || r.pts.len() < 3 {
            continue;
        }
        if let Some(ui) = ep_indices[ri].0 {
            if let Some(side) = infer_face_side(&nodes[ui], r.pts[0], r.pts[1]) {
                groups.entry((ui, side)).or_default().push((ri, true));
            }
        }
        if let Some(vi) = ep_indices[ri].1 {
            let last = r.pts.len() - 1;
            if let Some(side) = infer_face_side(&nodes[vi], r.pts[last], r.pts[last - 1]) {
                groups.entry((vi, side)).or_default().push((ri, false));
            }
        }
    }

    let mut scratch_a = Vec::with_capacity(16);
    let mut scratch_b = Vec::with_capacity(16);
    let mut cand_a = Vec::with_capacity(16);
    let mut cand_b = Vec::with_capacity(16);
    let mut segs_a = Vec::with_capacity(16);
    let mut segs_b = Vec::with_capacity(16);

    for ((_, side), members) in groups {
        if members.len() < 2 {
            continue;
        }
        for _sweep in 0..3 {
            let mut improved = false;
            for i in 0..members.len() {
                for j in (i + 1)..members.len() {
                    let (ra, from_a) = members[i];
                    let (rb, from_b) = members[j];
                    if ra == rb {
                        continue;
                    }
                    let pa = endpoint_anchor(&routes[ra].pts, from_a);
                    let pb = endpoint_anchor(&routes[rb].pts, from_b);
                    let ca = face_coord(pa, side);
                    let cb = face_coord(pb, side);
                    if (ca - cb).abs() < 1.5 {
                        continue;
                    }
                    if !move_endpoint_coord_into(
                        &routes[ra].pts,
                        from_a,
                        side,
                        cb,
                        &mut scratch_a,
                        &mut cand_a,
                    ) || !move_endpoint_coord_into(
                        &routes[rb].pts,
                        from_b,
                        side,
                        ca,
                        &mut scratch_b,
                        &mut cand_b,
                    ) {
                        continue;
                    }
                    if endpoint_anchor(&cand_a, !from_a).x
                        != endpoint_anchor(&routes[ra].pts, !from_a).x
                        || endpoint_anchor(&cand_a, !from_a).y
                            != endpoint_anchor(&routes[ra].pts, !from_a).y
                        || endpoint_anchor(&cand_b, !from_b).x
                            != endpoint_anchor(&routes[rb].pts, !from_b).x
                        || endpoint_anchor(&cand_b, !from_b).y
                            != endpoint_anchor(&routes[rb].pts, !from_b).y
                    {
                        continue;
                    }
                    if !preserves_terminals(&routes[ra].pts, &cand_a, 4.0)
                        || !preserves_terminals(&routes[rb].pts, &cand_b, 4.0)
                    {
                        continue;
                    }
                    segments_of_into(&cand_a, &mut segs_a);
                    segments_of_into(&cand_b, &mut segs_b);
                    if !all_segs_orthogonal(&segs_a) || !all_segs_orthogonal(&segs_b) {
                        continue;
                    }
                    let box_a = segs_bbox(&segs_a);
                    let box_b = segs_bbox(&segs_b);
                    let (ua, va) = ep_indices[ra];
                    let (ub, vb) = ep_indices[rb];
                    if node_grid.any_pts_pierce_rect(&cand_a, ua, va, node_rects, 1.0)
                        || node_grid.any_pts_pierce_rect(&cand_b, ub, vb, node_rects, 1.0)
                    {
                        continue;
                    }
                    if let (Some(ui), Some(vi)) = (ua, va) {
                        if interior_pierces_endpoints_segs(&segs_a, node_rects[ui], node_rects[vi]) {
                            continue;
                        }
                    }
                    if let (Some(ui), Some(vi)) = (ub, vb) {
                        if interior_pierces_endpoints_segs(&segs_b, node_rects[ui], node_rects[vi]) {
                            continue;
                        }
                    }
                    if seg_grid.has_overlap_segs(&segs_a, ra, rb)
                        || seg_grid.has_overlap_segs(&segs_b, ra, rb)
                        || pair_has_overlap_boxed(&segs_a, box_a, &segs_b, box_b)
                    {
                        continue;
                    }

                    let orig_box_a = route_bboxes[ra];
                    let orig_box_b = route_bboxes[rb];
                    let before_cross =
                        seg_grid.cross_count_segs(&all_segs[ra], ra, rb)
                            + seg_grid.cross_count_segs(&all_segs[rb], ra, rb)
                            + pair_cross_count_boxed(
                                &all_segs[ra],
                                orig_box_a,
                                &all_segs[rb],
                                orig_box_b,
                            );
                    let after_cross =
                        seg_grid.cross_count_segs(&segs_a, ra, rb)
                            + seg_grid.cross_count_segs(&segs_b, ra, rb)
                            + pair_cross_count_boxed(&segs_a, box_a, &segs_b, box_b);

                    let before_len = wire_len(&all_segs[ra]) + wire_len(&all_segs[rb]);
                    let after_len = wire_len(&segs_a) + wire_len(&segs_b);

                    if after_cross < before_cross
                        || (after_cross == before_cross && after_len < before_len - 4.0)
                    {
                        routes[ra].pts.clear();
                        routes[ra].pts.extend_from_slice(&cand_a);
                        routes[ra].segments.clear();
                        routes[ra].segments.extend_from_slice(&segs_a);
                        routes[rb].pts.clear();
                        routes[rb].pts.extend_from_slice(&cand_b);
                        routes[rb].segments.clear();
                        routes[rb].segments.extend_from_slice(&segs_b);
                        all_segs[ra].clear();
                        all_segs[ra].extend_from_slice(&segs_a);
                        all_segs[rb].clear();
                        all_segs[rb].extend_from_slice(&segs_b);
                        route_bboxes[ra] = box_a;
                        route_bboxes[rb] = box_b;
                        seg_grid.update_route(ra, &all_segs[ra]);
                        seg_grid.update_route(rb, &all_segs[rb]);
                        improved = true;
                    }
                }
            }
            if !improved {
                break;
            }
        }
    }
}

#[derive(Clone, Copy)]
struct TrackSeg {
    ri: usize,
    seg_k: usize,
    horiz: bool,
    coord: f64,
    span_min: f64,
    span_max: f64,
}

fn collect_interior_tracks(routes: &[EdgeRoute]) -> Vec<TrackSeg> {
    let mut tracks = Vec::new();
    for (ri, r) in routes.iter().enumerate() {
        if r.ce.kind == EdgeKind::SelfLoop || r.pts.len() < 4 {
            continue;
        }
        for k in 1..(r.pts.len() - 2) {
            let a = r.pts[k];
            let b = r.pts[k + 1];
            let seg = Seg {
                x1: a.x,
                y1: a.y,
                x2: b.x,
                y2: b.y,
            };
            let prev = Seg {
                x1: r.pts[k - 1].x,
                y1: r.pts[k - 1].y,
                x2: a.x,
                y2: a.y,
            };
            let next = Seg {
                x1: b.x,
                y1: b.y,
                x2: r.pts[k + 2].x,
                y2: r.pts[k + 2].y,
            };
            if is_horiz_seg(seg) && is_vert_seg(prev) && is_vert_seg(next) {
                tracks.push(TrackSeg {
                    ri,
                    seg_k: k,
                    horiz: true,
                    coord: a.y,
                    span_min: a.x.min(b.x),
                    span_max: a.x.max(b.x),
                });
            } else if is_vert_seg(seg) && is_horiz_seg(prev) && is_horiz_seg(next) {
                tracks.push(TrackSeg {
                    ri,
                    seg_k: k,
                    horiz: false,
                    coord: a.x,
                    span_min: a.y.min(b.y),
                    span_max: a.y.max(b.y),
                });
            }
        }
    }
    tracks
}

fn move_interior_track_into(
    pts: &[Point],
    seg_k: usize,
    horiz: bool,
    new_coord: f64,
    scratch: &mut Vec<Point>,
    out_clean: &mut Vec<Point>,
) -> bool {
    if seg_k == 0 || seg_k + 2 >= pts.len() {
        return false;
    }
    scratch.clear();
    scratch.extend_from_slice(pts);
    let c = round4(new_coord);
    if horiz {
        scratch[seg_k].y = c;
        scratch[seg_k + 1].y = c;
    } else {
        scratch[seg_k].x = c;
        scratch[seg_k + 1].x = c;
    }
    clean_points_into(scratch, out_clean);
    true
}

fn move_interior_track(pts: &[Point], seg_k: usize, horiz: bool, new_coord: f64) -> Option<Vec<Point>> {
    let mut scratch = Vec::new();
    let mut out = Vec::new();
    if move_interior_track_into(pts, seg_k, horiz, new_coord, &mut scratch, &mut out) {
        Some(out)
    } else {
        None
    }
}

fn optimize_parallel_tracks(
    routes: &mut [EdgeRoute],
    node_rects: &[Rect],
    ep_indices: &[(Option<usize>, Option<usize>)],
    all_segs: &mut [Vec<Seg>],
    route_bboxes: &mut [Rect],
    node_grid: &mut GridIndex,
    seg_grid: &mut SegGrid,
) {
    let mut route_ver: Vec<u32> = vec![0; routes.len()];
    let mut failed_pairs: HashMap<(u32, u16, u32, u16), (u32, u32, u32)> = HashMap::new();
    let mut buckets: HashMap<(bool, isize), (f64, Vec<usize>)> = HashMap::new();
    let mut route_wire_len: Vec<f64> = all_segs.iter().map(|s| wire_len(s)).collect();
    let mut cand_js: Vec<usize> = Vec::with_capacity(128);
    let mut scratch_a: Vec<Point> = Vec::with_capacity(16);
    let mut scratch_b: Vec<Point> = Vec::with_capacity(16);
    let mut cand_a: Vec<Point> = Vec::with_capacity(16);
    let mut cand_b: Vec<Point> = Vec::with_capacity(16);
    let mut segs_a: Vec<Seg> = Vec::with_capacity(16);
    let mut segs_b: Vec<Seg> = Vec::with_capacity(16);
    let mut old_diff_a: Vec<Seg> = Vec::with_capacity(8);
    let mut new_diff_a: Vec<Seg> = Vec::with_capacity(8);
    let mut old_diff_b: Vec<Seg> = Vec::with_capacity(8);
    let mut new_diff_b: Vec<Seg> = Vec::with_capacity(8);

    let mut cross_valid: Vec<bool> = vec![false; routes.len()];
    let mut has_cross: Vec<bool> = vec![false; routes.len()];
    let mut route_pierces: Vec<Option<bool>> = vec![None; routes.len()];
    let mut route_stale: Vec<bool> = vec![false; routes.len()];
    let mut route_epoch: Vec<u32> = vec![0; routes.len()];
    let mut route_epoch_valid: Vec<bool> = vec![false; routes.len()];
    let max_iters = if routes.len() > 200 { 4 } else { 16 };

    for _iter in 0..max_iters {
        let tracks = collect_interior_tracks(routes);
        if tracks.len() < 2 {
            break;
        }
        for bkt in buckets.values_mut() {
            bkt.0 = 0.0;
            bkt.1.clear();
        }
        for (ti, t) in tracks.iter().enumerate() {
            let b = (t.coord / 96.0).floor() as isize;
            let entry = buckets.entry((t.horiz, b)).or_insert_with(|| (0.0, Vec::new()));
            let len = t.span_max - t.span_min;
            if len > entry.0 {
                entry.0 = len;
            }
            entry.1.push(ti);
        }
        for bkt in buckets.values_mut() {
            if bkt.1.len() > 1 {
                bkt.1.sort_unstable_by(|&a, &b| {
                    tracks[a]
                        .span_min
                        .total_cmp(&tracks[b].span_min)
                        .then_with(|| a.cmp(&b))
                });
            }
        }
        route_stale.fill(false);
        let mut swapped = false;

        for i in 0..tracks.len() {
            let ta = tracks[i];
            let ra = ta.ri;
            if route_stale[ra] {
                continue;
            }
            let b = (ta.coord / 96.0).floor() as isize;
            cand_js.clear();
            for db in -1..=1 {
                if let Some((max_len, list)) = buckets.get(&(ta.horiz, b + db)) {
                    if list.is_empty() {
                        continue;
                    }
                    let min_start = ta.span_min - *max_len - 8.0;
                    let start = if list.len() > 8 {
                        list.partition_point(|&ti| tracks[ti].span_min < min_start)
                    } else {
                        0
                    };
                    let max_end = ta.span_max + 8.0;
                    for &j in &list[start..] {
                        let tb = tracks[j];
                        if tb.span_min > max_end {
                            break;
                        }
                        if j > i && tb.span_max + 8.0 >= ta.span_min {
                            cand_js.push(j);
                        }
                    }
                }
            }
            cand_js.sort_unstable();
            for &j in &cand_js {
                if route_stale[ra] {
                    break;
                }
                let tb = tracks[j];
                let rb = tb.ri;
                if ra == rb || route_stale[rb] {
                    continue;
                }
                let diff = (ta.coord - tb.coord).abs();
                if diff <= 2.5 || diff > 96.0 {
                    continue;
                }
                if !cross_valid[ra] {
                    has_cross[ra] = seg_grid.has_any_cross_segs(&all_segs[ra], ra, usize::MAX);
                    cross_valid[ra] = true;
                }
                if !cross_valid[rb] {
                    has_cross[rb] = seg_grid.has_any_cross_segs(&all_segs[rb], rb, usize::MAX);
                    cross_valid[rb] = true;
                }
                if !has_cross[ra] && !has_cross[rb] {
                    let pts_a = &routes[ra].pts;
                    let pts_b = &routes[rb].pts;
                    if ta.seg_k > 0
                        && ta.seg_k + 2 < pts_a.len()
                        && tb.seg_k > 0
                        && tb.seg_k + 2 < pts_b.len()
                    {
                        let (a0, a_prev, a_next, ca) = if ta.horiz {
                            (
                                pts_a[ta.seg_k].y,
                                pts_a[ta.seg_k - 1].y,
                                pts_a[ta.seg_k + 2].y,
                                round4(tb.coord),
                            )
                        } else {
                            (
                                pts_a[ta.seg_k].x,
                                pts_a[ta.seg_k - 1].x,
                                pts_a[ta.seg_k + 2].x,
                                round4(tb.coord),
                            )
                        };
                        let (b0, b_prev, b_next, cb) = if tb.horiz {
                            (
                                pts_b[tb.seg_k].y,
                                pts_b[tb.seg_k - 1].y,
                                pts_b[tb.seg_k + 2].y,
                                round4(ta.coord),
                            )
                        } else {
                            (
                                pts_b[tb.seg_k].x,
                                pts_b[tb.seg_k - 1].x,
                                pts_b[tb.seg_k + 2].x,
                                round4(ta.coord),
                            )
                        };
                        let same_side = (a_prev - a0) * (a_prev - ca) > 0.0
                            && (a_next - a0) * (a_next - ca) > 0.0
                            && (b_prev - b0) * (b_prev - cb) > 0.0
                            && (b_next - b0) * (b_next - cb) > 0.0;
                        if same_side {
                            let delta = ((ca - a_prev).abs() + (a_next - ca).abs()
                                - (a0 - a_prev).abs()
                                - (a_next - a0).abs())
                                + ((cb - b_prev).abs() + (b_next - cb).abs()
                                    - (b0 - b_prev).abs()
                                    - (b_next - b0).abs());
                            if delta >= -6.0 {
                                continue;
                            }
                        }
                    }
                }
                let orig_box_a = route_bboxes[ra];
                let orig_box_b = route_bboxes[rb];
                if !route_epoch_valid[ra] {
                    route_epoch[ra] = seg_grid.max_cell_ver(orig_box_a, 98.0);
                    route_epoch_valid[ra] = true;
                }
                if !route_epoch_valid[rb] {
                    route_epoch[rb] = seg_grid.max_cell_ver(orig_box_b, 98.0);
                    route_epoch_valid[rb] = true;
                }
                let local_epoch = route_epoch[ra].max(route_epoch[rb]);
                let pair_key = (ra as u32, ta.seg_k as u16, rb as u32, tb.seg_k as u16);
                if failed_pairs.get(&pair_key) == Some(&(route_ver[ra], route_ver[rb], local_epoch))
                {
                    continue;
                }

                if !move_interior_track_into(
                    &routes[ra].pts,
                    ta.seg_k,
                    ta.horiz,
                    tb.coord,
                    &mut scratch_a,
                    &mut cand_a,
                ) || !move_interior_track_into(
                    &routes[rb].pts,
                    tb.seg_k,
                    tb.horiz,
                    ta.coord,
                    &mut scratch_b,
                    &mut cand_b,
                ) {
                    failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                    continue;
                }
                if !preserves_terminals(&routes[ra].pts, &cand_a, 4.0)
                    || !preserves_terminals(&routes[rb].pts, &cand_b, 4.0)
                {
                    failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                    continue;
                }
                let before_len = route_wire_len[ra] + route_wire_len[rb];
                let after_len = pts_wire_len(&cand_a) + pts_wire_len(&cand_b);
                if after_len >= before_len - 6.0 {
                    if !cross_valid[ra] {
                        has_cross[ra] = seg_grid.has_any_cross_segs(&all_segs[ra], ra, usize::MAX);
                        cross_valid[ra] = true;
                    }
                    if !cross_valid[rb] {
                        has_cross[rb] = seg_grid.has_any_cross_segs(&all_segs[rb], rb, usize::MAX);
                        cross_valid[rb] = true;
                    }
                    if !has_cross[ra] && !has_cross[rb] {
                        failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                        continue;
                    }
                }

                segments_of_into(&cand_a, &mut segs_a);
                segments_of_into(&cand_b, &mut segs_b);
                if !all_segs_orthogonal(&segs_a) || !all_segs_orthogonal(&segs_b) {
                    failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                    continue;
                }
                let box_a = segs_bbox(&segs_a);
                let box_b = segs_bbox(&segs_b);
                let (ua, va) = ep_indices[ra];
                let (ub, vb) = ep_indices[rb];
                new_diff_a.clear();
                for &s in &segs_a {
                    if !all_segs[ra].iter().any(|&os| seg_eq(os, s)) {
                        new_diff_a.push(s);
                    }
                }
                new_diff_b.clear();
                for &s in &segs_b {
                    if !all_segs[rb].iter().any(|&os| seg_eq(os, s)) {
                        new_diff_b.push(s);
                    }
                }
                let pierces_a = match route_pierces[ra] {
                    Some(false) => {
                        node_grid.any_segs_pierce_rect(&new_diff_a, ua, va, node_rects, 1.0)
                    }
                    Some(true) => node_grid.any_segs_pierce_rect(&segs_a, ua, va, node_rects, 1.0),
                    None => {
                        let base_p = node_grid.any_segs_pierce_rect(
                            &all_segs[ra],
                            ua,
                            va,
                            node_rects,
                            1.0,
                        );
                        route_pierces[ra] = Some(base_p);
                        if base_p {
                            node_grid.any_segs_pierce_rect(&segs_a, ua, va, node_rects, 1.0)
                        } else {
                            node_grid.any_segs_pierce_rect(&new_diff_a, ua, va, node_rects, 1.0)
                        }
                    }
                };
                if pierces_a {
                    failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                    continue;
                }
                let pierces_b = match route_pierces[rb] {
                    Some(false) => {
                        node_grid.any_segs_pierce_rect(&new_diff_b, ub, vb, node_rects, 1.0)
                    }
                    Some(true) => node_grid.any_segs_pierce_rect(&segs_b, ub, vb, node_rects, 1.0),
                    None => {
                        let base_p = node_grid.any_segs_pierce_rect(
                            &all_segs[rb],
                            ub,
                            vb,
                            node_rects,
                            1.0,
                        );
                        route_pierces[rb] = Some(base_p);
                        if base_p {
                            node_grid.any_segs_pierce_rect(&segs_b, ub, vb, node_rects, 1.0)
                        } else {
                            node_grid.any_segs_pierce_rect(&new_diff_b, ub, vb, node_rects, 1.0)
                        }
                    }
                };
                if pierces_b {
                    failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                    continue;
                }
                if let (Some(ui), Some(vi)) = (ua, va) {
                    if interior_pierces_endpoints_segs(&segs_a, node_rects[ui], node_rects[vi]) {
                        failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                        continue;
                    }
                }
                if let (Some(ui), Some(vi)) = (ub, vb) {
                    if interior_pierces_endpoints_segs(&segs_b, node_rects[ui], node_rects[vi]) {
                        failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                        continue;
                    }
                }
                if seg_grid.has_overlap_segs(&new_diff_a, ra, rb)
                    || seg_grid.has_overlap_segs(&new_diff_b, ra, rb)
                    || pair_has_overlap_boxed(&segs_a, box_a, &segs_b, box_b)
                {
                    failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                    continue;
                }

                old_diff_a.clear();
                for &s in &all_segs[ra] {
                    if !segs_a.iter().any(|&ns| seg_eq(ns, s)) {
                        old_diff_a.push(s);
                    }
                }
                old_diff_b.clear();
                for &s in &all_segs[rb] {
                    if !segs_b.iter().any(|&ns| seg_eq(ns, s)) {
                        old_diff_b.push(s);
                    }
                }

                let (before_cross, after_cross) = if let (
                    Some(old_ta),
                    Some(new_ta),
                    Some(old_tb),
                    Some(new_tb),
                ) = (
                    take_exact_track_seg(&mut old_diff_a, ta.horiz, ta.coord, ta.span_min, ta.span_max),
                    take_exact_track_seg(
                        &mut new_diff_a,
                        ta.horiz,
                        round4(tb.coord),
                        ta.span_min,
                        ta.span_max,
                    ),
                    take_exact_track_seg(&mut old_diff_b, tb.horiz, tb.coord, tb.span_min, tb.span_max),
                    take_exact_track_seg(
                        &mut new_diff_b,
                        tb.horiz,
                        round4(ta.coord),
                        tb.span_min,
                        tb.span_max,
                    ),
                ) {
                    let (d_before, d_after) = seg_grid
                        .swapped_parallel_track_cross_delta(old_ta, old_tb, new_ta, new_tb, ra, rb);
                    let b_cross = seg_grid.cross_count_segs(&old_diff_a, ra, rb)
                        + seg_grid.cross_count_segs(&old_diff_b, ra, rb)
                        + d_before
                        + pair_cross_count_boxed(
                            &all_segs[ra],
                            orig_box_a,
                            &all_segs[rb],
                            orig_box_b,
                        );
                    let max_allowed = if after_len < before_len - 6.0 {
                        b_cross
                    } else if b_cross == 0 {
                        failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                        continue;
                    } else {
                        b_cross - 1
                    };
                    let pair_after =
                        pair_cross_count_boxed(&segs_a, box_a, &segs_b, box_b) + d_after;
                    let a_cross = if pair_after > max_allowed {
                        max_allowed + 1
                    } else {
                        let c1 = seg_grid.cross_count_segs_capped(
                            &new_diff_a,
                            ra,
                            rb,
                            max_allowed - pair_after,
                        );
                        if pair_after + c1 > max_allowed {
                            pair_after + c1
                        } else {
                            pair_after
                                + c1
                                + seg_grid.cross_count_segs_capped(
                                    &new_diff_b,
                                    ra,
                                    rb,
                                    max_allowed - pair_after - c1,
                                )
                        }
                    };
                    (b_cross, a_cross)
                } else {
                    // Track endpoints merged or shifted; restore extracted pieces from all_segs/segs via full scan
                    old_diff_a.clear();
                    for &s in &all_segs[ra] {
                        if !segs_a.iter().any(|&ns| seg_eq(ns, s)) {
                            old_diff_a.push(s);
                        }
                    }
                    old_diff_b.clear();
                    for &s in &all_segs[rb] {
                        if !segs_b.iter().any(|&ns| seg_eq(ns, s)) {
                            old_diff_b.push(s);
                        }
                    }
                    new_diff_a.clear();
                    for &s in &segs_a {
                        if !all_segs[ra].iter().any(|&os| seg_eq(os, s)) {
                            new_diff_a.push(s);
                        }
                    }
                    new_diff_b.clear();
                    for &s in &segs_b {
                        if !all_segs[rb].iter().any(|&os| seg_eq(os, s)) {
                            new_diff_b.push(s);
                        }
                    }
                    let b_cross = seg_grid.cross_count_segs(&old_diff_a, ra, rb)
                        + seg_grid.cross_count_segs(&old_diff_b, ra, rb)
                        + pair_cross_count_boxed(
                            &all_segs[ra],
                            orig_box_a,
                            &all_segs[rb],
                            orig_box_b,
                        );
                    let max_allowed = if after_len < before_len - 6.0 {
                        b_cross
                    } else if b_cross == 0 {
                        failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                        continue;
                    } else {
                        b_cross - 1
                    };
                    let pair_after = pair_cross_count_boxed(&segs_a, box_a, &segs_b, box_b);
                    let a_cross = if pair_after > max_allowed {
                        max_allowed + 1
                    } else {
                        let c1 = seg_grid.cross_count_segs_capped(
                            &new_diff_a,
                            ra,
                            rb,
                            max_allowed - pair_after,
                        );
                        if pair_after + c1 > max_allowed {
                            pair_after + c1
                        } else {
                            pair_after
                                + c1
                                + seg_grid.cross_count_segs_capped(
                                    &new_diff_b,
                                    ra,
                                    rb,
                                    max_allowed - pair_after - c1,
                                )
                        }
                    };
                    (b_cross, a_cross)
                };

                if after_cross < before_cross
                    || (after_cross == before_cross && after_len < before_len - 6.0)
                {
                    let diff_a = changed_segs_bbox(&all_segs[ra], &segs_a);
                    let diff_b = changed_segs_bbox(&all_segs[rb], &segs_b);
                    routes[ra].pts.clear();
                    routes[ra].pts.extend_from_slice(&cand_a);
                    routes[ra].segments.clear();
                    routes[ra].segments.extend_from_slice(&segs_a);
                    routes[rb].pts.clear();
                    routes[rb].pts.extend_from_slice(&cand_b);
                    routes[rb].segments.clear();
                    routes[rb].segments.extend_from_slice(&segs_b);
                    all_segs[ra].clear();
                    all_segs[ra].extend_from_slice(&segs_a);
                    all_segs[rb].clear();
                    all_segs[rb].extend_from_slice(&segs_b);
                    route_bboxes[ra] = box_a;
                    route_bboxes[rb] = box_b;
                    seg_grid.update_route(ra, &all_segs[ra]);
                    seg_grid.update_route(rb, &all_segs[rb]);
                    route_wire_len[ra] = wire_len(&all_segs[ra]);
                    route_wire_len[rb] = wire_len(&all_segs[rb]);
                    seg_grid.bump_box(diff_a, 4.0);
                    seg_grid.bump_box(diff_b, 4.0);
                    route_ver[ra] += 1;
                    route_ver[rb] += 1;
                    route_pierces[ra] = Some(false);
                    route_pierces[rb] = Some(false);
                    route_stale[ra] = true;
                    route_stale[rb] = true;
                    seg_grid.invalidate_valid_near(
                        diff_a,
                        4.0,
                        route_bboxes,
                        98.0,
                        &mut route_epoch_valid,
                    );
                    seg_grid.invalidate_valid_near(
                        diff_b,
                        4.0,
                        route_bboxes,
                        98.0,
                        &mut route_epoch_valid,
                    );
                    route_epoch_valid[ra] = false;
                    route_epoch_valid[rb] = false;
                    cross_valid[ra] = false;
                    cross_valid[rb] = false;
                    seg_grid.mark_routes_near_segs(&old_diff_a, 4.0, &mut cross_valid, false);
                    seg_grid.mark_routes_near_segs(&new_diff_a, 4.0, &mut cross_valid, false);
                    seg_grid.mark_routes_near_segs(&old_diff_b, 4.0, &mut cross_valid, false);
                    seg_grid.mark_routes_near_segs(&new_diff_b, 4.0, &mut cross_valid, false);
                    swapped = true;
                } else {
                    failed_pairs.insert(pair_key, (route_ver[ra], route_ver[rb], local_epoch));
                }
            }
        }
        if !swapped {
            break;
        }
    }
}

pub fn polish_routes(
    routes: &mut [EdgeRoute],
    nodes: &[LayoutNode],
) {
    if routes.len() < 2 || nodes.is_empty() {
        return;
    }
    let mut segs_tmp = Vec::new();
    for r in routes.iter_mut() {
        r.pts = clean_points(&r.pts);
        segments_of_into(&r.pts, &mut segs_tmp);
        r.segments = segs_tmp.clone();
    }
    let (node_idx, node_rects) = build_node_index_and_rects(nodes);
    let ep_indices = route_endpoint_indices(routes, &node_idx);
    let mut all_segs: Vec<Vec<Seg>> = routes.iter().map(|r| r.segments.clone()).collect();
    let mut route_bboxes: Vec<Rect> = all_segs.iter().map(|s| segs_bbox(s)).collect();
    let mut node_grid = GridIndex::from_rects(&node_rects);
    let mut seg_grid = SegGrid::from_all_segs(&all_segs, &route_bboxes);
    optimize_face_ports(
        routes,
        nodes,
        &node_rects,
        &ep_indices,
        &mut all_segs,
        &mut route_bboxes,
        &mut node_grid,
        &mut seg_grid,
    );
    optimize_parallel_tracks(
        routes,
        &node_rects,
        &ep_indices,
        &mut all_segs,
        &mut route_bboxes,
        &mut node_grid,
        &mut seg_grid,
    );
}

pub fn polish_deconflict_and_simplify_routes(
    routes: &mut [EdgeRoute],
    nodes: &[LayoutNode],
) {
    if routes.is_empty() || nodes.is_empty() {
        return;
    }
    let mut segs_tmp = Vec::with_capacity(16);
    let mut all_segs: Vec<Vec<Seg>> = Vec::with_capacity(routes.len());
    for r in routes.iter_mut() {
        r.pts = clean_points(&r.pts);
        segments_of_into(&r.pts, &mut segs_tmp);
        r.segments = segs_tmp.clone();
        all_segs.push(r.segments.clone());
    }
    let (node_idx, node_rects) = build_node_index_and_rects(nodes);
    let ep_indices = route_endpoint_indices(routes, &node_idx);
    let mut route_bboxes: Vec<Rect> = all_segs.iter().map(|s| segs_bbox(s)).collect();
    let mut node_grid = GridIndex::from_rects(&node_rects);
    let mut seg_grid = SegGrid::from_all_segs(&all_segs, &route_bboxes);

    if routes.len() >= 2 {
        optimize_face_ports(
            routes,
            nodes,
            &node_rects,
            &ep_indices,
            &mut all_segs,
            &mut route_bboxes,
            &mut node_grid,
            &mut seg_grid,
        );
        optimize_parallel_tracks(
            routes,
            &node_rects,
            &ep_indices,
            &mut all_segs,
            &mut route_bboxes,
            &mut node_grid,
            &mut seg_grid,
        );
    }
    super::deconflict::deconflict_routes_with_state(
        routes,
        &node_rects,
        &ep_indices,
        &mut all_segs,
        &mut route_bboxes,
        &mut node_grid,
        &mut seg_grid,
    );
    simplify_route_bends_with_state(
        routes,
        &node_rects,
        &ep_indices,
        &mut all_segs,
        &mut route_bboxes,
        &mut node_grid,
        &mut seg_grid,
    );
}

pub fn simplify_route_bends(routes: &mut [EdgeRoute], nodes: &[LayoutNode]) {
    if routes.is_empty() || nodes.is_empty() {
        return;
    }
    let (node_idx, node_rects) = build_node_index_and_rects(nodes);
    let ep_indices = route_endpoint_indices(routes, &node_idx);
    let mut all_segs: Vec<Vec<Seg>> = routes
        .iter()
        .map(|r| {
            let mut s = Vec::new();
            segments_of_into(&r.pts, &mut s);
            s
        })
        .collect();
    let mut route_bboxes: Vec<Rect> = all_segs.iter().map(|s| segs_bbox(s)).collect();
    let mut node_grid = GridIndex::from_rects(&node_rects);
    let mut seg_grid = SegGrid::from_all_segs(&all_segs, &route_bboxes);

    simplify_route_bends_with_state(
        routes,
        &node_rects,
        &ep_indices,
        &mut all_segs,
        &mut route_bboxes,
        &mut node_grid,
        &mut seg_grid,
    );
}

fn simplify_route_bends_with_state(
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

    let mut cand_buf = Vec::with_capacity(16);
    let mut cand_segs = Vec::with_capacity(16);
    let mut active: Vec<bool> = vec![true; routes.len()];
    let mut next_active: Vec<bool> = vec![false; routes.len()];

    for _pass in 0..3 {
        let mut any_changed = false;
        next_active.fill(false);
        for ri in 0..routes.len() {
            if !active[ri] || routes[ri].ce.kind == EdgeKind::SelfLoop || routes[ri].pts.len() < 5
            {
                continue;
            }
            let orig = routes[ri].pts.clone();
            let orig_cross = seg_grid.cross_count_segs(&all_segs[ri], ri, usize::MAX);
            let orig_len = wire_len(&all_segs[ri]);
            let (u_idx, v_idx) = ep_indices[ri];

            let mut cands: Vec<Vec<Point>> = Vec::new();
            let p0 = orig[0];
            let p_end = orig[orig.len() - 1];
            let first_horiz = is_horiz_seg(all_segs[ri][0]);
            let last_horiz = is_horiz_seg(all_segs[ri][all_segs[ri].len() - 1]);
            let first_vert = is_vert_seg(all_segs[ri][0]);
            let last_vert = is_vert_seg(all_segs[ri][all_segs[ri].len() - 1]);

            if first_horiz && last_horiz {
                let mut mxs: Vec<f64> = orig.iter().map(|p| round4(p.x)).collect();
                mxs.push(round4((p0.x + p_end.x) * 0.5));
                for mx in mxs {
                    cands.push(vec![
                        p0,
                        Point { x: mx, y: p0.y },
                        Point { x: mx, y: p_end.y },
                        p_end,
                    ]);
                }
            } else if first_vert && last_vert {
                let mut mys: Vec<f64> = orig.iter().map(|p| round4(p.y)).collect();
                mys.push(round4((p0.y + p_end.y) * 0.5));
                for my in mys {
                    cands.push(vec![
                        p0,
                        Point { x: p0.x, y: my },
                        Point { x: p_end.x, y: my },
                        p_end,
                    ]);
                }
            }

            // Also try direct 2-segment L-collapse when first & last are perpendicular
            if (first_horiz && last_vert) || (first_vert && last_horiz) {
                let corner = if first_horiz {
                    Point { x: p_end.x, y: p0.y }
                } else {
                    Point { x: p0.x, y: p_end.y }
                };
                cands.push(vec![p0, corner, p_end]);
            }

            // Local U-jog / staircase collapses: slide interior segment k onto k-2 or k+2 neighbor
            for k in 1..(orig.len() - 2) {
                let seg_k = Seg {
                    x1: orig[k].x,
                    y1: orig[k].y,
                    x2: orig[k + 1].x,
                    y2: orig[k + 1].y,
                };
                if is_horiz_seg(seg_k) {
                    if k >= 2 {
                        let c = orig[k - 2].y;
                        if let Some(p) = move_interior_track(&orig, k, true, c) {
                            cands.push(p);
                        }
                    }
                    if k + 2 < orig.len() {
                        let c = orig[k + 2].y;
                        if let Some(p) = move_interior_track(&orig, k, true, c) {
                            cands.push(p);
                        }
                    }
                } else if is_vert_seg(seg_k) {
                    if k >= 2 {
                        let c = orig[k - 2].x;
                        if let Some(p) = move_interior_track(&orig, k, false, c) {
                            cands.push(p);
                        }
                    }
                    if k + 2 < orig.len() {
                        let c = orig[k + 2].x;
                        if let Some(p) = move_interior_track(&orig, k, false, c) {
                            cands.push(p);
                        }
                    }
                }
            }

            let mut best: Option<(usize, usize, f64, Vec<Point>, Vec<Seg>, Rect)> = None;
            for raw_cand in cands {
                clean_points_into(&raw_cand, &mut cand_buf);
                if cand_buf.len() > orig.len() {
                    continue;
                }
                if !preserves_terminals(&orig, &cand_buf, 8.0) {
                    continue;
                }
                segments_of_into(&cand_buf, &mut cand_segs);
                if !all_segs_orthogonal(&cand_segs) {
                    continue;
                }
                let cand_len = wire_len(&cand_segs);
                let improves_shape = cand_buf.len() < orig.len()
                    || (cand_buf.len() == orig.len() && cand_len < orig_len - 6.0);
                if !improves_shape {
                    continue;
                }
                let cand_box = segs_bbox(&cand_segs);
                if node_grid.any_pts_pierce_rect(&cand_buf, u_idx, v_idx, node_rects, 2.0) {
                    continue;
                }
                if let (Some(ui), Some(vi)) = (u_idx, v_idx) {
                    if interior_pierces_endpoints_segs(&cand_segs, node_rects[ui], node_rects[vi]) {
                        continue;
                    }
                }
                if seg_grid.has_overlap_segs(&cand_segs, ri, usize::MAX) {
                    continue;
                }
                let cand_cross = seg_grid.cross_count_segs(&cand_segs, ri, usize::MAX);
                if cand_cross > orig_cross {
                    continue;
                }
                let cand_key = (cand_cross, cand_buf.len(), cand_len);
                let take = match &best {
                    None => true,
                    Some((bc, bp, bl, _, _, _)) => {
                        cand_key.0 < *bc
                            || (cand_key.0 == *bc && cand_key.1 < *bp)
                            || (cand_key.0 == *bc && cand_key.1 == *bp && cand_key.2 < *bl - 0.5)
                    }
                };
                if take {
                    best = Some((
                        cand_key.0,
                        cand_key.1,
                        cand_key.2,
                        cand_buf.clone(),
                        cand_segs.clone(),
                        cand_box,
                    ));
                }
            }

            if let Some((_, _, _, new_pts, new_segs, new_box)) = best {
                routes[ri].pts = new_pts;
                routes[ri].segments = new_segs.clone();
                all_segs[ri] = new_segs;
                route_bboxes[ri] = new_box;
                seg_grid.update_route(ri, &all_segs[ri]);
                next_active[ri] = true;
                seg_grid.mark_routes_near_segs(&all_segs[ri], 4.0, &mut next_active, true);
                any_changed = true;
            }
        }
        if !any_changed {
            break;
        }
        std::mem::swap(&mut active, &mut next_active);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editorial::geometry::segments_of;
    use crate::editorial::types::{ClassEdge, EditorialEdge, EditorialNode};

    fn make_node(id: &str, x: f64, y: f64, w: f64, h: f64) -> LayoutNode {
        LayoutNode {
            raw: EditorialNode {
                id: id.to_string(),
                label: id.to_string(),
                ..Default::default()
            },
            title_lines: vec![id.to_string()],
            sub_lines: Vec::new(),
            rank: 0,
            order: 0,
            x,
            y,
            w,
            h,
            cx: x + w / 2.0,
            cy: y + h / 2.0,
        }
    }

    fn make_route(idx: usize, u_id: &str, v_id: &str, pts: Vec<Point>) -> EdgeRoute {
        let segs = segments_of(&pts);
        EdgeRoute {
            ce: ClassEdge {
                idx,
                edge: EditorialEdge {
                    from: u_id.to_string(),
                    to: v_id.to_string(),
                    ..Default::default()
                },
                u_id: u_id.to_string(),
                v_id: v_id.to_string(),
                kind: EdgeKind::Adjacent,
                short_label: None,
                label_text: None,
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
                min_r: 0,
                max_r: 1,
                gutter_idx: None,
                same_rank_offset: None,
                pair_order: None,
            },
            pts,
            path_d: String::new(),
            segments: segs,
            label_box: None,
        }
    }

    #[test]
    fn polish_routes_untangles_crossing_fanout() {
        let nodes = vec![
            make_node("u", 0.0, 100.0, 100.0, 80.0),
            make_node("v_top", 220.0, 40.0, 100.0, 60.0),
            make_node("v_bot", 220.0, 180.0, 100.0, 60.0),
        ];
        // Route 0 exits bottom of u's Right face (y=156) and climbs to v_top (y=72),
        // while Route 1 exits top of u's Right face (y=124) and drops to v_bot (y=212).
        let mut routes = vec![
            make_route(
                0,
                "u",
                "v_top",
                vec![
                    Point { x: 100.0, y: 156.0 },
                    Point { x: 160.0, y: 156.0 },
                    Point { x: 160.0, y: 72.0 },
                    Point { x: 220.0, y: 72.0 },
                ],
            ),
            make_route(
                1,
                "u",
                "v_bot",
                vec![
                    Point { x: 100.0, y: 124.0 },
                    Point { x: 180.0, y: 124.0 },
                    Point { x: 180.0, y: 212.0 },
                    Point { x: 220.0, y: 212.0 },
                ],
            ),
        ];

        polish_routes(&mut routes, &nodes);

        assert_eq!(pair_cross_count(&routes[0].segments, &routes[1].segments), 0);
        assert_eq!(routes[0].pts[0].y, 124.0);
        assert_eq!(routes[1].pts[0].y, 156.0);
    }

    #[test]
    fn simplify_route_bends_collapses_redundant_detour() {
        let nodes = vec![
            make_node("u", 0.0, 100.0, 100.0, 60.0),
            make_node("v", 260.0, 180.0, 100.0, 60.0),
        ];
        // 6-point staircase/detour that can collapse cleanly into 4 points without obstruction.
        let mut routes = vec![make_route(
            0,
            "u",
            "v",
            vec![
                Point { x: 100.0, y: 132.0 },
                Point { x: 140.0, y: 132.0 },
                Point { x: 140.0, y: 92.0 },
                Point { x: 200.0, y: 92.0 },
                Point { x: 200.0, y: 212.0 },
                Point { x: 260.0, y: 212.0 },
            ],
        )];
        let orig_start = routes[0].pts[0];
        let orig_end = *routes[0].pts.last().unwrap();

        simplify_route_bends(&mut routes, &nodes);

        assert_eq!(routes[0].pts.len(), 4);
        assert_eq!(routes[0].pts[0].x, orig_start.x);
        assert_eq!(routes[0].pts[0].y, orig_start.y);
        assert_eq!(routes[0].pts[3].x, orig_end.x);
        assert_eq!(routes[0].pts[3].y, orig_end.y);
    }

    #[test]
    fn swapped_parallel_track_cross_delta_matches_full_grid_100_cases() {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next_u64 = || -> u64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        for case in 0..100 {
            let horiz = case % 2 == 0;
            let mut all_segs: Vec<Vec<Seg>> = Vec::new();
            // 30 background orthogonal/crossing segments
            for _ in 0..30 {
                let c = ((next_u64() % 40) * 8) as f64;
                let lo = ((next_u64() % 20) * 8) as f64;
                let hi = lo + 8.0 + ((next_u64() % 20) * 8) as f64;
                let seg = if (next_u64() & 1) == 0 {
                    Seg { x1: lo, y1: c, x2: hi, y2: c }
                } else {
                    Seg { x1: c, y1: lo, x2: c, y2: hi }
                };
                all_segs.push(vec![seg]);
            }
            let ca = ((next_u64() % 30) * 8) as f64;
            let cb = ca + 8.0 + ((next_u64() % 8) * 8) as f64;
            let xa0 = ((next_u64() % 18) * 8) as f64;
            let xa1 = xa0 + 16.0 + ((next_u64() % 18) * 8) as f64;
            let xb0 = ((next_u64() % 18) * 8) as f64;
            let xb1 = xb0 + 16.0 + ((next_u64() % 18) * 8) as f64;
            let (old_a, old_b, new_a, new_b) = if horiz {
                (
                    Seg { x1: xa0, y1: ca, x2: xa1, y2: ca },
                    Seg { x1: xb0, y1: cb, x2: xb1, y2: cb },
                    Seg { x1: xa0, y1: cb, x2: xa1, y2: cb },
                    Seg { x1: xb0, y1: ca, x2: xb1, y2: ca },
                )
            } else {
                (
                    Seg { x1: ca, y1: xa0, x2: ca, y2: xa1 },
                    Seg { x1: cb, y1: xb0, x2: cb, y2: xb1 },
                    Seg { x1: cb, y1: xa0, x2: cb, y2: xa1 },
                    Seg { x1: ca, y1: xb0, x2: ca, y2: xb1 },
                )
            };
            let ra = all_segs.len();
            all_segs.push(vec![old_a]);
            let rb = all_segs.len();
            all_segs.push(vec![old_b]);
            let bboxes: Vec<Rect> = all_segs.iter().map(|s| segs_bbox(s)).collect();
            let mut grid = SegGrid::from_all_segs(&all_segs, &bboxes);

            let full_before = grid.cross_count_segs(&[old_a, old_b], ra, rb) as isize;
            let full_after = grid.cross_count_segs(&[new_a, new_b], ra, rb) as isize;
            let (can_before, can_after) =
                grid.swapped_parallel_track_cross_delta(old_a, old_b, new_a, new_b, ra, rb);
            assert_eq!(
                full_before - full_after,
                (can_before as isize) - (can_after as isize),
                "mismatch on case {case}"
            );
        }
    }
}
