use super::geometry::{round4, seg_intersects_rect, segments_of};
use super::types::{EdgeRoute, LayoutNode, Point, Rect, Seg};

pub(super) fn node_rect(n: &LayoutNode) -> Rect {
    Rect {
        x: n.x,
        y: n.y,
        w: n.w,
        h: n.h,
    }
}

pub(super) fn seg_len(s: Seg) -> f64 {
    (s.x2 - s.x1).hypot(s.y2 - s.y1)
}

pub(super) fn is_horiz_seg(s: Seg) -> bool {
    (s.y1 - s.y2).abs() < 0.25 && (s.x1 - s.x2).abs() > 0.5
}

pub(super) fn is_vert_seg(s: Seg) -> bool {
    (s.x1 - s.x2).abs() < 0.25 && (s.y1 - s.y2).abs() > 0.5
}

fn seg_piercing_nodes(s: Seg, u_id: &str, v_id: &str, nodes: &[LayoutNode], pad: f64) -> Vec<Rect> {
    if seg_len(s) <= 0.5 {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for n in nodes {
        if n.raw.id == u_id || n.raw.id == v_id {
            continue;
        }
        let r = node_rect(n);
        if r.w > 0.0 && r.h > 0.0 && seg_intersects_rect(s, r, pad) {
            hits.push(r);
        }
    }
    hits
}

pub(super) fn route_pierces_any(pts: &[Point], u_id: &str, v_id: &str, nodes: &[LayoutNode], pad: f64) -> bool {
    segments_of(pts)
        .into_iter()
        .any(|s| !seg_piercing_nodes(s, u_id, v_id, nodes, pad).is_empty())
}

pub(super) fn segs_collinear_overlap(a: Seg, b: Seg) -> bool {
    if seg_len(a) <= 4.0 || seg_len(b) <= 4.0 {
        return false;
    }
    if is_horiz_seg(a) && is_horiz_seg(b) {
        if (a.y1 - b.y1).abs() >= 2.5 {
            return false;
        }
        let lo = a.x1.min(a.x2).max(b.x1.min(b.x2));
        let hi = a.x1.max(a.x2).min(b.x1.max(b.x2));
        hi - lo > 4.5
    } else if is_vert_seg(a) && is_vert_seg(b) {
        if (a.x1 - b.x1).abs() >= 2.5 {
            return false;
        }
        let lo = a.y1.min(a.y2).max(b.y1.min(b.y2));
        let hi = a.y1.max(a.y2).min(b.y1.max(b.y2));
        hi - lo > 4.5
    } else {
        false
    }
}

pub(super) fn segs_cross(a: Seg, b: Seg) -> bool {
    if is_horiz_seg(a) && is_vert_seg(b) {
        let bx = b.x1;
        let ay = a.y1;
        bx > a.x1.min(a.x2) + 1.5
            && bx < a.x1.max(a.x2) - 1.5
            && ay > b.y1.min(b.y2) + 1.5
            && ay < b.y1.max(b.y2) - 1.5
    } else if is_vert_seg(a) && is_horiz_seg(b) {
        let ax = a.x1;
        let by = b.y1;
        ax > b.x1.min(b.x2) + 1.5
            && ax < b.x1.max(b.x2) - 1.5
            && by > a.y1.min(a.y2) + 1.5
            && by < a.y1.max(a.y2) - 1.5
    } else {
        false
    }
}

pub(super) fn clean_points(points: &[Point]) -> Vec<Point> {
    let mut pts: Vec<Point> = Vec::with_capacity(points.len());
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
    pts
}

pub(super) fn route_has_overlap(pts: &[Point], self_idx: usize, all_segs: &[Vec<Seg>]) -> bool {
    let cand_segs = segments_of(pts);
    for (ri, r_segs) in all_segs.iter().enumerate() {
        if ri == self_idx {
            continue;
        }
        for &sa in &cand_segs {
            for &sb in r_segs {
                if segs_collinear_overlap(sa, sb) {
                    return true;
                }
            }
        }
    }
    false
}

pub(super) fn route_cross_count(pts: &[Point], self_idx: usize, all_segs: &[Vec<Seg>]) -> usize {
    let cand_segs = segments_of(pts);
    let mut count = 0usize;
    for (ri, r_segs) in all_segs.iter().enumerate() {
        if ri == self_idx {
            continue;
        }
        for &sa in &cand_segs {
            for &sb in r_segs {
                if segs_cross(sa, sb) {
                    count += 1;
                }
            }
        }
    }
    count
}

fn build_shifted_segment_pts(pts: &[Point], seg_k: usize, delta: f64) -> Option<Vec<Point>> {
    if seg_k + 1 >= pts.len() {
        return None;
    }
    let a = pts[seg_k];
    let b = pts[seg_k + 1];
    let horiz = (a.y - b.y).abs() < 0.25 && (a.x - b.x).abs() > 0.5;
    let vert = (a.x - b.x).abs() < 0.25 && (a.y - b.y).abs() > 0.5;
    if !horiz && !vert {
        return None;
    }

    let is_start = seg_k == 0;
    let is_end = seg_k + 2 == pts.len();
    let len = (b.x - a.x).hypot(b.y - a.y);
    let stub = 3.5_f64.min((len - 1.5).max(0.5) * 0.35);

    if !is_start && !is_end {
        let mut out = pts.to_vec();
        if horiz {
            out[seg_k].y = round4(a.y + delta);
            out[seg_k + 1].y = round4(b.y + delta);
        } else {
            out[seg_k].x = round4(a.x + delta);
            out[seg_k + 1].x = round4(b.x + delta);
        }
        return Some(clean_points(&out));
    }

    if len <= 4.0 {
        return None;
    }

    let mut out = Vec::with_capacity(pts.len() + 4);
    out.extend_from_slice(&pts[..seg_k]);
    if horiz {
        let dir = if b.x >= a.x { 1.0 } else { -1.0 };
        let y_shift = round4(a.y + delta);
        out.push(a);
        if is_start {
            let sx = round4(a.x + dir * stub);
            out.push(Point { x: sx, y: a.y });
            out.push(Point { x: sx, y: y_shift });
        } else {
            out.push(Point {
                x: a.x,
                y: y_shift,
            });
        }
        if is_end {
            let ex = round4(b.x - dir * stub);
            out.push(Point { x: ex, y: y_shift });
            out.push(Point { x: ex, y: b.y });
        } else {
            out.push(Point {
                x: b.x,
                y: y_shift,
            });
        }
        out.push(b);
    } else {
        let dir = if b.y >= a.y { 1.0 } else { -1.0 };
        let x_shift = round4(a.x + delta);
        out.push(a);
        if is_start {
            let sy = round4(a.y + dir * stub);
            out.push(Point { x: a.x, y: sy });
            out.push(Point { x: x_shift, y: sy });
        } else {
            out.push(Point {
                x: x_shift,
                y: a.y,
            });
        }
        if is_end {
            let ey = round4(b.y - dir * stub);
            out.push(Point { x: x_shift, y: ey });
            out.push(Point { x: b.x, y: ey });
        } else {
            out.push(Point {
                x: x_shift,
                y: b.y,
            });
        }
        out.push(b);
    }
    out.extend_from_slice(&pts[(seg_k + 2)..]);
    Some(clean_points(&out))
}

fn build_detour_around_hits(
    pts: &[Point],
    seg_k: usize,
    hits: &[Rect],
    u_id: &str,
    v_id: &str,
    nodes: &[LayoutNode],
    pad: f64,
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

        let mut cands = Vec::new();
        for step in [8.0, 16.0, 26.0, 40.0, 60.0, 90.0, 130.0] {
            cands.push(round4(by1 - step));
            cands.push(round4(by2 + step));
        }
        cands.sort_by(|y1, y2| (y1 - a.y).abs().total_cmp(&(y2 - a.y).abs()));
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
            if !route_pierces_any(&cleaned, u_id, v_id, nodes, pad) {
                return Some(cleaned);
            }
        }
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

        let mut cands = Vec::new();
        for step in [8.0, 16.0, 26.0, 40.0, 60.0, 90.0, 130.0] {
            cands.push(round4(bx1 - step));
            cands.push(round4(bx2 + step));
        }
        cands.sort_by(|x1, x2| (x1 - a.x).abs().total_cmp(&(x2 - a.x).abs()));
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
            if !route_pierces_any(&cleaned, u_id, v_id, nodes, pad) {
                return Some(cleaned);
            }
        }
    }
    None
}

pub fn deconflict_routes(routes: &mut [EdgeRoute], nodes: &[LayoutNode]) {
    if routes.is_empty() || nodes.is_empty() {
        return;
    }

    let shift_offsets: &[f64] = &[
        6.0, -6.0, 12.0, -12.0, 18.0, -18.0, 24.0, -24.0, 30.0, -30.0, 38.0, -38.0, 46.0, -46.0,
        56.0, -56.0, 68.0, -68.0, 84.0, -84.0, 104.0, -104.0, 128.0, -128.0,
    ];

    let sync_all_segs = |rs: &[EdgeRoute]| -> Vec<Vec<Seg>> {
        rs.iter().map(|r| segments_of(&r.pts)).collect()
    };

    // Pass A: eliminate all non-endpoint foreign node piercings
    for _pass in 0..6 {
        let mut changed = false;
        let all_segs = sync_all_segs(routes);
        for ri in 0..routes.len() {
            let u_id = routes[ri].ce.u_id.clone();
            let v_id = routes[ri].ce.v_id.clone();
            if !route_pierces_any(&routes[ri].pts, &u_id, &v_id, nodes, 0.5) {
                continue;
            }
            let base_pts = clean_points(&routes[ri].pts);
            let segs = segments_of(&base_pts);
            for (seg_k, &s) in segs.iter().enumerate() {
                let hits = seg_piercing_nodes(s, &u_id, &v_id, nodes, 0.5);
                if hits.is_empty() {
                    continue;
                }
                let mut chosen: Option<Vec<Point>> = None;
                let mut best_cross = usize::MAX;
                for &d in shift_offsets {
                    let Some(cand) = build_shifted_segment_pts(&base_pts, seg_k, d) else {
                        continue;
                    };
                    if route_pierces_any(&cand, &u_id, &v_id, nodes, 0.5) {
                        continue;
                    }
                    let ov_pen = if route_has_overlap(&cand, ri, &all_segs) {
                        1000
                    } else {
                        0
                    };
                    let cc = ov_pen + route_cross_count(&cand, ri, &all_segs);
                    if cc < best_cross {
                        best_cross = cc;
                        chosen = Some(cand);
                        if ov_pen == 0 && cc == 0 {
                            break;
                        }
                    }
                }
                if chosen.is_none() {
                    chosen = build_detour_around_hits(
                        &base_pts, seg_k, &hits, &u_id, &v_id, nodes, 0.5,
                    )
                    .or_else(|| {
                        build_detour_around_hits(
                            &base_pts, seg_k, &hits, &u_id, &v_id, nodes, -1.5,
                        )
                    });
                }
                if let Some(new_pts) = chosen {
                    routes[ri].pts = new_pts;
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }

    // Pass B: eliminate all collinear overlaps between distinct routes
    for _pass in 0..128 {
        let mut changed = false;
        for ri in 0..routes.len() {
            routes[ri].pts = clean_points(&routes[ri].pts);
        }
        let all_segs = sync_all_segs(routes);

        let mut conflicts: Vec<(usize, usize, usize, usize)> = Vec::new();
        for i in 0..routes.len() {
            for j in (i + 1)..routes.len() {
                for (sa_k, &sa) in all_segs[i].iter().enumerate() {
                    for (sb_k, &sb) in all_segs[j].iter().enumerate() {
                        if segs_collinear_overlap(sa, sb) {
                            conflicts.push((i, sa_k, j, sb_k));
                        }
                    }
                }
            }
        }
        if conflicts.is_empty() {
            break;
        }

        for (i, sa_k, j, sb_k) in conflicts {
            let i_interior = sa_k > 0 && sa_k + 2 < routes[i].pts.len();
            let j_interior = sb_k > 0 && sb_k + 2 < routes[j].pts.len();
            let la = seg_len(all_segs[i][sa_k]);
            let lb = seg_len(all_segs[j][sb_k]);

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
                let base_pts = clean_points(&routes[target_idx].pts);
                let u_id = routes[target_idx].ce.u_id.clone();
                let v_id = routes[target_idx].ce.v_id.clone();
                let mut best_cand: Option<Vec<Point>> = None;
                let mut best_cross = usize::MAX;
                for &d in shift_offsets {
                    let Some(cand) = build_shifted_segment_pts(&base_pts, seg_k, d) else {
                        continue;
                    };
                    if route_pierces_any(&cand, &u_id, &v_id, nodes, 0.5) {
                        continue;
                    }
                    if route_has_overlap(&cand, target_idx, &all_segs) {
                        continue;
                    }
                    let cc = route_cross_count(&cand, target_idx, &all_segs);
                    if cc < best_cross {
                        best_cross = cc;
                        best_cand = Some(cand);
                        if cc == 0 {
                            break;
                        }
                    }
                }
                if let Some(new_pts) = best_cand {
                    routes[target_idx].pts = new_pts;
                    changed = true;
                    break;
                }
            }
            if changed {
                break;
            }
        }
        if !changed {
            break;
        }
    }

    // Pass C: simplify degenerate/collinear midpoints and sync route segments
    for r in routes.iter_mut() {
        r.pts = clean_points(&r.pts);
        r.segments = segments_of(&r.pts);
    }
}
