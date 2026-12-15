use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

use crate::profiles::{EdgeStyle, LayoutDensity};

use super::types::{
    Direction, EditorialEdge, EditorialNode, EditorialNodeShape, EditorialPhaseColor,
    EditorialSection, EditorialTone, LayoutNode, Point, Rect, SectionTopology, Seg,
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

#[derive(Copy, Clone, Debug)]
pub struct FmtNum(pub f64);

impl std::fmt::Display for FmtNum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let n = self.0;
        if n.abs() < 1e-9 {
            return f.write_str("0");
        }
        let r = n.round();
        if (n - r).abs() < 1e-9 {
            return write!(f, "{}", r as i64);
        }
        if n.is_finite() && n.abs() < 9.0e11 {
            let scaled = (n * 10000.0).round() as i64;
            if scaled == 0 {
                return f.write_str("0");
            }
            if scaled < 0 {
                f.write_str("-")?;
            }
            let abs = scaled.unsigned_abs();
            let int_part = abs / 10000;
            let frac = (abs % 10000) as u32;
            if frac == 0 {
                return write!(f, "{int_part}");
            }
            let mut buf = [b'0'; 4];
            buf[0] = b'0' + (frac / 1000) as u8;
            buf[1] = b'0' + ((frac / 100) % 10) as u8;
            buf[2] = b'0' + ((frac / 10) % 10) as u8;
            buf[3] = b'0' + (frac % 10) as u8;
            let mut end = 4usize;
            while end > 0 && buf[end - 1] == b'0' {
                end -= 1;
            }
            let frac_str = std::str::from_utf8(&buf[..end]).unwrap_or("");
            return write!(f, "{int_part}.{frac_str}");
        }
        let rounded = (n * 10000.0).round() / 10000.0;
        let s = format!("{rounded:.4}");
        f.write_str(s.trim_end_matches('0').trim_end_matches('.'))
    }
}

pub fn push_num(out: &mut String, n: f64) {
    let _ = write!(out, "{}", FmtNum(n));
}

pub fn fmt_num(n: f64) -> FmtNum {
    FmtNum(n)
}

pub fn esc_xml(s: &str) -> Cow<'_, str> {
    if !s
        .as_bytes()
        .iter()
        .any(|&b| matches!(b, b'&' | b'<' | b'>' | b'"' | b'\''))
    {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

#[inline]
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
    match ch {
        'i' | 'l' | 'I' | 'j' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '!' | '|' | '\''
        | '"' | ' ' => 0.36,
        'm' | 'w' | 'M' | 'W' | 'G' | 'O' | 'Q' | '@' | '#' | '%' | '&' => 0.78,
        _ => 0.56,
    }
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

pub(crate) fn collapse_ws(text: &str) -> String {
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
    let mut out = String::with_capacity(pts.len() * 24);
    out.push_str("M ");
    push_num(&mut out, pts[0].x);
    out.push(' ');
    push_num(&mut out, pts[0].y);
    if pts.len() == 2 {
        out.push_str(" L ");
        push_num(&mut out, pts[1].x);
        out.push(' ');
        push_num(&mut out, pts[1].y);
        return out;
    }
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
            out.push_str(" L ");
            push_num(&mut out, cur.x);
            out.push(' ');
            push_num(&mut out, cur.y);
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
        out.push_str(" L ");
        push_num(&mut out, p1x);
        out.push(' ');
        push_num(&mut out, p1y);
        out.push_str(" Q ");
        push_num(&mut out, cur.x);
        out.push(' ');
        push_num(&mut out, cur.y);
        out.push(' ');
        push_num(&mut out, p2x);
        out.push(' ');
        push_num(&mut out, p2y);
    }
    let last = pts[pts.len() - 1];
    out.push_str(" L ");
    push_num(&mut out, last.x);
    out.push(' ');
    push_num(&mut out, last.y);
    out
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
    let mut out = String::with_capacity(64);
    out.push_str("M ");
    push_num(&mut out, pts[0].x);
    out.push(' ');
    push_num(&mut out, pts[0].y);
    if pts.len() == 2 {
        out.push_str(" L ");
        push_num(&mut out, pts[1].x);
        out.push(' ');
        push_num(&mut out, pts[1].y);
        return out;
    }
    if pts.len() == 3 {
        out.push_str(" Q ");
        push_num(&mut out, pts[1].x);
        out.push(' ');
        push_num(&mut out, pts[1].y);
        out.push(' ');
        push_num(&mut out, pts[2].x);
        out.push(' ');
        push_num(&mut out, pts[2].y);
        return out;
    }
    if pts.len() == 4 {
        let [p0, p1, p2, p3] = [pts[0], pts[1], pts[2], pts[3]];
        let is_horiz_z = p0.y == p1.y && p1.x == p2.x && p2.y == p3.y;
        let is_vert_z = p0.x == p1.x && p1.y == p2.y && p2.x == p3.x;
        if is_horiz_z && js_sign(p1.x - p0.x) * js_sign(p3.x - p2.x) >= 0.0 {
            let mid_x = round4((p1.x + p2.x) / 2.0);
            out.push_str(" C ");
            push_num(&mut out, mid_x);
            out.push(' ');
            push_num(&mut out, p0.y);
            out.push(' ');
            push_num(&mut out, mid_x);
            out.push(' ');
            push_num(&mut out, p3.y);
            out.push(' ');
            push_num(&mut out, p3.x);
            out.push(' ');
            push_num(&mut out, p3.y);
            return out;
        }
        if is_vert_z && js_sign(p1.y - p0.y) * js_sign(p3.y - p2.y) >= 0.0 {
            let mid_y = round4((p1.y + p2.y) / 2.0);
            out.push_str(" C ");
            push_num(&mut out, p0.x);
            out.push(' ');
            push_num(&mut out, mid_y);
            out.push(' ');
            push_num(&mut out, p3.x);
            out.push(' ');
            push_num(&mut out, mid_y);
            out.push(' ');
            push_num(&mut out, p3.x);
            out.push(' ');
            push_num(&mut out, p3.y);
            return out;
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
    let mut groups: BTreeMap<(&str, &str, &'static str, bool, bool, bool), usize> = BTreeMap::new();
    let mut out: Vec<EditorialEdge> = Vec::new();
    let mut labels: Vec<Vec<String>> = Vec::new();

    for e in edges {
        let tone_str = e.tone.unwrap_or(EditorialTone::Muted).as_str();
        let key = (
            e.from.as_str(),
            e.to.as_str(),
            tone_str,
            e.dotted == Some(true),
            e.dashed == Some(true),
            e.thick == Some(true),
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
        let mut stratum_of: HashMap<&str, usize> = HashMap::with_capacity(nodes.len());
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

    let n_nodes = nodes.len();
    let mut node_idx: HashMap<&str, usize> = HashMap::with_capacity(n_nodes);
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n_nodes];
    let mut indeg: Vec<usize> = vec![0; n_nodes];
    let mut outdeg: Vec<usize> = vec![0; n_nodes];

    for (i, n) in nodes.iter().enumerate() {
        node_idx.insert(n.id.as_str(), i);
    }

    for e in edges {
        let Some(&u) = node_idx.get(e.from.as_str()) else {
            continue;
        };
        let Some(&v) = node_idx.get(e.to.as_str()) else {
            continue;
        };
        if u == v {
            continue;
        }
        adj[u].push(v);
        indeg[v] += 1;
        outdeg[u] += 1;
    }

    let mut feeds_sink: Vec<bool> = vec![false; n_nodes];
    for (u, vs) in adj.iter().enumerate() {
        if vs.iter().any(|&v| outdeg[v] == 0) {
            feeds_sink[u] = true;
        }
    }

    let mut root_vec: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.start == Some(true))
        .map(|(i, _)| i)
        .collect();
    if root_vec.is_empty() {
        root_vec = (0..n_nodes).filter(|&i| indeg[i] == 0).collect();
    }
    if root_vec.is_empty() {
        root_vec.push(0);
    }
    let mut is_root: Vec<bool> = vec![false; n_nodes];
    for &r in &root_vec {
        is_root[r] = true;
    }

    let mut state: Vec<u8> = vec![0; n_nodes];
    let mut back_edges: HashMap<(usize, usize), ()> = HashMap::new();

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        u: usize,
        adj: &[Vec<usize>],
        outdeg: &[usize],
        is_root: &[bool],
        feeds_sink: &[bool],
        state: &mut [u8],
        back_edges: &mut HashMap<(usize, usize), ()>,
    ) {
        state[u] = 1;
        let from_root = is_root[u];
        let mut neighbors = adj[u].clone();
        neighbors.sort_by(|&a, &b| {
            let sink_a = outdeg[a] == 0;
            let sink_b = outdeg[b] == 0;
            let sa = if sink_a {
                2
            } else if from_root && feeds_sink[a] {
                1
            } else {
                0
            };
            let sb = if sink_b {
                2
            } else if from_root && feeds_sink[b] {
                1
            } else {
                0
            };
            if sa != sb {
                return sa.cmp(&sb);
            }
            if !from_root {
                let oa = outdeg[a];
                let ob = outdeg[b];
                if oa != ob {
                    return ob.cmp(&oa);
                }
            }
            a.cmp(&b)
        });

        for v in neighbors {
            let st = state[v];
            if st == 1 {
                back_edges.insert((u, v), ());
            } else if st == 0 {
                dfs(v, adj, outdeg, is_root, feeds_sink, state, back_edges);
            }
        }
        state[u] = 2;
    }

    for &r in &root_vec {
        if state[r] == 0 {
            dfs(
                r,
                &adj,
                &outdeg,
                &is_root,
                &feeds_sink,
                &mut state,
                &mut back_edges,
            );
        }
    }
    for i in 0..n_nodes {
        if state[i] == 0 {
            dfs(
                i,
                &adj,
                &outdeg,
                &is_root,
                &feeds_sink,
                &mut state,
                &mut back_edges,
            );
        }
    }

    let mut dag_adj: Vec<Vec<usize>> = vec![Vec::new(); n_nodes];
    let mut dag_indeg: Vec<usize> = vec![0; n_nodes];
    let mut seen_fwd: HashMap<(usize, usize), ()> = HashMap::with_capacity(edges.len());
    for e in edges {
        let Some(&u) = node_idx.get(e.from.as_str()) else {
            continue;
        };
        let Some(&v) = node_idx.get(e.to.as_str()) else {
            continue;
        };
        if u == v || back_edges.contains_key(&(u, v)) || seen_fwd.contains_key(&(u, v)) {
            continue;
        }
        seen_fwd.insert((u, v), ());
        dag_adj[u].push(v);
        dag_indeg[v] += 1;
    }

    let mut ranks_vec: Vec<usize> = vec![0; n_nodes];
    let mut queue: Vec<usize> = Vec::with_capacity(n_nodes);
    for (i, &ind) in dag_indeg.iter().enumerate() {
        if ind == 0 {
            queue.push(i);
        }
    }
    let mut qi = 0;
    while qi < queue.len() {
        let u = queue[qi];
        qi += 1;
        let ru = ranks_vec[u];
        for &v in &dag_adj[u] {
            if ru + 1 > ranks_vec[v] {
                ranks_vec[v] = ru + 1;
            }
            dag_indeg[v] = dag_indeg[v].saturating_sub(1);
            if dag_indeg[v] == 0 {
                queue.push(v);
            }
        }
    }

    for (i, n) in nodes.iter().enumerate() {
        rank.insert(n.id.clone(), ranks_vec[i]);
    }
    rank
}

pub fn order_ranks(
    by_rank: &mut [Vec<LayoutNode>],
    edges: &[EditorialEdge],
    zone_order: &BTreeMap<String, usize>,
) {
    if by_rank.is_empty() {
        return;
    }
    let max_rank = by_rank.len().saturating_sub(1);
    let total_nodes: usize = by_rank.iter().map(|list| list.len()).sum();
    if total_nodes <= 1 {
        for list in by_rank.iter_mut() {
            for (i, n) in list.iter_mut().enumerate() {
                n.order = i;
            }
        }
        return;
    }

    let mut id_to_idx: HashMap<&str, usize> = HashMap::with_capacity(total_nodes);
    let mut pos_rank: Vec<usize> = Vec::with_capacity(total_nodes);
    let mut node_zone: Vec<usize> = Vec::with_capacity(total_nodes);
    let mut phase_rank: Vec<Option<EditorialPhaseColor>> = Vec::with_capacity(total_nodes);

    // Assign stable integer indices across by_rank (borrow raw.id transiently).
    for (r_idx, list) in by_rank.iter().enumerate() {
        for n in list {
            let idx = pos_rank.len();
            pos_rank.push(r_idx);
            let z = *zone_order.get(n.raw.zone.as_deref().unwrap_or("")).unwrap_or(&0);
            node_zone.push(z);
            phase_rank.push(n.raw.phase_color);
            id_to_idx.insert(n.raw.id.as_str(), idx);
        }
    }

    let mut incident: Vec<Vec<usize>> = vec![Vec::new(); total_nodes];
    let mut out_deg: Vec<usize> = vec![0; total_nodes];
    for e in edges {
        let Some(&u) = id_to_idx.get(e.from.as_str()) else {
            continue;
        };
        let Some(&v) = id_to_idx.get(e.to.as_str()) else {
            continue;
        };
        if u == v {
            continue;
        }
        incident[u].push(v);
        incident[v].push(u);
        out_deg[u] += 1;
    }

    // Store integer index inside a parallel mirror of by_rank so we never hash/clone strings again.
    let mut rank_ids: Vec<Vec<usize>> = Vec::with_capacity(by_rank.len());
    let mut next_id = 0usize;
    for list in by_rank.iter() {
        let mut ids = Vec::with_capacity(list.len());
        for _ in list {
            ids.push(next_id);
            next_id += 1;
        }
        rank_ids.push(ids);
    }

    let mut pos_order: Vec<usize> = vec![0; total_nodes];

    // Initial sort matching exact tie-breakers: (zone, start, sink, phase_color lowercase string)
    let phase_key = |c: Option<EditorialPhaseColor>| -> &'static str {
        c.map_or("", EditorialPhaseColor::as_str)
    };

    for (r_idx, list) in by_rank.iter_mut().enumerate() {
        let ids = &mut rank_ids[r_idx];
        let mut order_perm: Vec<usize> = (0..list.len()).collect();
        order_perm.sort_by(|&ia, &ib| {
            let ida = ids[ia];
            let idb = ids[ib];
            let za = node_zone[ida];
            let zb = node_zone[idb];
            if za != zb {
                return za.cmp(&zb);
            }
            let sa = if list[ia].raw.start == Some(true) { 0 } else { 1 };
            let sb = if list[ib].raw.start == Some(true) { 0 } else { 1 };
            if sa != sb {
                return sa.cmp(&sb);
            }
            let sink_a = if out_deg[ida] == 0 { 0 } else { 1 };
            let sink_b = if out_deg[idb] == 0 { 0 } else { 1 };
            if sink_a != sink_b {
                return sink_a.cmp(&sink_b);
            }
            phase_key(phase_rank[ida]).cmp(phase_key(phase_rank[idb]))
        });
        let mut new_nodes: Vec<LayoutNode> = Vec::with_capacity(list.len());
        let mut new_ids: Vec<usize> = Vec::with_capacity(list.len());
        // Safety/no-clone move: use Option slot extraction
        let mut slots: Vec<Option<LayoutNode>> = list.drain(..).map(Some).collect();
        for (pos, &perm_i) in order_perm.iter().enumerate() {
            let mut node = slots[perm_i].take().unwrap();
            node.order = pos;
            let gid = ids[perm_i];
            pos_order[gid] = pos;
            new_nodes.push(node);
            new_ids.push(gid);
        }
        *list = new_nodes;
        *ids = new_ids;
    }

    let barycenter_idx = |gid: usize,
                          cur_order: usize,
                          target_rank: usize,
                          pos_rank: &[usize],
                          pos_order: &[usize]|
     -> f64 {
        let mut sum = 0usize;
        let mut cnt = 0usize;
        for &pid in &incident[gid] {
            if pos_rank[pid] == target_rank {
                sum += pos_order[pid];
                cnt += 1;
            }
        }
        if cnt == 0 {
            cur_order as f64
        } else {
            sum as f64 / cnt as f64
        }
    };

    let mut sort_buf: Vec<(usize, f64, usize, usize)> = Vec::new();
    for pass in 0..6 {
        if pass % 2 == 0 {
            for r in 1..=max_rank {
                if rank_ids[r].len() < 2 {
                    continue;
                }
                sort_buf.clear();
                for (pos, &gid) in rank_ids[r].iter().enumerate() {
                    let b = barycenter_idx(gid, pos, r - 1, &pos_rank, &pos_order);
                    sort_buf.push((node_zone[gid], b, pos, gid));
                }
                sort_buf.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
                let mut slots: Vec<Option<LayoutNode>> = by_rank[r].drain(..).map(Some).collect();
                for (new_pos, &(_, _, old_pos, gid)) in sort_buf.iter().enumerate() {
                    let mut node = slots[old_pos].take().unwrap();
                    node.order = new_pos;
                    by_rank[r].push(node);
                    rank_ids[r][new_pos] = gid;
                    pos_order[gid] = new_pos;
                }
            }
        } else {
            for r in (0..max_rank).rev() {
                if rank_ids[r].len() < 2 {
                    continue;
                }
                sort_buf.clear();
                for (pos, &gid) in rank_ids[r].iter().enumerate() {
                    let b = barycenter_idx(gid, pos, r + 1, &pos_rank, &pos_order);
                    sort_buf.push((node_zone[gid], b, pos, gid));
                }
                sort_buf.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
                let mut slots: Vec<Option<LayoutNode>> = by_rank[r].drain(..).map(Some).collect();
                for (new_pos, &(_, _, old_pos, gid)) in sort_buf.iter().enumerate() {
                    let mut node = slots[old_pos].take().unwrap();
                    node.order = new_pos;
                    by_rank[r].push(node);
                    rank_ids[r][new_pos] = gid;
                    pos_order[gid] = new_pos;
                }
            }
        }
    }

    let pair_crossings_idx = |a_id: usize,
                              b_id: usize,
                              ar: usize,
                              br: usize,
                              pos_rank: &[usize],
                              pos_order: &[usize]|
     -> usize {
        let mut cross = 0usize;
        for &pa in &incident[a_id] {
            let par = pos_rank[pa];
            if par == ar {
                continue;
            }
            let pao = pos_order[pa];
            for &pb in &incident[b_id] {
                let pbr = pos_rank[pb];
                if pbr == br {
                    continue;
                }
                let same_side = (par < ar && pbr < br) || (par > ar && pbr > br);
                if same_side && pao > pos_order[pb] {
                    cross += 1;
                }
            }
        }
        cross
    };

    for _pass in 0..4 {
        let mut improved = false;
        for r in 0..by_rank.len() {
            let len = rank_ids[r].len();
            if len < 2 {
                continue;
            }
            for i in 0..(len - 1) {
                let a_id = rank_ids[r][i];
                let b_id = rank_ids[r][i + 1];
                if node_zone[a_id] != node_zone[b_id] {
                    continue;
                }
                let c_swap = pair_crossings_idx(b_id, a_id, r, r, &pos_rank, &pos_order);
                let c_cur = pair_crossings_idx(a_id, b_id, r, r, &pos_rank, &pos_order);
                if c_swap < c_cur {
                    by_rank[r].swap(i, i + 1);
                    rank_ids[r].swap(i, i + 1);
                    by_rank[r][i].order = i;
                    by_rank[r][i + 1].order = i + 1;
                    pos_order[b_id] = i;
                    pos_order[a_id] = i + 1;
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }

    for list in by_rank.iter_mut() {
        for (i, n) in list.iter_mut().enumerate() {
            n.order = i;
        }
    }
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
    let mut by_lo: Vec<usize> = (0..n).collect();
    by_lo.sort_unstable_by(|&a, &b| {
        norm[a]
            .0
            .total_cmp(&norm[b].0)
            .then_with(|| norm[a].1.total_cmp(&norm[b].1))
            .then_with(|| a.cmp(&b))
    });
    for a_pos in 0..n {
        let i = by_lo[a_pos];
        let (li, hi, _) = norm[i];
        for &j in &by_lo[(a_pos + 1)..] {
            let (lj, hj, _) = norm[j];
            if lj + eps >= hi {
                break;
            }
            if li + eps < lj && hi + eps < hj {
                adj[i].push(j);
                adj[j].push(i);
                if default_sides[i] == default_sides[j] {
                    default_conflicts += 1;
                }
            }
        }
    }

    for list in &mut adj {
        list.sort_unstable();
    }

    if default_conflicts == 0 {
        return default_sides;
    }

    let apply_flip = |i: usize, sides: &mut [u8], same_cnt: &mut [usize]| {
        sides[i] = 1 - sides[i];
        same_cnt[i] = adj[i].len() - same_cnt[i];
        let s_new = sides[i];
        for &nb in &adj[i] {
            if sides[nb] == s_new {
                same_cnt[nb] += 1;
            } else {
                same_cnt[nb] -= 1;
            }
        }
    };

    let local_search = |mut sides: Vec<u8>| -> (f64, Vec<u8>) {
        let mut same_cnt: Vec<usize> = vec![0; n];
        let mut same_twice = 0usize;
        let mut pen = 0.0_f64;
        for i in 0..n {
            let s = sides[i];
            let bias = norm[i].2;
            if s == 0 && bias < 0.0 {
                pen += -bias;
            } else if s == 1 && bias > 0.0 {
                pen += bias;
            }
            let mut sc = 0usize;
            for &nb in &adj[i] {
                if sides[nb] == s {
                    sc += 1;
                }
            }
            same_cnt[i] = sc;
            same_twice += sc;
        }
        let mut conf = (same_twice / 2) as isize;
        let mut best_cost = (conf as f64) * 100.0 + pen;

        for _pass in 0..8 {
            let mut improved = false;
            for _ in 0..4 {
                let mut one_improved = false;
                for i in 0..n {
                    let d_conf = (adj[i].len() as isize) - 2 * (same_cnt[i] as isize);
                    let bias = norm[i].2;
                    let d_bias = if sides[i] == 0 { bias } else { -bias };
                    let delta = (d_conf as f64) * 100.0 + d_bias;
                    if delta < -1e-6 {
                        apply_flip(i, &mut sides, &mut same_cnt);
                        conf += d_conf;
                        pen += d_bias;
                        best_cost = (conf as f64) * 100.0 + pen;
                        improved = true;
                        one_improved = true;
                    }
                }
                if !one_improved {
                    break;
                }
            }
            for i in 0..n {
                let mut adj_idx = 0usize;
                while adj_idx < adj[i].len() {
                    let j = adj[i][adj_idx];
                    adj_idx += 1;
                    if j <= i || sides[i] == sides[j] {
                        continue;
                    }
                    let dc_i = (adj[i].len() as isize) - 2 * (same_cnt[i] as isize);
                    let db_i = if sides[i] == 0 { norm[i].2 } else { -norm[i].2 };
                    let dc_j = (adj[j].len() as isize) - 2 * (same_cnt[j] as isize);
                    let db_j = if sides[j] == 0 { norm[j].2 } else { -norm[j].2 };
                    let d_conf = dc_i + dc_j - 2;
                    let d_bias = db_i + db_j;
                    let delta = (d_conf as f64) * 100.0 + d_bias;
                    if delta < -1e-6 {
                        apply_flip(i, &mut sides, &mut same_cnt);
                        apply_flip(j, &mut sides, &mut same_cnt);
                        conf += d_conf;
                        pen += d_bias;
                        best_cost = (conf as f64) * 100.0 + pen;
                        improved = true;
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

#[cfg(test)]
mod tests {
    use super::partition_two_page_intervals;

    fn brute_partition_two_page_intervals(intervals: &[(f64, f64, f64)]) -> (f64, Vec<u8>) {
        let n = intervals.len();
        let default_sides: Vec<u8> = intervals
            .iter()
            .map(|&(_, _, bias)| if bias >= 0.0 { 0 } else { 1 })
            .collect();
        let norm: Vec<(f64, f64, f64)> = intervals
            .iter()
            .map(|&(a, b, bias)| (a.min(b), a.max(b), bias))
            .collect();
        let eps = 0.01;
        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        for i in 0..n {
            let (li, hi, _) = norm[i];
            for j in (i + 1)..n {
                let (lj, hj, _) = norm[j];
                let interleave = (li + eps < lj && lj + eps < hi && hi + eps < hj)
                    || (lj + eps < li && li + eps < hj && hj + eps < hi);
                if interleave {
                    adj[i].push(j);
                    adj[j].push(i);
                }
            }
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
        let (mut best_score, mut best_sides) = local_search(default_sides.clone());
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
        let flipped: Vec<u8> = default_sides.iter().map(|&s| 1 - s).collect();
        let (f_score, f_sides) = local_search(flipped);
        if f_score + 1e-6 < best_score {
            best_score = f_score;
            best_sides = f_sides;
        }
        (best_score, best_sides)
    }

    fn eval_intervals(intervals: &[(f64, f64, f64)], sides: &[u8]) -> (f64, usize) {
        let eps = 0.01;
        let norm: Vec<(f64, f64, f64)> = intervals
            .iter()
            .map(|&(a, b, bias)| (a.min(b), a.max(b), bias))
            .collect();
        let mut conf = 0usize;
        let mut pen = 0.0_f64;
        for i in 0..norm.len() {
            let (li, hi, bias) = norm[i];
            if sides[i] == 0 && bias < 0.0 {
                pen += -bias;
            } else if sides[i] == 1 && bias > 0.0 {
                pen += bias;
            }
            for j in (i + 1)..norm.len() {
                let (lj, hj, _) = norm[j];
                let interleave = (li + eps < lj && lj + eps < hi && hi + eps < hj)
                    || (lj + eps < li && li + eps < hj && hj + eps < hi);
                if interleave && sides[i] == sides[j] {
                    conf += 1;
                }
            }
        }
        ((conf as f64) * 100.0 + pen, conf)
    }

    #[test]
    fn incremental_partition_matches_brute_force_oracle() {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next_u32 = || -> u32 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 32) as u32
        };

        let mut total_brute_cost = 0.0_f64;
        let mut total_fast_cost = 0.0_f64;
        let mut total_brute_conf = 0usize;
        let mut total_fast_conf = 0usize;

        for case in 0..200 {
            let n = 4 + (next_u32() as usize % 25);
            let mut intervals = Vec::with_capacity(n);
            for _ in 0..n {
                let a = (next_u32() % 200) as f64;
                let b = a + 5.0 + (next_u32() % 120) as f64;
                let bias = ((next_u32() % 401) as f64 - 200.0) * 0.05;
                intervals.push((a, b, bias));
            }
            let (brute_cost, brute_sides) = brute_partition_two_page_intervals(&intervals);
            let (_, brute_conf) = eval_intervals(&intervals, &brute_sides);
            let fast_sides = partition_two_page_intervals(&intervals);
            assert_eq!(fast_sides.len(), n);
            let (fast_cost, fast_conf) = eval_intervals(&intervals, &fast_sides);

            total_brute_cost += brute_cost;
            total_fast_cost += fast_cost;
            total_brute_conf += brute_conf;
            total_fast_conf += fast_conf;

            // Strict local optimality invariant under all 1-opt and all N*(N-1)/2 2-opt moves
            let mut probe = fast_sides.clone();
            for i in 0..n {
                probe[i] = 1 - probe[i];
                let (c, _) = eval_intervals(&intervals, &probe);
                assert!(
                    c + 1e-6 >= fast_cost,
                    "case {case}: non-1opt-local at {i}: {c} < {fast_cost}"
                );
                probe[i] = 1 - probe[i];
            }
            for i in 0..n {
                for j in (i + 1)..n {
                    if probe[i] == probe[j] {
                        continue;
                    }
                    probe[i] = 1 - probe[i];
                    probe[j] = 1 - probe[j];
                    let (c, _) = eval_intervals(&intervals, &probe);
                    assert!(
                        c + 1e-6 >= fast_cost,
                        "case {case}: non-2opt-local at ({i},{j}): {c} < {fast_cost}"
                    );
                    probe[i] = 1 - probe[i];
                    probe[j] = 1 - probe[j];
                }
            }
        }

        assert!(
            total_fast_cost <= total_brute_cost * 1.005,
            "aggregate fast cost {total_fast_cost} > brute {total_brute_cost}"
        );
        assert!(
            total_fast_conf <= total_brute_conf + 10,
            "aggregate fast conflicts {total_fast_conf} > brute {total_brute_conf}"
        );

        // Exact 0-conflict optimal partition on a 20-interval bipartite path graph (all +bias)
        let bipartite: Vec<(f64, f64, f64)> = (0..20)
            .map(|i| ((i as f64) * 10.0, (i as f64) * 10.0 + 15.0, 1.0))
            .collect();
        let bip_sides = partition_two_page_intervals(&bipartite);
        let (_, bip_conf) = eval_intervals(&bipartite, &bip_sides);
        assert_eq!(bip_conf, 0, "bipartite chain should achieve 0 conflicts");
    }
}
