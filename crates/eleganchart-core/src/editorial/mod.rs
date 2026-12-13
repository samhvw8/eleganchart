pub mod atlas_layout;
pub mod banded_layout;
pub mod deconflict;
pub mod emit_excalidraw;
pub mod emit_svg;
pub mod flow_layout;
pub mod geometry;
pub mod html_shell;
pub mod route_polish;
pub mod theme;
pub mod types;

use std::collections::BTreeMap;

use crate::profiles::{resolve_render_options, MotionMode, RenderOptions, ResolvedRenderOptions};

use self::banded_layout::SectionLayoutOptions;
use self::emit_excalidraw::emit_sections_excalidraw_doc;
use self::emit_svg::{BuiltSvg, FinalizedSection};
use self::flow_layout::{build_section_svg, layout_section};
use self::geometry::{esc_xml, fmt_num, FONT_SANS};
use self::html_shell::render_html_shell;
use self::types::{EditorialPage, EditorialSection, HtmlDiagramBlock, HtmlShellPage};

pub(super) mod layout_util {
    use std::collections::HashMap;

    use super::geometry::rects_overlap;
    use super::types::{
        EdgeRoute, EditorialNode, EditorialTone, LayoutNode, Point, Rect, Seg,
    };

    #[derive(Clone, Copy)]
    pub(crate) struct SpanSlot {
        pub pos: f64,
        pub a: f64,
        pub b: f64,
    }

    #[inline]
    pub(crate) fn is_healthy_phase(n: &EditorialNode) -> bool {
        n.phase_color.is_some()
            && matches!(
                n.tone,
                None | Some(EditorialTone::Default) | Some(EditorialTone::Muted)
            )
    }

    #[inline]
    pub(crate) fn node_rect(n: &LayoutNode) -> Rect {
        Rect {
            x: n.x,
            y: n.y,
            w: n.w,
            h: n.h,
        }
    }

    #[inline(always)]
    pub(crate) fn spans_overlap(a1: f64, b1: f64, a2: f64, b2: f64) -> bool {
        a1.min(b1).max(a2.min(b2)) <= a1.max(b1).min(a2.max(b2)) + 6.0
    }

    #[inline]
    pub(crate) fn overlaps_slot(
        slots: &[SpanSlot],
        cand: f64,
        sa: f64,
        sb: f64,
        min_sep: f64,
    ) -> bool {
        let lo = sa.min(sb);
        let hi = sa.max(sb);
        slots.iter().any(|s| {
            (s.pos - cand).abs() < min_sep && s.a.min(s.b).max(lo) <= s.a.max(s.b).min(hi) + 6.0
        })
    }

    pub(crate) const EMPTY_BBOX: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: -1.0,
        h: -1.0,
    };

    #[inline]
    pub(crate) fn bbox_overlaps(a: Rect, b: Rect, pad: f64) -> bool {
        a.w >= 0.0 && b.w >= 0.0 && rects_overlap(a, b, pad)
    }

    #[inline]
    pub(crate) fn pts_bbox(pts: &[Point]) -> Rect {
        let Some(&first) = pts.first() else {
            return EMPTY_BBOX;
        };
        let mut min_x = first.x;
        let mut max_x = first.x;
        let mut min_y = first.y;
        let mut max_y = first.y;
        for &p in &pts[1..] {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        Rect {
            x: min_x,
            y: min_y,
            w: max_x - min_x,
            h: max_y - min_y,
        }
    }

    #[inline]
    pub(crate) fn segs_bbox(segs: &[Seg]) -> Rect {
        let Some(&first) = segs.first() else {
            return EMPTY_BBOX;
        };
        let mut min_x = first.x1.min(first.x2);
        let mut max_x = first.x1.max(first.x2);
        let mut min_y = first.y1.min(first.y2);
        let mut max_y = first.y1.max(first.y2);
        for &s in &segs[1..] {
            min_x = min_x.min(s.x1).min(s.x2);
            max_x = max_x.max(s.x1).max(s.x2);
            min_y = min_y.min(s.y1).min(s.y2);
            max_y = max_y.max(s.y1).max(s.y2);
        }
        Rect {
            x: min_x,
            y: min_y,
            w: max_x - min_x,
            h: max_y - min_y,
        }
    }

    pub(crate) fn build_node_index_and_rects(
        nodes: &[LayoutNode],
    ) -> (HashMap<&str, usize>, Vec<Rect>) {
        let mut idx = HashMap::with_capacity(nodes.len());
        let mut rects = Vec::with_capacity(nodes.len());
        for (i, n) in nodes.iter().enumerate() {
            idx.insert(n.raw.id.as_str(), i);
            rects.push(node_rect(n));
        }
        (idx, rects)
    }

    #[inline(always)]
    pub(crate) fn seg_len(s: Seg) -> f64 {
        let dx = (s.x2 - s.x1).abs();
        let dy = (s.y2 - s.y1).abs();
        if dx == 0.0 {
            dy
        } else if dy == 0.0 {
            dx
        } else {
            dx.hypot(dy)
        }
    }

    #[inline]
    pub(crate) fn is_horiz_seg(s: Seg) -> bool {
        (s.y1 - s.y2).abs() < 0.25 && (s.x1 - s.x2).abs() > 0.5
    }

    #[inline]
    pub(crate) fn is_vert_seg(s: Seg) -> bool {
        (s.x1 - s.x2).abs() < 0.25 && (s.y1 - s.y2).abs() > 0.5
    }

    #[inline]
    pub(crate) fn seg_bbox(s: Seg) -> Rect {
        let min_x = s.x1.min(s.x2);
        let min_y = s.y1.min(s.y2);
        Rect {
            x: min_x,
            y: min_y,
            w: s.x1.max(s.x2) - min_x,
            h: s.y1.max(s.y2) - min_y,
        }
    }

    #[inline]
    pub(crate) fn seg_eq(a: Seg, b: Seg) -> bool {
        a.x1 == b.x1 && a.y1 == b.y1 && a.x2 == b.x2 && a.y2 == b.y2
    }

    pub(crate) fn changed_segs_bbox(old_segs: &[Seg], new_segs: &[Seg]) -> Rect {
        let mut b = EMPTY_BBOX;
        let mut expand = |s: Seg| {
            let r = seg_bbox(s);
            if b.w < 0.0 {
                b = r;
            } else {
                let x1 = b.x.min(r.x);
                let y1 = b.y.min(r.y);
                let x2 = (b.x + b.w).max(r.x + r.w);
                let y2 = (b.y + b.h).max(r.y + r.h);
                b = Rect {
                    x: x1,
                    y: y1,
                    w: x2 - x1,
                    h: y2 - y1,
                };
            }
        };
        for &s in old_segs {
            if !new_segs.iter().any(|&ns| seg_eq(ns, s)) {
                expand(s);
            }
        }
        for &s in new_segs {
            if !old_segs.iter().any(|&os| seg_eq(os, s)) {
                expand(s);
            }
        }
        b
    }

    #[inline]
    pub(crate) fn segs_collinear_overlap(a: Seg, b: Seg) -> bool {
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

    #[inline]
    pub(crate) fn segs_cross(a: Seg, b: Seg) -> bool {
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

    pub(crate) fn route_endpoint_indices(
        routes: &[EdgeRoute],
        node_idx: &HashMap<&str, usize>,
    ) -> Vec<(Option<usize>, Option<usize>)> {
        routes
            .iter()
            .map(|r| {
                (
                    node_idx.get(r.ce.u_id.as_str()).copied(),
                    node_idx.get(r.ce.v_id.as_str()).copied(),
                )
            })
            .collect()
    }

    #[derive(Clone, Copy)]
    struct NodeStrip {
        lo: f64,
        hi: f64,
        cross_lo: f64,
        cross_hi: f64,
        ni: u32,
    }

    /// Fixed-resolution 2D spatial grid (up to 96x96 cells) + sorted 1D strips for fast node queries.
    pub(crate) struct GridIndex {
        ox: f64,
        oy: f64,
        inv_cx: f64,
        inv_cy: f64,
        nx: usize,
        ny: usize,
        cells: Vec<Vec<u32>>,
        x_strips: Vec<Vec<NodeStrip>>,
        y_strips: Vec<Vec<NodeStrip>>,
        stamps: Vec<u32>,
        cur_stamp: u32,
    }

    impl GridIndex {
        pub(crate) fn new(min_x: f64, min_y: f64, max_x: f64, max_y: f64, cap: usize) -> Self {
            if !min_x.is_finite() || !min_y.is_finite() || !max_x.is_finite() || !max_y.is_finite()
            {
                return Self {
                    ox: 0.0,
                    oy: 0.0,
                    inv_cx: 1.0 / 128.0,
                    inv_cy: 1.0 / 128.0,
                    nx: 1,
                    ny: 1,
                    cells: vec![Vec::new()],
                    x_strips: Vec::new(),
                    y_strips: Vec::new(),
                    stamps: vec![0; cap],
                    cur_stamp: 0,
                };
            }
            let ox = min_x - 64.0;
            let oy = min_y - 64.0;
            let span_x = (max_x - min_x + 128.0).max(128.0);
            let span_y = (max_y - min_y + 128.0).max(128.0);
            let cs_x = (span_x / 96.0).max(128.0);
            let cs_y = (span_y / 96.0).max(128.0);
            let nx = ((span_x / cs_x).ceil() as usize).clamp(1, 96);
            let ny = ((span_y / cs_y).ceil() as usize).clamp(1, 96);
            let n_cells = nx * ny;
            Self {
                ox,
                oy,
                inv_cx: 1.0 / cs_x,
                inv_cy: 1.0 / cs_y,
                nx,
                ny,
                cells: vec![Vec::new(); n_cells],
                x_strips: Vec::new(),
                y_strips: Vec::new(),
                stamps: vec![0; cap],
                cur_stamp: 0,
            }
        }

        pub(crate) fn from_rects(rects: &[Rect]) -> Self {
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for r in rects {
                if r.w >= 0.0 && r.h >= 0.0 {
                    min_x = min_x.min(r.x);
                    min_y = min_y.min(r.y);
                    max_x = max_x.max(r.x + r.w);
                    max_y = max_y.max(r.y + r.h);
                }
            }
            let mut g = Self::new(min_x, min_y, max_x, max_y, rects.len());
            g.x_strips = vec![Vec::new(); g.nx];
            g.y_strips = vec![Vec::new(); g.ny];
            for (i, &r) in rects.iter().enumerate() {
                g.insert(i, r);
                if r.w > 0.0 && r.h > 0.0 {
                    let (x1, x2, y1, y2) = g.cell_bounds(r, 0.0);
                    let ni = i as u32;
                    let xs = NodeStrip {
                        lo: r.y,
                        hi: r.y + r.h,
                        cross_lo: r.x,
                        cross_hi: r.x + r.w,
                        ni,
                    };
                    for bx in x1..=x2 {
                        g.x_strips[bx].push(xs);
                    }
                    let ys = NodeStrip {
                        lo: r.x,
                        hi: r.x + r.w,
                        cross_lo: r.y,
                        cross_hi: r.y + r.h,
                        ni,
                    };
                    for by in y1..=y2 {
                        g.y_strips[by].push(ys);
                    }
                }
            }
            for s in &mut g.x_strips {
                s.sort_by(|a, b| a.lo.total_cmp(&b.lo));
            }
            for s in &mut g.y_strips {
                s.sort_by(|a, b| a.lo.total_cmp(&b.lo));
            }
            g
        }

        #[inline]
        pub(crate) fn cell_bounds(&self, r: Rect, pad: f64) -> (usize, usize, usize, usize) {
            let p = pad.max(0.0);
            let x1 = (((r.x - p - self.ox) * self.inv_cx).floor() as isize)
                .clamp(0, (self.nx - 1) as isize) as usize;
            let x2 = (((r.x + r.w + p - self.ox) * self.inv_cx).floor() as isize)
                .clamp(0, (self.nx - 1) as isize) as usize;
            let y1 = (((r.y - p - self.oy) * self.inv_cy).floor() as isize)
                .clamp(0, (self.ny - 1) as isize) as usize;
            let y2 = (((r.y + r.h + p - self.oy) * self.inv_cy).floor() as isize)
                .clamp(0, (self.ny - 1) as isize) as usize;
            (x1, x2, y1, y2)
        }

        pub(crate) fn insert(&mut self, idx: usize, r: Rect) {
            if r.w < 0.0 || r.h < 0.0 {
                return;
            }
            if idx >= self.stamps.len() {
                self.stamps.resize(idx + 1, 0);
            }
            let (x1, x2, y1, y2) = self.cell_bounds(r, 0.0);
            let idx_u32 = idx as u32;
            for cy in y1..=y2 {
                let row = cy * self.nx;
                for cx in x1..=x2 {
                    self.cells[row + cx].push(idx_u32);
                }
            }
        }

        #[inline]
        fn next_stamp(&mut self) -> u32 {
            if self.cur_stamp == u32::MAX {
                self.stamps.fill(0);
                self.cur_stamp = 1;
            } else {
                self.cur_stamp += 1;
            }
            self.cur_stamp
        }

        pub(crate) fn any_rect_overlap(&mut self, cand: Rect, pad: f64, rects: &[Rect]) -> bool {
            if rects.is_empty() || cand.w < 0.0 || cand.h < 0.0 {
                return false;
            }
            let stamp = self.next_stamp();
            let (x1, x2, y1, y2) = self.cell_bounds(cand, pad);
            for cy in y1..=y2 {
                let row = cy * self.nx;
                for cx in x1..=x2 {
                    for &idx_u in &self.cells[row + cx] {
                        let idx = idx_u as usize;
                        if self.stamps[idx] == stamp {
                            continue;
                        }
                        self.stamps[idx] = stamp;
                        if rects_overlap(cand, rects[idx], pad) {
                            return true;
                        }
                    }
                }
            }
            false
        }

        #[inline]
        fn seg_pierces_any_node(
            &mut self,
            s: Seg,
            u_idx: Option<usize>,
            v_idx: Option<usize>,
            node_rects: &[Rect],
            pad: f64,
        ) -> bool {
            let p = pad.max(0.0);
            let u32_skip = u_idx.map(|u| u as u32).unwrap_or(u32::MAX);
            let v32_skip = v_idx.map(|v| v as u32).unwrap_or(u32::MAX);
            if !self.x_strips.is_empty() && s.x1 == s.x2 {
                let x = s.x1;
                let seg_lo = s.y1.min(s.y2);
                let seg_hi = s.y1.max(s.y2);
                let bx1 = (((x - p - self.ox) * self.inv_cx).floor() as isize)
                    .clamp(0, (self.nx - 1) as isize) as usize;
                let bx2 = (((x + p - self.ox) * self.inv_cx).floor() as isize)
                    .clamp(0, (self.nx - 1) as isize) as usize;
                let hi_bound = seg_hi + pad;
                let lo_bound = seg_lo - pad;
                for bx in bx1..=bx2 {
                    for &e in &self.x_strips[bx] {
                        if e.lo >= hi_bound {
                            break;
                        }
                        if e.ni != u32_skip
                            && e.ni != v32_skip
                            && e.hi > lo_bound
                            && x > e.cross_lo - pad
                            && x < e.cross_hi + pad
                        {
                            return true;
                        }
                    }
                }
                return false;
            }
            if !self.y_strips.is_empty() && s.y1 == s.y2 {
                let y = s.y1;
                let seg_lo = s.x1.min(s.x2);
                let seg_hi = s.x1.max(s.x2);
                let by1 = (((y - p - self.oy) * self.inv_cy).floor() as isize)
                    .clamp(0, (self.ny - 1) as isize) as usize;
                let by2 = (((y + p - self.oy) * self.inv_cy).floor() as isize)
                    .clamp(0, (self.ny - 1) as isize) as usize;
                let hi_bound = seg_hi + pad;
                let lo_bound = seg_lo - pad;
                for by in by1..=by2 {
                    for &e in &self.y_strips[by] {
                        if e.lo >= hi_bound {
                            break;
                        }
                        if e.ni != u32_skip
                            && e.ni != v32_skip
                            && e.hi > lo_bound
                            && y > e.cross_lo - pad
                            && y < e.cross_hi + pad
                        {
                            return true;
                        }
                    }
                }
                return false;
            }
            let sbox = seg_bbox(s);
            let stamp = self.next_stamp();
            let (x1, x2, y1, y2) = self.cell_bounds(sbox, pad);
            for cy in y1..=y2 {
                let row = cy * self.nx;
                for cx in x1..=x2 {
                    for &ni_u in &self.cells[row + cx] {
                        let ni = ni_u as usize;
                        if self.stamps[ni] == stamp {
                            continue;
                        }
                        self.stamps[ni] = stamp;
                        if Some(ni) == u_idx || Some(ni) == v_idx {
                            continue;
                        }
                        let r = node_rects[ni];
                        if r.w > 0.0
                            && r.h > 0.0
                            && rects_overlap(sbox, r, pad)
                            && super::geometry::seg_intersects_rect(s, r, pad)
                        {
                            return true;
                        }
                    }
                }
            }
            false
        }

        pub(crate) fn any_pts_pierce_rect(
            &mut self,
            pts: &[Point],
            u_idx: Option<usize>,
            v_idx: Option<usize>,
            node_rects: &[Rect],
            pad: f64,
        ) -> bool {
            if node_rects.is_empty() || pts.len() < 2 {
                return false;
            }
            for pair in pts.windows(2) {
                let a = pair[0];
                let b = pair[1];
                if a.x == b.x && a.y == b.y {
                    continue;
                }
                let s = Seg {
                    x1: a.x,
                    y1: a.y,
                    x2: b.x,
                    y2: b.y,
                };
                if seg_len(s) <= 0.5 {
                    continue;
                }
                if self.seg_pierces_any_node(s, u_idx, v_idx, node_rects, pad) {
                    return true;
                }
            }
            false
        }

        pub(crate) fn count_pts_piercing_rects(
            &mut self,
            pts: &[Point],
            u_idx: Option<usize>,
            v_idx: Option<usize>,
            node_rects: &[Rect],
            pad: f64,
        ) -> usize {
            if node_rects.is_empty() || pts.len() < 2 {
                return 0;
            }
            let mut count = 0usize;
            for pair in pts.windows(2) {
                let a = pair[0];
                let b = pair[1];
                if a.x == b.x && a.y == b.y {
                    continue;
                }
                let s = Seg {
                    x1: a.x,
                    y1: a.y,
                    x2: b.x,
                    y2: b.y,
                };
                if seg_len(s) <= 0.5 {
                    continue;
                }
                if self.seg_pierces_any_node(s, u_idx, v_idx, node_rects, pad) {
                    count += 1;
                }
            }
            count
        }

        pub(crate) fn any_segs_pierce_rect(
            &mut self,
            segs: &[Seg],
            u_idx: Option<usize>,
            v_idx: Option<usize>,
            node_rects: &[Rect],
            pad: f64,
        ) -> bool {
            if node_rects.is_empty() || segs.is_empty() {
                return false;
            }
            for &s in segs {
                if seg_len(s) <= 0.5 {
                    continue;
                }
                if self.seg_pierces_any_node(s, u_idx, v_idx, node_rects, pad) {
                    return true;
                }
            }
            false
        }

        pub(crate) fn any_seg_pierces_rect(
            &mut self,
            s: Seg,
            u_idx: Option<usize>,
            v_idx: Option<usize>,
            node_rects: &[Rect],
            pad: f64,
        ) -> bool {
            if node_rects.is_empty() {
                return false;
            }
            let sbox = seg_bbox(s);
            let stamp = self.next_stamp();
            let (x1, x2, y1, y2) = self.cell_bounds(sbox, pad);
            for cy in y1..=y2 {
                let row = cy * self.nx;
                for cx in x1..=x2 {
                    for &ni_u in &self.cells[row + cx] {
                        let ni = ni_u as usize;
                        if self.stamps[ni] == stamp {
                            continue;
                        }
                        self.stamps[ni] = stamp;
                        if Some(ni) == u_idx || Some(ni) == v_idx {
                            continue;
                        }
                        let r = node_rects[ni];
                        if r.w > 0.0
                            && r.h > 0.0
                            && rects_overlap(sbox, r, pad)
                            && super::geometry::seg_intersects_rect(s, r, pad)
                        {
                            return true;
                        }
                    }
                }
            }
            false
        }

        pub(crate) fn collect_seg_piercing_rects(
            &mut self,
            s: Seg,
            u_idx: Option<usize>,
            v_idx: Option<usize>,
            node_rects: &[Rect],
            pad: f64,
            out: &mut Vec<Rect>,
        ) {
            out.clear();
            if node_rects.is_empty() || seg_len(s) <= 0.5 {
                return;
            }
            let sbox = seg_bbox(s);
            let stamp = self.next_stamp();
            let (x1, x2, y1, y2) = self.cell_bounds(sbox, pad);
            for cy in y1..=y2 {
                let row = cy * self.nx;
                for cx in x1..=x2 {
                    for &ni_u in &self.cells[row + cx] {
                        let ni = ni_u as usize;
                        if self.stamps[ni] == stamp {
                            continue;
                        }
                        self.stamps[ni] = stamp;
                        if Some(ni) == u_idx || Some(ni) == v_idx {
                            continue;
                        }
                        let r = node_rects[ni];
                        if r.w > 0.0
                            && r.h > 0.0
                            && rects_overlap(sbox, r, pad)
                            && super::geometry::seg_intersects_rect(s, r, pad)
                        {
                            out.push(r);
                        }
                    }
                }
            }
        }
    }

    #[derive(Clone, Copy)]
    struct OrthoSeg {
        coord: f64,
        lo: f64,
        hi: f64,
        ri: u32,
        seg_k: u16,
        long_ok: bool,
    }

    #[derive(Clone, Copy)]
    struct SegEntry {
        ri: u32,
        seg_k: u16,
        seg: Seg,
        r: Rect,
    }

    /// Orientation-split 1D orthogonal strip index + coarse 16x16 epoch grid for route acceleration.
    pub(crate) struct SegGrid {
        ox: f64,
        oy: f64,
        inv_sx: f64,
        inv_sy: f64,
        n_v: usize,
        n_h: usize,
        h_strips: Vec<Vec<OrthoSeg>>,
        v_strips: Vec<Vec<OrthoSeg>>,
        other_segs: Vec<SegEntry>,
        route_h_strips: Vec<Vec<u16>>,
        route_v_strips: Vec<Vec<u16>>,
        route_has_other: Vec<bool>,
        inv_ep_x: f64,
        inv_ep_y: f64,
        ep_nx: usize,
        ep_ny: usize,
        cell_vers: Vec<u32>,
        cur_epoch: u32,
    }

    impl SegGrid {
        pub(crate) fn from_all_segs(all_segs: &[Vec<Seg>], route_bboxes: &[Rect]) -> Self {
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for r in route_bboxes {
                if r.w >= 0.0 && r.h >= 0.0 {
                    min_x = min_x.min(r.x);
                    min_y = min_y.min(r.y);
                    max_x = max_x.max(r.x + r.w);
                    max_y = max_y.max(r.y + r.h);
                }
            }
            let (ox, oy, inv_sx, inv_sy, n_v, n_h, inv_ep_x, inv_ep_y, ep_nx, ep_ny) =
                if !min_x.is_finite()
                    || !min_y.is_finite()
                    || !max_x.is_finite()
                    || !max_y.is_finite()
                {
                    (
                        0.0,
                        0.0,
                        1.0 / 32.0,
                        1.0 / 32.0,
                        1usize,
                        1usize,
                        1.0 / 128.0,
                        1.0 / 128.0,
                        1usize,
                        1usize,
                    )
                } else {
                    let ox = min_x - 64.0;
                    let oy = min_y - 64.0;
                    let span_x = (max_x - min_x + 128.0).max(32.0);
                    let span_y = (max_y - min_y + 128.0).max(32.0);
                    let strip_w = (span_x / 512.0).max(32.0);
                    let strip_h = (span_y / 512.0).max(32.0);
                    let n_v = ((span_x / strip_w).ceil() as usize).clamp(1, 512);
                    let n_h = ((span_y / strip_h).ceil() as usize).clamp(1, 512);
                    let ep_x = (span_x / 16.0).max(128.0);
                    let ep_y = (span_y / 16.0).max(128.0);
                    let ep_nx = ((span_x / ep_x).ceil() as usize).clamp(1, 16);
                    let ep_ny = ((span_y / ep_y).ceil() as usize).clamp(1, 16);
                    (
                        ox,
                        oy,
                        1.0 / strip_w,
                        1.0 / strip_h,
                        n_v,
                        n_h,
                        1.0 / ep_x,
                        1.0 / ep_y,
                        ep_nx,
                        ep_ny,
                    )
                };
            let n_routes = all_segs.len();
            let mut g = Self {
                ox,
                oy,
                inv_sx,
                inv_sy,
                n_v,
                n_h,
                h_strips: vec![Vec::new(); n_h],
                v_strips: vec![Vec::new(); n_v],
                other_segs: Vec::new(),
                route_h_strips: vec![Vec::new(); n_routes],
                route_v_strips: vec![Vec::new(); n_routes],
                route_has_other: vec![false; n_routes],
                inv_ep_x,
                inv_ep_y,
                ep_nx,
                ep_ny,
                cell_vers: vec![0; ep_nx * ep_ny],
                cur_epoch: 0,
            };
            for (ri, segs) in all_segs.iter().enumerate() {
                g.insert_route_segs(ri, segs);
            }
            g
        }

        #[inline(always)]
        fn y_strip(&self, y: f64) -> usize {
            (((y - self.oy) * self.inv_sy).floor() as isize).clamp(0, (self.n_h - 1) as isize)
                as usize
        }

        #[inline(always)]
        fn x_strip(&self, x: f64) -> usize {
            (((x - self.ox) * self.inv_sx).floor() as isize).clamp(0, (self.n_v - 1) as isize)
                as usize
        }

        #[inline(always)]
        fn epoch_bounds(&self, r: Rect, pad: f64) -> (usize, usize, usize, usize) {
            let p = pad.max(0.0);
            let x1 = (((r.x - p - self.ox) * self.inv_ep_x).floor() as isize)
                .clamp(0, (self.ep_nx - 1) as isize) as usize;
            let x2 = (((r.x + r.w + p - self.ox) * self.inv_ep_x).floor() as isize)
                .clamp(0, (self.ep_nx - 1) as isize) as usize;
            let y1 = (((r.y - p - self.oy) * self.inv_ep_y).floor() as isize)
                .clamp(0, (self.ep_ny - 1) as isize) as usize;
            let y2 = (((r.y + r.h + p - self.oy) * self.inv_ep_y).floor() as isize)
                .clamp(0, (self.ep_ny - 1) as isize) as usize;
            (x1, x2, y1, y2)
        }

        fn insert_route_segs(&mut self, ri: usize, segs: &[Seg]) {
            let ri_u32 = ri as u32;
            for (seg_k, &seg) in segs.iter().enumerate() {
                let long_ok = seg_len(seg) > 4.0;
                if is_horiz_seg(seg) {
                    let by = self.y_strip(seg.y1);
                    self.h_strips[by].push(OrthoSeg {
                        coord: seg.y1,
                        lo: seg.x1.min(seg.x2),
                        hi: seg.x1.max(seg.x2),
                        ri: ri_u32,
                        seg_k: seg_k as u16,
                        long_ok,
                    });
                    let by_u16 = by as u16;
                    if !self.route_h_strips[ri].contains(&by_u16) {
                        self.route_h_strips[ri].push(by_u16);
                    }
                } else if is_vert_seg(seg) {
                    let bx = self.x_strip(seg.x1);
                    self.v_strips[bx].push(OrthoSeg {
                        coord: seg.x1,
                        lo: seg.y1.min(seg.y2),
                        hi: seg.y1.max(seg.y2),
                        ri: ri_u32,
                        seg_k: seg_k as u16,
                        long_ok,
                    });
                    let bx_u16 = bx as u16;
                    if !self.route_v_strips[ri].contains(&bx_u16) {
                        self.route_v_strips[ri].push(bx_u16);
                    }
                } else {
                    self.other_segs.push(SegEntry {
                        ri: ri_u32,
                        seg_k: seg_k as u16,
                        seg,
                        r: seg_bbox(seg),
                    });
                    self.route_has_other[ri] = true;
                }
            }
        }

        pub(crate) fn update_route(&mut self, ri: usize, new_segs: &[Seg]) {
            let ri_u32 = ri as u32;
            for by_u in std::mem::take(&mut self.route_h_strips[ri]) {
                self.h_strips[by_u as usize].retain(|e| e.ri != ri_u32);
            }
            for bx_u in std::mem::take(&mut self.route_v_strips[ri]) {
                self.v_strips[bx_u as usize].retain(|e| e.ri != ri_u32);
            }
            if self.route_has_other[ri] {
                self.other_segs.retain(|e| e.ri != ri_u32);
                self.route_has_other[ri] = false;
            }
            self.insert_route_segs(ri, new_segs);
        }

        #[inline]
        pub(crate) fn bump_box(&mut self, r: Rect, pad: f64) {
            if r.w < 0.0 || r.h < 0.0 {
                return;
            }
            if self.cur_epoch == u32::MAX {
                self.cell_vers.fill(0);
                self.cur_epoch = 1;
            } else {
                self.cur_epoch += 1;
            }
            let e = self.cur_epoch;
            let (x1, x2, y1, y2) = self.epoch_bounds(r, pad);
            for cy in y1..=y2 {
                let row = cy * self.ep_nx;
                for cx in x1..=x2 {
                    self.cell_vers[row + cx] = e;
                }
            }
        }

        #[inline]
        pub(crate) fn max_cell_ver(&self, r: Rect, pad: f64) -> u32 {
            if r.w < 0.0 || r.h < 0.0 {
                return 0;
            }
            let (x1, x2, y1, y2) = self.epoch_bounds(r, pad);
            let mut m = 0u32;
            for cy in y1..=y2 {
                let row = cy * self.ep_nx;
                for &v in &self.cell_vers[(row + x1)..=(row + x2)] {
                    if v > m {
                        m = v;
                    }
                }
            }
            m
        }

        pub(crate) fn invalidate_valid_near(
            &self,
            diff: Rect,
            diff_pad: f64,
            query_bboxes: &[Rect],
            query_pad: f64,
            valid: &mut [bool],
        ) {
            if diff.w < 0.0 || diff.h < 0.0 {
                return;
            }
            let (bx1, bx2, by1, by2) = self.epoch_bounds(diff, diff_pad);
            for (r, v) in valid.iter_mut().enumerate() {
                if !*v {
                    continue;
                }
                let rb = query_bboxes[r];
                if rb.w < 0.0 || rb.h < 0.0 {
                    continue;
                }
                let (rx1, rx2, ry1, ry2) = self.epoch_bounds(rb, query_pad);
                if rx1 <= bx2 && rx2 >= bx1 && ry1 <= by2 && ry2 >= by1 {
                    *v = false;
                }
            }
        }

        #[inline]
        fn seg_overlaps_any(&self, sa: Seg, skip_a: usize, skip_b: usize) -> bool {
            if seg_len(sa) <= 4.0 {
                return false;
            }
            if is_horiz_seg(sa) {
                let c = sa.y1;
                let lo = sa.x1.min(sa.x2);
                let hi = sa.x1.max(sa.x2);
                let y1 = self.y_strip(c - 2.5);
                let y2 = self.y_strip(c + 2.5);
                for by in y1..=y2 {
                    for &e in &self.h_strips[by] {
                        if !e.long_ok {
                            continue;
                        }
                        let ri = e.ri as usize;
                        if ri == skip_a || ri == skip_b {
                            continue;
                        }
                        if (e.coord - c).abs() < 2.5 && e.hi.min(hi) - e.lo.max(lo) > 4.5 {
                            return true;
                        }
                    }
                }
            } else if is_vert_seg(sa) {
                let c = sa.x1;
                let lo = sa.y1.min(sa.y2);
                let hi = sa.y1.max(sa.y2);
                let x1 = self.x_strip(c - 2.5);
                let x2 = self.x_strip(c + 2.5);
                for bx in x1..=x2 {
                    for &e in &self.v_strips[bx] {
                        if !e.long_ok {
                            continue;
                        }
                        let ri = e.ri as usize;
                        if ri == skip_a || ri == skip_b {
                            continue;
                        }
                        if (e.coord - c).abs() < 2.5 && e.hi.min(hi) - e.lo.max(lo) > 4.5 {
                            return true;
                        }
                    }
                }
            } else {
                return false;
            }
            if !self.other_segs.is_empty() {
                for &e in &self.other_segs {
                    let ri = e.ri as usize;
                    if ri != skip_a && ri != skip_b && segs_collinear_overlap(sa, e.seg) {
                        return true;
                    }
                }
            }
            false
        }

        pub(crate) fn has_overlap_segs(
            &mut self,
            cand_segs: &[Seg],
            skip_a: usize,
            skip_b: usize,
        ) -> bool {
            for &sa in cand_segs {
                if self.seg_overlaps_any(sa, skip_a, skip_b) {
                    return true;
                }
            }
            false
        }

        pub(crate) fn has_overlap_pts(
            &mut self,
            pts: &[Point],
            skip_a: usize,
            skip_b: usize,
        ) -> bool {
            if pts.len() < 2 {
                return false;
            }
            for pair in pts.windows(2) {
                let a = pair[0];
                let b = pair[1];
                if a.x == b.x && a.y == b.y {
                    continue;
                }
                let sa = Seg {
                    x1: a.x,
                    y1: a.y,
                    x2: b.x,
                    y2: b.y,
                };
                if self.seg_overlaps_any(sa, skip_a, skip_b) {
                    return true;
                }
            }
            false
        }

        pub(crate) fn cross_count_segs(
            &mut self,
            cand_segs: &[Seg],
            skip_a: usize,
            skip_b: usize,
        ) -> usize {
            self.cross_count_segs_capped(cand_segs, skip_a, skip_b, usize::MAX)
        }

        #[inline]
        pub(crate) fn has_any_cross_segs(
            &mut self,
            cand_segs: &[Seg],
            skip_a: usize,
            skip_b: usize,
        ) -> bool {
            self.cross_count_segs_capped(cand_segs, skip_a, skip_b, 0) > 0
        }

        #[inline]
        fn seg_cross_count_capped(
            &self,
            sa: Seg,
            skip_a: usize,
            skip_b: usize,
            rem_limit: usize,
            count: &mut usize,
        ) -> bool {
            if is_horiz_seg(sa) {
                let c = sa.y1;
                let lo = sa.x1.min(sa.x2);
                let hi = sa.x1.max(sa.x2);
                if hi - lo <= 3.0 {
                    return false;
                }
                let x1 = self.x_strip(lo + 1.5);
                let x2 = self.x_strip(hi - 1.5);
                let lo_pad = lo + 1.5;
                let hi_pad = hi - 1.5;
                for bx in x1..=x2 {
                    for &e in &self.v_strips[bx] {
                        let ri = e.ri as usize;
                        if ri == skip_a || ri == skip_b {
                            continue;
                        }
                        if e.coord > lo_pad
                            && e.coord < hi_pad
                            && c > e.lo + 1.5
                            && c < e.hi - 1.5
                        {
                            *count += 1;
                            if *count > rem_limit {
                                return true;
                            }
                        }
                    }
                }
            } else if is_vert_seg(sa) {
                let c = sa.x1;
                let lo = sa.y1.min(sa.y2);
                let hi = sa.y1.max(sa.y2);
                if hi - lo <= 3.0 {
                    return false;
                }
                let y1 = self.y_strip(lo + 1.5);
                let y2 = self.y_strip(hi - 1.5);
                let lo_pad = lo + 1.5;
                let hi_pad = hi - 1.5;
                for by in y1..=y2 {
                    for &e in &self.h_strips[by] {
                        let ri = e.ri as usize;
                        if ri == skip_a || ri == skip_b {
                            continue;
                        }
                        if e.coord > lo_pad
                            && e.coord < hi_pad
                            && c > e.lo + 1.5
                            && c < e.hi - 1.5
                        {
                            *count += 1;
                            if *count > rem_limit {
                                return true;
                            }
                        }
                    }
                }
            } else {
                return false;
            }
            if !self.other_segs.is_empty() {
                for &e in &self.other_segs {
                    let ri = e.ri as usize;
                    if ri != skip_a && ri != skip_b && segs_cross(sa, e.seg) {
                        *count += 1;
                        if *count > rem_limit {
                            return true;
                        }
                    }
                }
            }
            false
        }

        pub(crate) fn cross_count_segs_capped(
            &mut self,
            cand_segs: &[Seg],
            skip_a: usize,
            skip_b: usize,
            limit: usize,
        ) -> usize {
            let mut count = 0usize;
            for &sa in cand_segs {
                if self.seg_cross_count_capped(sa, skip_a, skip_b, limit, &mut count) {
                    return count;
                }
            }
            count
        }

        #[inline]
        fn seg_cross_count_range(
            &self,
            is_horiz: bool,
            coord: f64,
            lo: f64,
            lo_incl: bool,
            hi: f64,
            hi_incl: bool,
            skip_a: usize,
            skip_b: usize,
        ) -> usize {
            if lo >= hi && !(lo == hi && lo_incl && hi_incl) {
                return 0;
            }
            let mut count = 0usize;
            if is_horiz {
                let x1 = self.x_strip(lo);
                let x2 = self.x_strip(hi);
                for bx in x1..=x2 {
                    for &e in &self.v_strips[bx] {
                        let ri = e.ri as usize;
                        if ri == skip_a || ri == skip_b {
                            continue;
                        }
                        let ok_lo = if lo_incl { e.coord >= lo } else { e.coord > lo };
                        let ok_hi = if hi_incl { e.coord <= hi } else { e.coord < hi };
                        if ok_lo && ok_hi && coord > e.lo + 1.5 && coord < e.hi - 1.5 {
                            count += 1;
                        }
                    }
                }
            } else {
                let y1 = self.y_strip(lo);
                let y2 = self.y_strip(hi);
                for by in y1..=y2 {
                    for &e in &self.h_strips[by] {
                        let ri = e.ri as usize;
                        if ri == skip_a || ri == skip_b {
                            continue;
                        }
                        let ok_lo = if lo_incl { e.coord >= lo } else { e.coord > lo };
                        let ok_hi = if hi_incl { e.coord <= hi } else { e.coord < hi };
                        if ok_lo && ok_hi && coord > e.lo + 1.5 && coord < e.hi - 1.5 {
                            count += 1;
                        }
                    }
                }
            }
            if !self.other_segs.is_empty() {
                let (ax0, ay0, ax1, ay1) = if is_horiz {
                    (lo - 1.5, coord, hi + 1.5, coord)
                } else {
                    (coord, lo - 1.5, coord, hi + 1.5)
                };
                let full_seg = Seg {
                    x1: ax0,
                    y1: ay0,
                    x2: ax1,
                    y2: ay1,
                };
                for &e in &self.other_segs {
                    let ri = e.ri as usize;
                    if ri != skip_a && ri != skip_b && segs_cross(full_seg, e.seg) {
                        let ix = if is_horiz {
                            let dx = e.seg.x2 - e.seg.x1;
                            let dy = e.seg.y2 - e.seg.y1;
                            if dy.abs() > 1e-9 {
                                e.seg.x1 + dx * ((coord - e.seg.y1) / dy)
                            } else {
                                e.seg.x1
                            }
                        } else {
                            let dx = e.seg.x2 - e.seg.x1;
                            let dy = e.seg.y2 - e.seg.y1;
                            if dx.abs() > 1e-9 {
                                e.seg.y1 + dy * ((coord - e.seg.x1) / dx)
                            } else {
                                e.seg.y1
                            }
                        };
                        let ok_lo = if lo_incl { ix >= lo } else { ix > lo };
                        let ok_hi = if hi_incl { ix <= hi } else { ix < hi };
                        if ok_lo && ok_hi {
                            count += 1;
                        }
                    }
                }
            }
            count
        }

        pub(crate) fn swapped_parallel_track_cross_delta(
            &mut self,
            old_a: Seg,
            old_b: Seg,
            new_a: Seg,
            new_b: Seg,
            skip_a: usize,
            skip_b: usize,
        ) -> (usize, usize) {
            let horiz = is_horiz_seg(old_a);
            let (ca, cb, xa0, xa1, xb0, xb1) = if horiz {
                (
                    old_a.y1,
                    old_b.y1,
                    old_a.x1.min(old_a.x2),
                    old_a.x1.max(old_a.x2),
                    old_b.x1.min(old_b.x2),
                    old_b.x1.max(old_b.x2),
                )
            } else {
                (
                    old_a.x1,
                    old_b.x1,
                    old_a.y1.min(old_a.y2),
                    old_a.y1.max(old_a.y2),
                    old_b.y1.min(old_b.y2),
                    old_b.y1.max(old_b.y2),
                )
            };
            let _ = (new_a, new_b);
            let la = xa0 + 1.5;
            let ha = xa1 - 1.5;
            let lb = xb0 + 1.5;
            let hb = xb1 - 1.5;
            let mut before = 0usize;
            let mut after = 0usize;
            if ha <= la || hb <= lb || (ca - cb).abs() < 1e-6 {
                return (
                    self.cross_count_segs(&[old_a, old_b], skip_a, skip_b),
                    self.cross_count_segs(&[new_a, new_b], skip_a, skip_b),
                );
            }
            let ov_lo = la.max(lb);
            let ov_hi = ha.min(hb);
            if ov_hi <= ov_lo {
                before += self.seg_cross_count_range(horiz, ca, la, false, ha, false, skip_a, skip_b);
                before += self.seg_cross_count_range(horiz, cb, lb, false, hb, false, skip_a, skip_b);
                after += self.seg_cross_count_range(horiz, cb, la, false, ha, false, skip_a, skip_b);
                after += self.seg_cross_count_range(horiz, ca, lb, false, hb, false, skip_a, skip_b);
                return (before, after);
            }
            if la < lb {
                let r_hi = lb.min(ha);
                let r_hi_incl = ha > lb;
                before += self.seg_cross_count_range(horiz, ca, la, false, r_hi, r_hi_incl, skip_a, skip_b);
                after += self.seg_cross_count_range(horiz, cb, la, false, r_hi, r_hi_incl, skip_a, skip_b);
            }
            if ha > hb {
                let r_lo = hb.max(la);
                let r_lo_incl = la < hb;
                before += self.seg_cross_count_range(horiz, ca, r_lo, r_lo_incl, ha, false, skip_a, skip_b);
                after += self.seg_cross_count_range(horiz, cb, r_lo, r_lo_incl, ha, false, skip_a, skip_b);
            }
            if lb < la {
                let r_hi = la.min(hb);
                let r_hi_incl = hb > la;
                before += self.seg_cross_count_range(horiz, cb, lb, false, r_hi, r_hi_incl, skip_a, skip_b);
                after += self.seg_cross_count_range(horiz, ca, lb, false, r_hi, r_hi_incl, skip_a, skip_b);
            }
            if hb > ha {
                let r_lo = ha.max(lb);
                let r_lo_incl = lb < ha;
                before += self.seg_cross_count_range(horiz, cb, r_lo, r_lo_incl, hb, false, skip_a, skip_b);
                after += self.seg_cross_count_range(horiz, ca, r_lo, r_lo_incl, hb, false, skip_a, skip_b);
            }
            (before, after)
        }

        pub(crate) fn any_route_hit_rect(&self, cand: Rect, pad: f64, skip_ri: usize) -> bool {
            if cand.w < 0.0 || cand.h < 0.0 {
                return false;
            }
            let x_lo = cand.x - pad;
            let x_hi = cand.x + cand.w + pad;
            let y_lo = cand.y - pad;
            let y_hi = cand.y + cand.h + pad;
            let y1 = self.y_strip(y_lo);
            let y2 = self.y_strip(y_hi);
            for by in y1..=y2 {
                for &e in &self.h_strips[by] {
                    if e.ri as usize != skip_ri
                        && e.coord > y_lo
                        && e.coord < y_hi
                        && e.hi > x_lo
                        && e.lo < x_hi
                    {
                        return true;
                    }
                }
            }
            let x1 = self.x_strip(x_lo);
            let x2 = self.x_strip(x_hi);
            for bx in x1..=x2 {
                for &e in &self.v_strips[bx] {
                    if e.ri as usize != skip_ri
                        && e.coord > x_lo
                        && e.coord < x_hi
                        && e.hi > y_lo
                        && e.lo < y_hi
                    {
                        return true;
                    }
                }
            }
            if !self.other_segs.is_empty() {
                for &e in &self.other_segs {
                    if e.ri as usize != skip_ri && super::geometry::seg_intersects_rect(e.seg, cand, pad)
                    {
                        return true;
                    }
                }
            }
            false
        }

        pub(crate) fn count_route_hits_rect(
            &self,
            cand: Rect,
            pad: f64,
            skip_ri: usize,
            seen_buf: &mut Vec<u32>,
        ) -> usize {
            seen_buf.clear();
            if cand.w < 0.0 || cand.h < 0.0 {
                return 0;
            }
            let x_lo = cand.x - pad;
            let x_hi = cand.x + cand.w + pad;
            let y_lo = cand.y - pad;
            let y_hi = cand.y + cand.h + pad;
            let y1 = self.y_strip(y_lo);
            let y2 = self.y_strip(y_hi);
            for by in y1..=y2 {
                for &e in &self.h_strips[by] {
                    if e.ri as usize != skip_ri
                        && e.coord > y_lo
                        && e.coord < y_hi
                        && e.hi > x_lo
                        && e.lo < x_hi
                        && !seen_buf.contains(&e.ri)
                    {
                        seen_buf.push(e.ri);
                    }
                }
            }
            let x1 = self.x_strip(x_lo);
            let x2 = self.x_strip(x_hi);
            for bx in x1..=x2 {
                for &e in &self.v_strips[bx] {
                    if e.ri as usize != skip_ri
                        && e.coord > x_lo
                        && e.coord < x_hi
                        && e.hi > y_lo
                        && e.lo < y_hi
                        && !seen_buf.contains(&e.ri)
                    {
                        seen_buf.push(e.ri);
                    }
                }
            }
            if !self.other_segs.is_empty() {
                for &e in &self.other_segs {
                    if e.ri as usize != skip_ri
                        && !seen_buf.contains(&e.ri)
                        && super::geometry::seg_intersects_rect(e.seg, cand, pad)
                    {
                        seen_buf.push(e.ri);
                    }
                }
            }
            seen_buf.len()
        }

        pub(crate) fn cross_count_pts(
            &mut self,
            pts: &[Point],
            skip_a: usize,
            skip_b: usize,
        ) -> usize {
            self.cross_count_pts_capped(pts, skip_a, skip_b, usize::MAX)
        }

        pub(crate) fn cross_count_pts_capped(
            &mut self,
            pts: &[Point],
            skip_a: usize,
            skip_b: usize,
            limit: usize,
        ) -> usize {
            if pts.len() < 2 {
                return 0;
            }
            let mut count = 0usize;
            for pair in pts.windows(2) {
                let a = pair[0];
                let b = pair[1];
                if a.x == b.x && a.y == b.y {
                    continue;
                }
                let sa = Seg {
                    x1: a.x,
                    y1: a.y,
                    x2: b.x,
                    y2: b.y,
                };
                if self.seg_cross_count_capped(sa, skip_a, skip_b, limit, &mut count) {
                    return count;
                }
            }
            count
        }


        pub(crate) fn collect_collinear_overlaps_for_route(
            &mut self,
            i: usize,
            segs_i: &[Seg],
            out: &mut Vec<(usize, usize, usize)>,
        ) {
            out.clear();
            for (sa_k, &sa) in segs_i.iter().enumerate() {
                if seg_len(sa) <= 4.0 {
                    continue;
                }
                if is_horiz_seg(sa) {
                    let c = sa.y1;
                    let lo = sa.x1.min(sa.x2);
                    let hi = sa.x1.max(sa.x2);
                    let y1 = self.y_strip(c - 2.5);
                    let y2 = self.y_strip(c + 2.5);
                    for by in y1..=y2 {
                        for &e in &self.h_strips[by] {
                            let j = e.ri as usize;
                            if j > i
                                && e.long_ok
                                && (e.coord - c).abs() < 2.5
                                && e.hi.min(hi) - e.lo.max(lo) > 4.5
                            {
                                out.push((j, sa_k, e.seg_k as usize));
                            }
                        }
                    }
                } else if is_vert_seg(sa) {
                    let c = sa.x1;
                    let lo = sa.y1.min(sa.y2);
                    let hi = sa.y1.max(sa.y2);
                    let x1 = self.x_strip(c - 2.5);
                    let x2 = self.x_strip(c + 2.5);
                    for bx in x1..=x2 {
                        for &e in &self.v_strips[bx] {
                            let j = e.ri as usize;
                            if j > i
                                && e.long_ok
                                && (e.coord - c).abs() < 2.5
                                && e.hi.min(hi) - e.lo.max(lo) > 4.5
                            {
                                out.push((j, sa_k, e.seg_k as usize));
                            }
                        }
                    }
                }
                if !self.other_segs.is_empty() {
                    for &e in &self.other_segs {
                        let j = e.ri as usize;
                        if j > i && segs_collinear_overlap(sa, e.seg) {
                            out.push((j, sa_k, e.seg_k as usize));
                        }
                    }
                }
            }
            out.sort_unstable();
        }

        pub(crate) fn mark_routes_near_segs(
            &mut self,
            segs: &[Seg],
            pad: f64,
            flags: &mut [bool],
            val: bool,
        ) {
            let p = pad.max(0.0);
            for &s in segs {
                let sbox = seg_bbox(s);
                let sx1 = sbox.x - p;
                let sx2 = sbox.x + sbox.w + p;
                let sy1 = sbox.y - p;
                let sy2 = sbox.y + sbox.h + p;
                let hy1 = self.y_strip(sy1 - 0.25);
                let hy2 = self.y_strip(sy2 + 0.25);
                for by in hy1..=hy2 {
                    for &e in &self.h_strips[by] {
                        if e.hi >= sx1 && e.lo <= sx2 && e.coord + 0.25 >= sy1 && e.coord - 0.25 <= sy2
                        {
                            flags[e.ri as usize] = val;
                        }
                    }
                }
                let vx1 = self.x_strip(sx1 - 0.25);
                let vx2 = self.x_strip(sx2 + 0.25);
                for bx in vx1..=vx2 {
                    for &e in &self.v_strips[bx] {
                        if e.hi >= sy1 && e.lo <= sy2 && e.coord + 0.25 >= sx1 && e.coord - 0.25 <= sx2
                        {
                            flags[e.ri as usize] = val;
                        }
                    }
                }
                if !self.other_segs.is_empty() {
                    for &e in &self.other_segs {
                        if rects_overlap(sbox, e.r, pad) {
                            flags[e.ri as usize] = val;
                        }
                    }
                }
            }
        }
    }
}

fn section_layout_options(
    resolved: &ResolvedRenderOptions,
    allow_motion: bool,
) -> SectionLayoutOptions<'_> {
    SectionLayoutOptions {
        theme: resolved.theme,
        profile: resolved.profile.as_ref(),
        density: resolved.density,
        layout: resolved.layout,
        layout_explicit: resolved.layout_explicit,
        edge_style: resolved.edge_style,
        motion: if allow_motion {
            resolved.motion
        } else {
            MotionMode::Off
        },
    }
}

pub fn render_editorial_svg(
    sections: &[EditorialSection],
    slug_prefix: &str,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let layout_opts = section_layout_options(&resolved, true);

    let built: Vec<(&EditorialSection, BuiltSvg)> = sections
        .iter()
        .enumerate()
        .map(|(idx, sec)| (sec, build_section_svg(sec, idx, slug_prefix, layout_opts)))
        .collect();

    if built.len() == 1 {
        let b = &built[0].1;
        return Ok(BuiltSvg {
            svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", b.svg),
            width: b.width,
            height: b.height,
        });
    }

    let max_w = built
        .iter()
        .map(|(_, b)| b.width)
        .fold(760.0_f64, f64::max);
    let gap = 24.0;
    let header_h = 28.0;
    let mut y = 0.0;
    let mut parts: Vec<String> = Vec::new();
    for (sec, b) in built {
        if let Some(ref title) = sec.title {
            if !title.is_empty() {
                parts.push(format!(
                    "<text x=\"4\" y=\"{}\" fill=\"#0f172a\" font-size=\"13\" font-weight=\"600\" font-family=\"{FONT_SANS}\">{}</text>",
                    fmt_num(y + 18.0),
                    esc_xml(title)
                ));
                y += header_h;
            }
        }
        parts.push(format!(
            "<g transform=\"translate(0,{})\">{}</g>",
            fmt_num(y),
            b.svg
        ));
        y += b.height + gap;
    }
    let total_h = (y - gap).max(120.0);
    let max_w_s = fmt_num(max_w);
    let total_h_s = fmt_num(total_h);
    let mut lines = Vec::with_capacity(parts.len() + 3);
    lines.push("<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string());
    lines.push(format!(
        "<svg viewBox=\"0 0 {max_w_s} {total_h_s}\" width=\"{max_w_s}\" height=\"{total_h_s}\" xmlns=\"http://www.w3.org/2000/svg\">"
    ));
    lines.extend(parts);
    lines.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: lines.join("\n"),
        width: max_w,
        height: total_h,
    })
}

pub(crate) fn build_editorial_excalidraw_doc(
    sections: &[EditorialSection],
    slug_prefix: &str,
    options: Option<&RenderOptions>,
) -> Result<crate::excalidraw::ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout_opts = section_layout_options(&resolved, false);
    let finalized: Vec<FinalizedSection<'_>> = sections
        .iter()
        .enumerate()
        .map(|(idx, sec)| layout_section(sec, idx, slug_prefix, layout_opts))
        .collect();
    Ok(emit_sections_excalidraw_doc(&finalized))
}

pub fn render_editorial_excalidraw(
    sections: &[EditorialSection],
    slug_prefix: &str,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_editorial_excalidraw_doc(sections, slug_prefix, options)?
        .to_json()
}

pub fn render_editorial_html(
    page: &EditorialPage,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let resolved = resolve_render_options(options)?;
    let layout_opts = section_layout_options(&resolved, false);
    let slug = crate::parse_util::slugify(&page.title, "statechart");

    let blocks: Vec<HtmlDiagramBlock> = page
        .sections
        .iter()
        .enumerate()
        .map(|(i, section)| {
            let built = build_section_svg(section, i, &slug, layout_opts);
            let title = section
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&page.title)
                .to_string();
            let meta = section
                .subtitle
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    format!(
                        "{} nodes · {} edges · {}×{}",
                        section.nodes.len(),
                        section.edges.len(),
                        fmt_num(built.width),
                        fmt_num(built.height)
                    )
                });
            HtmlDiagramBlock {
                title,
                meta,
                svg: built.svg,
            }
        })
        .collect();

    let table_rows: Vec<Vec<String>> = page
        .sections
        .iter()
        .flat_map(|sec| {
            let name_of: BTreeMap<&str, &str> = sec
                .nodes
                .iter()
                .map(|n| (n.id.as_str(), n.label.as_str()))
                .collect();
            let sec_name = sec
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&sec.id);
            sec.edges.iter().map(move |e| {
                let from_name = name_of.get(e.from.as_str()).copied().unwrap_or(&e.from);
                let to_name = name_of.get(e.to.as_str()).copied().unwrap_or(&e.to);
                let label = e
                    .label
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("→");
                vec![
                    sec_name.to_string(),
                    from_name.to_string(),
                    label.to_string(),
                    to_name.to_string(),
                ]
            })
        })
        .collect();

    render_html_shell(
        &HtmlShellPage {
            title: page.title.clone(),
            eyebrow: page.eyebrow.clone(),
            subtitle: page.subtitle.clone(),
            metrics: page.metrics.clone(),
            blocks,
            cards_heading: page.cards_heading.clone(),
            cards_meta: page.cards_meta.clone(),
            cards: page.cards.clone(),
            ledger_heading: page.ledger_heading.clone(),
            ledger_meta: page.ledger_meta.clone(),
            ledger: page.ledger.clone(),
            notes_heading: page.notes_heading.clone(),
            notes: page.notes.clone(),
            table_heading: Some(
                page.transitions_heading
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Full edge labels & node index")
                    .to_string(),
            ),
            table_headers: Some(vec![
                "Section".to_string(),
                "From".to_string(),
                "Edge / Relation".to_string(),
                "To".to_string(),
            ]),
            table_rows: Some(table_rows),
            footer_left: page.footer_left.clone(),
            footer_right: page.footer_right.clone(),
        },
        options,
    )
}
