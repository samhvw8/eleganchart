use std::collections::{BTreeMap, BTreeSet};

use crate::profiles::{EdgeStyle, LayoutDensity};

use super::types::{
    Direction, EditorialEdge, EditorialNode, EditorialNodeShape, EditorialSection, EditorialTone,
    LayoutNode, Point, Rect, SectionTopology, Seg,
};

pub const FONT_SANS: &str =
    "'Inter', 'Geist', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif";
pub const FONT_MONO: &str = "'JetBrains Mono', 'Geist Mono', ui-monospace, Menlo, monospace";

pub fn ceil4(n: f64) -> f64 {
    (n / 4.0).ceil() * 4.0
}

pub fn round4(n: f64) -> f64 {
    ((n / 4.0) + 0.5).floor() * 4.0
}

pub fn fmt_num(n: f64) -> String {
    if n.abs() < 1e-9 {
        return "0".to_string();
    }
    if (n - n.round()).abs() < 1e-9 {
        return format!("{}", n.round() as i64);
    }
    let rounded = (n * 10000.0).round() / 10000.0;
    let s = format!("{rounded:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn esc_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn char_advance(ch: char, mono: bool) -> f64 {
    let cp = ch as u32;
    if cp >= 0x1100
        && (cp <= 0x11ff
            || (0x2e80..=0x9fff).contains(&cp)
            || (0xac00..=0xd7af).contains(&cp)
            || (0xf900..=0xfaff).contains(&cp)
            || cp >= 0x1f300)
    {
        return 1.0;
    }
    if mono {
        return 0.62;
    }
    if "ilIjtfr.,:;!|'\" ".contains(ch) {
        return 0.36;
    }
    if "mwMWGOQ@#%&".contains(ch) {
        return 0.78;
    }
    0.56
}

pub fn text_width(text: &str, font_size: f64, mono: bool, letter_spacing_em: f64) -> f64 {
    let mut em = 0.0;
    let mut chars = 0usize;
    for ch in text.chars() {
        em += char_advance(ch, mono);
        chars += 1;
    }
    em * font_size + (chars.saturating_sub(1) as f64) * letter_spacing_em * font_size
}

fn collapse_ws(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_ws = false;
    for ch in text.trim().chars() {
        if ch.is_whitespace() {
            if !in_ws && !out.is_empty() {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

fn slice_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

pub fn wrap_text(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let clean = collapse_ws(text);
    if clean.is_empty() {
        return vec![String::new()];
    }
    let words: Vec<&str> = clean.split(' ').collect();
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for (i, w) in words.iter().enumerate() {
        let next = if cur.is_empty() {
            (*w).to_string()
        } else {
            format!("{cur} {w}")
        };
        if next.chars().count() <= max_chars || cur.is_empty() {
            cur = next;
        } else {
            lines.push(cur);
            cur = (*w).to_string();
            if lines.len() == max_lines.saturating_sub(1) {
                let rest = words[i..].join(" ");
                cur = if rest.chars().count() > max_chars {
                    let take = max_chars.saturating_sub(1).max(4);
                    format!("{}…", slice_chars(&rest, take))
                } else {
                    rest
                };
                break;
            }
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            if last.chars().count() > max_chars {
                let take = max_chars.saturating_sub(1);
                *last = format!("{}…", slice_chars(last, take));
            }
        }
    }
    lines
}

pub struct EdgeParts {
    pub short_label: Option<String>,
    pub label_text: Option<String>,
    pub pill_lines: Option<Vec<String>>,
    pub badge_list: Vec<String>,
    pub pill_w: f64,
    pub pill_h: f64,
}

pub fn format_edge_parts(
    raw: Option<&str>,
    badges: Option<&[String]>,
    wrap_cols: Option<usize>,
) -> EdgeParts {
    let clean = collapse_ws(raw.unwrap_or(""));
    let badge_list: Vec<String> = badges.map(|b| b.to_vec()).unwrap_or_default();
    if clean.is_empty() && badge_list.is_empty() {
        return EdgeParts {
            short_label: None,
            label_text: None,
            pill_lines: None,
            badge_list: Vec::new(),
            pill_w: 0.0,
            pill_h: 22.0,
        };
    }
    let max_body = if !badge_list.is_empty() { 26 } else { 30 };
    let label_text = if !clean.is_empty() {
        if clean.chars().count() > max_body {
            Some(format!("{}…", slice_chars(&clean, max_body - 1)))
        } else {
            Some(clean)
        }
    } else if !badge_list.is_empty() {
        Some("Step".to_string())
    } else {
        None
    };

    let short_label = if !badge_list.is_empty() {
        Some(format!(
            "{} · {}",
            badge_list.join(","),
            label_text.as_deref().unwrap_or("")
        ))
    } else {
        label_text.clone()
    };

    if let (Some(wc), Some(ref lt)) = (wrap_cols, &label_text) {
        if wc > 0 && badge_list.is_empty() && lt.chars().count() > wc {
            let mut prepped = String::with_capacity(lt.len());
            let mut chars = lt.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '/' {
                    while prepped.ends_with(' ') {
                        prepped.pop();
                    }
                    prepped.push('/');
                    prepped.push(' ');
                    while matches!(chars.peek(), Some(ch) if ch.is_whitespace()) {
                        chars.next();
                    }
                } else {
                    prepped.push(c);
                }
            }
            let longest_word = prepped
                .split_whitespace()
                .map(|w| w.chars().count())
                .max()
                .unwrap_or(0);
            let mut safe_cols = wc.max(longest_word.min(20));
            let clean_lines = |lines: Vec<String>| -> Vec<String> {
                lines
                    .into_iter()
                    .map(|l| {
                        let trimmed = l.trim_end();
                        if trimmed.ends_with("/ ") {
                            trimmed.trim_end_matches(' ').to_string()
                        } else {
                            trimmed.trim().to_string()
                        }
                    })
                    .collect()
            };
            let mut wrapped = clean_lines(wrap_text(&prepped, safe_cols, 2));
            while safe_cols < prepped.chars().count()
                && wrapped.len() == 2
                && wrapped[1].ends_with('…')
                && !lt.ends_with('…')
            {
                safe_cols += 2;
                wrapped = clean_lines(wrap_text(&prepped, safe_cols, 2));
            }
            if wrapped.len() > 1 {
                let max_line_w = wrapped
                    .iter()
                    .map(|l| text_width(l, 10.0, false, 0.0))
                    .fold(0.0_f64, f64::max);
                let pill_w = ceil4(16.0 + max_line_w).max(40.0);
                return EdgeParts {
                    short_label,
                    label_text,
                    pill_lines: Some(wrapped),
                    badge_list,
                    pill_w,
                    pill_h: 30.0,
                };
            }
        }
    }

    let chip_widths: Vec<f64> = badge_list
        .iter()
        .map(|b| ceil4(text_width(b, 7.5, true, 0.06) + 9.0).max(20.0))
        .collect();
    let chips_w: f64 =
        chip_widths.iter().sum::<f64>() + (chip_widths.len().saturating_sub(1) as f64) * 3.0;
    let text_w = label_text
        .as_deref()
        .map(|t| text_width(t, 10.5, false, 0.0))
        .unwrap_or(0.0);
    let gap = if chips_w > 0.0 && text_w > 0.0 {
        6.0
    } else {
        0.0
    };
    let pill_w = ceil4(16.0 + chips_w + gap + text_w).max(40.0);
    EdgeParts {
        short_label,
        label_text,
        pill_lines: None,
        badge_list,
        pill_w,
        pill_h: 22.0,
    }
}

pub fn rects_overlap(a: Rect, b: Rect, pad: f64) -> bool {
    a.x < b.x + b.w + pad
        && a.x + a.w + pad > b.x
        && a.y < b.y + b.h + pad
        && a.y + a.h + pad > b.y
}

pub fn seg_intersects_rect(s: Seg, r: Rect, pad: f64) -> bool {
    let min_x = s.x1.min(s.x2);
    let max_x = s.x1.max(s.x2);
    let min_y = s.y1.min(s.y2);
    let max_y = s.y1.max(s.y2);
    max_x > r.x - pad && min_x < r.x + r.w + pad && max_y > r.y - pad && min_y < r.y + r.h + pad
}

fn simplify_orthogonal_pts(points: &[Point]) -> Vec<Point> {
    let mut pts: Vec<Point> = Vec::new();
    for &p in points {
        if let Some(prev) = pts.last() {
            if prev.x == p.x && prev.y == p.y {
                continue;
            }
        }
        if pts.len() >= 2 {
            let a = pts[pts.len() - 2];
            let b = pts[pts.len() - 1];
            if (a.x == b.x && b.x == p.x) || (a.y == b.y && b.y == p.y) {
                let last = pts.len() - 1;
                pts[last] = p;
                continue;
            }
        }
        pts.push(p);
    }
    pts
}

pub fn ortho_path(points: &[Point], radius: f64) -> String {
    let pts = simplify_orthogonal_pts(points);
    if pts.len() < 2 {
        return String::new();
    }
    if pts.len() == 2 {
        return format!(
            "M {} {} L {} {}",
            fmt_num(pts[0].x),
            fmt_num(pts[0].y),
            fmt_num(pts[1].x),
            fmt_num(pts[1].y)
        );
    }
    let mut d = vec![format!("M {} {}", fmt_num(pts[0].x), fmt_num(pts[0].y))];
    for i in 1..(pts.len() - 1) {
        let prev = pts[i - 1];
        let cur = pts[i];
        let next = pts[i + 1];
        let dx1 = cur.x - prev.x;
        let dy1 = cur.y - prev.y;
        let dx2 = next.x - cur.x;
        let dy2 = next.y - cur.y;
        let len1 = dx1.hypot(dy1);
        let len2 = dx2.hypot(dy2);
        let r = radius.min((len1 / 2.0).floor()).min((len2 / 2.0).floor());
        if r < 2.0 {
            d.push(format!("L {} {}", fmt_num(cur.x), fmt_num(cur.y)));
            continue;
        }
        let sx1 = if dx1 == 0.0 { 0.0 } else { dx1.signum() };
        let sy1 = if dy1 == 0.0 { 0.0 } else { dy1.signum() };
        let sx2 = if dx2 == 0.0 { 0.0 } else { dx2.signum() };
        let sy2 = if dy2 == 0.0 { 0.0 } else { dy2.signum() };
        let p1x = cur.x - sx1 * r;
        let p1y = cur.y - sy1 * r;
        let p2x = cur.x + sx2 * r;
        let p2y = cur.y + sy2 * r;
        d.push(format!(
            "L {} {} Q {} {} {} {}",
            fmt_num(p1x),
            fmt_num(p1y),
            fmt_num(cur.x),
            fmt_num(cur.y),
            fmt_num(p2x),
            fmt_num(p2y)
        ));
    }
    let last = pts[pts.len() - 1];
    d.push(format!("L {} {}", fmt_num(last.x), fmt_num(last.y)));
    d.join(" ")
}

fn js_sign(v: f64) -> f64 {
    if v == 0.0 {
        0.0
    } else if v > 0.0 {
        1.0
    } else {
        -1.0
    }
}

pub fn format_edge_path(points: &[Point], style: EdgeStyle, radius: f64) -> String {
    if style == EdgeStyle::Sharp {
        return ortho_path(points, 0.0);
    }
    if style != EdgeStyle::Curved {
        return ortho_path(points, radius);
    }
    let pts = simplify_orthogonal_pts(points);
    if pts.len() < 2 {
        return String::new();
    }
    if pts.len() == 2 {
        return format!(
            "M {} {} L {} {}",
            fmt_num(pts[0].x),
            fmt_num(pts[0].y),
            fmt_num(pts[1].x),
            fmt_num(pts[1].y)
        );
    }
    if pts.len() == 3 {
        return format!(
            "M {} {} Q {} {} {} {}",
            fmt_num(pts[0].x),
            fmt_num(pts[0].y),
            fmt_num(pts[1].x),
            fmt_num(pts[1].y),
            fmt_num(pts[2].x),
            fmt_num(pts[2].y)
        );
    }
    if pts.len() == 4 {
        let [p0, p1, p2, p3] = [pts[0], pts[1], pts[2], pts[3]];
        let is_horiz_z = p0.y == p1.y && p1.x == p2.x && p2.y == p3.y;
        let is_vert_z = p0.x == p1.x && p1.y == p2.y && p2.x == p3.x;
        if is_horiz_z && js_sign(p1.x - p0.x) * js_sign(p3.x - p2.x) >= 0.0 {
            let mid_x = round4((p1.x + p2.x) / 2.0);
            return format!(
                "M {} {} C {} {} {} {} {} {}",
                fmt_num(p0.x),
                fmt_num(p0.y),
                fmt_num(mid_x),
                fmt_num(p0.y),
                fmt_num(mid_x),
                fmt_num(p3.y),
                fmt_num(p3.x),
                fmt_num(p3.y)
            );
        }
        if is_vert_z && js_sign(p1.y - p0.y) * js_sign(p3.y - p2.y) >= 0.0 {
            let mid_y = round4((p1.y + p2.y) / 2.0);
            return format!(
                "M {} {} C {} {} {} {} {} {}",
                fmt_num(p0.x),
                fmt_num(p0.y),
                fmt_num(p0.x),
                fmt_num(mid_y),
                fmt_num(p3.x),
                fmt_num(mid_y),
                fmt_num(p3.x),
                fmt_num(p3.y)
            );
        }
    }
    ortho_path(&pts, 16.0_f64.max(radius + 8.0))
}

pub fn segments_of(points: &[Point]) -> Vec<Seg> {
    let mut out = Vec::new();
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if a.x != b.x || a.y != b.y {
            out.push(Seg {
                x1: a.x,
                y1: a.y,
                x2: b.x,
                y2: b.y,
            });
        }
    }
    out
}

pub fn merge_parallel_edges(edges: &[EditorialEdge]) -> Vec<EditorialEdge> {
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    let mut out: Vec<EditorialEdge> = Vec::new();
    let mut labels: Vec<Vec<String>> = Vec::new();

    for e in edges {
        let tone_str = e.tone.unwrap_or(EditorialTone::Muted).as_str();
        let key = format!(
            "{}\0{}\0{}\0{}\0{}\0{}",
            e.from,
            e.to,
            tone_str,
            if e.dotted == Some(true) { "1" } else { "0" },
            if e.dashed == Some(true) { "1" } else { "0" },
            if e.thick == Some(true) { "1" } else { "0" },
        );
        let lbl = collapse_ws(e.label.as_deref().unwrap_or(""));
        if let Some(&idx) = groups.get(&key) {
            if !lbl.is_empty() && !labels[idx].contains(&lbl) {
                labels[idx].push(lbl);
            }
            if e.bidirectional == Some(true) {
                out[idx].bidirectional = Some(true);
            }
            if let Some(ref b_in) = e.badges {
                if !b_in.is_empty() {
                    let existing = out[idx].badges.get_or_insert_with(Vec::new);
                    for b in b_in {
                        if !existing.contains(b) {
                            existing.push(b.clone());
                        }
                    }
                    existing.sort_by(|a, b| {
                        let na: f64 = a.get(1..).and_then(|s| s.parse().ok()).unwrap_or(0.0);
                        let nb: f64 = b.get(1..).and_then(|s| s.parse().ok()).unwrap_or(0.0);
                        na.total_cmp(&nb)
                    });
                }
            }
            if let Some(ref r_in) = e.rules {
                if !r_in.is_empty() {
                    let existing = out[idx].rules.get_or_insert_with(Vec::new);
                    for r in r_in {
                        if !existing.contains(r) {
                            existing.push(r.clone());
                        }
                    }
                }
            }
        } else {
            let idx = out.len();
            groups.insert(key, idx);
            out.push(e.clone());
            labels.push(if lbl.is_empty() { vec![] } else { vec![lbl] });
        }
    }

    for (e, lbls) in out.iter_mut().zip(labels.into_iter()) {
        if !lbls.is_empty() {
            e.label = Some(lbls.join(" / "));
        }
    }
    out
}

pub fn assign_ranks(
    nodes: &[EditorialNode],
    edges: &[EditorialEdge],
    direction: Direction,
) -> BTreeMap<String, usize> {
    let mut rank: BTreeMap<String, usize> = BTreeMap::new();
    if nodes.is_empty() {
        return rank;
    }

    if nodes.iter().any(|n| n.rank_hint.is_some()) {
        let mut strata: BTreeSet<usize> = BTreeSet::new();
        let mut stratum_of: BTreeMap<&str, usize> = BTreeMap::new();
        for n in nodes {
            let s = n.rank_hint.unwrap_or(0);
            strata.insert(s);
            stratum_of.insert(n.id.as_str(), s);
        }
        let mut base = 0usize;
        for s in strata {
            let sub_nodes: Vec<EditorialNode> = nodes
                .iter()
                .filter(|n| n.rank_hint.unwrap_or(0) == s)
                .map(|n| {
                    let mut c = n.clone();
                    c.rank_hint = None;
                    c
                })
                .collect();
            let sub_edges: Vec<EditorialEdge> = edges
                .iter()
                .filter(|e| {
                    stratum_of.get(e.from.as_str()) == Some(&s)
                        && stratum_of.get(e.to.as_str()) == Some(&s)
                })
                .cloned()
                .collect();
            let local = assign_ranks(&sub_nodes, &sub_edges, direction);
            let max_local = local.values().copied().max().unwrap_or(0);
            for (id, lr) in local {
                rank.insert(id, base + lr);
            }
            base += max_local + 1;
        }
        return rank;
    }

    let mut node_idx: BTreeMap<String, usize> = BTreeMap::new();
    let mut adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut indeg: BTreeMap<String, usize> = BTreeMap::new();
    let mut outdeg: BTreeMap<String, usize> = BTreeMap::new();

    for (i, n) in nodes.iter().enumerate() {
        node_idx.insert(n.id.clone(), i);
        adj.insert(n.id.clone(), Vec::new());
        indeg.insert(n.id.clone(), 0);
        outdeg.insert(n.id.clone(), 0);
    }

    for e in edges {
        if e.from == e.to || !adj.contains_key(&e.from) || !adj.contains_key(&e.to) {
            continue;
        }
        adj.get_mut(&e.from).unwrap().push(e.to.clone());
        *indeg.get_mut(&e.to).unwrap() += 1;
        *outdeg.get_mut(&e.from).unwrap() += 1;
    }

    let is_sink = |id: &str| *outdeg.get(id).unwrap_or(&0) == 0;
    let mut feeds_sink: BTreeSet<String> = BTreeSet::new();
    for (u, vs) in &adj {
        if vs.iter().any(|v| is_sink(v)) {
            feeds_sink.insert(u.clone());
        }
    }

    let mut root_vec: Vec<String> = nodes
        .iter()
        .filter(|n| n.start == Some(true))
        .map(|n| n.id.clone())
        .collect();
    if root_vec.is_empty() {
        root_vec = nodes
            .iter()
            .filter(|n| *indeg.get(&n.id).unwrap_or(&0) == 0)
            .map(|n| n.id.clone())
            .collect();
    }
    if root_vec.is_empty() {
        root_vec.push(nodes[0].id.clone());
    }
    let root_set: BTreeSet<String> = root_vec.iter().cloned().collect();

    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    for n in nodes {
        state.insert(n.id.clone(), 0);
    }
    let mut back_edges: BTreeSet<(String, String)> = BTreeSet::new();

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        u: &str,
        adj: &BTreeMap<String, Vec<String>>,
        outdeg: &BTreeMap<String, usize>,
        node_idx: &BTreeMap<String, usize>,
        root_set: &BTreeSet<String>,
        feeds_sink: &BTreeSet<String>,
        state: &mut BTreeMap<String, u8>,
        back_edges: &mut BTreeSet<(String, String)>,
    ) {
        state.insert(u.to_string(), 1);
        let from_root = root_set.contains(u);
        let mut neighbors = adj.get(u).cloned().unwrap_or_default();
        neighbors.sort_by(|a, b| {
            let sink_a = *outdeg.get(a).unwrap_or(&0) == 0;
            let sink_b = *outdeg.get(b).unwrap_or(&0) == 0;
            let sa = if sink_a {
                2
            } else if from_root && feeds_sink.contains(a) {
                1
            } else {
                0
            };
            let sb = if sink_b {
                2
            } else if from_root && feeds_sink.contains(b) {
                1
            } else {
                0
            };
            if sa != sb {
                return sa.cmp(&sb);
            }
            if !from_root {
                let oa = *outdeg.get(a).unwrap_or(&0);
                let ob = *outdeg.get(b).unwrap_or(&0);
                if oa != ob {
                    return ob.cmp(&oa);
                }
            }
            node_idx
                .get(a)
                .unwrap_or(&0)
                .cmp(node_idx.get(b).unwrap_or(&0))
        });

        for v in neighbors {
            let st = *state.get(&v).unwrap_or(&0);
            if st == 1 {
                back_edges.insert((u.to_string(), v));
            } else if st == 0 {
                dfs(
                    &v,
                    adj,
                    outdeg,
                    node_idx,
                    root_set,
                    feeds_sink,
                    state,
                    back_edges,
                );
            }
        }
        state.insert(u.to_string(), 2);
    }

    for r in &root_vec {
        if *state.get(r).unwrap_or(&0) == 0 {
            dfs(
                r,
                &adj,
                &outdeg,
                &node_idx,
                &root_set,
                &feeds_sink,
                &mut state,
                &mut back_edges,
            );
        }
    }
    for n in nodes {
        if *state.get(&n.id).unwrap_or(&0) == 0 {
            dfs(
                &n.id,
                &adj,
                &outdeg,
                &node_idx,
                &root_set,
                &feeds_sink,
                &mut state,
                &mut back_edges,
            );
        }
    }

    let mut dag_adj: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut dag_indeg: BTreeMap<String, usize> = BTreeMap::new();
    for n in nodes {
        dag_adj.insert(n.id.clone(), Vec::new());
        dag_indeg.insert(n.id.clone(), 0);
    }
    let mut seen_fwd: BTreeSet<(String, String)> = BTreeSet::new();
    for e in edges {
        if e.from == e.to || !dag_adj.contains_key(&e.from) || !dag_adj.contains_key(&e.to) {
            continue;
        }
        let key = (e.from.clone(), e.to.clone());
        if back_edges.contains(&key) || seen_fwd.contains(&key) {
            continue;
        }
        seen_fwd.insert(key);
        dag_adj.get_mut(&e.from).unwrap().push(e.to.clone());
        *dag_indeg.get_mut(&e.to).unwrap() += 1;
    }

    let mut queue: Vec<String> = Vec::new();
    for n in nodes {
        if *dag_indeg.get(&n.id).unwrap_or(&0) == 0 {
            rank.insert(n.id.clone(), 0);
            queue.push(n.id.clone());
        }
    }
    let mut qi = 0;
    while qi < queue.len() {
        let u = queue[qi].clone();
        qi += 1;
        let ru = *rank.get(&u).unwrap_or(&0);
        if let Some(vs) = dag_adj.get(&u) {
            for v in vs {
                let prev = *rank.get(v).unwrap_or(&0);
                rank.insert(v.clone(), prev.max(ru + 1));
                let next_in = dag_indeg.get(v).copied().unwrap_or(1).saturating_sub(1);
                dag_indeg.insert(v.clone(), next_in);
                if next_in == 0 {
                    queue.push(v.clone());
                }
            }
        }
    }

    for n in nodes {
        rank.entry(n.id.clone()).or_insert(0);
    }
    rank
}

pub fn order_ranks(
    by_rank: &mut [Vec<LayoutNode>],
    edges: &[EditorialEdge],
    zone_order: &BTreeMap<String, usize>,
) {
    let max_rank = by_rank.len().saturating_sub(1);
    let mut node_rank: BTreeMap<String, usize> = BTreeMap::new();
    let mut incident: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut out_deg: BTreeMap<String, usize> = BTreeMap::new();

    for list in by_rank.iter() {
        for n in list {
            node_rank.insert(n.raw.id.clone(), n.rank);
            incident.insert(n.raw.id.clone(), Vec::new());
            out_deg.insert(n.raw.id.clone(), 0);
        }
    }
    for e in edges {
        if e.from == e.to || !node_rank.contains_key(&e.from) || !node_rank.contains_key(&e.to) {
            continue;
        }
        incident.get_mut(&e.from).unwrap().push(e.to.clone());
        incident.get_mut(&e.to).unwrap().push(e.from.clone());
        *out_deg.get_mut(&e.from).unwrap() += 1;
    }

    let sync_order = |by_rank: &mut [Vec<LayoutNode>]| {
        for list in by_rank.iter_mut() {
            for (i, n) in list.iter_mut().enumerate() {
                n.order = i;
            }
        }
    };

    for list in by_rank.iter_mut() {
        list.sort_by(|a, b| {
            let za = *zone_order.get(a.raw.zone.as_deref().unwrap_or("")).unwrap_or(&0);
            let zb = *zone_order.get(b.raw.zone.as_deref().unwrap_or("")).unwrap_or(&0);
            if za != zb {
                return za.cmp(&zb);
            }
            let sa = if a.raw.start == Some(true) { 0 } else { 1 };
            let sb = if b.raw.start == Some(true) { 0 } else { 1 };
            if sa != sb {
                return sa.cmp(&sb);
            }
            let sink_a = if *out_deg.get(&a.raw.id).unwrap_or(&0) == 0 {
                0
            } else {
                1
            };
            let sink_b = if *out_deg.get(&b.raw.id).unwrap_or(&0) == 0 {
                0
            } else {
                1
            };
            if sink_a != sink_b {
                return sink_a.cmp(&sink_b);
            }
            let pa = a
                .raw
                .phase_color
                .map(|c| format!("{c:?}").to_lowercase())
                .unwrap_or_default();
            let pb = b
                .raw
                .phase_color
                .map(|c| format!("{c:?}").to_lowercase())
                .unwrap_or_default();
            pa.cmp(&pb)
        });
    }
    sync_order(by_rank);

    let build_pos_map = |by_rank: &[Vec<LayoutNode>]| -> BTreeMap<String, (usize, usize)> {
        let mut m = BTreeMap::new();
        for list in by_rank {
            for n in list {
                m.insert(n.raw.id.clone(), (n.rank, n.order));
            }
        }
        m
    };

    let barycenter = |n: &LayoutNode,
                      target_rank: usize,
                      pos: &BTreeMap<String, (usize, usize)>|
     -> f64 {
        let peers: Vec<usize> = incident
            .get(&n.raw.id)
            .map(|v| {
                v.iter()
                    .filter_map(|pid| {
                        let &(pr, po) = pos.get(pid)?;
                        if pr == target_rank {
                            Some(po)
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        if peers.is_empty() {
            return n.order as f64;
        }
        peers.iter().sum::<usize>() as f64 / peers.len() as f64
    };

    for pass in 0..6 {
        if pass % 2 == 0 {
            for r in 1..=max_rank {
                let pos = build_pos_map(by_rank);
                by_rank[r].sort_by(|a, b| {
                    let za = *zone_order.get(a.raw.zone.as_deref().unwrap_or("")).unwrap_or(&0);
                    let zb = *zone_order.get(b.raw.zone.as_deref().unwrap_or("")).unwrap_or(&0);
                    if za != zb {
                        return za.cmp(&zb);
                    }
                    let ba = barycenter(a, r - 1, &pos);
                    let bb = barycenter(b, r - 1, &pos);
                    ba.total_cmp(&bb).then_with(|| a.order.cmp(&b.order))
                });
                for (i, n) in by_rank[r].iter_mut().enumerate() {
                    n.order = i;
                }
            }
        } else {
            for r in (0..max_rank).rev() {
                let pos = build_pos_map(by_rank);
                by_rank[r].sort_by(|a, b| {
                    let za = *zone_order.get(a.raw.zone.as_deref().unwrap_or("")).unwrap_or(&0);
                    let zb = *zone_order.get(b.raw.zone.as_deref().unwrap_or("")).unwrap_or(&0);
                    if za != zb {
                        return za.cmp(&zb);
                    }
                    let ba = barycenter(a, r + 1, &pos);
                    let bb = barycenter(b, r + 1, &pos);
                    ba.total_cmp(&bb).then_with(|| a.order.cmp(&b.order))
                });
                for (i, n) in by_rank[r].iter_mut().enumerate() {
                    n.order = i;
                }
            }
        }
    }

    let pair_crossings =
        |a: &LayoutNode, b: &LayoutNode, pos: &BTreeMap<String, (usize, usize)>| -> usize {
            let mut cross = 0usize;
            let a_peers: Vec<(usize, usize)> = incident
                .get(&a.raw.id)
                .map(|v| {
                    v.iter()
                        .filter_map(|id| pos.get(id).copied().filter(|&(pr, _)| pr != a.rank))
                        .collect()
                })
                .unwrap_or_default();
            let b_peers: Vec<(usize, usize)> = incident
                .get(&b.raw.id)
                .map(|v| {
                    v.iter()
                        .filter_map(|id| pos.get(id).copied().filter(|&(pr, _)| pr != b.rank))
                        .collect()
                })
                .unwrap_or_default();
            for &(par, pao) in &a_peers {
                for &(pbr, pbo) in &b_peers {
                    let same_side =
                        (par < a.rank && pbr < b.rank) || (par > a.rank && pbr > b.rank);
                    if same_side && pao > pbo {
                        cross += 1;
                    }
                }
            }
            cross
        };

    for _pass in 0..4 {
        let mut improved = false;
        for r in 0..by_rank.len() {
            let pos = build_pos_map(by_rank);
            let len = by_rank[r].len();
            if len < 2 {
                continue;
            }
            for i in 0..(len - 1) {
                let za = by_rank[r][i].raw.zone.as_deref().unwrap_or("");
                let zb = by_rank[r][i + 1].raw.zone.as_deref().unwrap_or("");
                if za != zb {
                    continue;
                }
                let c_swap = pair_crossings(&by_rank[r][i + 1], &by_rank[r][i], &pos);
                let c_cur = pair_crossings(&by_rank[r][i], &by_rank[r][i + 1], &pos);
                if c_swap < c_cur {
                    by_rank[r].swap(i, i + 1);
                    by_rank[r][i].order = i;
                    by_rank[r][i + 1].order = i + 1;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }
    sync_order(by_rank);
}

pub struct NodeDimensions {
    pub w: f64,
    pub h: f64,
    pub title_lines: Vec<String>,
    pub sub_lines: Vec<String>,
}

pub fn node_size(
    n: &EditorialNode,
    dir: Direction,
    ports_left_right: usize,
    ports_top_bottom: usize,
    has_phase_pill: bool,
    density: LayoutDensity,
) -> NodeDimensions {
    let title_wrap = match (density, dir) {
        (LayoutDensity::Compact, Direction::LR) => 20,
        (LayoutDensity::Compact, Direction::TD) => 24,
        (LayoutDensity::Spacious, Direction::LR) => 26,
        (LayoutDensity::Spacious, Direction::TD) => 30,
        (LayoutDensity::Balanced, Direction::LR) => 24,
        (LayoutDensity::Balanced, Direction::TD) => 28,
    };
    let sub_wrap = match density {
        LayoutDensity::Compact => 24,
        LayoutDensity::Spacious => 30,
        LayoutDensity::Balanced => 28,
    };
    let sub_multi_wrap = match (density, dir) {
        (LayoutDensity::Compact, Direction::LR) => 24,
        (LayoutDensity::Compact, Direction::TD) => 22,
        (_, Direction::LR) => 28,
        (_, Direction::TD) => 26,
    };
    let title_lines = wrap_text(&n.label, title_wrap, 3);
    let mut sub_lines = Vec::new();
    if let Some(ref raw_subs) = n.sublabel_lines {
        if !raw_subs.is_empty() {
            for raw_sub in raw_subs {
                for wl in wrap_text(raw_sub, sub_multi_wrap, 2) {
                    if sub_lines.len() < 4 {
                        sub_lines.push(wl);
                    }
                }
            }
        } else if let Some(ref sub) = n.sublabel {
            if !sub.is_empty() {
                sub_lines = wrap_text(sub, sub_wrap, 3);
            }
        }
    } else if let Some(ref sub) = n.sublabel {
        if !sub.is_empty() {
            sub_lines = wrap_text(sub, sub_wrap, 3);
        }
    }

    let max_title_w = title_lines
        .iter()
        .map(|l| text_width(l, 13.0, false, 0.0))
        .fold(0.0_f64, f64::max);
    let max_sub_w = if !sub_lines.is_empty() {
        sub_lines
            .iter()
            .map(|l| text_width(l, 10.0, false, 0.0))
            .fold(0.0_f64, f64::max)
            + if has_phase_pill { 20.0 } else { 0.0 }
    } else {
        0.0
    };
    let tag_w = n
        .tag
        .as_deref()
        .filter(|t| !t.is_empty())
        .map(|t| ceil4(text_width(t, 7.5, true, 0.08) + 12.0))
        .unwrap_or(0.0);
    let badge_widths: Vec<f64> = n
        .badges
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|b| ceil4(text_width(b, 7.5, true, 0.06) + 10.0).max(22.0))
        .collect();
    let total_badges_w: f64 =
        badge_widths.iter().sum::<f64>() + (badge_widths.len().saturating_sub(1) as f64) * 4.0;
    let shape = n.shape.unwrap_or(EditorialNodeShape::Box);
    let has_top_person_icon = shape == EditorialNodeShape::Person;
    let has_header_strip = tag_w > 0.0 || !badge_widths.is_empty() || has_top_person_icon;
    let header_w = (if has_top_person_icon { 22.0 } else { 0.0 })
        + (if tag_w > 0.0 { tag_w + 10.0 } else { 0.0 })
        + (if total_badges_w > 0.0 {
            total_badges_w + 10.0
        } else {
            0.0
        })
        + 12.0;
    let end_pad = if n.end == Some(true) {
        22.0
    } else if shape == EditorialNodeShape::External {
        16.0
    } else {
        0.0
    };

    let (min_node_w, title_pad_x, sub_pad_x, base_pad_y, min_node_h): (f64, f64, f64, f64, f64) =
        if shape == EditorialNodeShape::Plain {
            match density {
                LayoutDensity::Compact => (72.0, 14.0, 14.0, 10.0, 32.0),
                LayoutDensity::Spacious => (96.0, 22.0, 20.0, 16.0, 44.0),
                LayoutDensity::Balanced => (84.0, 18.0, 16.0, 14.0, 38.0),
            }
        } else {
            match density {
                LayoutDensity::Compact => (128.0, 26.0, 24.0, 18.0, 48.0),
                LayoutDensity::Spacious => (164.0, 42.0, 38.0, 28.0, 64.0),
                LayoutDensity::Balanced => (148.0, 36.0, 32.0, 24.0, 56.0),
            }
        };

    let title_side_need = if n.end == Some(true) {
        (title_pad_x + end_pad).max(58.0)
    } else {
        title_pad_x + end_pad
    };
    let mut w = ceil4(
        min_node_w
            .max(max_title_w + title_side_need)
            .max(max_sub_w + sub_pad_x)
            .max(header_w + end_pad),
    );
    let sub_extra = if !sub_lines.is_empty() {
        (sub_lines.len() as f64) * 14.0 + if has_phase_pill { 10.0 } else { 4.0 }
    } else {
        0.0
    };
    let mut h = ceil4(
        base_pad_y
            + (title_lines.len() as f64) * 17.0
            + sub_extra
            + if has_header_strip { 20.0 } else { 0.0 },
    )
    .max(min_node_h);

    match shape {
        EditorialNodeShape::Database => {
            w = w.max(if density == LayoutDensity::Compact {
                136.0
            } else {
                156.0
            });
            h = ceil4(
                h + if density == LayoutDensity::Compact {
                    12.0
                } else {
                    16.0
                },
            );
        }
        EditorialNodeShape::Queue => {
            w = ceil4(
                w + if density == LayoutDensity::Compact {
                    18.0
                } else {
                    22.0
                },
            );
        }
        EditorialNodeShape::Diamond => {
            w = ceil4(
                (w + if density == LayoutDensity::Compact {
                    42.0
                } else {
                    52.0
                })
                .max(if density == LayoutDensity::Compact {
                    160.0
                } else {
                    184.0
                }),
            );
            h = ceil4(
                (h + if density == LayoutDensity::Compact {
                    20.0
                } else {
                    26.0
                })
                .max(if density == LayoutDensity::Compact {
                    76.0
                } else {
                    86.0
                }),
            );
        }
        EditorialNodeShape::Hexagon => {
            w = ceil4(
                w + if density == LayoutDensity::Compact {
                    22.0
                } else {
                    28.0
                },
            );
        }
        EditorialNodeShape::Subroutine => {
            w = ceil4(
                w + if density == LayoutDensity::Compact {
                    20.0
                } else {
                    24.0
                },
            );
        }
        EditorialNodeShape::Circle => {
            w = ceil4(
                w + if density == LayoutDensity::Compact {
                    12.0
                } else {
                    16.0
                },
            );
        }
        EditorialNodeShape::Person => {
            h = ceil4(h + 6.0);
        }
        EditorialNodeShape::Box | EditorialNodeShape::External | EditorialNodeShape::Plain => {}
    }

    if dir == Direction::LR {
        let port_gap = if ports_left_right >= 2 {
            if density == LayoutDensity::Compact {
                20.0
            } else {
                24.0
            }
        } else {
            14.0
        };
        h = h.max(ceil4(
            28.0 + (ports_left_right.saturating_sub(1) as f64) * port_gap,
        ));
    } else {
        let port_gap = if ports_top_bottom >= 2 {
            if density == LayoutDensity::Compact {
                20.0
            } else {
                24.0
            }
        } else {
            18.0
        };
        w = w.max(ceil4(
            36.0 + (ports_top_bottom.saturating_sub(1) as f64) * port_gap,
        ));
    }

    NodeDimensions {
        w,
        h,
        title_lines,
        sub_lines,
    }
}

pub fn zone_parts_of(z: Option<&str>) -> Vec<String> {
    match z {
        Some(raw) if !raw.trim().is_empty() => raw
            .split(" / ")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

struct ZoneTreeNode {
    children: Vec<(String, ZoneTreeNode)>,
    full_path: Option<String>,
}

pub fn compute_zone_order(nodes: &[EditorialNode]) -> (BTreeMap<String, usize>, usize) {
    compute_zone_order_with_edges(nodes, &[])
}

pub fn compute_zone_order_with_edges(
    nodes: &[EditorialNode],
    edges: &[EditorialEdge],
) -> (BTreeMap<String, usize>, usize) {
    let mut root = ZoneTreeNode {
        children: Vec::new(),
        full_path: None,
    };
    let mut max_zone_depth = 0usize;
    let mut node_zone_parts: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for n in nodes {
        let parts = zone_parts_of(n.zone.as_deref());
        if parts.is_empty() {
            continue;
        }
        max_zone_depth = max_zone_depth.max(parts.len());
        let mut cur = &mut root;
        for part in &parts {
            let pos = cur.children.iter().position(|(k, _)| k == part);
            let idx = match pos {
                Some(i) => i,
                None => {
                    cur.children.push((
                        part.clone(),
                        ZoneTreeNode {
                            children: Vec::new(),
                            full_path: None,
                        },
                    ));
                    cur.children.len() - 1
                }
            };
            cur = &mut cur.children[idx].1;
        }
        cur.full_path = Some(parts.join(" / "));
        node_zone_parts.insert(n.id.as_str(), parts);
    }

    if !edges.is_empty() && !node_zone_parts.is_empty() {
        let mut edge_pairs: Vec<(&[String], &[String])> = Vec::new();
        for e in edges {
            if e.from == e.to {
                continue;
            }
            if let (Some(zp_a), Some(zp_b)) = (
                node_zone_parts.get(e.from.as_str()),
                node_zone_parts.get(e.to.as_str()),
            ) {
                edge_pairs.push((zp_a.as_slice(), zp_b.as_slice()));
            }
        }

        fn optimize_children(
            node: &mut ZoneTreeNode,
            prefix: &[String],
            edge_pairs: &[(&[String], &[String])],
        ) {
            for i in 0..node.children.len() {
                let mut child_prefix = prefix.to_vec();
                child_prefix.push(node.children[i].0.clone());
                optimize_children(&mut node.children[i].1, &child_prefix, edge_pairs);
            }
            let k = node.children.len();
            if k < 2 {
                return;
            }
            let d = prefix.len();
            let mut weights = vec![vec![0usize; k]; k];
            let mut name_to_idx: BTreeMap<&str, usize> = BTreeMap::new();
            for (i, (name, _)) in node.children.iter().enumerate() {
                name_to_idx.insert(name.as_str(), i);
            }
            let mut total_w = 0usize;
            for &(za, zb) in edge_pairs {
                if za.len() <= d || zb.len() <= d {
                    continue;
                }
                if za[..d] != prefix[..] || zb[..d] != prefix[..] {
                    continue;
                }
                if let (Some(&ia), Some(&ib)) = (
                    name_to_idx.get(za[d].as_str()),
                    name_to_idx.get(zb[d].as_str()),
                ) {
                    if ia != ib {
                        weights[ia][ib] += 1;
                        weights[ib][ia] += 1;
                        total_w += 1;
                    }
                }
            }
            if total_w == 0 {
                return;
            }

            let span_cost = |perm: &[usize]| -> usize {
                let mut cost = 0usize;
                for i in 0..k {
                    for j in (i + 1)..k {
                        let w = weights[perm[i]][perm[j]];
                        if w > 0 {
                            cost += w * (j - i);
                        }
                    }
                }
                cost
            };

            let mut perm: Vec<usize> = (0..k).collect();
            let mut best_cost = span_cost(&perm);
            for _ in 0..k {
                let mut improved = false;
                for i in 0..k {
                    for j in (i + 1)..k {
                        perm.swap(i, j);
                        let c = span_cost(&perm);
                        if c < best_cost {
                            best_cost = c;
                            improved = true;
                        } else {
                            perm.swap(i, j);
                        }
                    }
                }
                if !improved {
                    break;
                }
            }

            if perm != (0..k).collect::<Vec<_>>() {
                let mut old: Vec<Option<(String, ZoneTreeNode)>> =
                    node.children.drain(..).map(Some).collect();
                node.children = perm
                    .into_iter()
                    .map(|idx| old[idx].take().unwrap())
                    .collect();
            }
        }

        optimize_children(&mut root, &[], &edge_pairs);
    }

    let mut zone_order = BTreeMap::new();
    fn walk(node: &ZoneTreeNode, zone_order: &mut BTreeMap<String, usize>) {
        if let Some(ref fp) = node.full_path {
            if !zone_order.contains_key(fp) {
                let next_idx = zone_order.len();
                zone_order.insert(fp.clone(), next_idx);
            }
        }
        for (_, child) in &node.children {
            walk(child, zone_order);
        }
    }
    walk(&root, &mut zone_order);
    let end_idx = zone_order.len();
    zone_order.insert(String::new(), end_idx);
    (zone_order, max_zone_depth)
}

/// Partition intervals `(lo, hi, side0_bias)` into two sides (`0` or `1`)
/// minimizing same-side interleaving `(lo_a < lo_b && lo_b < hi_a && hi_a < hi_b)`.
/// Preserves the bias-derived default assignment when it already has 0 conflicts.
pub fn partition_two_page_intervals(intervals: &[(f64, f64, f64)]) -> Vec<u8> {
    let n = intervals.len();
    let default_sides: Vec<u8> = intervals
        .iter()
        .map(|&(_, _, bias)| if bias >= 0.0 { 0 } else { 1 })
        .collect();
    if n <= 1 {
        return default_sides;
    }

    let norm: Vec<(f64, f64, f64)> = intervals
        .iter()
        .map(|&(a, b, bias)| (a.min(b), a.max(b), bias))
        .collect();

    let eps = 0.01;
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut default_conflicts = 0usize;
    for i in 0..n {
        let (li, hi, _) = norm[i];
        for j in (i + 1)..n {
            let (lj, hj, _) = norm[j];
            let interleave = (li + eps < lj && lj + eps < hi && hi + eps < hj)
                || (lj + eps < li && li + eps < hj && hj + eps < hi);
            if interleave {
                adj[i].push(j);
                adj[j].push(i);
                if default_sides[i] == default_sides[j] {
                    default_conflicts += 1;
                }
            }
        }
    }

    if default_conflicts == 0 {
        return default_sides;
    }

    let eval = |sides: &[u8]| -> f64 {
        let mut conf = 0usize;
        let mut pen = 0.0_f64;
        for i in 0..n {
            let s = sides[i];
            let bias = norm[i].2;
            if s == 0 && bias < 0.0 {
                pen += -bias;
            } else if s == 1 && bias > 0.0 {
                pen += bias;
            }
            for &j in &adj[i] {
                if j > i && sides[j] == s {
                    conf += 1;
                }
            }
        }
        (conf as f64) * 100.0 + pen
    };

    let local_search = |mut sides: Vec<u8>| -> (f64, Vec<u8>) {
        let mut best_cost = eval(&sides);
        for _pass in 0..8 {
            let mut improved = false;
            for i in 0..n {
                sides[i] = 1 - sides[i];
                let c = eval(&sides);
                if c + 1e-6 < best_cost {
                    best_cost = c;
                    improved = true;
                } else {
                    sides[i] = 1 - sides[i];
                }
            }
            for i in 0..n {
                for j in (i + 1)..n {
                    if sides[i] == sides[j] {
                        continue;
                    }
                    sides[i] = 1 - sides[i];
                    sides[j] = 1 - sides[j];
                    let c = eval(&sides);
                    if c + 1e-6 < best_cost {
                        best_cost = c;
                        improved = true;
                    } else {
                        sides[i] = 1 - sides[i];
                        sides[j] = 1 - sides[j];
                    }
                }
            }
            if !improved {
                break;
            }
        }
        (best_cost, sides)
    };

    // Start 1: default sides
    let (mut best_score, mut best_sides) = local_search(default_sides.clone());

    // Start 2: greedy 2-coloring in descending conflict-degree order
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        adj[b]
            .len()
            .cmp(&adj[a].len())
            .then_with(|| norm[b].2.abs().total_cmp(&norm[a].2.abs()))
            .then_with(|| a.cmp(&b))
    });
    let mut greedy: Vec<Option<u8>> = vec![None; n];
    for idx in order {
        let mut c0 = 0usize;
        let mut c1 = 0usize;
        for &nb in &adj[idx] {
            if let Some(s) = greedy[nb] {
                if s == 0 {
                    c0 += 1;
                } else {
                    c1 += 1;
                }
            }
        }
        let s = if c0 != c1 {
            if c0 < c1 { 0 } else { 1 }
        } else if norm[idx].2 >= 0.0 {
            0
        } else {
            1
        };
        greedy[idx] = Some(s);
    }
    let greedy_vec: Vec<u8> = greedy.into_iter().map(|v| v.unwrap_or(0)).collect();
    let (g_score, g_sides) = local_search(greedy_vec);
    if g_score + 1e-6 < best_score {
        best_score = g_score;
        best_sides = g_sides;
    }

    // Start 3: reverse-bias start for escaping symmetric local traps
    let flipped: Vec<u8> = default_sides.iter().map(|&s| 1 - s).collect();
    let (f_score, f_sides) = local_search(flipped);
    if f_score + 1e-6 < best_score {
        best_sides = f_sides;
    }

    best_sides
}

pub fn analyze_section_topology(section: &EditorialSection) -> SectionTopology {
    let merged = merge_parallel_edges(&section.edges);
    let ranks = assign_ranks(&section.nodes, &merged, section.direction);
    let (zone_order, max_zone_depth) = compute_zone_order(&section.nodes);
    let max_rank = if section.nodes.is_empty() {
        0
    } else {
        ranks.values().copied().max().unwrap_or(0)
    };
    let mut back_edge_count = 0usize;
    for e in &merged {
        if e.from == e.to {
            continue;
        }
        if ranks.get(&e.to).copied().unwrap_or(0) < ranks.get(&e.from).copied().unwrap_or(0) {
            back_edge_count += 1;
        }
    }
    SectionTopology {
        node_count: section.nodes.len(),
        edge_count: section.edges.len(),
        max_rank,
        zone_count: zone_order.len().saturating_sub(1),
        max_zone_depth,
        back_edge_count,
    }
}
