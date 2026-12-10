use std::collections::BTreeMap;

use super::deconflict::{
    clean_points, is_horiz_seg, is_vert_seg, node_rect, route_cross_count, route_has_overlap,
    route_pierces_any, seg_len, segs_collinear_overlap, segs_cross,
};
use super::geometry::{round4, seg_intersects_rect, segments_of};
use super::types::{EdgeKind, EdgeRoute, EditorialNodeShape, LayoutNode, Point, Rect, Seg, Side};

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
    let start_len = (cand[1].x - cand[0].x).hypot(cand[1].y - cand[0].y);
    let end_len = (cand[c_last].x - cand[c_last - 1].x).hypot(cand[c_last].y - cand[c_last - 1].y);
    start_len >= min_stub && end_len >= min_stub
}

fn interior_pierces_endpoints(pts: &[Point], u_rect: Rect, v_rect: Rect) -> bool {
    let segs = segments_of(pts);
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

fn cross_excluding(segs: &[Seg], skip_a: usize, skip_b: usize, all_segs: &[Vec<Seg>]) -> usize {
    let mut count = 0usize;
    for (ri, r_segs) in all_segs.iter().enumerate() {
        if ri == skip_a || ri == skip_b {
            continue;
        }
        for &sa in segs {
            for &sb in r_segs {
                if segs_cross(sa, sb) {
                    count += 1;
                }
            }
        }
    }
    count
}

fn pair_cross_count(a: &[Seg], b: &[Seg]) -> usize {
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

fn has_overlap_excluding(segs: &[Seg], skip_a: usize, skip_b: usize, all_segs: &[Vec<Seg>]) -> bool {
    for (ri, r_segs) in all_segs.iter().enumerate() {
        if ri == skip_a || ri == skip_b {
            continue;
        }
        for &sa in segs {
            for &sb in r_segs {
                if segs_collinear_overlap(sa, sb) {
                    return true;
                }
            }
        }
    }
    false
}

fn pair_has_overlap(a: &[Seg], b: &[Seg]) -> bool {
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

fn move_endpoint_coord(pts: &[Point], is_from: bool, side: Side, new_coord: f64) -> Option<Vec<Point>> {
    if pts.len() < 3 {
        return None;
    }
    let mut out = pts.to_vec();
    let last = out.len() - 1;
    let c = round4(new_coord);
    match (is_from, side) {
        (true, Side::Left | Side::Right) => {
            out[0].y = c;
            out[1].y = c;
        }
        (false, Side::Left | Side::Right) => {
            out[last].y = c;
            out[last - 1].y = c;
        }
        (true, Side::Top | Side::Bottom) => {
            out[0].x = c;
            out[1].x = c;
        }
        (false, Side::Top | Side::Bottom) => {
            out[last].x = c;
            out[last - 1].x = c;
        }
    }
    Some(clean_points(&out))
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
    port_coord: &mut BTreeMap<String, Point>,
) {
    let mut node_map: BTreeMap<&str, (usize, &LayoutNode)> = BTreeMap::new();
    for (ni, n) in nodes.iter().enumerate() {
        node_map.insert(n.raw.id.as_str(), (ni, n));
    }

    let mut groups: BTreeMap<(usize, Side), Vec<(usize, bool)>> = BTreeMap::new();
    for (ri, r) in routes.iter().enumerate() {
        if r.ce.kind == EdgeKind::SelfLoop || r.pts.len() < 3 {
            continue;
        }
        if let Some(&(ui, un)) = node_map.get(r.ce.u_id.as_str()) {
            if let Some(side) = infer_face_side(un, r.pts[0], r.pts[1]) {
                groups.entry((ui, side)).or_default().push((ri, true));
            }
        }
        if let Some(&(vi, vn)) = node_map.get(r.ce.v_id.as_str()) {
            let last = r.pts.len() - 1;
            if let Some(side) = infer_face_side(vn, r.pts[last], r.pts[last - 1]) {
                groups.entry((vi, side)).or_default().push((ri, false));
            }
        }
    }

    let mut all_segs: Vec<Vec<Seg>> = routes.iter().map(|r| segments_of(&r.pts)).collect();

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
                    let Some(cand_a) = move_endpoint_coord(&routes[ra].pts, from_a, side, cb)
                    else {
                        continue;
                    };
                    let Some(cand_b) = move_endpoint_coord(&routes[rb].pts, from_b, side, ca)
                    else {
                        continue;
                    };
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
                    let segs_a = segments_of(&cand_a);
                    let segs_b = segments_of(&cand_b);
                    if !all_segs_orthogonal(&segs_a) || !all_segs_orthogonal(&segs_b) {
                        continue;
                    }
                    let ua = routes[ra].ce.u_id.as_str();
                    let va = routes[ra].ce.v_id.as_str();
                    let ub = routes[rb].ce.u_id.as_str();
                    let vb = routes[rb].ce.v_id.as_str();
                    if route_pierces_any(&cand_a, ua, va, nodes, 1.0)
                        || route_pierces_any(&cand_b, ub, vb, nodes, 1.0)
                    {
                        continue;
                    }
                    if let (Some(&(_, un)), Some(&(_, vn))) = (node_map.get(ua), node_map.get(va)) {
                        if interior_pierces_endpoints(&cand_a, node_rect(un), node_rect(vn)) {
                            continue;
                        }
                    }
                    if let (Some(&(_, un)), Some(&(_, vn))) = (node_map.get(ub), node_map.get(vb)) {
                        if interior_pierces_endpoints(&cand_b, node_rect(un), node_rect(vn)) {
                            continue;
                        }
                    }
                    if has_overlap_excluding(&segs_a, ra, rb, &all_segs)
                        || has_overlap_excluding(&segs_b, ra, rb, &all_segs)
                        || pair_has_overlap(&segs_a, &segs_b)
                    {
                        continue;
                    }

                    let before_cross = cross_excluding(&all_segs[ra], ra, rb, &all_segs)
                        + cross_excluding(&all_segs[rb], ra, rb, &all_segs)
                        + pair_cross_count(&all_segs[ra], &all_segs[rb]);
                    let after_cross = cross_excluding(&segs_a, ra, rb, &all_segs)
                        + cross_excluding(&segs_b, ra, rb, &all_segs)
                        + pair_cross_count(&segs_a, &segs_b);

                    let before_len = wire_len(&all_segs[ra]) + wire_len(&all_segs[rb]);
                    let after_len = wire_len(&segs_a) + wire_len(&segs_b);

                    if after_cross < before_cross
                        || (after_cross == before_cross && after_len < before_len - 4.0)
                    {
                        let key_a = format!(
                            "{}:{}",
                            routes[ra].ce.idx,
                            if from_a { "from" } else { "to" }
                        );
                        let key_b = format!(
                            "{}:{}",
                            routes[rb].ce.idx,
                            if from_b { "from" } else { "to" }
                        );
                        port_coord.insert(key_a, endpoint_anchor(&cand_a, from_a));
                        port_coord.insert(key_b, endpoint_anchor(&cand_b, from_b));
                        routes[ra].pts = cand_a;
                        routes[ra].segments = segs_a.clone();
                        routes[rb].pts = cand_b;
                        routes[rb].segments = segs_b.clone();
                        all_segs[ra] = segs_a;
                        all_segs[rb] = segs_b;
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

fn move_interior_track(pts: &[Point], seg_k: usize, horiz: bool, new_coord: f64) -> Option<Vec<Point>> {
    if seg_k == 0 || seg_k + 2 >= pts.len() {
        return None;
    }
    let mut out = pts.to_vec();
    let c = round4(new_coord);
    if horiz {
        out[seg_k].y = c;
        out[seg_k + 1].y = c;
    } else {
        out[seg_k].x = c;
        out[seg_k + 1].x = c;
    }
    Some(clean_points(&out))
}

fn optimize_parallel_tracks(routes: &mut [EdgeRoute], nodes: &[LayoutNode]) {
    let mut node_map: BTreeMap<&str, &LayoutNode> = BTreeMap::new();
    for n in nodes {
        node_map.insert(n.raw.id.as_str(), n);
    }

    let mut all_segs: Vec<Vec<Seg>> = routes.iter().map(|r| segments_of(&r.pts)).collect();

    for _iter in 0..96 {
        let tracks = collect_interior_tracks(routes);
        let mut swapped = false;

        'outer: for i in 0..tracks.len() {
            let ta = tracks[i];
            for tb in tracks.iter().skip(i + 1).copied() {
                if ta.ri == tb.ri || ta.horiz != tb.horiz {
                    continue;
                }
                let diff = (ta.coord - tb.coord).abs();
                if diff <= 2.5 || diff > 160.0 {
                    continue;
                }
                if ta.span_max + 80.0 < tb.span_min || tb.span_max + 80.0 < ta.span_min {
                    continue;
                }
                let ra = ta.ri;
                let rb = tb.ri;
                let Some(cand_a) = move_interior_track(&routes[ra].pts, ta.seg_k, ta.horiz, tb.coord)
                else {
                    continue;
                };
                let Some(cand_b) = move_interior_track(&routes[rb].pts, tb.seg_k, tb.horiz, ta.coord)
                else {
                    continue;
                };
                if !preserves_terminals(&routes[ra].pts, &cand_a, 4.0)
                    || !preserves_terminals(&routes[rb].pts, &cand_b, 4.0)
                {
                    continue;
                }
                let segs_a = segments_of(&cand_a);
                let segs_b = segments_of(&cand_b);
                if !all_segs_orthogonal(&segs_a) || !all_segs_orthogonal(&segs_b) {
                    continue;
                }
                let ua = routes[ra].ce.u_id.as_str();
                let va = routes[ra].ce.v_id.as_str();
                let ub = routes[rb].ce.u_id.as_str();
                let vb = routes[rb].ce.v_id.as_str();
                if route_pierces_any(&cand_a, ua, va, nodes, 1.0)
                    || route_pierces_any(&cand_b, ub, vb, nodes, 1.0)
                {
                    continue;
                }
                if let (Some(&un), Some(&vn)) = (node_map.get(ua), node_map.get(va)) {
                    if interior_pierces_endpoints(&cand_a, node_rect(un), node_rect(vn)) {
                        continue;
                    }
                }
                if let (Some(&un), Some(&vn)) = (node_map.get(ub), node_map.get(vb)) {
                    if interior_pierces_endpoints(&cand_b, node_rect(un), node_rect(vn)) {
                        continue;
                    }
                }
                if has_overlap_excluding(&segs_a, ra, rb, &all_segs)
                    || has_overlap_excluding(&segs_b, ra, rb, &all_segs)
                    || pair_has_overlap(&segs_a, &segs_b)
                {
                    continue;
                }

                let before_cross = cross_excluding(&all_segs[ra], ra, rb, &all_segs)
                    + cross_excluding(&all_segs[rb], ra, rb, &all_segs)
                    + pair_cross_count(&all_segs[ra], &all_segs[rb]);
                let after_cross = cross_excluding(&segs_a, ra, rb, &all_segs)
                    + cross_excluding(&segs_b, ra, rb, &all_segs)
                    + pair_cross_count(&segs_a, &segs_b);

                let before_len = wire_len(&all_segs[ra]) + wire_len(&all_segs[rb]);
                let after_len = wire_len(&segs_a) + wire_len(&segs_b);

                if after_cross < before_cross
                    || (after_cross == before_cross && after_len < before_len - 6.0)
                {
                    routes[ra].pts = cand_a;
                    routes[ra].segments = segs_a.clone();
                    routes[rb].pts = cand_b;
                    routes[rb].segments = segs_b.clone();
                    all_segs[ra] = segs_a;
                    all_segs[rb] = segs_b;
                    swapped = true;
                    break 'outer;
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
    port_coord: &mut BTreeMap<String, Point>,
) {
    if routes.len() < 2 || nodes.is_empty() {
        return;
    }
    for r in routes.iter_mut() {
        r.pts = clean_points(&r.pts);
        r.segments = segments_of(&r.pts);
    }
    optimize_face_ports(routes, nodes, port_coord);
    optimize_parallel_tracks(routes, nodes);
}

pub fn simplify_route_bends(routes: &mut [EdgeRoute], nodes: &[LayoutNode]) {
    if routes.is_empty() || nodes.is_empty() {
        return;
    }
    let mut node_map: BTreeMap<&str, &LayoutNode> = BTreeMap::new();
    for n in nodes {
        node_map.insert(n.raw.id.as_str(), n);
    }
    let mut all_segs: Vec<Vec<Seg>> = routes.iter().map(|r| segments_of(&r.pts)).collect();

    for _pass in 0..3 {
        let mut any_changed = false;
        for ri in 0..routes.len() {
            if routes[ri].ce.kind == EdgeKind::SelfLoop || routes[ri].pts.len() < 5 {
                continue;
            }
            let orig = routes[ri].pts.clone();
            let orig_segs = &all_segs[ri];
            let orig_cross = route_cross_count(&orig, ri, &all_segs);
            let orig_len = wire_len(orig_segs);
            let u_id = routes[ri].ce.u_id.clone();
            let v_id = routes[ri].ce.v_id.clone();

            let mut cands: Vec<Vec<Point>> = Vec::new();
            let p0 = orig[0];
            let p_end = orig[orig.len() - 1];
            let first_horiz = is_horiz_seg(orig_segs[0]);
            let last_horiz = is_horiz_seg(orig_segs[orig_segs.len() - 1]);
            let first_vert = is_vert_seg(orig_segs[0]);
            let last_vert = is_vert_seg(orig_segs[orig_segs.len() - 1]);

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

            let mut best: Option<(usize, usize, f64, Vec<Point>, Vec<Seg>)> = None;
            for raw_cand in cands {
                let cand = clean_points(&raw_cand);
                if cand.len() > orig.len() {
                    continue;
                }
                if !preserves_terminals(&orig, &cand, 8.0) {
                    continue;
                }
                let cand_segs = segments_of(&cand);
                if !all_segs_orthogonal(&cand_segs) {
                    continue;
                }
                let cand_len = wire_len(&cand_segs);
                let improves_shape = cand.len() < orig.len()
                    || (cand.len() == orig.len() && cand_len < orig_len - 6.0);
                if !improves_shape {
                    continue;
                }
                if route_pierces_any(&cand, &u_id, &v_id, nodes, 2.0) {
                    continue;
                }
                if let (Some(&un), Some(&vn)) =
                    (node_map.get(u_id.as_str()), node_map.get(v_id.as_str()))
                {
                    if interior_pierces_endpoints(&cand, node_rect(un), node_rect(vn)) {
                        continue;
                    }
                }
                if route_has_overlap(&cand, ri, &all_segs) {
                    continue;
                }
                let cand_cross = route_cross_count(&cand, ri, &all_segs);
                if cand_cross > orig_cross {
                    continue;
                }
                let cand_key = (cand_cross, cand.len(), cand_len);
                let take = match &best {
                    None => true,
                    Some((bc, bp, bl, _, _)) => {
                        cand_key.0 < *bc
                            || (cand_key.0 == *bc && cand_key.1 < *bp)
                            || (cand_key.0 == *bc && cand_key.1 == *bp && cand_key.2 < *bl - 0.5)
                    }
                };
                if take {
                    best = Some((cand_key.0, cand_key.1, cand_key.2, cand, cand_segs));
                }
            }

            if let Some((_, _, _, new_pts, new_segs)) = best {
                routes[ri].pts = new_pts;
                routes[ri].segments = new_segs.clone();
                all_segs[ri] = new_segs;
                any_changed = true;
            }
        }
        if !any_changed {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            edge: EditorialEdge {
                from: u_id.to_string(),
                to: v_id.to_string(),
                ..Default::default()
            },
            short_label: None,
            label_text: None,
            pill_lines: None,
            badge_list: Vec::new(),
            pts,
            path_d: String::new(),
            segments: segs,
            label_box: None,
        }
    }

    #[test]
    fn polish_routes_untangles_crossing_fanout_and_syncs_port_coord() {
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
        let mut port_coord = BTreeMap::new();
        port_coord.insert("0:from".to_string(), routes[0].pts[0]);
        port_coord.insert("1:from".to_string(), routes[1].pts[0]);

        polish_routes(&mut routes, &nodes, &mut port_coord);

        assert_eq!(pair_cross_count(&routes[0].segments, &routes[1].segments), 0);
        assert_eq!(routes[0].pts[0].y, 124.0);
        assert_eq!(routes[1].pts[0].y, 156.0);
        assert_eq!(port_coord["0:from"].y, 124.0);
        assert_eq!(port_coord["1:from"].y, 156.0);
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
}
