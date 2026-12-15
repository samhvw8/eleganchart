use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, ortho_path, rects_overlap, round4, seg_intersects_rect, text_width,
    wrap_text, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::{
    build_editorial_excalidraw_doc, render_editorial_html, render_editorial_svg,
};
use crate::editorial::types::{
    Direction, EditorialEdge, EditorialLegendItem, EditorialNode, EditorialNodeShape,
    EditorialPage, EditorialPhaseColor, EditorialSection, EditorialTone, LegendKind, Point, Rect,
    Seg,
};
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc};
use crate::frontends::MermaidParseOptions;
use crate::parse_util::{
    find_outside_brackets_and_quotes, parse_direction, slugify, slugify_ident,
    split_quoted_delims, split_trailing_colon_label, strip_inline_comment, strip_quotes,
};
use crate::profiles::{
    resolve_render_options, EdgeStyle, LayoutDensity, RenderOptions, ResolvedRenderOptions,
};
use crate::svg_util::{next_svg_seq, write_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT};

// ============================================================================
// Shared utilities across all 5 systems & architecture families
// ============================================================================

struct ParsedHeader {
    title: Option<String>,
    subtitle: Option<String>,
    header_idx: usize,
    header_line: String,
    lines: Vec<String>,
}

fn parse_dsl_header(input: &str, expected_desc: &str) -> Result<ParsedHeader, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = normalized.split('\n').map(str::to_string).collect();
    let mut i = 0usize;
    let mut title: Option<String> = None;
    let mut subtitle: Option<String> = None;
    let mut header_idx: Option<usize> = None;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" && header_idx.is_none() {
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                let fm = lines[i].trim();
                if fm == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                if let Some((k, v)) = fm.split_once(':') {
                    match k.trim().to_ascii_lowercase().as_str() {
                        "title" => {
                            let val = strip_quotes(v);
                            if !val.is_empty() {
                                title = Some(val);
                            }
                        }
                        "subtitle" => {
                            let val = strip_quotes(v);
                            if !val.is_empty() {
                                subtitle = Some(val);
                            }
                        }
                        _ => {}
                    }
                }
                i += 1;
            }
            if !closed {
                return Err("Unclosed YAML frontmatter \"---\" block.".to_string());
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            let dir = rest.trim();
            if let Some(t) = dir.strip_prefix("title:").or_else(|| dir.strip_prefix("title ")) {
                let val = strip_quotes(t);
                if !val.is_empty() {
                    title = Some(val);
                }
            } else if let Some(s) = dir
                .strip_prefix("subtitle:")
                .or_else(|| dir.strip_prefix("subtitle "))
            {
                let val = strip_quotes(s);
                if !val.is_empty() {
                    subtitle = Some(val);
                }
            }
            i += 1;
            continue;
        }
        header_idx = Some(i);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err(format!("Empty {expected_desc} input."));
    };
    let header_line = strip_inline_comment(&lines[h_idx]).0.trim().to_string();
    Ok(ParsedHeader {
        title,
        subtitle,
        header_idx: h_idx,
        header_line,
        lines,
    })
}

fn try_parse_title_or_subtitle(
    trimmed: &str,
    title: &mut Option<String>,
    subtitle: &mut Option<String>,
) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("title ") || lower.starts_with("title:") || lower.starts_with("title\t") {
        let rest = trimmed[5..].trim_start_matches(':').trim();
        let val = strip_quotes(rest);
        if !val.is_empty() {
            *title = Some(val);
        }
        return true;
    }
    if lower.starts_with("subtitle ")
        || lower.starts_with("subtitle:")
        || lower.starts_with("subtitle\t")
    {
        let rest = trimmed[8..].trim_start_matches(':').trim();
        let val = strip_quotes(rest);
        if !val.is_empty() {
            *subtitle = Some(val);
        }
        return true;
    }
    false
}

fn resolve_title<'a>(
    doc_title: Option<&'a str>,
    title_override: Option<&'a str>,
    fallback: &'a str,
) -> &'a str {
    title_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| doc_title.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or(fallback)
}

fn resolve_opt_title(doc_title: Option<&str>, title_override: Option<&str>) -> Option<String> {
    title_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| doc_title.map(str::trim).filter(|s| !s.is_empty()))
        .map(str::to_string)
}

fn unique_ident(raw: &str, used: &mut BTreeSet<String>, fallback: &str, prefix: &str) -> String {
    let base = slugify_ident(raw, fallback, prefix);
    if used.insert(base.clone()) {
        return base;
    }
    let mut idx = 2usize;
    loop {
        let cand = format!("{base}_{idx}");
        if used.insert(cand.clone()) {
            return cand;
        }
        idx += 1;
    }
}

fn split_edge_chain(line: &str) -> Option<(Vec<&str>, Option<String>, bool, bool)> {
    // Returns (chain_nodes, trailing_label, dashed, bidirectional)
    let tokens = ["<-->", "-.->", "==>", "-->", "->"];
    let mut has_any = false;
    for tok in tokens {
        if find_outside_brackets_and_quotes(line, tok).is_some() {
            has_any = true;
            break;
        }
    }
    if !has_any {
        return None;
    }

    let mut parts: Vec<&str> = Vec::new();
    let mut rest = line;
    let mut dashed = false;
    let mut bidirectional = false;

    loop {
        let mut best: Option<(usize, &str)> = None;
        for tok in tokens {
            if let Some(pos) = find_outside_brackets_and_quotes(rest, tok) {
                if best.is_none_or(|(bp, btok)| pos < bp || (pos == bp && tok.len() > btok.len()))
                {
                    best = Some((pos, tok));
                }
            }
        }
        let Some((pos, tok)) = best else {
            parts.push(rest.trim());
            break;
        };
        if tok == "-.->" {
            dashed = true;
        }
        if tok == "<-->" {
            bidirectional = true;
        }
        parts.push(rest[..pos].trim());
        rest = &rest[pos + tok.len()..];
    }

    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return None;
    }

    let last = parts.pop().unwrap();
    let mut label: Option<String> = None;
    let mut last_clean = last;
    if last_clean.starts_with('|') {
        if let Some(end_bar) = last_clean[1..].find('|') {
            let lbl = strip_quotes(&last_clean[1..1 + end_bar]);
            if !lbl.is_empty() {
                label = Some(lbl);
            }
            last_clean = last_clean[2 + end_bar..].trim();
        }
    }
    let (rhs_node, colon_lbl) = split_trailing_colon_label(last_clean);
    if label.is_none() {
        label = colon_lbl;
    }
    if rhs_node.is_empty() {
        return None;
    }
    parts.push(rhs_node);
    Some((parts, label, dashed, bidirectional))
}

fn parse_id_and_label(raw: &str, fallback_prefix: &str, seq: usize) -> (String, String, bool) {
    let t = raw.trim();
    if t.starts_with('"') || t.starts_with('\'') {
        let label = strip_quotes(t);
        let id = slugify_ident(&label, fallback_prefix, "n_");
        let id = if id == fallback_prefix {
            format!("{fallback_prefix}_{seq}")
        } else {
            id
        };
        return (id, label, true);
    }
    for (open, close) in [("[", "]"), ("(", ")")] {
        if let Some(open_idx) = t.find(open) {
            let id_part = t[..open_idx].trim();
            let rest = &t[open_idx + open.len()..];
            if let Some(close_rel) = rest.rfind(close) {
                let inner = strip_quotes(rest[..close_rel].trim());
                let id = if id_part.is_empty() {
                    slugify_ident(&inner, fallback_prefix, "n_")
                } else {
                    id_part.to_string()
                };
                let label = if inner.is_empty() { id.clone() } else { inner };
                return (id, label, true);
            }
        }
    }
    // Check `id "Label"` or `id: "Label"`
    if let Some((first, rest)) = t.split_once(char::is_whitespace) {
        let r = rest.trim();
        if r.starts_with('"') || r.starts_with('\'') {
            let id = first.trim_end_matches(':').trim().to_string();
            let label = strip_quotes(r);
            return (id, label, true);
        }
    }
    if let Some((lhs, rhs)) = t.split_once(':') {
        let id = lhs.trim().to_string();
        let label = strip_quotes(rhs);
        if !id.is_empty() && !label.is_empty() {
            return (id, label, true);
        }
    }
    let id = t.split_whitespace().next().unwrap_or(t).to_string();
    (id.clone(), id, false)
}

fn compute_dag_ranks(node_ids: &[String], edges: &[(String, String)]) -> (BTreeMap<String, usize>, Vec<bool>) {
    let mut idx_of: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, id) in node_ids.iter().enumerate() {
        idx_of.insert(id.as_str(), i);
    }
    let n = node_ids.len();
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (ei, (u, v)) in edges.iter().enumerate() {
        if let (Some(&ui), Some(&vi)) = (idx_of.get(u.as_str()), idx_of.get(v.as_str())) {
            adj[ui].push((vi, ei));
        }
    }

    // DFS cycle detection to classify back-edges
    let mut state = vec![0u8; n]; // 0=unvisited, 1=visiting, 2=done
    let mut is_back = vec![false; edges.len()];
    fn dfs(
        u: usize,
        adj: &[Vec<(usize, usize)>],
        state: &mut [u8],
        is_back: &mut [bool],
    ) {
        state[u] = 1;
        for &(v, ei) in &adj[u] {
            if state[v] == 1 || u == v {
                is_back[ei] = true;
            } else if state[v] == 0 {
                dfs(v, adj, state, is_back);
            }
        }
        state[u] = 2;
    }
    for i in 0..n {
        if state[i] == 0 {
            dfs(i, &adj, &mut state, &mut is_back);
        }
    }

    // Kahn's topological longest-path rank over DAG edges
    let mut indeg = vec![0usize; n];
    let mut dag_adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (ei, (u, v)) in edges.iter().enumerate() {
        if is_back[ei] {
            continue;
        }
        if let (Some(&ui), Some(&vi)) = (idx_of.get(u.as_str()), idx_of.get(v.as_str())) {
            dag_adj[ui].push(vi);
            indeg[vi] += 1;
        }
    }

    let mut q: VecDeque<usize> = VecDeque::new();
    for (i, &d) in indeg.iter().enumerate() {
        if d == 0 {
            q.push_back(i);
        }
    }
    let mut ranks = vec![0usize; n];
    while let Some(u) = q.pop_front() {
        for &v in &dag_adj[u] {
            if ranks[u] + 1 > ranks[v] {
                ranks[v] = ranks[u] + 1;
            }
            indeg[v] -= 1;
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }

    let mut map = BTreeMap::new();
    for (i, id) in node_ids.iter().enumerate() {
        map.insert(id.clone(), ranks[i]);
    }
    (map, is_back)
}

fn place_pill_collision_free(
    pts: &[Point],
    label: &str,
    obstacles: &mut Vec<Rect>,
    svg_w: f64,
    svg_h: f64,
) -> Option<(Rect, Vec<String>)> {
    let trimmed = label.trim();
    if trimmed.is_empty() || pts.len() < 2 {
        return None;
    }
    let lines = wrap_text(trimmed, 18, 2);
    let lw = lines
        .iter()
        .map(|l| text_width(l, 9.5, false, 0.0))
        .fold(0.0_f64, f64::max);
    let pw = ceil4(lw + 14.0).max(32.0);
    let ph = ceil4((lines.len() as f64) * 12.5 + 7.0);

    let mut best_seg = 0usize;
    let mut best_len = -1.0_f64;
    for si in 0..pts.len().saturating_sub(1) {
        let len = (pts[si + 1].x - pts[si].x).hypot(pts[si + 1].y - pts[si].y);
        if len > best_len {
            best_len = len;
            best_seg = si;
        }
    }
    let a = pts[best_seg];
    let b = pts[best_seg + 1];
    let mid_x = (a.x + b.x) * 0.5;
    let mid_y = (a.y + b.y) * 0.5;
    let horiz = (a.y - b.y).abs() < (a.x - b.x).abs();

    let mut chosen: Option<Rect> = None;
    for off in [0.0, -16.0, 16.0, -30.0, 30.0, -46.0, 46.0] {
        let (cx, cy) = if horiz {
            (mid_x, mid_y + off)
        } else {
            (mid_x + off, mid_y)
        };
        let cand = Rect {
            x: round4((cx - pw * 0.5).clamp(8.0, (svg_w - pw - 8.0).max(8.0))),
            y: round4((cy - ph * 0.5).clamp(8.0, (svg_h - ph - 8.0).max(8.0))),
            w: pw,
            h: ph,
        };
        if !obstacles.iter().any(|o| rects_overlap(cand, *o, 3.0)) {
            chosen = Some(cand);
            break;
        }
    }
    let rect = chosen.unwrap_or(Rect {
        x: round4((mid_x - pw * 0.5).clamp(8.0, (svg_w - pw - 8.0).max(8.0))),
        y: round4((mid_y - ph * 0.5).clamp(8.0, (svg_h - ph - 8.0).max(8.0))),
        w: pw,
        h: ph,
    });
    obstacles.push(rect);
    Some((rect, lines))
}

fn write_title_and_subtitle(
    out: &mut String,
    title: Option<&str>,
    subtitle: Option<&str>,
) {
    if let Some(t) = title.filter(|s| !s.trim().is_empty()) {
        let _ = writeln!(
            out,
            "<text x=\"24\" y=\"30\" fill=\"var(--sc-ink)\" font-size=\"16\" font-weight=\"700\" font-family=\"{FONT_SANS}\" letter-spacing=\"-0.01em\">{}</text>",
            esc_xml(t)
        );
    }
    if let Some(s) = subtitle.filter(|s| !s.trim().is_empty()) {
        let sy = if title.is_some_and(|t| !t.trim().is_empty()) {
            48.0
        } else {
            28.0
        };
        let _ = writeln!(
            out,
            "<text x=\"24\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(sy),
            esc_xml(s)
        );
    }
}

fn header_height(title: Option<&str>, subtitle: Option<&str>) -> f64 {
    let has_t = title.is_some_and(|t| !t.trim().is_empty());
    let has_s = subtitle.is_some_and(|s| !s.trim().is_empty());
    match (has_t, has_s) {
        (true, true) => 68.0,
        (true, false) => 52.0,
        (false, true) => 44.0,
        (false, false) => 18.0,
    }
}

fn rect_overlap_area(a: Rect, b: Rect) -> f64 {
    let x_ov = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let y_ov = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if x_ov > 0.0 && y_ov > 0.0 {
        x_ov * y_ov
    } else {
        0.0
    }
}

// ============================================================================
// 1. Wardley Map Diagram
// ============================================================================

fn default_wardley_kind() -> String {
    "wardley".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WardleyStage {
    Genesis,
    CustomBuilt,
    Product,
    Commodity,
}

impl WardleyStage {
    pub fn from_evolution(evo: f64) -> Self {
        let x = evo.clamp(0.0, 1.0);
        if x < 0.25 {
            Self::Genesis
        } else if x < 0.50 {
            Self::CustomBuilt
        } else if x < 0.75 {
            Self::Product
        } else {
            Self::Commodity
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Genesis => "Genesis",
            Self::CustomBuilt => "Custom Built",
            Self::Product => "Product (+rental)",
            Self::Commodity => "Commodity (+utility)",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Genesis => "I · Genesis",
            Self::CustomBuilt => "II · Custom Built",
            Self::Product => "III · Product",
            Self::Commodity => "IV · Commodity",
        }
    }

    fn phase_color(self) -> EditorialPhaseColor {
        match self {
            Self::Genesis => EditorialPhaseColor::Purple,
            Self::CustomBuilt => EditorialPhaseColor::Blue,
            Self::Product => EditorialPhaseColor::Teal,
            Self::Commodity => EditorialPhaseColor::Tan,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WardleyNode {
    pub id: String,
    pub label: String,
    pub visibility: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evolution: Option<f64>,
    #[serde(default)]
    pub anchor: bool,
    #[serde(default)]
    pub inertia: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evolved_to: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WardleyEdge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub dashed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WardleyDiagram {
    #[serde(default = "default_wardley_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub nodes: Vec<WardleyNode>,
    #[serde(default, alias = "dependencies")]
    pub edges: Vec<WardleyEdge>,
}

fn parse_wardley_num(raw: &str, line_no: usize, field: &str) -> Result<f64, String> {
    let t = raw.trim();
    let v: f64 = if let Some(pct) = t.strip_suffix('%') {
        pct.trim()
            .parse::<f64>()
            .map(|n| n / 100.0)
            .map_err(|_| format!("Line {line_no}: invalid {field} percentage \"{t}\"."))?
    } else {
        match t.to_ascii_lowercase().as_str() {
            "genesis" => 0.125,
            "custom" | "custom-built" | "custom_built" => 0.375,
            "product" => 0.625,
            "commodity" | "utility" => 0.875,
            _ => t
                .parse::<f64>()
                .map_err(|_| format!("Line {line_no}: invalid {field} number \"{t}\"."))?,
        }
    };
    if !v.is_finite() || !(0.0..=1.0).contains(&v) {
        return Err(format!(
            "Line {line_no}: {field} value {v} must be in [0.0, 1.0]."
        ));
    }
    Ok(v)
}

fn parse_wardley_decl(
    rest: &str,
    default_vis: f64,
    require_two_coords: bool,
    line_no: usize,
) -> Result<(Option<String>, String, f64, Option<f64>, bool), String> {
    let mut s = rest.trim();
    let mut inertia = false;
    if s.len() >= 7 && s.is_char_boundary(s.len() - 7) && s[s.len() - 7..].eq_ignore_ascii_case("inertia") {
        let stripped = &s[..s.len() - 7];
        let prev = stripped.chars().last();
        if prev.is_none_or(|c| c.is_whitespace() || c == ']' || c == ')') {
            inertia = true;
            s = stripped.trim();
        }
    }
    if s.len() >= 9
        && s.is_char_boundary(s.len() - 9)
        && (s[s.len() - 9..].eq_ignore_ascii_case("(inertia)")
            || s[s.len() - 9..].eq_ignore_ascii_case("[inertia]"))
    {
        inertia = true;
        s = s[..s.len() - 9].trim();
    }

    let (name_part, coords_vec) = if let Some(open) = s.rfind('[') {
        if let Some(close_rel) = s[open + 1..].find(']') {
            let inside = &s[open + 1..open + 1 + close_rel];
            let nums: Vec<&str> = inside
                .split(|c| c == ',' || char::is_whitespace(c))
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .collect();
            let after = s[open + 1 + close_rel + 1..].trim();
            if after.eq_ignore_ascii_case("inertia") {
                inertia = true;
            }
            (&s[..open], nums)
        } else {
            return Err(format!("Line {line_no}: unclosed `[` in Wardley node."));
        }
    } else {
        // Check trailing numeric tokens without brackets
        let mut tokens: Vec<&str> = Vec::new();
        let mut cut = s.len();
        let mut cursor = s.trim_end();
        while let Some(idx) = cursor.rfind(char::is_whitespace) {
            let tok = cursor[idx + 1..].trim_matches(',');
            if tok.parse::<f64>().is_ok() {
                tokens.push(tok);
                cut = idx;
                cursor = cursor[..idx].trim_end();
            } else {
                break;
            }
        }
        tokens.reverse();
        (&s[..cut], tokens)
    };

    let name_trimmed = name_part.trim();
    let (explicit_id, label) = if let Some((id_tok, lbl_rest)) = name_trimmed.split_once(char::is_whitespace) {
        let lr = lbl_rest.trim();
        if (lr.starts_with('"') || lr.starts_with('\'')) && !name_trimmed.starts_with('"') && !name_trimmed.starts_with('\'') {
            (Some(id_tok.to_string()), strip_quotes(lr))
        } else {
            (None, strip_quotes(name_trimmed))
        }
    } else {
        (None, strip_quotes(name_trimmed))
    };

    if label.is_empty() {
        return Err(format!("Line {line_no}: Wardley node name cannot be empty."));
    }

    let (vis, evo) = match coords_vec.len() {
        0 => {
            if require_two_coords {
                (default_vis, Some(0.5))
            } else {
                (default_vis, None)
            }
        }
        1 => {
            let v = parse_wardley_num(coords_vec[0], line_no, "visibility")?;
            (v, if require_two_coords { Some(0.5) } else { None })
        }
        2 => {
            let v = parse_wardley_num(coords_vec[0], line_no, "visibility")?;
            let e = parse_wardley_num(coords_vec[1], line_no, "evolution")?;
            (v, Some(e))
        }
        _ => {
            return Err(format!(
                "Line {line_no}: expected [visibility] or [visibility, evolution] for \"{label}\"."
            ));
        }
    };

    Ok((explicit_id, label, vis, evo, inertia))
}

fn find_wardley_node_idx(nodes: &[WardleyNode], key: &str) -> Option<usize> {
    let clean = strip_quotes(key);
    let slug = slugify_ident(&clean, "node", "w_");
    nodes.iter().position(|n| {
        n.id == clean || n.label.eq_ignore_ascii_case(&clean) || n.id == slug
    })
}

pub fn parse_mermaid_wardley(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<WardleyDiagram, String> {
    let parsed = parse_dsl_header(input, "Wardley map")?;
    let mut title = parsed.title;
    let mut subtitle = parsed.subtitle;

    let h_lower = parsed.header_line.to_ascii_lowercase();
    let header_ok = h_lower == "wardley"
        || h_lower == "wardleymap"
        || h_lower.starts_with("wardley ")
        || h_lower.starts_with("wardleymap ");
    if !header_ok {
        return Err(format!(
            "Line {}: expected `wardleyMap` or `wardley` header, got \"{}\".",
            parsed.header_idx + 1,
            parsed.header_line
        ));
    }
    if let Some((_, rest)) = parsed.header_line.split_once(char::is_whitespace) {
        let t = strip_quotes(rest);
        if !t.is_empty() && !t.eq_ignore_ascii_case("lr") && !t.eq_ignore_ascii_case("td") {
            title.get_or_insert(t);
        }
    }

    let mut nodes: Vec<WardleyNode> = Vec::new();
    let mut edges: Vec<WardleyEdge> = Vec::new();
    let mut used_ids: BTreeSet<String> = BTreeSet::new();

    for (off, raw_line) in parsed.lines[parsed.header_idx + 1..].iter().enumerate() {
        let line_no = parsed.header_idx + 2 + off;
        let (code, comment) = strip_inline_comment(raw_line);
        if let Some(c) = comment {
            if let Some(t) = c.strip_prefix("title:") {
                title = Some(strip_quotes(t));
            } else if let Some(s) = c.strip_prefix("subtitle:") {
                subtitle = Some(strip_quotes(s));
            }
        }
        let trimmed = code.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }
        if try_parse_title_or_subtitle(trimmed, &mut title, &mut subtitle) {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();

        if lower.starts_with("anchor ") || lower.starts_with("anchor\t") {
            let (explicit_id, label, vis, evo, _) =
                parse_wardley_decl(&trimmed[6..], 0.95, false, line_no)?;
            let id = match explicit_id {
                Some(eid) => {
                    used_ids.insert(eid.clone());
                    eid
                }
                None => unique_ident(&label, &mut used_ids, "anchor", "a_"),
            };
            nodes.push(WardleyNode {
                id,
                label,
                visibility: vis,
                evolution: evo,
                anchor: true,
                inertia: false,
                evolved_to: None,
                note: None,
            });
            continue;
        }

        if lower.starts_with("component ") || lower.starts_with("component\t") {
            let (explicit_id, label, vis, evo, inertia) =
                parse_wardley_decl(&trimmed[9..], 0.5, true, line_no)?;
            let id = match explicit_id {
                Some(eid) => {
                    used_ids.insert(eid.clone());
                    eid
                }
                None => unique_ident(&label, &mut used_ids, "component", "c_"),
            };
            nodes.push(WardleyNode {
                id,
                label,
                visibility: vis,
                evolution: evo,
                anchor: false,
                inertia,
                evolved_to: None,
                note: None,
            });
            continue;
        }

        if lower.starts_with("evolve ") || lower.starts_with("evolve\t") {
            let rest = trimmed[6..].trim();
            let (target_raw, evo_raw) = if let Some(pos) = find_outside_brackets_and_quotes(rest, "-->") {
                (&rest[..pos], &rest[pos + 3..])
            } else if let Some(pos) = find_outside_brackets_and_quotes(rest, "->") {
                (&rest[..pos], &rest[pos + 2..])
            } else if rest.ends_with(']') {
                if let Some(open) = rest.rfind('[') {
                    (&rest[..open], &rest[open..])
                } else {
                    return Err(format!(
                        "Line {line_no}: invalid `evolve` statement \"{trimmed}\"."
                    ));
                }
            } else if let Some(pos) = rest.rfind(char::is_whitespace) {
                (&rest[..pos], &rest[pos + 1..])
            } else {
                return Err(format!(
                    "Line {line_no}: invalid `evolve` statement \"{trimmed}\"."
                ));
            };
            let evo_clean = evo_raw
                .trim()
                .trim_matches(|c| c == '[' || c == ']')
                .split(',')
                .next_back()
                .unwrap_or("")
                .trim();
            let new_evo = parse_wardley_num(evo_clean, line_no, "evolution")?;
            let idx = find_wardley_node_idx(&nodes, target_raw.trim()).ok_or_else(|| {
                format!(
                    "Line {line_no}: `evolve` references unknown component \"{}\".",
                    strip_quotes(target_raw)
                )
            })?;
            nodes[idx].evolved_to = Some(new_evo);
            continue;
        }

        if let Some((chain, label, dashed, _)) = split_edge_chain(trimmed) {
            let mut prev_id: Option<String> = None;
            for (ci, raw_node) in chain.iter().enumerate() {
                let nid = if let Some(idx) = find_wardley_node_idx(&nodes, raw_node) {
                    nodes[idx].id.clone()
                } else {
                    let lbl = strip_quotes(raw_node);
                    let id = unique_ident(&lbl, &mut used_ids, "component", "c_");
                    nodes.push(WardleyNode {
                        id: id.clone(),
                        label: lbl,
                        visibility: 0.5,
                        evolution: Some(0.5),
                        anchor: false,
                        inertia: false,
                        evolved_to: None,
                        note: None,
                    });
                    id
                };
                if let Some(ref pid) = prev_id {
                    edges.push(WardleyEdge {
                        from: pid.clone(),
                        to: nid.clone(),
                        label: if ci + 1 == chain.len() {
                            label.clone()
                        } else {
                            None
                        },
                        dashed,
                    });
                }
                prev_id = Some(nid);
            }
            continue;
        }

        return Err(format!(
            "Line {line_no}: unrecognized Wardley statement \"{trimmed}\"."
        ));
    }

    if nodes.is_empty() {
        return Err("Wardley map must declare at least one anchor or component.".to_string());
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            if !t.trim().is_empty() {
                title = Some(t.clone());
            }
        }
    }

    let id = slugify(title.as_deref().unwrap_or("wardley"), "wardley");
    Ok(WardleyDiagram {
        kind: default_wardley_kind(),
        id,
        title,
        subtitle,
        nodes,
        edges,
    })
}

pub fn parse_json_wardley(v: &Value) -> Result<WardleyDiagram, String> {
    let obj = v
        .as_object()
        .ok_or_else(|| "Wardley JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        let kl = kind.trim().to_ascii_lowercase();
        if !matches!(kl.as_str(), "wardley" | "wardleymap" | "wardley-map") {
            return Err(format!("Expected kind=\"wardley\", got \"{kind}\"."));
        }
    }

    let mut diag: WardleyDiagram = if obj.contains_key("nodes") {
        WardleyDiagram::deserialize(v).map_err(|e| format!("Invalid Wardley JSON: {e}"))?
    } else {
        let title = obj
            .get("title")
            .and_then(Value::as_str)
            .map(str::to_string);
        let subtitle = obj
            .get("subtitle")
            .and_then(Value::as_str)
            .map(str::to_string);
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut nodes = Vec::new();
        let mut used_ids = BTreeSet::new();

        if let Some(anchors) = obj.get("anchors").and_then(Value::as_array) {
            for a in anchors {
                let lbl = a
                    .get("label")
                    .or_else(|| a.get("name"))
                    .or_else(|| a.get("id"))
                    .and_then(Value::as_str)
                    .unwrap_or("Anchor")
                    .to_string();
                let nid = a
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| unique_ident(&lbl, &mut used_ids, "anchor", "a_"));
                used_ids.insert(nid.clone());
                let vis = a.get("visibility").and_then(Value::as_f64).unwrap_or(0.95);
                let evo = a.get("evolution").and_then(Value::as_f64);
                nodes.push(WardleyNode {
                    id: nid,
                    label: lbl,
                    visibility: vis,
                    evolution: evo,
                    anchor: true,
                    inertia: false,
                    evolved_to: None,
                    note: a.get("note").and_then(Value::as_str).map(str::to_string),
                });
            }
        }
        if let Some(comps) = obj.get("components").and_then(Value::as_array) {
            for c in comps {
                let lbl = c
                    .get("label")
                    .or_else(|| c.get("name"))
                    .or_else(|| c.get("id"))
                    .and_then(Value::as_str)
                    .unwrap_or("Component")
                    .to_string();
                let nid = c
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| unique_ident(&lbl, &mut used_ids, "component", "c_"));
                used_ids.insert(nid.clone());
                let vis = c.get("visibility").and_then(Value::as_f64).unwrap_or(0.5);
                let evo = c.get("evolution").and_then(Value::as_f64).unwrap_or(0.5);
                let inertia = c.get("inertia").and_then(Value::as_bool).unwrap_or(false);
                let evolved_to = c
                    .get("evolvedTo")
                    .or_else(|| c.get("evolve"))
                    .and_then(Value::as_f64);
                nodes.push(WardleyNode {
                    id: nid,
                    label: lbl,
                    visibility: vis,
                    evolution: Some(evo),
                    anchor: c.get("anchor").and_then(Value::as_bool).unwrap_or(false),
                    inertia,
                    evolved_to,
                    note: c.get("note").and_then(Value::as_str).map(str::to_string),
                });
            }
        }
        let raw_edges = obj
            .get("edges")
            .or_else(|| obj.get("dependencies"))
            .and_then(Value::as_array);
        let mut edges = Vec::new();
        if let Some(arr) = raw_edges {
            for e in arr {
                let parsed_e: WardleyEdge = WardleyEdge::deserialize(e)
                    .map_err(|err| format!("Invalid Wardley edge: {err}"))?;
                edges.push(parsed_e);
            }
        }
        if let Some(evos) = obj.get("evolutions").and_then(Value::as_array) {
            for ev in evos {
                let target = ev
                    .get("target")
                    .or_else(|| ev.get("id"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if let Some(to_val) = ev.get("to").or_else(|| ev.get("evolution")).and_then(Value::as_f64) {
                    if let Some(idx) = find_wardley_node_idx(&nodes, target) {
                        nodes[idx].evolved_to = Some(to_val);
                    }
                }
            }
        }
        WardleyDiagram {
            kind: default_wardley_kind(),
            id,
            title,
            subtitle,
            nodes,
            edges,
        }
    };

    if diag.nodes.is_empty() {
        return Err("Wardley JSON must contain at least one node.".to_string());
    }
    let mut seen = BTreeSet::new();
    for (ni, n) in diag.nodes.iter_mut().enumerate() {
        if n.id.trim().is_empty() {
            n.id = unique_ident(&n.label, &mut seen, &format!("w_{ni}"), "w_");
        } else if !seen.insert(n.id.clone()) {
            return Err(format!("Duplicate Wardley node id \"{}\".", n.id));
        }
        if !n.visibility.is_finite() || !(0.0..=1.0).contains(&n.visibility) {
            return Err(format!(
                "Wardley node \"{}\" visibility {} must be in [0.0, 1.0].",
                n.label, n.visibility
            ));
        }
        if let Some(e) = n.evolution {
            if !e.is_finite() || !(0.0..=1.0).contains(&e) {
                return Err(format!(
                    "Wardley node \"{}\" evolution {} must be in [0.0, 1.0].",
                    n.label, e
                ));
            }
        }
        if let Some(et) = n.evolved_to {
            if !et.is_finite() || !(0.0..=1.0).contains(&et) {
                return Err(format!(
                    "Wardley node \"{}\" evolvedTo {} must be in [0.0, 1.0].",
                    n.label, et
                ));
            }
        }
    }
    for (ei, e) in diag.edges.iter().enumerate() {
        if find_wardley_node_idx(&diag.nodes, &e.from).is_none()
            || find_wardley_node_idx(&diag.nodes, &e.to).is_none()
        {
            return Err(format!(
                "Wardley edge[{ei}] ({} -> {}) references an unknown node.",
                e.from, e.to
            ));
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("wardley"), "wardley");
    }
    diag.kind = default_wardley_kind();
    Ok(diag)
}

#[derive(Clone)]
struct PlacedWardleyNode {
    raw: WardleyNode,
    cx: f64,
    cy: f64,
    r: f64,
    evo_val: f64,
    evolved_x: Option<f64>,
    stage: WardleyStage,
    label_lines: Vec<String>,
    label_rect: Rect,
    leader_start: Option<(f64, f64)>,
    leader_end: Option<(f64, f64)>,
}

struct PlacedWardleyEdge {
    raw: WardleyEdge,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    label_rect: Option<Rect>,
    label_lines: Vec<String>,
}

struct WardleyLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    plot_rect: Rect,
    inner_pad: f64,
    nodes: Vec<PlacedWardleyNode>,
    edges: Vec<PlacedWardleyEdge>,
}

impl WardleyLayout {
    fn map_x(&self, evo: f64) -> f64 {
        let inner_w = self.plot_rect.w - 2.0 * self.inner_pad;
        round4(self.plot_rect.x + self.inner_pad + evo.clamp(0.0, 1.0) * inner_w)
    }

    fn map_y(&self, vis: f64) -> f64 {
        let inner_h = self.plot_rect.h - 2.0 * self.inner_pad;
        round4(self.plot_rect.y + self.plot_rect.h - self.inner_pad - vis.clamp(0.0, 1.0) * inner_h)
    }
}

fn layout_wardley(
    doc: &WardleyDiagram,
    resolved: &ResolvedRenderOptions,
    title_override: Option<&str>,
) -> Result<WardleyLayout, String> {
    let (plot_w, plot_h) = match resolved.density {
        LayoutDensity::Compact => (680.0, 440.0),
        LayoutDensity::Balanced => (780.0, 500.0),
        LayoutDensity::Spacious => (900.0, 580.0),
    };
    let inner_pad = 24.0;
    let title = resolve_opt_title(doc.title.as_deref(), title_override);
    let subtitle = doc.subtitle.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let top_h = header_height(title.as_deref(), subtitle.as_deref()) + 12.0;
    let left_gutter = 78.0;
    let right_gutter = 32.0;
    let bottom_gutter = 62.0;

    let plot_rect = Rect {
        x: left_gutter,
        y: top_h,
        w: plot_w,
        h: plot_h,
    };
    let svg_w = ceil4(left_gutter + plot_w + right_gutter);
    let svg_h = ceil4(top_h + plot_h + bottom_gutter);

    // Resolve anchor evolution coordinates when unspecified
    let mut resolved_evo: Vec<f64> = doc
        .nodes
        .iter()
        .map(|n| n.evolution.unwrap_or(0.5))
        .collect();
    let anchor_count = doc.nodes.iter().filter(|n| n.anchor).count();
    let mut anchor_seen = 0usize;
    for (ni, n) in doc.nodes.iter().enumerate() {
        if n.anchor && n.evolution.is_none() {
            let mut sum = 0.0;
            let mut cnt = 0usize;
            for e in &doc.edges {
                if e.from == n.id {
                    if let Some(ti) = find_wardley_node_idx(&doc.nodes, &e.to) {
                        if let Some(ev) = doc.nodes[ti].evolution {
                            sum += ev;
                            cnt += 1;
                        }
                    }
                } else if e.to == n.id {
                    if let Some(fi) = find_wardley_node_idx(&doc.nodes, &e.from) {
                        if let Some(ev) = doc.nodes[fi].evolution {
                            sum += ev;
                            cnt += 1;
                        }
                    }
                }
            }
            resolved_evo[ni] = if cnt > 0 {
                (sum / cnt as f64).clamp(0.08, 0.92)
            } else if anchor_count <= 1 {
                0.5
            } else {
                0.25 + (anchor_seen as f64 / (anchor_count - 1) as f64) * 0.5
            };
            anchor_seen += 1;
        }
    }

    let map_x = |evo: f64| -> f64 {
        let inner_w = plot_rect.w - 2.0 * inner_pad;
        round4(plot_rect.x + inner_pad + evo.clamp(0.0, 1.0) * inner_w)
    };
    let map_y = |vis: f64| -> f64 {
        let inner_h = plot_rect.h - 2.0 * inner_pad;
        round4(plot_rect.y + plot_rect.h - inner_pad - vis.clamp(0.0, 1.0) * inner_h)
    };

    struct RawPt {
        idx: usize,
        cx: f64,
        cy: f64,
        r: f64,
        evo_val: f64,
        evolved_x: Option<f64>,
        label_lines: Vec<String>,
        bw: f64,
        bh: f64,
    }

    let mut raws = Vec::with_capacity(doc.nodes.len());
    let mut node_obstacles: Vec<Rect> = Vec::with_capacity(doc.nodes.len() * 2);

    for (idx, n) in doc.nodes.iter().enumerate() {
        let evo = resolved_evo[idx];
        let cx = map_x(evo);
        let cy = map_y(n.visibility);
        let r = if n.anchor { 8.0 } else { 7.0 };
        let outer = r + 5.0;
        node_obstacles.push(Rect {
            x: round4(cx - outer),
            y: round4(cy - outer),
            w: round4(outer * 2.0),
            h: round4(outer * 2.0),
        });
        if n.inertia {
            node_obstacles.push(Rect {
                x: round4(cx + r + 2.0),
                y: round4(cy - 12.0),
                w: 8.0,
                h: 24.0,
            });
        }
        let evolved_x = n.evolved_to.map(map_x);
        if let Some(ex) = evolved_x {
            node_obstacles.push(Rect {
                x: round4(ex - outer),
                y: round4(cy - outer),
                w: round4(outer * 2.0),
                h: round4(outer * 2.0),
            });
        }
        let label_lines = wrap_text(&n.label, 20, 2);
        let lw = label_lines
            .iter()
            .map(|l| text_width(l, 10.5, false, 0.0))
            .fold(0.0_f64, f64::max);
        let bw = ceil4(lw + 14.0).max(52.0);
        let bh = ceil4((label_lines.len() as f64) * 13.5 + 8.0);
        raws.push(RawPt {
            idx,
            cx,
            cy,
            r,
            evo_val: evo,
            evolved_x,
            label_lines,
            bw,
            bh,
        });
    }

    // Build edge segments for label-avoidance scoring & rendering
    let mut edge_segs: Vec<Seg> = Vec::new();
    let mut placed_edges: Vec<PlacedWardleyEdge> = Vec::with_capacity(doc.edges.len());
    for e in &doc.edges {
        let (Some(ui), Some(vi)) = (
            find_wardley_node_idx(&doc.nodes, &e.from),
            find_wardley_node_idx(&doc.nodes, &e.to),
        ) else {
            continue;
        };
        let u = &raws[ui];
        let v = &raws[vi];
        let dx = v.cx - u.cx;
        let dy = v.cy - u.cy;
        let dist = dx.hypot(dy).max(1.0);
        let ux = dx / dist;
        let uy = dy / dist;
        let start_pad = u.r + 4.0;
        let end_pad = v.r + 5.0;
        let (x1, y1, x2, y2) = if dist > start_pad + end_pad + 2.0 {
            (
                round4(u.cx + ux * start_pad),
                round4(u.cy + uy * start_pad),
                round4(v.cx - ux * end_pad),
                round4(v.cy - uy * end_pad),
            )
        } else {
            (u.cx, u.cy, v.cx, v.cy)
        };
        edge_segs.push(Seg { x1, y1, x2, y2 });
        placed_edges.push(PlacedWardleyEdge {
            raw: e.clone(),
            x1,
            y1,
            x2,
            y2,
            label_rect: None,
            label_lines: Vec::new(),
        });
    }
    for r in &raws {
        if let Some(ex) = r.evolved_x {
            edge_segs.push(Seg {
                x1: r.cx,
                y1: r.cy,
                x2: ex,
                y2: r.cy,
            });
        }
    }

    // Place node labels greedily, avoiding nodes, previous labels, and edge lines
    let mut order: Vec<usize> = (0..raws.len()).collect();
    order.sort_by(|&a, &b| {
        let na = raws
            .iter()
            .filter(|o| o.idx != a && (o.cx - raws[a].cx).hypot(o.cy - raws[a].cy) < 110.0)
            .count();
        let nb = raws
            .iter()
            .filter(|o| o.idx != b && (o.cx - raws[b].cx).hypot(o.cy - raws[b].cy) < 110.0)
            .count();
        nb.cmp(&na).then_with(|| a.cmp(&b))
    });

    let plot_bounds = Rect {
        x: plot_rect.x + 4.0,
        y: plot_rect.y + 4.0,
        w: plot_rect.w - 8.0,
        h: plot_rect.h - 8.0,
    };
    let mut placed_rects: Vec<Rect> = Vec::with_capacity(raws.len());
    let mut label_out: Vec<Option<(Rect, Option<(f64, f64)>, Option<(f64, f64)>)>> =
        vec![None; raws.len()];

    let angles: [f64; 12] = [
        -90.0, 0.0, 180.0, 90.0, -45.0, -135.0, 45.0, 135.0, -25.0, -155.0, 25.0, 155.0,
    ];
    let gaps = [8.0, 16.0, 26.0, 38.0, 52.0, 68.0];

    for &idx in &order {
        let g = &raws[idx];
        let mut best: Option<(f64, Rect)> = None;
        let mr = g.r + 4.5;

        for &gap in &gaps {
            for (di, &deg) in angles.iter().enumerate() {
                let rad = deg.to_radians();
                let dx = rad.cos();
                let dy = rad.sin();
                let ax = g.cx + dx * (mr + gap);
                let ay = g.cy + dy * (mr + gap);
                let rx = if dx > 0.25 {
                    ax
                } else if dx < -0.25 {
                    ax - g.bw
                } else {
                    ax - g.bw * 0.5
                };
                let ry = if dy > 0.25 {
                    ay
                } else if dy < -0.25 {
                    ay - g.bh
                } else {
                    ay - g.bh * 0.5
                };
                let cand = Rect {
                    x: round4(rx),
                    y: round4(ry),
                    w: g.bw,
                    h: g.bh,
                };
                if cand.x < plot_bounds.x
                    || cand.y < plot_bounds.y
                    || cand.x + cand.w > plot_bounds.x + plot_bounds.w
                    || cand.y + cand.h > plot_bounds.y + plot_bounds.h
                {
                    continue;
                }
                if node_obstacles.iter().any(|o| rects_overlap(cand, *o, 3.0))
                    || placed_rects.iter().any(|p| rects_overlap(cand, *p, 4.0))
                {
                    continue;
                }
                let line_hits = edge_segs
                    .iter()
                    .filter(|s| seg_intersects_rect(**s, cand, 2.0))
                    .count();
                let dist = ((cand.x + cand.w * 0.5) - g.cx).hypot((cand.y + cand.h * 0.5) - g.cy);
                let score = dist + (line_hits as f64) * 45.0 + (di as f64) * 1.2;
                if best.as_ref().is_none_or(|(bs, _)| score < *bs) {
                    best = Some((score, cand));
                }
            }
            if best.as_ref().is_some_and(|(s, _)| *s < 85.0) {
                break;
            }
        }

        let chosen = match best {
            Some((_, r)) => r,
            None => {
                let mut fb = Rect {
                    x: round4((g.cx - g.bw * 0.5).clamp(plot_bounds.x, plot_bounds.x + plot_bounds.w - g.bw)),
                    y: round4((g.cy - mr - 8.0 - g.bh).clamp(plot_bounds.y, plot_bounds.y + plot_bounds.h - g.bh)),
                    w: g.bw,
                    h: g.bh,
                };
                let mut best_pen = f64::INFINITY;
                let mut sy = plot_bounds.y;
                while sy + g.bh <= plot_bounds.y + plot_bounds.h {
                    let mut sx = plot_bounds.x;
                    while sx + g.bw <= plot_bounds.x + plot_bounds.w {
                        let cand = Rect {
                            x: round4(sx),
                            y: round4(sy),
                            w: g.bw,
                            h: g.bh,
                        };
                        let mut ov = 0.0;
                        for o in &node_obstacles {
                            ov += rect_overlap_area(cand, *o) * 80.0;
                        }
                        for p in &placed_rects {
                            ov += rect_overlap_area(cand, *p) * 100.0;
                        }
                        let line_hits = edge_segs
                            .iter()
                            .filter(|s| seg_intersects_rect(**s, cand, 2.0))
                            .count();
                        let dist = ((cand.x + cand.w * 0.5) - g.cx).hypot((cand.y + cand.h * 0.5) - g.cy);
                        let pen = ov + (line_hits as f64) * 35.0 + dist * 0.1;
                        if pen < best_pen {
                            best_pen = pen;
                            fb = cand;
                        }
                        sx += 20.0;
                    }
                    sy += 20.0;
                }
                fb
            }
        };

        placed_rects.push(chosen);
        let nx = g.cx.clamp(chosen.x, chosen.x + chosen.w);
        let ny = g.cy.clamp(chosen.y, chosen.y + chosen.h);
        let gap_dist = (nx - g.cx).hypot(ny - g.cy) - mr;
        let (ls, le) = if gap_dist > 12.0 {
            let dx = nx - g.cx;
            let dy = ny - g.cy;
            let len = dx.hypot(dy).max(1.0);
            (
                Some((round4(g.cx + (dx / len) * mr), round4(g.cy + (dy / len) * mr))),
                Some((round4(nx), round4(ny))),
            )
        } else {
            (None, None)
        };
        label_out[idx] = Some((chosen, ls, le));
    }

    // Place edge labels avoiding nodes & node labels
    let mut pill_obstacles = node_obstacles;
    pill_obstacles.extend(placed_rects);
    for pe in &mut placed_edges {
        if let Some(lbl) = pe.raw.label.as_deref() {
            let pts = [
                Point { x: pe.x1, y: pe.y1 },
                Point { x: pe.x2, y: pe.y2 },
            ];
            if let Some((lr, lines)) =
                place_pill_collision_free(&pts, lbl, &mut pill_obstacles, svg_w, svg_h)
            {
                pe.label_rect = Some(lr);
                pe.label_lines = lines;
            }
        }
    }

    let mut nodes_out = Vec::with_capacity(doc.nodes.len());
    for g in raws {
        let (label_rect, leader_start, leader_end) = label_out[g.idx].unwrap();
        nodes_out.push(PlacedWardleyNode {
            raw: doc.nodes[g.idx].clone(),
            cx: g.cx,
            cy: g.cy,
            r: g.r,
            evo_val: g.evo_val,
            evolved_x: g.evolved_x,
            stage: WardleyStage::from_evolution(g.evo_val),
            label_lines: g.label_lines,
            label_rect,
            leader_start,
            leader_end,
        });
    }

    Ok(WardleyLayout {
        svg_w,
        svg_h,
        title,
        subtitle,
        plot_rect,
        inner_pad,
        nodes: nodes_out,
        edges: placed_edges,
    })
}

fn render_wardley_svg_inner(
    doc: &WardleyDiagram,
    opts: Option<&RenderOptions>,
    title_override: Option<&str>,
) -> Result<(BuiltSvg, WardleyLayout), String> {
    let resolved = resolve_render_options(opts)?;
    let layout = layout_wardley(doc, &resolved, title_override)?;
    let seq = next_svg_seq();
    let root_id = format!("wardley-{}-{seq}", slugify(&doc.id, "wardley"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let mut out = String::with_capacity(4096 + (layout.nodes.len() + layout.edges.len()) * 320);
    write_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: false,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: None,
            title: layout.title.as_deref().unwrap_or("Wardley Map"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Wardley value chain and evolution map."),
            css: &base_css,
        },
    );
    let _ = writeln!(
        out,
        "  <filter id=\"{root_id}-shadow\" x=\"-8%\" y=\"-10%\" width=\"116%\" height=\"124%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2\" flood-color=\"#000000\" flood-opacity=\"0.07\"/></filter>"
    );
    let _ = writeln!(
        out,
        "  <marker id=\"{root_id}-arrow\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-arrow)\"/></marker>"
    );
    let _ = writeln!(
        out,
        "  <marker id=\"{root_id}-evolve\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-tone-focal-stroke)\"/></marker>"
    );
    let _ = writeln!(
        out,
        "  <marker id=\"{root_id}-axis\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-ink)\"/></marker>"
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');

    write_title_and_subtitle(&mut out, layout.title.as_deref(), layout.subtitle.as_deref());

    let pr = layout.plot_rect;
    let stages: [(WardleyStage, f64, f64, &str); 4] = [
        (WardleyStage::Genesis, 0.0, 0.25, "0.52"),
        (WardleyStage::CustomBuilt, 0.25, 0.50, "0.42"),
        (WardleyStage::Product, 0.50, 0.75, "0.36"),
        (WardleyStage::Commodity, 0.75, 1.00, "0.48"),
    ];

    // 4 shaded evolution columns
    for (stage, x0, x1, op) in stages {
        let px0 = if x0 == 0.0 { pr.x } else { layout.map_x(x0) };
        let px1 = if (x1 - 1.0).abs() < 1e-6 {
            pr.x + pr.w
        } else {
            layout.map_x(x1)
        };
        let pal = phase_palette(stage.phase_color());
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" fill-opacity=\"{op}\"/>",
            fmt_num(px0),
            fmt_num(pr.y),
            fmt_num(px1 - px0),
            fmt_num(pr.h),
            pal.fill,
        );
        if x0 > 0.0 {
            let _ = writeln!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1.1\" stroke-dasharray=\"4,4\"/>",
                fmt_num(px0),
                fmt_num(pr.y),
                fmt_num(px0),
                fmt_num(pr.y + pr.h),
            );
        }
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
            fmt_num((px0 + px1) * 0.5),
            fmt_num(pr.y + pr.h + 18.0),
            esc_xml(stage.label()),
        );
    }

    // Horizontal visibility guides
    for frac in [0.25, 0.50, 0.75] {
        let gy = layout.map_y(frac);
        let _ = writeln!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"0.9\" stroke-dasharray=\"3,4\" opacity=\"0.75\"/>",
            fmt_num(pr.x),
            fmt_num(gy),
            fmt_num(pr.x + pr.w),
            fmt_num(gy),
        );
    }

    // Plot border & axes
    let _ = writeln!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"none\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1.2\"/>",
        fmt_num(pr.x),
        fmt_num(pr.y),
        fmt_num(pr.w),
        fmt_num(pr.h),
    );
    // Y-axis (Invisible -> Visible)
    let _ = writeln!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-ink)\" stroke-width=\"1.5\" marker-end=\"url(#{root_id}-axis)\"/>",
        fmt_num(pr.x),
        fmt_num(pr.y + pr.h + 4.0),
        fmt_num(pr.x),
        fmt_num(pr.y - 6.0),
    );
    let _ = writeln!(
        out,
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"end\">Visible</text>",
        fmt_num(pr.x - 10.0),
        fmt_num(pr.y + 12.0),
    );
    let _ = writeln!(
        out,
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"end\">Invisible</text>",
        fmt_num(pr.x - 10.0),
        fmt_num(pr.y + pr.h - 4.0),
    );
    let _ = writeln!(
        out,
        "<text transform=\"rotate(-90 {} {})\" x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" letter-spacing=\"0.06em\">VALUE CHAIN</text>",
        fmt_num(pr.x - 42.0),
        fmt_num(pr.y + pr.h * 0.5),
        fmt_num(pr.x - 42.0),
        fmt_num(pr.y + pr.h * 0.5),
    );
    // X-axis (Evolution ->)
    let _ = writeln!(
        out,
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-ink)\" stroke-width=\"1.5\" marker-end=\"url(#{root_id}-axis)\"/>",
        fmt_num(pr.x - 4.0),
        fmt_num(pr.y + pr.h),
        fmt_num(pr.x + pr.w + 8.0),
        fmt_num(pr.y + pr.h),
    );
    let _ = writeln!(
        out,
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" letter-spacing=\"0.06em\">EVOLUTION →</text>",
        fmt_num(pr.x + pr.w * 0.5),
        fmt_num(pr.y + pr.h + 42.0),
    );

    // Dependency edges
    for pe in &layout.edges {
        let dash = if pe.raw.dashed {
            " stroke-dasharray=\"5 3\""
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\">",
            esc_xml(&pe.raw.from),
            esc_xml(&pe.raw.to),
        );
        let _ = writeln!(
            out,
            "  <line class=\"edge-stroke\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-edge)\" stroke-width=\"1.5\"{dash} marker-end=\"url(#{root_id}-arrow)\"/>",
            fmt_num(pe.x1),
            fmt_num(pe.y1),
            fmt_num(pe.x2),
            fmt_num(pe.y2),
        );
        out.push_str("</g>\n");
    }

    // Evolution arrows + ghost target circles
    for node in &layout.nodes {
        if let Some(ex) = node.evolved_x {
            let dir = if ex >= node.cx { 1.0 } else { -1.0 };
            let sx = node.cx + dir * (node.r + (if node.raw.inertia { 9.0 } else { 3.0 }));
            let gx = ex - dir * (node.r + 3.0);
            let _ = writeln!(
                out,
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-focal-stroke)\" stroke-width=\"1.8\" stroke-dasharray=\"5 3\" marker-end=\"url(#{root_id}-evolve)\"/>",
                fmt_num(sx),
                fmt_num(node.cy),
                fmt_num(gx),
                fmt_num(node.cy),
            );
            let _ = writeln!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"var(--sc-paper)\" fill-opacity=\"0.85\" stroke=\"var(--sc-tone-focal-stroke)\" stroke-width=\"1.6\" stroke-dasharray=\"3 2\"/>",
                fmt_num(ex),
                fmt_num(node.cy),
                fmt_num(node.r),
            );
        }
    }

    // Nodes (anchors at top, components with optional inertia bar) + placed labels
    for node in &layout.nodes {
        let pal = if node.raw.anchor {
            tone_palette(EditorialTone::Link)
        } else if node.raw.inertia {
            tone_palette(EditorialTone::Warn)
        } else {
            phase_palette(node.stage.phase_color())
        };
        let _ = writeln!(out, "<g class=\"node\" data-id=\"{}\">", esc_xml(&node.raw.id));
        if let (Some((lx1, ly1)), Some((lx2, ly2))) = (node.leader_start, node.leader_end) {
            let _ = writeln!(
                out,
                "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"2.5 2.5\" opacity=\"0.7\"/>",
                fmt_num(lx1),
                fmt_num(ly1),
                fmt_num(lx2),
                fmt_num(ly2),
                pal.stroke,
            );
        }
        if node.raw.anchor {
            let r = node.r;
            let _ = writeln!(
                out,
                "  <polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.8\"/>",
                fmt_num(node.cx),
                fmt_num(node.cy - r),
                fmt_num(node.cx + r),
                fmt_num(node.cy),
                fmt_num(node.cx),
                fmt_num(node.cy + r),
                fmt_num(node.cx - r),
                fmt_num(node.cy),
                pal.fill,
                pal.stroke,
            );
        } else {
            let _ = writeln!(
                out,
                "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"/>",
                fmt_num(node.cx),
                fmt_num(node.cy),
                fmt_num(node.r),
                pal.fill,
                pal.stroke,
            );
            let _ = writeln!(
                out,
                "  <circle cx=\"{}\" cy=\"{}\" r=\"2.4\" fill=\"{}\"/>",
                fmt_num(node.cx),
                fmt_num(node.cy),
                pal.stroke,
            );
            if node.raw.inertia {
                let _ = writeln!(
                    out,
                    "  <rect x=\"{}\" y=\"{}\" width=\"4\" height=\"22\" rx=\"1.5\" fill=\"var(--sc-tone-focal-stroke)\"/>",
                    fmt_num(node.cx + node.r + 3.0),
                    fmt_num(node.cy - 11.0),
                );
            }
        }
        let lr = node.label_rect;
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"var(--sc-pill-bg)\" fill-opacity=\"0.94\" stroke=\"{}\" stroke-width=\"1\" filter=\"url(#{root_id}-shadow)\"/>",
            fmt_num(lr.x),
            fmt_num(lr.y),
            fmt_num(lr.w),
            fmt_num(lr.h),
            pal.tag_stroke,
        );
        let line_h = 13.5;
        let total_h = (node.label_lines.len() as f64) * line_h;
        let mut ty = lr.y + (lr.h - total_h) * 0.5 + line_h * 0.5;
        for line in &node.label_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(lr.x + lr.w * 0.5),
                fmt_num(ty),
                esc_xml(line),
            );
            ty += line_h;
        }
        out.push_str("</g>\n");
    }

    // Edge label pills
    for pe in &layout.edges {
        if let Some(lr) = pe.label_rect {
            out.push_str("<g class=\"edge-label\">\n");
            let _ = writeln!(
                out,
                "  <rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(lr.x),
                fmt_num(lr.y),
                fmt_num(lr.w),
                fmt_num(lr.h),
            );
            let line_h = 12.5;
            let total_h = (pe.label_lines.len() as f64) * line_h;
            let mut ty = lr.y + (lr.h - total_h) * 0.5 + line_h * 0.5;
            for line in &pe.label_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"9.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(lr.x + lr.w * 0.5),
                    fmt_num(ty),
                    esc_xml(line),
                );
                ty += line_h;
            }
            out.push_str("</g>\n");
        }
    }

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

pub fn render_wardley_svg(
    doc: &WardleyDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_wardley_svg_inner(doc, opts, title)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_wardley_html(
    doc: &WardleyDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    let (built, layout) = render_wardley_svg_inner(doc, opts, title)?;
    let page_title = resolve_title(doc.title.as_deref(), title, "Wardley Map");
    let anchors = doc.nodes.iter().filter(|n| n.anchor).count();
    let inertia_cnt = doc.nodes.iter().filter(|n| n.inertia).count();
    let evolving_cnt = doc.nodes.iter().filter(|n| n.evolved_to.is_some()).count();
    let subtitle = doc
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} components · {} anchors · {} dependencies",
                doc.nodes.len() - anchors,
                anchors,
                doc.edges.len()
            )
        });

    let metrics = vec![
        html_metric("Nodes", doc.nodes.len(), Some(format!("{anchors} anchors")), true),
        html_metric("Dependencies", doc.edges.len(), Some("Value chain links".to_string()), false),
        html_metric("Evolving", evolving_cnt, Some(format!("{inertia_cnt} with inertia")), false),
    ];

    let rows = layout
        .nodes
        .iter()
        .map(|n| {
            let flags = match (n.raw.anchor, n.raw.inertia, n.raw.evolved_to) {
                (true, _, _) => "Anchor".to_string(),
                (false, true, Some(et)) => format!("Inertia → {:.2}", et),
                (false, true, None) => "Inertia".to_string(),
                (false, false, Some(et)) => format!("Evolves → {:.2}", et),
                _ => "Component".to_string(),
            };
            vec![
                n.raw.label.clone(),
                n.stage.label().to_string(),
                format!("vis {:.2} · evo {:.2}", n.raw.visibility, n.evo_val),
                flags,
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title: page_title,
            eyebrow: "ELEGANCHART · WARDLEY MAP",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} nodes · {}×{}",
                doc.nodes.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Value chain & evolution inventory",
            table_headers: &["Component", "Evolution Stage", "Coordinates", "Flags"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        opts,
    )
}

pub fn build_wardley_excalidraw_doc(
    doc: &WardleyDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(opts)?;
    let layout = layout_wardley(doc, &resolved, title)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut ex = ExcalidrawDoc::new(0x5741_5244_4c45_5931, pal.paper.clone());

    ex.rect("wardley-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);

    if let Some(ref t) = layout.title {
        ex.text("wardley-title", 24.0, 16.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    let pr = layout.plot_rect;
    for (si, (stage, x0, x1)) in [
        (WardleyStage::Genesis, 0.0_f64, 0.25_f64),
        (WardleyStage::CustomBuilt, 0.25_f64, 0.50_f64),
        (WardleyStage::Product, 0.50_f64, 0.75_f64),
        (WardleyStage::Commodity, 0.75_f64, 1.00_f64),
    ]
    .into_iter()
    .enumerate()
    {
        let px0 = if x0 == 0.0 { pr.x } else { layout.map_x(x0) };
        let px1 = if (x1 - 1.0).abs() < 1e-6 { pr.x + pr.w } else { layout.map_x(x1) };
        let ht = pal.phase(stage.phase_color());
        ex.rect(format!("wardley-col-{si}"), px0, pr.y, px1 - px0, pr.h, &pal.grid, &ht.fill)
            .stroke_width(0.8)
            .opacity(45)
            .roundness(None);
        ex.text(
            format!("wardley-col-lbl-{si}"),
            px0,
            pr.y + pr.h + 8.0,
            px1 - px0,
            18.0,
            stage.label().to_string(),
            10.5,
            2,
            "center",
            "top",
            &pal.ink,
            None,
        );
    }

    ex.arrow(
        "wardley-y-axis",
        pr.x,
        pr.y + pr.h + 4.0,
        vec![[0.0, 0.0], [0.0, round4(-(pr.h + 10.0))]],
        &pal.ink,
        1.5,
        "solid",
    )
    .elbowed(false);
    ex.arrow(
        "wardley-x-axis",
        pr.x - 4.0,
        pr.y + pr.h,
        vec![[0.0, 0.0], [round4(pr.w + 12.0), 0.0]],
        &pal.ink,
        1.5,
        "solid",
    )
    .elbowed(false);

    for (ei, pe) in layout.edges.iter().enumerate() {
        ex.arrow(
            format!("wardley-edge-{ei}"),
            pe.x1,
            pe.y1,
            vec![[0.0, 0.0], [round4(pe.x2 - pe.x1), round4(pe.y2 - pe.y1)]],
            &pal.edge,
            1.5,
            if pe.raw.dashed { "dashed" } else { "solid" },
        )
        .elbowed(false);
    }

    for (ni, node) in layout.nodes.iter().enumerate() {
        let ht = if node.raw.anchor {
            pal.tone(EditorialTone::Link)
        } else if node.raw.inertia {
            pal.tone(EditorialTone::Warn)
        } else {
            pal.phase(node.stage.phase_color())
        };
        if let Some(ex_x) = node.evolved_x {
            ex.arrow(
                format!("wardley-evolve-{ni}"),
                node.cx,
                node.cy,
                vec![[0.0, 0.0], [round4(ex_x - node.cx), 0.0]],
                &pal.tone_focal.stroke,
                1.8,
                "dashed",
            )
            .elbowed(false);
            ex.ellipse(
                format!("wardley-ghost-{ni}"),
                ex_x - node.r,
                node.cy - node.r,
                node.r * 2.0,
                node.r * 2.0,
                &pal.tone_focal.stroke,
                &pal.paper,
            )
            .stroke_style("dashed")
            .stroke_width(1.5);
        }
        if node.raw.anchor {
            ex.diamond(
                format!("wardley-node-{ni}"),
                node.cx - node.r,
                node.cy - node.r,
                node.r * 2.0,
                node.r * 2.0,
                &ht.stroke,
                &ht.fill,
            )
            .stroke_width(1.8);
        } else {
            ex.ellipse(
                format!("wardley-node-{ni}"),
                node.cx - node.r,
                node.cy - node.r,
                node.r * 2.0,
                node.r * 2.0,
                &ht.stroke,
                &ht.fill,
            )
            .stroke_width(2.0);
            if node.raw.inertia {
                ex.rect(
                    format!("wardley-inertia-{ni}"),
                    node.cx + node.r + 3.0,
                    node.cy - 11.0,
                    4.0,
                    22.0,
                    &pal.tone_focal.stroke,
                    &pal.tone_focal.stroke,
                )
                .stroke_width(1.0);
            }
        }
        let lr = node.label_rect;
        let lid = format!("wardley-lbl-{ni}");
        let tid = format!("wardley-lbl-txt-{ni}");
        ex.rect(lid.clone(), lr.x, lr.y, lr.w, lr.h, &pal.pill_border, &pal.pill_bg)
            .stroke_width(1.0)
            .bind_text(tid.clone());
        ex.text(
            tid,
            lr.x + 4.0,
            lr.y + 3.0,
            (lr.w - 8.0).max(16.0),
            (lr.h - 6.0).max(12.0),
            node.label_lines.join("\n"),
            10.5,
            2,
            "center",
            "middle",
            &pal.ink,
            Some(&lid),
        );
    }

    Ok(ex)
}

pub fn render_wardley_excalidraw(
    doc: &WardleyDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    build_wardley_excalidraw_doc(doc, opts, title)?.to_json()
}

// ============================================================================
// 2. Event Modeling Diagram
// ============================================================================

fn default_event_model_kind() -> String {
    "eventmodel".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EventModelLaneKind {
    Ui,
    Commands,
    Events,
    ReadModels,
    Automations,
}

impl EventModelLaneKind {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ui" | "screen" | "screens" | "wireframe" | "wireframes" => Some(Self::Ui),
            "cmd" | "cmds" | "command" | "commands" => Some(Self::Commands),
            "event" | "events" | "domain_event" | "domain_events" => Some(Self::Events),
            "view" | "views" | "readmodel" | "readmodels" | "read_model" | "read_models" => {
                Some(Self::ReadModels)
            }
            "auto" | "automation" | "automations" | "processor" | "policy" => {
                Some(Self::Automations)
            }
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ui => "UI / Screen",
            Self::Commands => "Commands",
            Self::Events => "Domain Events",
            Self::ReadModels => "Read Models",
            Self::Automations => "Automation",
        }
    }

    pub fn phase_color(self) -> EditorialPhaseColor {
        match self {
            Self::Ui => EditorialPhaseColor::Tan,
            Self::Commands => EditorialPhaseColor::Blue,
            Self::Events => EditorialPhaseColor::Orange,
            Self::ReadModels => EditorialPhaseColor::Teal,
            Self::Automations => EditorialPhaseColor::Purple,
        }
    }

    pub fn all() -> [Self; 5] {
        [
            Self::Ui,
            Self::Commands,
            Self::Events,
            Self::ReadModels,
            Self::Automations,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventModelNode {
    pub id: String,
    pub label: String,
    pub lane: EventModelLaneKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slice: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slice_idx: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sublabel: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventModelEdge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub dashed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventModelDiagram {
    #[serde(default = "default_event_model_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub nodes: Vec<EventModelNode>,
    pub edges: Vec<EventModelEdge>,
}

fn upsert_em_node(
    nodes: &mut Vec<EventModelNode>,
    idx_map: &mut BTreeMap<String, usize>,
    lane: EventModelLaneKind,
    id: String,
    label: String,
    slice: Option<String>,
    slice_idx: Option<usize>,
    explicit: bool,
) {
    if let Some(&idx) = idx_map.get(&id) {
        if explicit && !label.is_empty() {
            nodes[idx].label = label;
            nodes[idx].lane = lane;
        }
        if slice.is_some() && nodes[idx].slice.is_none() {
            nodes[idx].slice = slice;
            nodes[idx].slice_idx = slice_idx;
        }
    } else {
        let idx = nodes.len();
        idx_map.insert(id.clone(), idx);
        nodes.push(EventModelNode {
            id,
            label,
            lane,
            slice,
            slice_idx,
            sublabel: None,
        });
    }
}

pub fn parse_mermaid_event_model(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<EventModelDiagram, String> {
    let parsed = parse_dsl_header(input, "Event Model")?;
    let mut title = parsed.title;
    let mut subtitle = parsed.subtitle;

    let h_lower = parsed.header_line.to_ascii_lowercase();
    let header_ok = h_lower == "eventmodel"
        || h_lower == "eventmodeling"
        || h_lower.starts_with("eventmodel ")
        || h_lower.starts_with("eventmodeling ");
    if !header_ok {
        return Err(format!(
            "Line {}: expected `eventModel` or `eventModeling` header, got \"{}\".",
            parsed.header_idx + 1,
            parsed.header_line
        ));
    }

    enum BlockMode {
        Lane(EventModelLaneKind),
        Slice(String, usize),
    }

    let mut nodes: Vec<EventModelNode> = Vec::new();
    let mut idx_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut edges: Vec<EventModelEdge> = Vec::new();
    let mut mode: Option<BlockMode> = None;
    let mut slice_counter = 0usize;
    let mut seq = 0usize;

    for (off, raw_line) in parsed.lines[parsed.header_idx + 1..].iter().enumerate() {
        let line_no = parsed.header_idx + 2 + off;
        let (code, comment) = strip_inline_comment(raw_line);
        if let Some(c) = comment {
            if let Some(t) = c.strip_prefix("title:") {
                title = Some(strip_quotes(t));
            } else if let Some(s) = c.strip_prefix("subtitle:") {
                subtitle = Some(strip_quotes(s));
            }
        }
        let trimmed = code.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();

        if mode.is_none() && try_parse_title_or_subtitle(trimmed, &mut title, &mut subtitle) {
            continue;
        }

        if trimmed == "}" || lower == "end" {
            if mode.is_none() {
                return Err(format!("Line {line_no}: unexpected `{trimmed}` outside block."));
            }
            mode = None;
            continue;
        }

        if lower.starts_with("lane ") {
            if mode.is_some() {
                return Err(format!("Line {line_no}: nested lane blocks are not supported."));
            }
            let after = trimmed[5..].trim();
            if !after.ends_with('{') {
                return Err(format!("Line {line_no}: `lane` block must end with `{{`."));
            }
            let lane_tok = after.trim_end_matches('{').trim();
            let first_word = lane_tok.split_whitespace().next().unwrap_or(lane_tok);
            let lane = EventModelLaneKind::parse(first_word).ok_or_else(|| {
                format!("Line {line_no}: unknown Event Model lane \"{first_word}\".")
            })?;
            mode = Some(BlockMode::Lane(lane));
            continue;
        }

        if lower.starts_with("slice ") {
            if mode.is_some() {
                return Err(format!("Line {line_no}: nested slice blocks are not supported."));
            }
            let after = trimmed[6..].trim();
            if !after.ends_with('{') {
                return Err(format!("Line {line_no}: `slice` block must end with `{{`."));
            }
            let slice_name = strip_quotes(after.trim_end_matches('{').trim());
            let sname = if slice_name.is_empty() {
                format!("Slice {}", slice_counter + 1)
            } else {
                slice_name
            };
            mode = Some(BlockMode::Slice(sname, slice_counter));
            slice_counter += 1;
            continue;
        }

        // Check prefixed node syntax: `ui ...`, `cmd ...`, `event ...`, `view ...`, `auto ...`
        if let Some((kw, rest)) = trimmed.split_once(char::is_whitespace) {
            if let Some(pref_lane) = EventModelLaneKind::parse(kw) {
                seq += 1;
                let (id, label, _) = parse_id_and_label(rest, "em", seq);
                let (slice, sidx) = match &mode {
                    Some(BlockMode::Slice(s, si)) => (Some(s.clone()), Some(*si)),
                    _ => (None, None),
                };
                upsert_em_node(&mut nodes, &mut idx_map, pref_lane, id, label, slice, sidx, true);
                continue;
            }
        }

        if let Some((chain, label, dashed, _)) = split_edge_chain(trimmed) {
            let fallback_lane = match &mode {
                Some(BlockMode::Lane(l)) => *l,
                _ => EventModelLaneKind::Commands,
            };
            let (slice, sidx) = match &mode {
                Some(BlockMode::Slice(s, si)) => (Some(s.clone()), Some(*si)),
                _ => (None, None),
            };
            let mut prev_id: Option<String> = None;
            for (ci, tok) in chain.iter().enumerate() {
                seq += 1;
                let (id, lbl, exp) = parse_id_and_label(tok, "em", seq);
                if !idx_map.contains_key(&id) || exp {
                    let target_lane = idx_map
                        .get(&id)
                        .map(|&i| nodes[i].lane)
                        .unwrap_or(fallback_lane);
                    upsert_em_node(
                        &mut nodes,
                        &mut idx_map,
                        target_lane,
                        id.clone(),
                        lbl,
                        slice.clone(),
                        sidx,
                        exp,
                    );
                }
                if let Some(ref pid) = prev_id {
                    edges.push(EventModelEdge {
                        from: pid.clone(),
                        to: id.clone(),
                        label: if ci + 1 == chain.len() {
                            label.clone()
                        } else {
                            None
                        },
                        dashed,
                    });
                }
                prev_id = Some(id);
            }
            continue;
        }

        if let Some(BlockMode::Lane(lane)) = &mode {
            seq += 1;
            let (id, label, _) = parse_id_and_label(trimmed, "em", seq);
            upsert_em_node(&mut nodes, &mut idx_map, *lane, id, label, None, None, true);
            continue;
        }

        return Err(format!(
            "Line {line_no}: unrecognized Event Model statement \"{trimmed}\"."
        ));
    }

    if mode.is_some() {
        return Err("Unclosed `{ ... }` block in Event Model.".to_string());
    }
    if nodes.is_empty() {
        return Err("Event Model must declare at least one node.".to_string());
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            if !t.trim().is_empty() {
                title = Some(t.clone());
            }
        }
    }

    let id = slugify(title.as_deref().unwrap_or("eventmodel"), "eventmodel");
    Ok(EventModelDiagram {
        kind: default_event_model_kind(),
        id,
        title,
        subtitle,
        nodes,
        edges,
    })
}

pub fn parse_json_event_model(v: &Value) -> Result<EventModelDiagram, String> {
    let obj = v
        .as_object()
        .ok_or_else(|| "Event Model JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        let kl = kind.trim().to_ascii_lowercase();
        if !matches!(
            kl.as_str(),
            "eventmodel" | "event-model" | "event_model" | "eventmodeling"
        ) {
            return Err(format!("Expected kind=\"eventmodel\", got \"{kind}\"."));
        }
    }
    let mut diag: EventModelDiagram =
        EventModelDiagram::deserialize(v).map_err(|e| format!("Invalid Event Model JSON: {e}"))?;
    if diag.nodes.is_empty() {
        return Err("Event Model JSON must contain at least one node.".to_string());
    }
    let mut ids = BTreeSet::new();
    for (ni, n) in diag.nodes.iter_mut().enumerate() {
        if n.id.trim().is_empty() {
            return Err(format!("Event Model node[{ni}] has empty id."));
        }
        if !ids.insert(n.id.clone()) {
            return Err(format!("Duplicate Event Model node id \"{}\".", n.id));
        }
        if n.label.trim().is_empty() {
            n.label = n.id.clone();
        }
    }
    for (ei, e) in diag.edges.iter().enumerate() {
        if !ids.contains(&e.from) || !ids.contains(&e.to) {
            return Err(format!(
                "Event Model edge[{ei}] ({} -> {}) references an unknown node.",
                e.from, e.to
            ));
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("eventmodel"), "eventmodel");
    }
    diag.kind = default_event_model_kind();
    Ok(diag)
}

struct EmPlacedLane {
    kind: EventModelLaneKind,
    idx: usize,
    band_rect: Rect,
    header_rect: Rect,
    label_lines: Vec<String>,
}

struct EmPlacedNode {
    raw: EventModelNode,
    col: usize,
    lane_row: usize,
    rect: Rect,
    title_lines: Vec<String>,
    sub_lines: Vec<String>,
}

struct EmRoutedEdge {
    raw: EventModelEdge,
    pts: Vec<Point>,
    is_back: bool,
    label_rect: Option<Rect>,
    label_lines: Vec<String>,
}

struct EventModelLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    lanes: Vec<EmPlacedLane>,
    nodes: Vec<EmPlacedNode>,
    edges: Vec<EmRoutedEdge>,
    slice_headers: Vec<(String, Rect)>,
}

fn layout_event_model(
    doc: &EventModelDiagram,
    resolved: &ResolvedRenderOptions,
    title_override: Option<&str>,
) -> EventModelLayout {
    let title = resolve_opt_title(doc.title.as_deref(), title_override);
    let subtitle = doc.subtitle.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);

    let (outer_pad, col_gap, node_gap, band_pad) = match resolved.density {
        LayoutDensity::Compact => (18.0, 42.0, 12.0, 14.0),
        LayoutDensity::Balanced => (24.0, 56.0, 16.0, 18.0),
        LayoutDensity::Spacious => (32.0, 72.0, 20.0, 24.0),
    };

    let active_lanes: Vec<EventModelLaneKind> = EventModelLaneKind::all()
        .into_iter()
        .filter(|l| doc.nodes.iter().any(|n| n.lane == *l))
        .collect();
    let lane_to_row: BTreeMap<EventModelLaneKind, usize> = active_lanes
        .iter()
        .enumerate()
        .map(|(i, &l)| (l, i))
        .collect();

    let node_ids: Vec<String> = doc.nodes.iter().map(|n| n.id.clone()).collect();
    let edge_pairs: Vec<(String, String)> = doc
        .edges
        .iter()
        .map(|e| (e.from.clone(), e.to.clone()))
        .collect();
    let (dag_ranks, is_back) = compute_dag_ranks(&node_ids, &edge_pairs);

    // Combine slice ordering with topological ranks so slices stay grouped left-to-right
    let has_slices = doc.nodes.iter().any(|n| n.slice_idx.is_some());
    let mut node_col: Vec<usize> = vec![0; doc.nodes.len()];
    if has_slices {
        let max_slice = doc.nodes.iter().filter_map(|n| n.slice_idx).max().unwrap_or(0);
        let mut cursor = 0usize;
        for si in 0..=max_slice {
            let slice_nodes: Vec<usize> = doc
                .nodes
                .iter()
                .enumerate()
                .filter(|(_, n)| n.slice_idx == Some(si))
                .map(|(i, _)| i)
                .collect();
            if slice_nodes.is_empty() {
                continue;
            }
            let min_r = slice_nodes
                .iter()
                .map(|&i| dag_ranks.get(&doc.nodes[i].id).copied().unwrap_or(0))
                .min()
                .unwrap_or(0);
            let mut max_local = 0usize;
            for &i in &slice_nodes {
                let local = dag_ranks.get(&doc.nodes[i].id).copied().unwrap_or(0) - min_r;
                node_col[i] = cursor + local;
                max_local = max_local.max(local);
            }
            cursor += max_local + 1;
        }
        for (i, n) in doc.nodes.iter().enumerate() {
            if n.slice_idx.is_none() {
                node_col[i] = dag_ranks.get(&n.id).copied().unwrap_or(0);
            }
        }
    } else {
        for (i, n) in doc.nodes.iter().enumerate() {
            node_col[i] = dag_ranks.get(&n.id).copied().unwrap_or(0);
        }
    }

    let max_col = node_col.iter().copied().max().unwrap_or(0);

    // Measure nodes
    struct Measured {
        title_lines: Vec<String>,
        sub_lines: Vec<String>,
        w: f64,
        h: f64,
    }
    let mut measured = Vec::with_capacity(doc.nodes.len());
    for n in &doc.nodes {
        let t_lines = wrap_text(&n.label, 18, 3);
        let s_lines = n
            .sublabel
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| wrap_text(s, 22, 2))
            .unwrap_or_default();
        let tw = t_lines
            .iter()
            .map(|l| text_width(l, 11.5, false, 0.0))
            .fold(0.0_f64, f64::max);
        let sw = s_lines
            .iter()
            .map(|l| text_width(l, 9.5, true, 0.0))
            .fold(0.0_f64, f64::max);
        let w = ceil4(tw.max(sw) + 28.0).clamp(112.0, 210.0);
        let h = ceil4(
            20.0 + (t_lines.len() as f64) * 15.0
                + if s_lines.is_empty() {
                    0.0
                } else {
                    4.0 + (s_lines.len() as f64) * 12.0
                },
        )
        .max(52.0);
        measured.push(Measured {
            title_lines: t_lines,
            sub_lines: s_lines,
            w,
            h,
        });
    }

    let mut cell_items: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    let mut col_widths = vec![116.0_f64; max_col + 1];
    for (ni, n) in doc.nodes.iter().enumerate() {
        let row = lane_to_row[&n.lane];
        let col = node_col[ni];
        col_widths[col] = col_widths[col].max(measured[ni].w);
        cell_items.entry((row, col)).or_default().push(ni);
    }

    let slice_band_h = if has_slices { 28.0 } else { 0.0 };
    let top_offset = header_height(title.as_deref(), subtitle.as_deref()) + slice_band_h;
    let lane_header_w = 136.0_f64;
    let content_x = outer_pad + lane_header_w + band_pad;
    let mut col_x = vec![0.0_f64; max_col + 1];
    let mut cx = content_x;
    for c in 0..=max_col {
        col_x[c] = cx;
        cx += col_widths[c] + col_gap;
    }
    let total_band_w = (cx - col_gap + band_pad) - outer_pad;

    let mut placed_lanes = Vec::with_capacity(active_lanes.len());
    let mut placed_nodes: Vec<Option<EmPlacedNode>> = (0..doc.nodes.len()).map(|_| None).collect();
    let mut cur_y = top_offset;

    for (row, &lane_kind) in active_lanes.iter().enumerate() {
        let mut max_stack_h = 68.0_f64;
        for c in 0..=max_col {
            if let Some(idxs) = cell_items.get(&(row, c)) {
                let sh: f64 = idxs.iter().map(|&i| measured[i].h).sum();
                let gaps = (idxs.len().saturating_sub(1) as f64) * node_gap;
                max_stack_h = max_stack_h.max(sh + gaps);
            }
        }
        let band_h = ceil4(max_stack_h + band_pad * 2.0);
        placed_lanes.push(EmPlacedLane {
            kind: lane_kind,
            idx: row,
            band_rect: Rect {
                x: outer_pad,
                y: cur_y,
                w: total_band_w,
                h: band_h,
            },
            header_rect: Rect {
                x: outer_pad,
                y: cur_y,
                w: lane_header_w,
                h: band_h,
            },
            label_lines: wrap_text(lane_kind.label(), 14, 2),
        });

        for c in 0..=max_col {
            if let Some(idxs) = cell_items.get(&(row, c)) {
                let stack_h: f64 = idxs.iter().map(|&i| measured[i].h).sum::<f64>()
                    + (idxs.len().saturating_sub(1) as f64) * node_gap;
                let mut ny = round4(cur_y + (band_h - stack_h) * 0.5);
                for &ni in idxs {
                    let m = &measured[ni];
                    let nx = round4(col_x[c] + (col_widths[c] - m.w) * 0.5);
                    placed_nodes[ni] = Some(EmPlacedNode {
                        raw: doc.nodes[ni].clone(),
                        col: c,
                        lane_row: row,
                        rect: Rect {
                            x: nx,
                            y: ny,
                            w: m.w,
                            h: m.h,
                        },
                        title_lines: m.title_lines.clone(),
                        sub_lines: m.sub_lines.clone(),
                    });
                    ny = round4(ny + m.h + node_gap);
                }
            }
        }
        cur_y = round4(cur_y + band_h);
    }

    let placed_nodes: Vec<EmPlacedNode> = placed_nodes.into_iter().map(|n| n.unwrap()).collect();
    let svg_w = ceil4(outer_pad * 2.0 + total_band_w).max(560.0);
    let svg_h = ceil4(cur_y + outer_pad + 12.0);

    // Slice header rects
    let mut slice_headers = Vec::new();
    if has_slices {
        let mut slice_spans: BTreeMap<usize, (String, usize, usize)> = BTreeMap::new();
        for pn in &placed_nodes {
            if let (Some(sname), Some(si)) = (&pn.raw.slice, pn.raw.slice_idx) {
                slice_spans
                    .entry(si)
                    .and_modify(|(_, min_c, max_c)| {
                        *min_c = (*min_c).min(pn.col);
                        *max_c = (*max_c).max(pn.col);
                    })
                    .or_insert_with(|| (sname.clone(), pn.col, pn.col));
            }
        }
        let header_y = top_offset - slice_band_h + 2.0;
        for (_, (name, min_c, max_c)) in slice_spans {
            let x0 = col_x[min_c];
            let x1 = col_x[max_c] + col_widths[max_c];
            slice_headers.push((
                name,
                Rect {
                    x: x0,
                    y: header_y,
                    w: (x1 - x0).max(60.0),
                    h: 22.0,
                },
            ));
        }
    }

    let mut id_to_idx: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, n) in placed_nodes.iter().enumerate() {
        id_to_idx.insert(n.raw.id.as_str(), i);
    }
    let mut obstacles: Vec<Rect> = placed_nodes.iter().map(|n| n.rect).collect();
    obstacles.extend(placed_lanes.iter().map(|l| l.header_rect));

    let mut routed_edges = Vec::with_capacity(doc.edges.len());
    for (ei, e) in doc.edges.iter().enumerate() {
        let (Some(&ui), Some(&vi)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
        else {
            continue;
        };
        let u = &placed_nodes[ui];
        let v = &placed_nodes[vi];
        let back = is_back[ei] || (v.col < u.col);
        let spread = ((ei % 5) as f64 - 2.0) * 7.0;
        let ucx = u.rect.x + u.rect.w * 0.5;
        let ucy = u.rect.y + u.rect.h * 0.5;
        let vcx = v.rect.x + v.rect.w * 0.5;
        let vcy = v.rect.y + v.rect.h * 0.5;

        let pts = if ui == vi {
            let sx = u.rect.x + u.rect.w * 0.7;
            let ex = u.rect.x + u.rect.w * 0.3;
            vec![
                Point { x: sx, y: u.rect.y },
                Point { x: sx, y: u.rect.y - 20.0 },
                Point { x: ex, y: u.rect.y - 20.0 },
                Point { x: ex, y: u.rect.y },
            ]
        } else if back {
            let band = &placed_lanes[u.lane_row].band_rect;
            let corr_y = (u.rect.y + u.rect.h + 14.0 + (ei % 3) as f64 * 8.0)
                .min(band.y + band.h - 6.0);
            vec![
                Point { x: ucx, y: u.rect.y + u.rect.h },
                Point { x: ucx, y: corr_y },
                Point { x: vcx, y: corr_y },
                Point { x: vcx, y: v.rect.y + v.rect.h },
            ]
        } else if u.col == v.col {
            let down = v.lane_row > u.lane_row;
            vec![
                Point {
                    x: ucx,
                    y: if down { u.rect.y + u.rect.h } else { u.rect.y },
                },
                Point {
                    x: vcx,
                    y: if down { v.rect.y } else { v.rect.y + v.rect.h },
                },
            ]
        } else {
            let sx = u.rect.x + u.rect.w;
            let ex = v.rect.x;
            if (ucy - vcy).abs() < 1.0 {
                vec![Point { x: sx, y: ucy }, Point { x: ex, y: vcy }]
            } else {
                let mx = round4(sx + (ex - sx) * 0.48 + spread);
                vec![
                    Point { x: sx, y: ucy },
                    Point { x: mx, y: ucy },
                    Point { x: mx, y: vcy },
                    Point { x: ex, y: vcy },
                ]
            }
        };

        let (label_rect, label_lines) = match e.label.as_deref() {
            Some(lbl) => match place_pill_collision_free(&pts, lbl, &mut obstacles, svg_w, svg_h) {
                Some((r, l)) => (Some(r), l),
                None => (None, Vec::new()),
            },
            None => (None, Vec::new()),
        };

        routed_edges.push(EmRoutedEdge {
            raw: e.clone(),
            pts,
            is_back: back,
            label_rect,
            label_lines,
        });
    }

    EventModelLayout {
        svg_w,
        svg_h,
        title,
        subtitle,
        lanes: placed_lanes,
        nodes: placed_nodes,
        edges: routed_edges,
        slice_headers,
    }
}

fn render_event_model_svg_inner(
    doc: &EventModelDiagram,
    opts: Option<&RenderOptions>,
    title_override: Option<&str>,
) -> Result<(BuiltSvg, EventModelLayout), String> {
    let resolved = resolve_render_options(opts)?;
    let layout = layout_event_model(doc, &resolved, title_override);
    let seq = next_svg_seq();
    let root_id = format!("eventmodel-{}-{seq}", slugify(&doc.id, "eventmodel"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());

    let mut out = String::with_capacity(4096 + (layout.nodes.len() + layout.edges.len() + layout.lanes.len()) * 320);
    write_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: false,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: None,
            title: layout.title.as_deref().unwrap_or("Event Model"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Event Modeling horizontal swimlane timeline."),
            css: &base_css,
        },
    );
    let _ = writeln!(
        out,
        "  <filter id=\"{root_id}-shadow\" x=\"-8%\" y=\"-10%\" width=\"116%\" height=\"124%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2\" flood-color=\"#000000\" flood-opacity=\"0.07\"/></filter>"
    );
    let _ = writeln!(
        out,
        "  <marker id=\"{root_id}-arrow\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-arrow)\"/></marker>"
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');
    write_title_and_subtitle(&mut out, layout.title.as_deref(), layout.subtitle.as_deref());

    // Slice header pills
    for (sname, sr) in &layout.slice_headers {
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"var(--sc-pill-zone-bg)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_num(sr.x),
            fmt_num(sr.y),
            fmt_num(sr.w),
            fmt_num(sr.h),
        );
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(sr.x + sr.w * 0.5),
            fmt_num(sr.y + sr.h * 0.5),
            esc_xml(sname),
        );
    }

    // Horizontal swimlanes
    for lane in &layout.lanes {
        let pal = phase_palette(lane.kind.phase_color());
        let br = lane.band_rect;
        let hr = lane.header_rect;
        let op = if lane.idx % 2 == 0 { "0.52" } else { "0.28" };
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" fill-opacity=\"{op}\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_num(br.x),
            fmt_num(br.y),
            fmt_num(br.w),
            fmt_num(br.h),
            pal.fill,
        );
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" fill-opacity=\"0.94\" stroke=\"{}\" stroke-width=\"1\"/>",
            fmt_num(hr.x),
            fmt_num(hr.y),
            fmt_num(hr.w),
            fmt_num(hr.h),
            pal.pill_fill,
            pal.tag_stroke,
        );
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"4\" height=\"{}\" rx=\"2\" fill=\"{}\"/>",
            fmt_num(hr.x + 2.0),
            fmt_num(hr.y + 6.0),
            fmt_num((hr.h - 12.0).max(8.0)),
            pal.stroke,
        );
        let lh = 15.0;
        let th = (lane.label_lines.len() as f64) * lh;
        let mut ty = hr.y + (hr.h - th) * 0.5 + lh * 0.5;
        for l in &lane.label_lines {
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11.5\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(hr.x + hr.w * 0.5 + 2.0),
                fmt_num(ty),
                esc_xml(l),
            );
            ty += lh;
        }
    }

    // Edges
    let corner_r = match resolved.edge_style {
        EdgeStyle::Sharp => 0.0,
        EdgeStyle::Rounded | EdgeStyle::Curved => 8.0,
    };
    for re in &layout.edges {
        let d = ortho_path(&re.pts, corner_r);
        let dash = if re.raw.dashed || re.is_back {
            " stroke-dasharray=\"5 3\""
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\">",
            esc_xml(&re.raw.from),
            esc_xml(&re.raw.to),
        );
        let _ = writeln!(
            out,
            "  <path class=\"edge-stroke\" d=\"{d}\" fill=\"none\" stroke=\"var(--sc-edge)\" stroke-width=\"1.5\"{dash} marker-end=\"url(#{root_id}-arrow)\"/>"
        );
        out.push_str("</g>\n");
    }

    // Nodes (sticky-note style cards with lane hue, or focal coral on Events in focus mode)
    let is_focus = resolved
        .profile
        .as_ref()
        .is_some_and(|p| p.focus_mode || p.name == "editorial-focus");
    for n in &layout.nodes {
        let pal = if is_focus && n.raw.lane == EventModelLaneKind::Events {
            tone_palette(EditorialTone::Focal)
        } else {
            phase_palette(n.raw.lane.phase_color())
        };
        let r = n.rect;
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let _ = writeln!(
            out,
            "<g class=\"node\" data-id=\"{}\" filter=\"url(#{root_id}-shadow)\">",
            esc_xml(&n.raw.id)
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
            fmt_num(r.x),
            fmt_num(r.y),
            fmt_num(r.w),
            fmt_num(r.h),
            pal.fill,
            pal.stroke,
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"4\" rx=\"2\" fill=\"{}\"/>",
            fmt_num(r.x + 8.0),
            fmt_num(r.y + 3.0),
            fmt_num((r.w - 16.0).max(16.0)),
            pal.stroke,
        );
        let th = (n.title_lines.len() as f64) * 15.0
            + if n.sub_lines.is_empty() {
                0.0
            } else {
                3.0 + (n.sub_lines.len() as f64) * 12.0
            };
        let mut ty = cy - th * 0.5 + 8.5;
        for line in &n.title_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"11.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(cx),
                fmt_num(ty),
                pal.text,
                esc_xml(line),
            );
            ty += 15.0;
        }
        if !n.sub_lines.is_empty() {
            ty += 2.0;
            for line in &n.sub_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(cx),
                    fmt_num(ty),
                    pal.sub_text,
                    esc_xml(line),
                );
                ty += 12.0;
            }
        }
        out.push_str("</g>\n");
    }

    // Edge label pills
    for re in &layout.edges {
        if let Some(lr) = re.label_rect {
            out.push_str("<g class=\"edge-label\">\n");
            let _ = writeln!(
                out,
                "  <rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(lr.x),
                fmt_num(lr.y),
                fmt_num(lr.w),
                fmt_num(lr.h),
            );
            let lh = 12.5;
            let th = (re.label_lines.len() as f64) * lh;
            let mut ty = lr.y + (lr.h - th) * 0.5 + lh * 0.5;
            for line in &re.label_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"9.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(lr.x + lr.w * 0.5),
                    fmt_num(ty),
                    esc_xml(line),
                );
                ty += lh;
            }
            out.push_str("</g>\n");
        }
    }

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

pub fn render_event_model_svg(
    doc: &EventModelDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_event_model_svg_inner(doc, opts, title)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_event_model_html(
    doc: &EventModelDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    let (built, layout) = render_event_model_svg_inner(doc, opts, title)?;
    let page_title = resolve_title(doc.title.as_deref(), title, "Event Model");
    let event_cnt = doc.nodes.iter().filter(|n| n.lane == EventModelLaneKind::Events).count();
    let cmd_cnt = doc.nodes.iter().filter(|n| n.lane == EventModelLaneKind::Commands).count();
    let view_cnt = doc.nodes.iter().filter(|n| n.lane == EventModelLaneKind::ReadModels).count();
    let subtitle = doc
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} lanes · {} sticky notes · {} flows",
                layout.lanes.len(),
                doc.nodes.len(),
                doc.edges.len()
            )
        });
    let metrics = vec![
        html_metric("Commands", cmd_cnt, Some("Intent triggers".to_string()), false),
        html_metric("Domain Events", event_cnt, Some("State facts".to_string()), true),
        html_metric("Read Models", view_cnt, Some(format!("{} flows", doc.edges.len())), false),
    ];
    let rows = doc
        .nodes
        .iter()
        .map(|n| {
            vec![
                n.label.clone(),
                n.lane.label().to_string(),
                n.slice.clone().unwrap_or_else(|| "—".to_string()),
                n.sublabel.clone().unwrap_or_else(|| n.id.clone()),
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title: page_title,
            eyebrow: "ELEGANCHART · EVENT MODELING",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} nodes · {} edges · {}×{}",
                doc.nodes.len(),
                doc.edges.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Event model elements",
            table_headers: &["Element", "Lane", "Slice", "ID / Notes"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        opts,
    )
}

pub fn build_event_model_excalidraw_doc(
    doc: &EventModelDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(opts)?;
    let layout = layout_event_model(doc, &resolved, title);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut ex = ExcalidrawDoc::new(0x4556_454e_544d_4f44, pal.paper.clone());

    ex.rect("em-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);
    if let Some(ref t) = layout.title {
        ex.text("em-title", 24.0, 16.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    for lane in &layout.lanes {
        let ht = pal.phase(lane.kind.phase_color());
        let br = lane.band_rect;
        let hr = lane.header_rect;
        ex.rect(format!("em-band-{}", lane.idx), br.x, br.y, br.w, br.h, &pal.zone_stroke, &ht.fill)
            .stroke_width(1.0)
            .opacity(if lane.idx % 2 == 0 { 65 } else { 40 });
        let hid = format!("em-hdr-{}", lane.idx);
        let htid = format!("em-hdr-txt-{}", lane.idx);
        ex.rect(hid.clone(), hr.x, hr.y, hr.w, hr.h, &ht.stroke, &ht.pill_fill)
            .stroke_width(1.2)
            .bind_text(htid.clone());
        ex.text(
            htid,
            hr.x + 6.0,
            hr.y + 6.0,
            (hr.w - 12.0).max(20.0),
            (hr.h - 12.0).max(16.0),
            lane.label_lines.join("\n"),
            11.5,
            2,
            "center",
            "middle",
            &pal.ink,
            Some(&hid),
        );
    }

    for (ni, n) in layout.nodes.iter().enumerate() {
        let ht = pal.phase(n.raw.lane.phase_color());
        let r = n.rect;
        let sid = format!("em-node-{ni}");
        let tid = format!("em-node-txt-{ni}");
        let txt = if n.sub_lines.is_empty() {
            n.title_lines.join("\n")
        } else {
            format!("{}\n{}", n.title_lines.join("\n"), n.sub_lines.join("\n"))
        };
        ex.rect(sid.clone(), r.x, r.y, r.w, r.h, &ht.stroke, &ht.fill)
            .stroke_width(1.5)
            .bind_text(tid.clone());
        ex.text(
            tid,
            r.x + 6.0,
            r.y + 4.0,
            (r.w - 12.0).max(20.0),
            (r.h - 8.0).max(16.0),
            txt,
            11.5,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&sid),
        );
    }

    for (ei, re) in layout.edges.iter().enumerate() {
        if re.pts.len() < 2 {
            continue;
        }
        let p0 = re.pts[0];
        let rel: Vec<[f64; 2]> = re
            .pts
            .iter()
            .map(|p| [round4(p.x - p0.x), round4(p.y - p0.y)])
            .collect();
        ex.arrow(
            format!("em-edge-{ei}"),
            p0.x,
            p0.y,
            rel,
            &pal.edge,
            1.5,
            if re.raw.dashed || re.is_back { "dashed" } else { "solid" },
        )
        .elbowed(true);
        if let Some(lr) = re.label_rect {
            let pid = format!("em-pill-{ei}");
            let ptid = format!("em-pill-txt-{ei}");
            ex.rect(pid.clone(), lr.x, lr.y, lr.w, lr.h, &pal.pill_border, &pal.pill_bg)
                .stroke_width(1.0)
                .bind_text(ptid.clone());
            ex.text(
                ptid,
                lr.x + 4.0,
                lr.y + 2.0,
                (lr.w - 8.0).max(16.0),
                (lr.h - 4.0).max(12.0),
                re.label_lines.join("\n"),
                9.5,
                2,
                "center",
                "middle",
                &pal.pill_text,
                Some(&pid),
            );
        }
    }

    Ok(ex)
}

pub fn render_event_model_excalidraw(
    doc: &EventModelDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    build_event_model_excalidraw_doc(doc, opts, title)?.to_json()
}

// ============================================================================
// 3. Deployment Diagram (via EditorialSection)
// ============================================================================

fn default_deployment_kind() -> String {
    "deployment".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentNode {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replicas: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shape: Option<EditorialNodeShape>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentEdge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub dashed: bool,
    #[serde(default)]
    pub bidirectional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentDiagram {
    #[serde(default = "default_deployment_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub direction: Direction,
    pub nodes: Vec<DeploymentNode>,
    pub edges: Vec<DeploymentEdge>,
}

impl DeploymentDiagram {
    pub fn to_section(&self) -> EditorialSection {
        let phase_cycle = [
            EditorialPhaseColor::Blue,
            EditorialPhaseColor::Teal,
            EditorialPhaseColor::Purple,
            EditorialPhaseColor::Tan,
            EditorialPhaseColor::Orange,
        ];
        let mut zone_phases: BTreeMap<String, EditorialPhaseColor> = BTreeMap::new();
        let mut next_phase = 0usize;

        let nodes = self
            .nodes
            .iter()
            .map(|n| {
                let top_zone = n
                    .zone
                    .as_deref()
                    .and_then(|z| z.split(" / ").next())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let inferred_phase = if !top_zone.is_empty() {
                    let pc = *zone_phases.entry(top_zone).or_insert_with(|| {
                        let c = phase_cycle[next_phase % phase_cycle.len()];
                        next_phase += 1;
                        c
                    });
                    Some(pc)
                } else {
                    None
                };

                let tag = n.replicas.map(|r| format!("x{r}"));
                let badges = n
                    .port
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|p| vec![format!(":{}", p.trim_start_matches(':'))]);

                EditorialNode {
                    id: n.id.clone(),
                    label: n.label.clone(),
                    sublabel: n.detail.clone(),
                    tag,
                    badges,
                    shape: Some(n.shape.unwrap_or(EditorialNodeShape::Box)),
                    tone: n.tone,
                    phase_color: n.phase_color.or(inferred_phase),
                    zone: n.zone.clone(),
                    ..Default::default()
                }
            })
            .collect();

        let edges = self
            .edges
            .iter()
            .map(|e| EditorialEdge {
                from: e.from.clone(),
                to: e.to.clone(),
                label: e.label.clone(),
                dashed: e.dashed.then_some(true),
                bidirectional: e.bidirectional.then_some(true),
                ..Default::default()
            })
            .collect();

        EditorialSection {
            id: self.id.clone(),
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            direction: self.direction,
            diagram_kind: None,
            nodes,
            edges,
            legend: Vec::new(),
        }
    }

    fn to_section_with_title(&self, title_override: Option<&str>) -> EditorialSection {
        let mut sec = self.to_section();
        if let Some(t) = title_override.map(str::trim).filter(|s| !s.is_empty()) {
            sec.title = Some(t.to_string());
        }
        sec
    }
}

fn parse_deployment_shape(s: &str) -> Option<EditorialNodeShape> {
    match s.trim().to_ascii_lowercase().as_str() {
        "box" | "service" | "container" | "pod" => Some(EditorialNodeShape::Box),
        "db" | "database" | "storage" | "postgres" | "redis" => Some(EditorialNodeShape::Database),
        "queue" | "topic" | "broker" | "kafka" | "sqs" => Some(EditorialNodeShape::Queue),
        "external" | "cdn" | "client" | "browser" => Some(EditorialNodeShape::External),
        "diamond" | "lb" | "router" => Some(EditorialNodeShape::Diamond),
        "hexagon" | "gateway" | "ingress" => Some(EditorialNodeShape::Hexagon),
        "circle" => Some(EditorialNodeShape::Circle),
        "person" | "user" => Some(EditorialNodeShape::Person),
        _ => None,
    }
}

fn extract_shorthand_tags(inner: &str) -> (String, Option<u32>, Option<String>) {
    let mut replicas: Option<u32> = None;
    let mut port: Option<String> = None;
    let mut kept: Vec<String> = Vec::new();
    for tok in inner.split_whitespace() {
        let tl = tok.to_ascii_lowercase();
        if (tl.starts_with('x') || tok.starts_with('×')) && tok.len() > 1 {
            let num_str = tok.trim_start_matches(['x', 'X', '×']);
            if let Ok(r) = num_str.parse::<u32>() {
                replicas = Some(r);
                continue;
            }
        }
        if let Some(p) = tok.strip_prefix(':') {
            if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit() || c == '-') {
                port = Some(p.to_string());
                continue;
            }
        }
        kept.push(tok.to_string());
    }
    let clean = kept.join(" ");
    (clean, replicas, port)
}

fn parse_deployment_shorthand(raw: &str) -> (DeploymentNode, bool) {
    let t = raw.trim();
    let specs: &[(&str, &str, EditorialNodeShape)] = &[
        ("[(", ")]", EditorialNodeShape::Database),
        ("([", "])", EditorialNodeShape::Queue),
        ("((", "))", EditorialNodeShape::Circle),
        ("{{", "}}", EditorialNodeShape::Hexagon),
        ("[", "]", EditorialNodeShape::Box),
        ("(", ")", EditorialNodeShape::Box),
        ("{", "}", EditorialNodeShape::Diamond),
    ];
    for &(open, close, shape) in specs {
        if let Some(oi) = t.find(open) {
            let id = t[..oi].trim();
            let rest = &t[oi + open.len()..];
            if let Some(ci) = rest.rfind(close) {
                let raw_inner = strip_quotes(&rest[..ci]);
                let (clean_lbl, replicas, port) = extract_shorthand_tags(&raw_inner);
                let label = if clean_lbl.is_empty() {
                    id.to_string()
                } else {
                    clean_lbl
                };
                return (
                    DeploymentNode {
                        id: id.to_string(),
                        label,
                        zone: None,
                        replicas,
                        port,
                        shape: Some(shape),
                        tone: None,
                        phase_color: None,
                        detail: None,
                    },
                    true,
                );
            }
        }
    }
    let id = t.split_whitespace().next().unwrap_or(t).to_string();
    (
        DeploymentNode {
            id: id.clone(),
            label: id,
            zone: None,
            replicas: None,
            port: None,
            shape: None,
            tone: None,
            phase_color: None,
            detail: None,
        },
        false,
    )
}

fn parse_artifact_stmt(rest: &str, line_no: usize) -> Result<DeploymentNode, String> {
    // artifact id "Label" [replicas:3] [port:443] [shape:database]
    let mut s = rest.trim();
    let mut replicas = None;
    let mut port = None;
    let mut shape = None;
    let mut tone = None;
    let mut phase_color = None;
    let mut detail = None;

    // Peel trailing `[key:val]` attribute blocks
    loop {
        let t = s.trim_end();
        if !t.ends_with(']') {
            break;
        }
        let Some(open) = t.rfind('[') else {
            break;
        };
        let inside = &t[open + 1..t.len() - 1];
        if !inside.contains(':') {
            break;
        }
        for item in split_quoted_delims(inside, &[',', ' ']) {
            if let Some((k, v)) = item.split_once(':') {
                let val = strip_quotes(v);
                match k.trim().to_ascii_lowercase().as_str() {
                    "replicas" | "replica" | "scale" => {
                        replicas = val.trim_start_matches(['x', 'X', '×']).parse::<u32>().ok();
                    }
                    "port" | "ports" => {
                        port = Some(val.trim_start_matches(':').to_string());
                    }
                    "shape" | "kind" => {
                        shape = parse_deployment_shape(&val);
                    }
                    "tone" => {
                        tone = EditorialTone::parse_alias(&val);
                    }
                    "phase" => {
                        phase_color = EditorialPhaseColor::parse_alias(&val);
                    }
                    "detail" | "note" => {
                        detail = Some(val);
                    }
                    _ => {}
                }
            }
        }
        s = t[..open].trim();
    }

    if s.is_empty() {
        return Err(format!("Line {line_no}: `artifact` must specify an id."));
    }
    let (id, label, _) = parse_id_and_label(s, "svc", line_no);
    Ok(DeploymentNode {
        id,
        label,
        zone: None,
        replicas,
        port,
        shape,
        tone,
        phase_color,
        detail,
    })
}

pub fn parse_mermaid_deployment(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<DeploymentDiagram, String> {
    let parsed = parse_dsl_header(input, "Deployment diagram")?;
    let mut title = parsed.title;
    let mut subtitle = parsed.subtitle;

    let mut header_parts = parsed.header_line.split_whitespace();
    let kw = header_parts.next().unwrap_or("");
    if !kw.eq_ignore_ascii_case("deployment") && !kw.eq_ignore_ascii_case("deploymentdiagram") {
        return Err(format!(
            "Line {}: expected `deployment` or `deploymentDiagram` header, got \"{}\".",
            parsed.header_idx + 1,
            parsed.header_line
        ));
    }
    let mut direction = header_parts
        .next()
        .and_then(parse_direction)
        .unwrap_or(Direction::LR);

    let mut nodes: Vec<DeploymentNode> = Vec::new();
    let mut idx_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut edges: Vec<DeploymentEdge> = Vec::new();
    let mut zone_stack: Vec<String> = Vec::new();

    let upsert_node = |nodes: &mut Vec<DeploymentNode>,
                       idx_map: &mut BTreeMap<String, usize>,
                       mut n: DeploymentNode,
                       cur_zone: Option<String>,
                       explicit: bool| {
        if n.zone.is_none() {
            n.zone = cur_zone;
        }
        if let Some(&idx) = idx_map.get(&n.id) {
            let ex = &mut nodes[idx];
            if explicit {
                ex.label = n.label;
                if n.shape.is_some() {
                    ex.shape = n.shape;
                }
            }
            if ex.zone.is_none() {
                ex.zone = n.zone;
            }
            if n.replicas.is_some() {
                ex.replicas = n.replicas;
            }
            if n.port.is_some() {
                ex.port = n.port;
            }
            if n.tone.is_some() {
                ex.tone = n.tone;
            }
            if n.phase_color.is_some() {
                ex.phase_color = n.phase_color;
            }
            if n.detail.is_some() {
                ex.detail = n.detail;
            }
        } else {
            let idx = nodes.len();
            idx_map.insert(n.id.clone(), idx);
            nodes.push(n);
        }
    };

    for (off, raw_line) in parsed.lines[parsed.header_idx + 1..].iter().enumerate() {
        let line_no = parsed.header_idx + 2 + off;
        let (code, comment) = strip_inline_comment(raw_line);
        if let Some(c) = comment {
            if let Some(t) = c.strip_prefix("title:") {
                title = Some(strip_quotes(t));
            } else if let Some(s) = c.strip_prefix("subtitle:") {
                subtitle = Some(strip_quotes(s));
            }
        }
        let trimmed = code.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();

        if try_parse_title_or_subtitle(trimmed, &mut title, &mut subtitle) {
            continue;
        }
        if lower.starts_with("direction ") {
            if let Some(d) = parse_direction(trimmed["direction ".len()..].trim()) {
                direction = d;
            }
            continue;
        }
        if trimmed == "}" || lower == "end" {
            if zone_stack.pop().is_none() {
                return Err(format!("Line {line_no}: unexpected `{trimmed}` outside zone/host block."));
            }
            continue;
        }

        if lower.starts_with("zone ") || lower.starts_with("host ") || lower.starts_with("subgraph ") {
            let after = trimmed.split_once(char::is_whitespace).map(|(_, r)| r).unwrap_or("").trim();
            if !after.ends_with('{') && !lower.starts_with("subgraph ") {
                return Err(format!("Line {line_no}: zone/host header must end with `{{`."));
            }
            let raw_name = after.trim_end_matches('{').trim();
            let zone_label = if let Some((_id, rest)) = raw_name.split_once(char::is_whitespace) {
                let r = rest.trim();
                if r.starts_with('"') || r.starts_with('\'') {
                    strip_quotes(r)
                } else {
                    strip_quotes(raw_name)
                }
            } else {
                strip_quotes(raw_name)
            };
            if zone_label.is_empty() {
                return Err(format!("Line {line_no}: zone/host name cannot be empty."));
            }
            zone_stack.push(zone_label);
            continue;
        }

        let cur_zone = if zone_stack.is_empty() {
            None
        } else {
            Some(zone_stack.join(" / "))
        };

        if lower.starts_with("artifact ") || lower.starts_with("artifact\t") {
            let n = parse_artifact_stmt(&trimmed[8..], line_no)?;
            upsert_node(&mut nodes, &mut idx_map, n, cur_zone, true);
            continue;
        }

        if let Some((chain, label, dashed, bidirectional)) = split_edge_chain(trimmed) {
            let mut prev: Option<String> = None;
            for (ci, tok) in chain.iter().enumerate() {
                let (n, exp) = parse_deployment_shorthand(tok);
                let nid = n.id.clone();
                upsert_node(&mut nodes, &mut idx_map, n, cur_zone.clone(), exp);
                if let Some(ref pid) = prev {
                    edges.push(DeploymentEdge {
                        from: pid.clone(),
                        to: nid.clone(),
                        label: if ci + 1 == chain.len() {
                            label.clone()
                        } else {
                            None
                        },
                        dashed,
                        bidirectional,
                    });
                }
                prev = Some(nid);
            }
            continue;
        }

        // Shorthand node declaration inside/outside zone
        let (n, exp) = parse_deployment_shorthand(trimmed);
        if exp {
            upsert_node(&mut nodes, &mut idx_map, n, cur_zone, true);
            continue;
        }

        return Err(format!(
            "Line {line_no}: unrecognized deployment statement \"{trimmed}\"."
        ));
    }

    if !zone_stack.is_empty() {
        return Err("Unclosed `zone { ... }` or `host { ... }` block.".to_string());
    }
    if nodes.is_empty() {
        return Err("Deployment diagram must declare at least one artifact or node.".to_string());
    }

    if let Some(o) = opts {
        if let Some(d) = o.direction {
            direction = d;
        }
        if let Some(ref t) = o.title {
            if !t.trim().is_empty() {
                title = Some(t.clone());
            }
        }
    }

    let id = slugify(title.as_deref().unwrap_or("deployment"), "deployment");
    Ok(DeploymentDiagram {
        kind: default_deployment_kind(),
        id,
        title,
        subtitle,
        direction,
        nodes,
        edges,
    })
}

pub fn parse_json_deployment(v: &Value) -> Result<DeploymentDiagram, String> {
    let obj = v
        .as_object()
        .ok_or_else(|| "Deployment JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        let kl = kind.trim().to_ascii_lowercase();
        if !matches!(
            kl.as_str(),
            "deployment" | "deploymentdiagram" | "deployment-diagram"
        ) {
            return Err(format!("Expected kind=\"deployment\", got \"{kind}\"."));
        }
    }
    let mut diag: DeploymentDiagram =
        DeploymentDiagram::deserialize(v).map_err(|e| format!("Invalid deployment JSON: {e}"))?;
    if diag.nodes.is_empty() {
        return Err("Deployment JSON must contain at least one node.".to_string());
    }
    let mut ids = BTreeSet::new();
    for (ni, n) in diag.nodes.iter_mut().enumerate() {
        if n.id.trim().is_empty() {
            return Err(format!("Deployment node[{ni}] has empty id."));
        }
        if !ids.insert(n.id.clone()) {
            return Err(format!("Duplicate deployment node id \"{}\".", n.id));
        }
        if n.label.trim().is_empty() {
            n.label = n.id.clone();
        }
    }
    for (ei, e) in diag.edges.iter().enumerate() {
        if !ids.contains(&e.from) || !ids.contains(&e.to) {
            return Err(format!(
                "Deployment edge[{ei}] ({} -> {}) references an unknown node.",
                e.from, e.to
            ));
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("deployment"), "deployment");
    }
    diag.kind = default_deployment_kind();
    Ok(diag)
}

pub fn render_deployment_svg(
    doc: &DeploymentDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<BuiltSvg, String> {
    let sec = doc.to_section_with_title(title);
    let slug = if sec.id.is_empty() { "deployment" } else { &sec.id };
    render_editorial_svg(std::slice::from_ref(&sec), slug, opts)
}

pub fn render_deployment_html(
    doc: &DeploymentDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    let sec = doc.to_section_with_title(title);
    let page_title = resolve_title(doc.title.as_deref(), title, "Deployment Topology").to_string();
    let zones: BTreeSet<&str> = doc
        .nodes
        .iter()
        .filter_map(|n| n.zone.as_deref())
        .collect();
    let total_replicas: u32 = doc.nodes.iter().map(|n| n.replicas.unwrap_or(1)).sum();
    let subtitle = doc
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} artifacts · {} zones/hosts · {} links",
                doc.nodes.len(),
                zones.len(),
                doc.edges.len()
            )
        });
    let page = EditorialPage {
        title: page_title,
        eyebrow: "ELEGANCHART · DEPLOYMENT TOPOLOGY".to_string(),
        subtitle,
        metrics: vec![
            html_metric("Artifacts", doc.nodes.len(), Some(format!("{total_replicas} total instances")), true),
            html_metric("Envelopes", zones.len(), Some("Zones & host clusters".to_string()), false),
            html_metric("Links", doc.edges.len(), Some("Network paths".to_string()), false),
        ],
        sections: vec![sec],
        cards_heading: None,
        cards_meta: None,
        cards: None,
        ledger_heading: None,
        ledger_meta: None,
        ledger: None,
        notes_heading: None,
        notes: None,
        transitions_heading: Some("Network links & artifact endpoints".to_string()),
        footer_left: "Generated by eleganchart".to_string(),
        footer_right: "Offline self-contained".to_string(),
    };
    render_editorial_html(&page, opts)
}

pub fn build_deployment_excalidraw_doc(
    doc: &DeploymentDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<ExcalidrawDoc, String> {
    let sec = doc.to_section_with_title(title);
    let slug = if sec.id.is_empty() { "deployment" } else { &sec.id };
    build_editorial_excalidraw_doc(std::slice::from_ref(&sec), slug, opts)
}

pub fn render_deployment_excalidraw(
    doc: &DeploymentDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    build_deployment_excalidraw_doc(doc, opts, title)?.to_json()
}

// ============================================================================
// 4. PERT / Schedule Network Diagram (CPM + EditorialSection)
// ============================================================================

fn default_pert_kind() -> String {
    "pert".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PertTask {
    pub id: String,
    pub label: String,
    pub duration: f64,
    #[serde(default)]
    pub early_start: f64,
    #[serde(default)]
    pub early_finish: f64,
    #[serde(default)]
    pub late_start: f64,
    #[serde(default)]
    pub late_finish: f64,
    #[serde(default)]
    pub float: f64,
    #[serde(default)]
    pub critical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PertEdge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PertDiagram {
    #[serde(default = "default_pert_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub direction: Direction,
    pub tasks: Vec<PertTask>,
    #[serde(default, alias = "dependencies")]
    pub edges: Vec<PertEdge>,
}

fn format_pert_num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    if (r - r.round()).abs() < 1e-6 {
        format!("{}", r.round() as i64)
    } else {
        let s = format!("{r:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn format_pert_dur(days: f64) -> String {
    if days.abs() < 1e-6 {
        return "0d".to_string();
    }
    if days < 1.0 - 1e-6 {
        let hrs = days * 24.0;
        if (hrs - hrs.round()).abs() < 1e-3 {
            return format!("{}h", hrs.round() as i64);
        }
    }
    format!("{}d", format_pert_num(days))
}

impl PertDiagram {
    pub fn critical_path_duration(&self) -> f64 {
        self.tasks
            .iter()
            .map(|t| t.early_finish)
            .fold(0.0_f64, f64::max)
    }

    pub fn critical_task_count(&self) -> usize {
        self.tasks.iter().filter(|t| t.critical).count()
    }

    pub fn to_section(&self) -> EditorialSection {
        let task_map: BTreeMap<&str, &PertTask> =
            self.tasks.iter().map(|t| (t.id.as_str(), t)).collect();

        let nodes = self
            .tasks
            .iter()
            .map(|t| {
                let sub = format!(
                    "{} · {}–{} · {} float",
                    format_pert_dur(t.duration),
                    format_pert_num(t.early_start),
                    format_pert_num(t.early_finish),
                    format_pert_dur(t.float)
                );
                EditorialNode {
                    id: t.id.clone(),
                    label: t.label.clone(),
                    sublabel: Some(sub),
                    tag: if t.critical {
                        Some("CRIT".to_string())
                    } else {
                        None
                    },
                    tone: Some(if t.critical {
                        EditorialTone::Focal
                    } else {
                        EditorialTone::Default
                    }),
                    phase_color: if t.critical {
                        None
                    } else {
                        Some(EditorialPhaseColor::Blue)
                    },
                    ..Default::default()
                }
            })
            .collect();

        let edges = self
            .edges
            .iter()
            .map(|e| {
                let is_crit = match (task_map.get(e.from.as_str()), task_map.get(e.to.as_str())) {
                    (Some(u), Some(v)) => {
                        u.critical && v.critical && (u.early_finish - v.early_start).abs() <= 1e-6
                    }
                    _ => false,
                };
                EditorialEdge {
                    from: e.from.clone(),
                    to: e.to.clone(),
                    label: e.label.clone(),
                    tone: if is_crit {
                        Some(EditorialTone::Focal)
                    } else {
                        None
                    },
                    thick: is_crit.then_some(true),
                    ..Default::default()
                }
            })
            .collect();

        let mut legend = vec![EditorialLegendItem {
            label: "Critical Path (0 float)".to_string(),
            tone: EditorialTone::Focal,
            kind: Some(LegendKind::Swatch),
            phase_color: None,
            dashed: None,
            dotted: None,
            thick: Some(true),
        }];
        if self.tasks.iter().any(|t| !t.critical) {
            legend.push(EditorialLegendItem {
                label: "Slack / Float Task".to_string(),
                tone: EditorialTone::Default,
                kind: Some(LegendKind::Swatch),
                phase_color: Some(EditorialPhaseColor::Blue),
                dashed: None,
                dotted: None,
                thick: None,
            });
        }

        EditorialSection {
            id: self.id.clone(),
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            direction: self.direction,
            diagram_kind: None,
            nodes,
            edges,
            legend,
        }
    }

    fn to_section_with_title(&self, title_override: Option<&str>) -> EditorialSection {
        let mut sec = self.to_section();
        if let Some(t) = title_override.map(str::trim).filter(|s| !s.is_empty()) {
            sec.title = Some(t.to_string());
        }
        sec
    }
}

fn parse_pert_duration(raw: &str) -> Option<f64> {
    let s = raw
        .trim()
        .trim_matches(|c| c == '(' || c == ')' || c == '[' || c == ']')
        .trim()
        .to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let (num_part, factor) = if let Some(n) = s.strip_suffix('d') {
        (n, 1.0)
    } else if let Some(n) = s.strip_suffix('w') {
        (n, 7.0)
    } else if let Some(n) = s.strip_suffix('h') {
        (n, 1.0 / 24.0)
    } else {
        (s.as_str(), 1.0)
    };
    let val: f64 = num_part.trim().parse().ok()?;
    if val.is_finite() && val >= 0.0 {
        Some(val * factor)
    } else {
        None
    }
}

fn compute_cpm(tasks: &mut [PertTask], edges: &[PertEdge]) -> Result<(), String> {
    if tasks.is_empty() {
        return Err("PERT diagram must declare at least one task.".to_string());
    }
    let mut idx_map: BTreeMap<String, usize> = BTreeMap::new();
    for (i, t) in tasks.iter().enumerate() {
        if !t.duration.is_finite() || t.duration < 0.0 {
            return Err(format!(
                "PERT task \"{}\" has invalid duration {}.",
                t.id, t.duration
            ));
        }
        if idx_map.insert(t.id.clone(), i).is_some() {
            return Err(format!("Duplicate PERT task id \"{}\".", t.id));
        }
    }

    let n = tasks.len();
    let mut succs: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indeg: Vec<usize> = vec![0; n];

    for (ei, e) in edges.iter().enumerate() {
        let Some(&ui) = idx_map.get(&e.from) else {
            return Err(format!(
                "PERT edge[{ei}] references unknown source task \"{}\".",
                e.from
            ));
        };
        let Some(&vi) = idx_map.get(&e.to) else {
            return Err(format!(
                "PERT edge[{ei}] references unknown target task \"{}\".",
                e.to
            ));
        };
        if ui == vi {
            return Err(format!("Self-dependency cycle on PERT task \"{}\".", e.from));
        }
        succs[ui].push(vi);
        preds[vi].push(ui);
        indeg[vi] += 1;
    }

    let mut q: VecDeque<usize> = VecDeque::new();
    for (i, &d) in indeg.iter().enumerate() {
        if d == 0 {
            q.push_back(i);
        }
    }
    let mut topo: Vec<usize> = Vec::with_capacity(n);
    while let Some(u) = q.pop_front() {
        topo.push(u);
        for &v in &succs[u] {
            indeg[v] -= 1;
            if indeg[v] == 0 {
                q.push_back(v);
            }
        }
    }
    if topo.len() != n {
        let stuck: Vec<&str> = tasks
            .iter()
            .enumerate()
            .filter(|(i, _)| indeg[*i] > 0)
            .map(|(_, t)| t.id.as_str())
            .collect();
        return Err(format!(
            "Cycle detected in PERT schedule network involving: {}.",
            stuck.join(", ")
        ));
    }

    // Forward pass
    for &u in &topo {
        let es = preds[u]
            .iter()
            .map(|&p| tasks[p].early_finish)
            .fold(0.0_f64, f64::max);
        tasks[u].early_start = es;
        tasks[u].early_finish = es + tasks[u].duration;
    }

    let project_dur = tasks
        .iter()
        .map(|t| t.early_finish)
        .fold(0.0_f64, f64::max);

    // Backward pass
    for &u in topo.iter().rev() {
        let lf = if succs[u].is_empty() {
            project_dur
        } else {
            succs[u]
                .iter()
                .map(|&s| tasks[s].late_start)
                .fold(f64::INFINITY, f64::min)
        };
        tasks[u].late_finish = lf;
        tasks[u].late_start = lf - tasks[u].duration;
        let raw_float = tasks[u].late_start - tasks[u].early_start;
        tasks[u].float = if raw_float.abs() < 1e-9 {
            0.0
        } else {
            raw_float.max(0.0)
        };
        tasks[u].critical = tasks[u].float <= 1e-6;
    }

    Ok(())
}

fn parse_pert_inline_task(raw: &str) -> (String, Option<String>, Option<f64>) {
    // Supports `T1`, `id: label (3d)`, `id "Label" (3d)`, `id (3d)`
    let mut s = raw.trim();
    let mut dur: Option<f64> = None;

    if s.ends_with(')') {
        if let Some(open) = s.rfind('(') {
            if let Some(d) = parse_pert_duration(&s[open..]) {
                dur = Some(d);
                s = s[..open].trim();
            }
        }
    }

    if let Some((lhs, rhs)) = s.split_once(':') {
        let id = lhs.trim().to_string();
        let lbl = strip_quotes(rhs);
        let label = if lbl.is_empty() { None } else { Some(lbl) };
        return (id, label, dur);
    }

    if let Some((first, rest)) = s.split_once(char::is_whitespace) {
        let id = first.trim().to_string();
        let r = rest.trim();
        if let Some(d) = parse_pert_duration(r) {
            return (id, None, Some(d));
        }
        let lbl = strip_quotes(r);
        return (id, if lbl.is_empty() { None } else { Some(lbl) }, dur);
    }

    (s.to_string(), None, dur)
}

pub fn parse_mermaid_pert(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<PertDiagram, String> {
    let parsed = parse_dsl_header(input, "PERT diagram")?;
    let mut title = parsed.title;
    let mut subtitle = parsed.subtitle;

    let mut header_parts = parsed.header_line.split_whitespace();
    let kw = header_parts.next().unwrap_or("");
    if !kw.eq_ignore_ascii_case("pert") && !kw.eq_ignore_ascii_case("schedulenetwork") {
        return Err(format!(
            "Line {}: expected `pert` or `scheduleNetwork` header, got \"{}\".",
            parsed.header_idx + 1,
            parsed.header_line
        ));
    }
    let mut direction = header_parts
        .next()
        .and_then(parse_direction)
        .unwrap_or(Direction::LR);

    let mut tasks: Vec<PertTask> = Vec::new();
    let mut idx_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut edges: Vec<PertEdge> = Vec::new();

    let upsert_task = |tasks: &mut Vec<PertTask>,
                       idx_map: &mut BTreeMap<String, usize>,
                       id: String,
                       label: Option<String>,
                       dur: Option<f64>| {
        if let Some(&i) = idx_map.get(&id) {
            if let Some(l) = label {
                tasks[i].label = l;
            }
            if let Some(d) = dur {
                tasks[i].duration = d;
            }
        } else {
            let i = tasks.len();
            let lbl = label.unwrap_or_else(|| id.clone());
            idx_map.insert(id.clone(), i);
            tasks.push(PertTask {
                id,
                label: lbl,
                duration: dur.unwrap_or(1.0),
                early_start: 0.0,
                early_finish: 0.0,
                late_start: 0.0,
                late_finish: 0.0,
                float: 0.0,
                critical: false,
            });
        }
    };

    for (off, raw_line) in parsed.lines[parsed.header_idx + 1..].iter().enumerate() {
        let line_no = parsed.header_idx + 2 + off;
        let (code, comment) = strip_inline_comment(raw_line);
        if let Some(c) = comment {
            if let Some(t) = c.strip_prefix("title:") {
                title = Some(strip_quotes(t));
            } else if let Some(s) = c.strip_prefix("subtitle:") {
                subtitle = Some(strip_quotes(s));
            }
        }
        let trimmed = code.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();

        if try_parse_title_or_subtitle(trimmed, &mut title, &mut subtitle) {
            continue;
        }
        if lower.starts_with("direction ") {
            if let Some(d) = parse_direction(trimmed["direction ".len()..].trim()) {
                direction = d;
            }
            continue;
        }

        if lower.starts_with("task ") || lower.starts_with("task\t") {
            let mut body = trimmed[4..].trim();
            let mut after_deps: Vec<String> = Vec::new();
            if let Some(after_pos) = find_outside_brackets_and_quotes(&body.to_ascii_lowercase(), " after ") {
                let deps_raw = &body[after_pos + 7..];
                for dep in split_quoted_delims(deps_raw, &[',', ' ']) {
                    let d = dep.trim();
                    if !d.is_empty() {
                        after_deps.push(d.to_string());
                    }
                }
                body = body[..after_pos].trim();
            }

            let Some((id_tok, rest_after_id)) = body.split_once(char::is_whitespace) else {
                return Err(format!(
                    "Line {line_no}: `task` must provide id and duration: \"{trimmed}\"."
                ));
            };
            let id = id_tok.trim_end_matches(':').trim().to_string();
            let rest = rest_after_id.trim();

            // Peel trailing duration token
            let (label_part, dur) = if let Some(last_ws) = rest.rfind(char::is_whitespace) {
                let tail = &rest[last_ws + 1..];
                if let Some(d) = parse_pert_duration(tail) {
                    (&rest[..last_ws], Some(d))
                } else if let Some(d) = parse_pert_duration(rest) {
                    ("", Some(d))
                } else {
                    (rest, None)
                }
            } else if let Some(d) = parse_pert_duration(rest) {
                ("", Some(d))
            } else {
                (rest, None)
            };

            let lbl = strip_quotes(label_part);
            let label = if lbl.is_empty() { None } else { Some(lbl) };
            let duration = dur.ok_or_else(|| {
                format!("Line {line_no}: task \"{id}\" is missing a valid duration (e.g. `5d`, `2w`, `4h`).")
            })?;
            upsert_task(&mut tasks, &mut idx_map, id.clone(), label, Some(duration));
            for dep in after_deps {
                edges.push(PertEdge {
                    from: dep,
                    to: id.clone(),
                    label: None,
                });
            }
            continue;
        }

        if let Some((chain, mut label, _, _)) = split_edge_chain(trimmed) {
            let mut prev: Option<String> = None;
            let last_idx = chain.len() - 1;
            let mut rhs_inline_override: Option<(Option<String>, Option<f64>)> = None;
            if let Some(ref lbl_str) = label {
                let s = lbl_str.trim();
                if s.ends_with(')') {
                    if let Some(open) = s.rfind('(') {
                        if let Some(d) = parse_pert_duration(&s[open..]) {
                            let task_lbl = strip_quotes(&s[..open]);
                            rhs_inline_override = Some((
                                if task_lbl.is_empty() { None } else { Some(task_lbl) },
                                Some(d),
                            ));
                            label = None;
                        }
                    }
                }
            }
            for (ci, tok) in chain.iter().enumerate() {
                let (id, mut lbl, mut dur) = parse_pert_inline_task(tok);
                if ci == last_idx {
                    if let Some((olbl, odur)) = rhs_inline_override.take() {
                        if lbl.is_none() {
                            lbl = olbl;
                        }
                        if dur.is_none() {
                            dur = odur;
                        }
                    }
                }
                if id.is_empty() {
                    return Err(format!("Line {line_no}: empty task identifier in edge."));
                }
                if !idx_map.contains_key(&id) || lbl.is_some() || dur.is_some() {
                    upsert_task(&mut tasks, &mut idx_map, id.clone(), lbl, dur);
                }
                if let Some(ref pid) = prev {
                    edges.push(PertEdge {
                        from: pid.clone(),
                        to: id.clone(),
                        label: if ci + 1 == chain.len() {
                            label.clone()
                        } else {
                            None
                        },
                    });
                }
                prev = Some(id);
            }
            continue;
        }

        if let Some(after_pos) = find_outside_brackets_and_quotes(&lower, " after ") {
            let target = trimmed[..after_pos].trim().to_string();
            let deps_raw = &trimmed[after_pos + 7..];
            for dep in split_quoted_delims(deps_raw, &[',', ' ']) {
                let d = dep.trim();
                if !d.is_empty() {
                    edges.push(PertEdge {
                        from: d.to_string(),
                        to: target.clone(),
                        label: None,
                    });
                }
            }
            continue;
        }

        return Err(format!(
            "Line {line_no}: unrecognized PERT statement \"{trimmed}\"."
        ));
    }

    compute_cpm(&mut tasks, &edges)?;

    if let Some(o) = opts {
        if let Some(d) = o.direction {
            direction = d;
        }
        if let Some(ref t) = o.title {
            if !t.trim().is_empty() {
                title = Some(t.clone());
            }
        }
    }

    let id = slugify(title.as_deref().unwrap_or("pert"), "pert");
    Ok(PertDiagram {
        kind: default_pert_kind(),
        id,
        title,
        subtitle,
        direction,
        tasks,
        edges,
    })
}

pub fn parse_json_pert(v: &Value) -> Result<PertDiagram, String> {
    let obj = v
        .as_object()
        .ok_or_else(|| "PERT JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        let kl = kind.trim().to_ascii_lowercase();
        if !matches!(
            kl.as_str(),
            "pert" | "schedulenetwork" | "schedule-network" | "cpm"
        ) {
            return Err(format!("Expected kind=\"pert\", got \"{kind}\"."));
        }
    }
    let mut diag: PertDiagram =
        PertDiagram::deserialize(v).map_err(|e| format!("Invalid PERT JSON: {e}"))?;
    for t in &mut diag.tasks {
        if t.id.trim().is_empty() {
            return Err("PERT JSON task has empty id.".to_string());
        }
        if t.label.trim().is_empty() {
            t.label = t.id.clone();
        }
    }
    compute_cpm(&mut diag.tasks, &diag.edges)?;
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("pert"), "pert");
    }
    diag.kind = default_pert_kind();
    Ok(diag)
}

pub fn render_pert_svg(
    doc: &PertDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<BuiltSvg, String> {
    let sec = doc.to_section_with_title(title);
    let slug = if sec.id.is_empty() { "pert" } else { &sec.id };
    render_editorial_svg(std::slice::from_ref(&sec), slug, opts)
}

pub fn render_pert_html(
    doc: &PertDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    let sec = doc.to_section_with_title(title);
    let page_title = resolve_title(doc.title.as_deref(), title, "PERT Schedule Network").to_string();
    let crit_dur = doc.critical_path_duration();
    let crit_cnt = doc.critical_task_count();
    let subtitle = doc
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "Critical path {} · {crit_cnt}/{} critical tasks · {} dependencies",
                format_pert_dur(crit_dur),
                doc.tasks.len(),
                doc.edges.len()
            )
        });
    let page = EditorialPage {
        title: page_title,
        eyebrow: "ELEGANCHART · PERT / CPM SCHEDULE".to_string(),
        subtitle,
        metrics: vec![
            html_metric(
                "Critical Path",
                format_pert_dur(crit_dur),
                Some("Minimum project duration".to_string()),
                true,
            ),
            html_metric(
                "Critical Tasks",
                format!("{crit_cnt} / {}", doc.tasks.len()),
                Some("Zero float".to_string()),
                false,
            ),
            html_metric("Dependencies", doc.edges.len(), Some("Precedence links".to_string()), false),
        ],
        sections: vec![sec],
        cards_heading: None,
        cards_meta: None,
        cards: None,
        ledger_heading: None,
        ledger_meta: None,
        ledger: None,
        notes_heading: None,
        notes: None,
        transitions_heading: Some("Schedule dependencies & CPM paths".to_string()),
        footer_left: "Generated by eleganchart".to_string(),
        footer_right: "Offline self-contained".to_string(),
    };
    render_editorial_html(&page, opts)
}

pub fn build_pert_excalidraw_doc(
    doc: &PertDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<ExcalidrawDoc, String> {
    let sec = doc.to_section_with_title(title);
    let slug = if sec.id.is_empty() { "pert" } else { &sec.id };
    build_editorial_excalidraw_doc(std::slice::from_ref(&sec), slug, opts)
}

pub fn render_pert_excalidraw(
    doc: &PertDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    build_pert_excalidraw_doc(doc, opts, title)?.to_json()
}

// ============================================================================
// 5. Service Blueprint Diagram
// ============================================================================

fn default_blueprint_kind() -> String {
    "blueprint".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlueprintLayer {
    Evidence,
    Customer,
    Frontstage,
    Backstage,
    Support,
}

impl BlueprintLayer {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "evidence" | "physical_evidence" | "physical" => Some(Self::Evidence),
            "customer" | "customer_actions" | "client" => Some(Self::Customer),
            "frontstage" | "frontstage_actions" | "front" | "onstage" => Some(Self::Frontstage),
            "backstage" | "backstage_actions" | "back" => Some(Self::Backstage),
            "support" | "support_processes" | "systems" => Some(Self::Support),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Evidence => "Physical Evidence",
            Self::Customer => "Customer Actions",
            Self::Frontstage => "Frontstage Actions",
            Self::Backstage => "Backstage Actions",
            Self::Support => "Support Processes",
        }
    }

    pub fn phase_color(self) -> EditorialPhaseColor {
        match self {
            Self::Evidence => EditorialPhaseColor::Tan,
            Self::Customer => EditorialPhaseColor::Blue,
            Self::Frontstage => EditorialPhaseColor::Teal,
            Self::Backstage => EditorialPhaseColor::Purple,
            Self::Support => EditorialPhaseColor::Orange,
        }
    }

    pub fn all() -> [Self; 5] {
        [
            Self::Evidence,
            Self::Customer,
            Self::Frontstage,
            Self::Backstage,
            Self::Support,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceBlueprintNode {
    pub id: String,
    pub label: String,
    pub layer: BlueprintLayer,
    #[serde(default)]
    pub stage: usize,
    #[serde(default)]
    pub fail: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceBlueprintEdge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub dashed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceBlueprintDiagram {
    #[serde(default = "default_blueprint_kind")]
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub stages: Vec<String>,
    pub nodes: Vec<ServiceBlueprintNode>,
    pub edges: Vec<ServiceBlueprintEdge>,
}

fn find_blueprint_node_idx(nodes: &[ServiceBlueprintNode], key: &str) -> Option<usize> {
    let clean = strip_quotes(key);
    nodes
        .iter()
        .position(|n| n.id == clean || n.label.eq_ignore_ascii_case(&clean))
}

pub fn parse_mermaid_service_blueprint(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<ServiceBlueprintDiagram, String> {
    let parsed = parse_dsl_header(input, "Service Blueprint")?;
    let mut title = parsed.title;
    let mut subtitle = parsed.subtitle;

    let h_lower = parsed.header_line.to_ascii_lowercase();
    if h_lower != "serviceblueprint" && !h_lower.starts_with("serviceblueprint ") {
        return Err(format!(
            "Line {}: expected `serviceBlueprint` header, got \"{}\".",
            parsed.header_idx + 1,
            parsed.header_line
        ));
    }

    enum BpBlock {
        Stage(usize),
        Lane(BlueprintLayer),
    }

    let mut stages: Vec<String> = Vec::new();
    let mut nodes: Vec<ServiceBlueprintNode> = Vec::new();
    let mut idx_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut used_ids: BTreeSet<String> = BTreeSet::new();
    let mut edges: Vec<ServiceBlueprintEdge> = Vec::new();
    let mut block: Option<BpBlock> = None;
    let mut last_stage_node: Option<usize> = None;

    let bp_add_node = |nodes: &mut Vec<ServiceBlueprintNode>,
                       idx_map: &mut BTreeMap<String, usize>,
                       used_ids: &mut BTreeSet<String>,
                       id_opt: Option<String>,
                       label: String,
                       layer: BlueprintLayer,
                       stage_idx: usize,
                       fail: bool,
                       fail_note: Option<String>|
     -> usize {
        let id = match id_opt {
            Some(eid) => {
                used_ids.insert(eid.clone());
                eid
            }
            None => unique_ident(&label, used_ids, "bp", "bp_"),
        };
        if let Some(&existing) = idx_map.get(&id) {
            if !label.is_empty() {
                nodes[existing].label = label;
            }
            if fail {
                nodes[existing].fail = true;
            }
            if fail_note.is_some() {
                nodes[existing].fail_note = fail_note;
            }
            existing
        } else {
            let idx = nodes.len();
            idx_map.insert(id.clone(), idx);
            nodes.push(ServiceBlueprintNode {
                id,
                label,
                layer,
                stage: stage_idx,
                fail,
                fail_note,
            });
            idx
        }
    };

    for (off, raw_line) in parsed.lines[parsed.header_idx + 1..].iter().enumerate() {
        let line_no = parsed.header_idx + 2 + off;
        let (code, comment) = strip_inline_comment(raw_line);
        if let Some(c) = comment {
            if let Some(t) = c.strip_prefix("title:") {
                title = Some(strip_quotes(t));
            } else if let Some(s) = c.strip_prefix("subtitle:") {
                subtitle = Some(strip_quotes(s));
            }
        }
        let trimmed = code.trim().trim_end_matches(';').trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();

        if block.is_none() && try_parse_title_or_subtitle(trimmed, &mut title, &mut subtitle) {
            continue;
        }
        if trimmed == "}" || lower == "end" {
            if block.is_none() {
                return Err(format!("Line {line_no}: unexpected `{trimmed}` outside block."));
            }
            block = None;
            last_stage_node = None;
            continue;
        }

        if lower.starts_with("stage ") {
            if block.is_some() {
                return Err(format!("Line {line_no}: nested blocks are not supported."));
            }
            let after = trimmed[6..].trim();
            if !after.ends_with('{') {
                return Err(format!("Line {line_no}: `stage` header must end with `{{`."));
            }
            let name = strip_quotes(after.trim_end_matches('{').trim());
            let si = stages.len();
            stages.push(if name.is_empty() {
                format!("Step {}", si + 1)
            } else {
                name
            });
            block = Some(BpBlock::Stage(si));
            last_stage_node = None;
            continue;
        }

        if lower.starts_with("lane ") {
            if block.is_some() {
                return Err(format!("Line {line_no}: nested blocks are not supported."));
            }
            let after = trimmed[5..].trim();
            if !after.ends_with('{') {
                return Err(format!("Line {line_no}: `lane` header must end with `{{`."));
            }
            let lane_tok = after.trim_end_matches('{').trim();
            let first = lane_tok.split_whitespace().next().unwrap_or(lane_tok);
            let layer = BlueprintLayer::parse(first).ok_or_else(|| {
                format!("Line {line_no}: unknown blueprint lane \"{first}\".")
            })?;
            block = Some(BpBlock::Lane(layer));
            continue;
        }

        if lower.starts_with("fail ") || lower.starts_with("fail:") {
            let rest = trimmed[4..].trim_start_matches(':').trim();
            let target = strip_quotes(rest);
            if let Some(idx) = find_blueprint_node_idx(&nodes, &target) {
                nodes[idx].fail = true;
            } else if let Some(BpBlock::Stage(si)) = block {
                if let Some(li) = last_stage_node {
                    nodes[li].fail = true;
                    if !target.is_empty() {
                        nodes[li].fail_note = Some(target);
                    }
                } else {
                    let ni = bp_add_node(
                        &mut nodes,
                        &mut idx_map,
                        &mut used_ids,
                        None,
                        if target.is_empty() { "Fail Point".to_string() } else { target },
                        BlueprintLayer::Frontstage,
                        si,
                        true,
                        None,
                    );
                    last_stage_node = Some(ni);
                }
            } else {
                return Err(format!(
                    "Line {line_no}: `fail` references unknown step \"{target}\"."
                ));
            }
            continue;
        }

        // Layer-prefixed statement: `evidence ...`, `customer ...`, `frontstage ...`, `backstage ...`, `support ...`
        let split_kw = trimmed
            .split_once(|c: char| c.is_whitespace() || c == ':')
            .map(|(k, r)| (k.trim(), r.trim_start_matches(':').trim()));
        if let Some((kw, rest)) = split_kw {
            if let Some(layer) = BlueprintLayer::parse(kw) {
                let stage_idx = match block {
                    Some(BpBlock::Stage(si)) => si,
                    _ => 0,
                };
                if stages.is_empty() {
                    stages.push("Step 1".to_string());
                }
                let has_explicit_id = !rest.starts_with('"') && !rest.starts_with('\'') && rest.contains(char::is_whitespace)
                    && rest.split_once(char::is_whitespace).is_some_and(|(_, r)| r.trim().starts_with('"') || r.trim().starts_with('\'') || r.trim().starts_with('['));
                let (id_opt, label) = if has_explicit_id {
                    let (id, lbl, _) = parse_id_and_label(rest, "bp", nodes.len() + 1);
                    (Some(id), lbl)
                } else if rest.contains('[') && rest.contains(']') {
                    let (id, lbl, _) = parse_id_and_label(rest, "bp", nodes.len() + 1);
                    (Some(id), lbl)
                } else {
                    (None, strip_quotes(rest))
                };
                if label.is_empty() {
                    return Err(format!("Line {line_no}: blueprint item cannot be empty."));
                }
                let ni = bp_add_node(
                    &mut nodes,
                    &mut idx_map,
                    &mut used_ids,
                    id_opt,
                    label,
                    layer,
                    stage_idx,
                    false,
                    None,
                );
                if matches!(block, Some(BpBlock::Stage(_))) {
                    last_stage_node = Some(ni);
                }
                continue;
            }
        }

        if let Some((chain, label, dashed, _)) = split_edge_chain(trimmed) {
            let default_layer = match block {
                Some(BpBlock::Lane(l)) => l,
                _ => BlueprintLayer::Frontstage,
            };
            let default_stage = match block {
                Some(BpBlock::Stage(si)) => si,
                _ => 0,
            };
            let mut prev: Option<String> = None;
            for (ci, tok) in chain.iter().enumerate() {
                let (id, lbl, exp) = parse_id_and_label(tok, "bp", nodes.len() + 1);
                let nid = if let Some(existing) = find_blueprint_node_idx(&nodes, &id) {
                    if exp {
                        nodes[existing].label = lbl;
                    }
                    nodes[existing].id.clone()
                } else {
                    let ni = bp_add_node(
                        &mut nodes,
                        &mut idx_map,
                        &mut used_ids,
                        Some(id),
                        lbl,
                        default_layer,
                        default_stage,
                        false,
                        None,
                    );
                    nodes[ni].id.clone()
                };
                if let Some(ref pid) = prev {
                    edges.push(ServiceBlueprintEdge {
                        from: pid.clone(),
                        to: nid.clone(),
                        label: if ci + 1 == chain.len() {
                            label.clone()
                        } else {
                            None
                        },
                        dashed,
                    });
                }
                prev = Some(nid);
            }
            continue;
        }

        if let Some(BpBlock::Lane(layer)) = block {
            let (id, lbl, exp) = parse_id_and_label(trimmed, "bp", nodes.len() + 1);
            let id_opt = if exp || !trimmed.starts_with('"') {
                Some(id)
            } else {
                None
            };
            bp_add_node(
                &mut nodes,
                &mut idx_map,
                &mut used_ids,
                id_opt,
                lbl,
                layer,
                0,
                false,
                None,
            );
            continue;
        }

        return Err(format!(
            "Line {line_no}: unrecognized serviceBlueprint statement \"{trimmed}\"."
        ));
    }

    if block.is_some() {
        return Err("Unclosed `{ ... }` block in serviceBlueprint.".to_string());
    }
    if nodes.is_empty() {
        return Err("Service Blueprint must declare at least one action or step.".to_string());
    }

    // If no explicit stages were declared (e.g. lane-block syntax), derive stage columns from DAG ranks
    if stages.is_empty() {
        let nids: Vec<String> = nodes.iter().map(|n| n.id.clone()).collect();
        let epairs: Vec<(String, String)> =
            edges.iter().map(|e| (e.from.clone(), e.to.clone())).collect();
        let (ranks, _) = compute_dag_ranks(&nids, &epairs);
        let mut lane_counts: BTreeMap<BlueprintLayer, usize> = BTreeMap::new();
        let mut max_s = 0usize;
        for n in &mut nodes {
            let s = if !epairs.is_empty() {
                ranks.get(&n.id).copied().unwrap_or(0)
            } else {
                let c = lane_counts.entry(n.layer).or_insert(0);
                let cur = *c;
                *c += 1;
                cur
            };
            n.stage = s;
            max_s = max_s.max(s);
        }
        stages = (0..=max_s).map(|i| format!("Stage {}", i + 1)).collect();
    }

    if let Some(o) = opts {
        if let Some(ref t) = o.title {
            if !t.trim().is_empty() {
                title = Some(t.clone());
            }
        }
    }

    let id = slugify(title.as_deref().unwrap_or("blueprint"), "blueprint");
    Ok(ServiceBlueprintDiagram {
        kind: default_blueprint_kind(),
        id,
        title,
        subtitle,
        stages,
        nodes,
        edges,
    })
}

pub fn parse_json_service_blueprint(v: &Value) -> Result<ServiceBlueprintDiagram, String> {
    let obj = v
        .as_object()
        .ok_or_else(|| "Service Blueprint JSON must be an object.".to_string())?;
    if let Some(kind) = obj.get("kind").and_then(Value::as_str) {
        let kl = kind.trim().to_ascii_lowercase();
        if !matches!(
            kl.as_str(),
            "blueprint" | "serviceblueprint" | "service-blueprint"
        ) {
            return Err(format!("Expected kind=\"blueprint\", got \"{kind}\"."));
        }
    }
    let mut diag: ServiceBlueprintDiagram = ServiceBlueprintDiagram::deserialize(v)
        .map_err(|e| format!("Invalid Service Blueprint JSON: {e}"))?;
    if diag.nodes.is_empty() {
        return Err("Service Blueprint JSON must contain at least one node.".to_string());
    }
    let mut ids = BTreeSet::new();
    let mut max_stage = 0usize;
    for (ni, n) in diag.nodes.iter_mut().enumerate() {
        if n.id.trim().is_empty() {
            return Err(format!("Service Blueprint node[{ni}] has empty id."));
        }
        if !ids.insert(n.id.clone()) {
            return Err(format!("Duplicate Service Blueprint node id \"{}\".", n.id));
        }
        if n.label.trim().is_empty() {
            n.label = n.id.clone();
        }
        max_stage = max_stage.max(n.stage);
    }
    if diag.stages.len() <= max_stage {
        for i in diag.stages.len()..=max_stage {
            diag.stages.push(format!("Stage {}", i + 1));
        }
    }
    for (ei, e) in diag.edges.iter().enumerate() {
        if !ids.contains(&e.from) || !ids.contains(&e.to) {
            return Err(format!(
                "Service Blueprint edge[{ei}] ({} -> {}) references an unknown node.",
                e.from, e.to
            ));
        }
    }
    if diag.id.trim().is_empty() {
        diag.id = slugify(diag.title.as_deref().unwrap_or("blueprint"), "blueprint");
    }
    diag.kind = default_blueprint_kind();
    Ok(diag)
}

struct BpPlacedLayer {
    layer: BlueprintLayer,
    idx: usize,
    band_rect: Rect,
    header_rect: Rect,
    label_lines: Vec<String>,
}

struct BpDivider {
    label: &'static str,
    y: f64,
    x1: f64,
    x2: f64,
    accent: bool,
}

struct BpPlacedNode {
    raw: ServiceBlueprintNode,
    rect: Rect,
    title_lines: Vec<String>,
    sub_lines: Vec<String>,
}

struct BpRoutedEdge {
    raw: ServiceBlueprintEdge,
    pts: Vec<Point>,
    label_rect: Option<Rect>,
    label_lines: Vec<String>,
}

struct ServiceBlueprintLayout {
    svg_w: f64,
    svg_h: f64,
    title: Option<String>,
    subtitle: Option<String>,
    stage_headers: Vec<(String, Rect)>,
    layers: Vec<BpPlacedLayer>,
    dividers: Vec<BpDivider>,
    nodes: Vec<BpPlacedNode>,
    edges: Vec<BpRoutedEdge>,
}

fn layout_service_blueprint(
    doc: &ServiceBlueprintDiagram,
    resolved: &ResolvedRenderOptions,
    title_override: Option<&str>,
) -> ServiceBlueprintLayout {
    let title = resolve_opt_title(doc.title.as_deref(), title_override);
    let subtitle = doc.subtitle.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let (outer_pad, col_gap, node_gap, band_pad, divider_gap) = match resolved.density {
        LayoutDensity::Compact => (18.0, 26.0, 10.0, 12.0, 20.0),
        LayoutDensity::Balanced => (24.0, 34.0, 14.0, 16.0, 24.0),
        LayoutDensity::Spacious => (32.0, 44.0, 18.0, 20.0, 28.0),
    };

    let stage_cnt = doc
        .stages
        .len()
        .max(doc.nodes.iter().map(|n| n.stage + 1).max().unwrap_or(1));
    let stage_names: Vec<String> = (0..stage_cnt)
        .map(|i| {
            doc.stages
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("Step {}", i + 1))
        })
        .collect();

    struct Measured {
        title_lines: Vec<String>,
        sub_lines: Vec<String>,
        w: f64,
        h: f64,
    }
    let mut measured = Vec::with_capacity(doc.nodes.len());
    for n in &doc.nodes {
        let t_lines = wrap_text(&n.label, 18, 3);
        let s_lines = n
            .fail_note
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| wrap_text(s, 20, 2))
            .unwrap_or_default();
        let tw = t_lines
            .iter()
            .map(|l| text_width(l, 11.0, false, 0.0))
            .fold(0.0_f64, f64::max);
        let sw = s_lines
            .iter()
            .map(|l| text_width(l, 9.5, true, 0.0))
            .fold(0.0_f64, f64::max);
        let badge_pad = if n.fail { 14.0 } else { 0.0 };
        let w = ceil4(tw.max(sw) + 28.0).clamp(118.0, 210.0);
        let h = ceil4(
            18.0 + badge_pad
                + (t_lines.len() as f64) * 14.5
                + if s_lines.is_empty() {
                    0.0
                } else {
                    4.0 + (s_lines.len() as f64) * 12.0
                },
        )
        .max(52.0);
        measured.push(Measured {
            title_lines: t_lines,
            sub_lines: s_lines,
            w,
            h,
        });
    }

    let mut stage_widths: Vec<f64> = stage_names
        .iter()
        .map(|s| ceil4(text_width(s, 11.0, false, 0.0) + 32.0).max(132.0))
        .collect();
    let mut cell_items: BTreeMap<(BlueprintLayer, usize), Vec<usize>> = BTreeMap::new();
    for (ni, n) in doc.nodes.iter().enumerate() {
        let s = n.stage.min(stage_cnt - 1);
        stage_widths[s] = stage_widths[s].max(measured[ni].w);
        cell_items.entry((n.layer, s)).or_default().push(ni);
    }

    let lane_header_w = 148.0_f64;
    let content_x = outer_pad + lane_header_w + band_pad;
    let mut stage_x = vec![0.0_f64; stage_cnt];
    let mut cx = content_x;
    for s in 0..stage_cnt {
        stage_x[s] = cx;
        cx += stage_widths[s] + col_gap;
    }
    let total_band_w = (cx - col_gap + band_pad) - outer_pad;

    let stage_hdr_h = 34.0;
    let top_offset = header_height(title.as_deref(), subtitle.as_deref()) + stage_hdr_h + 10.0;
    let stage_headers: Vec<(String, Rect)> = stage_names
        .iter()
        .enumerate()
        .map(|(si, name)| {
            (
                format!("{} · {}", si + 1, name),
                Rect {
                    x: stage_x[si],
                    y: top_offset - stage_hdr_h - 6.0,
                    w: stage_widths[si],
                    h: 28.0,
                },
            )
        })
        .collect();

    let all_layers = BlueprintLayer::all();
    let mut placed_layers = Vec::with_capacity(all_layers.len());
    let mut dividers = Vec::new();
    let mut placed_nodes: Vec<Option<BpPlacedNode>> = (0..doc.nodes.len()).map(|_| None).collect();
    let mut cur_y = top_offset;

    for (li, &layer) in all_layers.iter().enumerate() {
        let mut max_stack_h = 56.0_f64;
        for s in 0..stage_cnt {
            if let Some(idxs) = cell_items.get(&(layer, s)) {
                let sh: f64 = idxs.iter().map(|&i| measured[i].h).sum();
                let gaps = (idxs.len().saturating_sub(1) as f64) * node_gap;
                max_stack_h = max_stack_h.max(sh + gaps);
            }
        }
        let band_h = ceil4(max_stack_h + band_pad * 2.0);
        placed_layers.push(BpPlacedLayer {
            layer,
            idx: li,
            band_rect: Rect {
                x: outer_pad,
                y: cur_y,
                w: total_band_w,
                h: band_h,
            },
            header_rect: Rect {
                x: outer_pad,
                y: cur_y,
                w: lane_header_w,
                h: band_h,
            },
            label_lines: wrap_text(layer.label(), 15, 2),
        });

        for s in 0..stage_cnt {
            if let Some(idxs) = cell_items.get(&(layer, s)) {
                let stack_h: f64 = idxs.iter().map(|&i| measured[i].h).sum::<f64>()
                    + (idxs.len().saturating_sub(1) as f64) * node_gap;
                let mut ny = round4(cur_y + (band_h - stack_h) * 0.5);
                for &ni in idxs {
                    let m = &measured[ni];
                    let nx = round4(stage_x[s] + (stage_widths[s] - m.w) * 0.5);
                    placed_nodes[ni] = Some(BpPlacedNode {
                        raw: doc.nodes[ni].clone(),
                        rect: Rect {
                            x: nx,
                            y: ny,
                            w: m.w,
                            h: m.h,
                        },
                        title_lines: m.title_lines.clone(),
                        sub_lines: m.sub_lines.clone(),
                    });
                    ny = round4(ny + m.h + node_gap);
                }
            }
        }

        cur_y = round4(cur_y + band_h);
        match layer {
            BlueprintLayer::Customer => {
                dividers.push(BpDivider {
                    label: "Line of Interaction",
                    y: round4(cur_y + divider_gap * 0.5),
                    x1: outer_pad,
                    x2: outer_pad + total_band_w,
                    accent: false,
                });
                cur_y = round4(cur_y + divider_gap);
            }
            BlueprintLayer::Frontstage => {
                dividers.push(BpDivider {
                    label: "Line of Visibility",
                    y: round4(cur_y + divider_gap * 0.5),
                    x1: outer_pad,
                    x2: outer_pad + total_band_w,
                    accent: true,
                });
                cur_y = round4(cur_y + divider_gap);
            }
            BlueprintLayer::Backstage => {
                dividers.push(BpDivider {
                    label: "Line of Internal Interaction",
                    y: round4(cur_y + divider_gap * 0.5),
                    x1: outer_pad,
                    x2: outer_pad + total_band_w,
                    accent: false,
                });
                cur_y = round4(cur_y + divider_gap);
            }
            _ => {
                cur_y = round4(cur_y + 4.0);
            }
        }
    }

    let placed_nodes: Vec<BpPlacedNode> = placed_nodes.into_iter().map(|n| n.unwrap()).collect();
    let svg_w = ceil4(outer_pad * 2.0 + total_band_w).max(600.0);
    let svg_h = ceil4(cur_y + outer_pad);

    let mut id_to_idx: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, n) in placed_nodes.iter().enumerate() {
        id_to_idx.insert(n.raw.id.as_str(), i);
    }
    let mut obstacles: Vec<Rect> = placed_nodes.iter().map(|n| n.rect).collect();
    obstacles.extend(placed_layers.iter().map(|l| l.header_rect));

    let mut routed_edges = Vec::with_capacity(doc.edges.len());
    for (ei, e) in doc.edges.iter().enumerate() {
        let (Some(&ui), Some(&vi)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
        else {
            continue;
        };
        let u = &placed_nodes[ui];
        let v = &placed_nodes[vi];
        let ucx = u.rect.x + u.rect.w * 0.5;
        let ucy = u.rect.y + u.rect.h * 0.5;
        let vcx = v.rect.x + v.rect.w * 0.5;
        let vcy = v.rect.y + v.rect.h * 0.5;
        let spread = ((ei % 5) as f64 - 2.0) * 6.0;

        let pts = if ui == vi {
            vec![
                Point { x: u.rect.x + u.rect.w * 0.7, y: u.rect.y },
                Point { x: u.rect.x + u.rect.w * 0.7, y: u.rect.y - 18.0 },
                Point { x: u.rect.x + u.rect.w * 0.3, y: u.rect.y - 18.0 },
                Point { x: u.rect.x + u.rect.w * 0.3, y: u.rect.y },
            ]
        } else if (ucx - vcx).abs() < 12.0 {
            let down = vcy > ucy;
            vec![
                Point { x: ucx, y: if down { u.rect.y + u.rect.h } else { u.rect.y } },
                Point { x: vcx, y: if down { v.rect.y } else { v.rect.y + v.rect.h } },
            ]
        } else if (ucy - vcy).abs() < 8.0 {
            let right = vcx > ucx;
            vec![
                Point { x: if right { u.rect.x + u.rect.w } else { u.rect.x }, y: ucy },
                Point { x: if right { v.rect.x } else { v.rect.x + v.rect.w }, y: vcy },
            ]
        } else if vcx > ucx {
            let sx = u.rect.x + u.rect.w;
            let ex = v.rect.x;
            let mx = round4(sx + (ex - sx) * 0.5 + spread);
            vec![
                Point { x: sx, y: ucy },
                Point { x: mx, y: ucy },
                Point { x: mx, y: vcy },
                Point { x: ex, y: vcy },
            ]
        } else {
            let sy = if vcy > ucy { u.rect.y + u.rect.h } else { u.rect.y };
            let ey = if vcy > ucy { v.rect.y } else { v.rect.y + v.rect.h };
            let my = round4((sy + ey) * 0.5 + spread);
            vec![
                Point { x: ucx, y: sy },
                Point { x: ucx, y: my },
                Point { x: vcx, y: my },
                Point { x: vcx, y: ey },
            ]
        };

        let (label_rect, label_lines) = match e.label.as_deref() {
            Some(lbl) => match place_pill_collision_free(&pts, lbl, &mut obstacles, svg_w, svg_h) {
                Some((r, l)) => (Some(r), l),
                None => (None, Vec::new()),
            },
            None => (None, Vec::new()),
        };

        routed_edges.push(BpRoutedEdge {
            raw: e.clone(),
            pts,
            label_rect,
            label_lines,
        });
    }

    ServiceBlueprintLayout {
        svg_w,
        svg_h,
        title,
        subtitle,
        stage_headers,
        layers: placed_layers,
        dividers,
        nodes: placed_nodes,
        edges: routed_edges,
    }
}

fn render_service_blueprint_svg_inner(
    doc: &ServiceBlueprintDiagram,
    opts: Option<&RenderOptions>,
    title_override: Option<&str>,
) -> Result<(BuiltSvg, ServiceBlueprintLayout), String> {
    let resolved = resolve_render_options(opts)?;
    let layout = layout_service_blueprint(doc, &resolved, title_override);
    let seq = next_svg_seq();
    let root_id = format!("blueprint-{}-{seq}", slugify(&doc.id, "blueprint"));
    let title_id = format!("{root_id}-title");
    let desc_id = format!("{root_id}-desc");
    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());

    let mut out = String::with_capacity(4096 + (layout.nodes.len() + layout.edges.len() + layout.layers.len()) * 320);
    write_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: false,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: None,
            title: layout.title.as_deref().unwrap_or("Service Blueprint"),
            desc: layout
                .subtitle
                .as_deref()
                .unwrap_or("Service blueprint layered journey diagram."),
            css: &base_css,
        },
    );
    let _ = writeln!(
        out,
        "  <filter id=\"{root_id}-shadow\" x=\"-8%\" y=\"-10%\" width=\"116%\" height=\"124%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2\" flood-color=\"#000000\" flood-opacity=\"0.07\"/></filter>"
    );
    let _ = writeln!(
        out,
        "  <marker id=\"{root_id}-arrow\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-arrow)\"/></marker>"
    );
    out.push_str("</defs>\n");
    out.push_str(SVG_PAPER_RECT);
    out.push('\n');
    write_title_and_subtitle(&mut out, layout.title.as_deref(), layout.subtitle.as_deref());

    // Stage column headers
    for (sname, sr) in &layout.stage_headers {
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"var(--sc-pill-zone-bg)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_num(sr.x),
            fmt_num(sr.y),
            fmt_num(sr.w),
            fmt_num(sr.h),
        );
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(sr.x + sr.w * 0.5),
            fmt_num(sr.y + sr.h * 0.5),
            esc_xml(sname),
        );
    }

    // Horizontal layer bands
    for l in &layout.layers {
        let pal = phase_palette(l.layer.phase_color());
        let br = l.band_rect;
        let hr = l.header_rect;
        let op = if l.idx % 2 == 0 { "0.48" } else { "0.28" };
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" fill-opacity=\"{op}\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_num(br.x),
            fmt_num(br.y),
            fmt_num(br.w),
            fmt_num(br.h),
            pal.fill,
        );
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" fill-opacity=\"0.94\" stroke=\"{}\" stroke-width=\"1\"/>",
            fmt_num(hr.x),
            fmt_num(hr.y),
            fmt_num(hr.w),
            fmt_num(hr.h),
            pal.pill_fill,
            pal.tag_stroke,
        );
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"4\" height=\"{}\" rx=\"2\" fill=\"{}\"/>",
            fmt_num(hr.x + 2.0),
            fmt_num(hr.y + 6.0),
            fmt_num((hr.h - 12.0).max(8.0)),
            pal.stroke,
        );
        let lh = 14.5;
        let th = (l.label_lines.len() as f64) * lh;
        let mut ty = hr.y + (hr.h - th) * 0.5 + lh * 0.5;
        for line in &l.label_lines {
            let _ = writeln!(
                out,
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"700\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(hr.x + hr.w * 0.5 + 2.0),
                fmt_num(ty),
                esc_xml(line),
            );
            ty += lh;
        }
    }

    // Crisp dashed visibility dividers
    for d in &layout.dividers {
        let stroke = if d.accent {
            "var(--sc-tone-focal-stroke)"
        } else {
            "var(--sc-muted)"
        };
        let dash = if d.accent { "7 4" } else { "4 4" };
        let sw = if d.accent { "1.8" } else { "1.2" };
        let _ = writeln!(
            out,
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" stroke-dasharray=\"{dash}\"/>",
            fmt_num(d.x1),
            fmt_num(d.y),
            fmt_num(d.x2),
            fmt_num(d.y),
        );
        let pw = ceil4(text_width(d.label, 9.0, true, 0.04) + 18.0);
        let px = round4(d.x1 + 8.0);
        let bg = if d.accent {
            "var(--sc-tone-focal-pill)"
        } else {
            "var(--sc-pill-bg)"
        };
        let tc = if d.accent {
            "var(--sc-tone-focal-text)"
        } else {
            "var(--sc-muted)"
        };
        let _ = writeln!(
            out,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"4\" fill=\"{bg}\" stroke=\"{stroke}\" stroke-width=\"0.9\"/>",
            fmt_num(px),
            fmt_num(d.y - 8.0),
            fmt_num(pw),
        );
        let _ = writeln!(
            out,
            "<text x=\"{}\" y=\"{}\" fill=\"{tc}\" font-size=\"9\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(px + pw * 0.5),
            fmt_num(d.y),
            esc_xml(d.label),
        );
    }

    // Edges
    let corner_r = match resolved.edge_style {
        EdgeStyle::Sharp => 0.0,
        EdgeStyle::Rounded | EdgeStyle::Curved => 8.0,
    };
    for re in &layout.edges {
        let d = ortho_path(&re.pts, corner_r);
        let dash = if re.raw.dashed {
            " stroke-dasharray=\"5 3\""
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\">",
            esc_xml(&re.raw.from),
            esc_xml(&re.raw.to),
        );
        let _ = writeln!(
            out,
            "  <path class=\"edge-stroke\" d=\"{d}\" fill=\"none\" stroke=\"var(--sc-edge)\" stroke-width=\"1.5\"{dash} marker-end=\"url(#{root_id}-arrow)\"/>"
        );
        out.push_str("</g>\n");
    }

    // Nodes + fail-point badges
    for n in &layout.nodes {
        let pal = if n.raw.fail {
            tone_palette(EditorialTone::Focal)
        } else {
            phase_palette(n.raw.layer.phase_color())
        };
        let r = n.rect;
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5 + if n.raw.fail { 5.0 } else { 0.0 };
        let _ = writeln!(
            out,
            "<g class=\"node\" data-id=\"{}\" filter=\"url(#{root_id}-shadow)\">",
            esc_xml(&n.raw.id),
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
            fmt_num(r.x),
            fmt_num(r.y),
            fmt_num(r.w),
            fmt_num(r.h),
            pal.fill,
            pal.stroke,
            if n.raw.fail { "2" } else { "1.4" },
        );
        if n.raw.fail {
            let bw = 46.0;
            let bx = round4(r.x + r.w - bw - 6.0);
            let by = round4(r.y + 5.0);
            let _ = writeln!(
                out,
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"13\" rx=\"3.5\" fill=\"var(--sc-badge-fill)\" stroke=\"var(--sc-badge-stroke)\" stroke-width=\"0.9\"/>",
                fmt_num(bx),
                fmt_num(by),
                fmt_num(bw),
            );
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-badge-text)\" font-size=\"7.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">! FAIL</text>",
                fmt_num(bx + bw * 0.5),
                fmt_num(by + 6.5),
            );
        }
        let th = (n.title_lines.len() as f64) * 14.5
            + if n.sub_lines.is_empty() {
                0.0
            } else {
                3.0 + (n.sub_lines.len() as f64) * 12.0
            };
        let mut ty = cy - th * 0.5 + 7.25;
        for line in &n.title_lines {
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(cx),
                fmt_num(ty),
                pal.text,
                esc_xml(line),
            );
            ty += 14.5;
        }
        if !n.sub_lines.is_empty() {
            ty += 2.0;
            for line in &n.sub_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(cx),
                    fmt_num(ty),
                    pal.sub_text,
                    esc_xml(line),
                );
                ty += 12.0;
            }
        }
        out.push_str("</g>\n");
    }

    // Edge label pills
    for re in &layout.edges {
        if let Some(lr) = re.label_rect {
            out.push_str("<g class=\"edge-label\">\n");
            let _ = writeln!(
                out,
                "  <rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"4\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(lr.x),
                fmt_num(lr.y),
                fmt_num(lr.w),
                fmt_num(lr.h),
            );
            let lh = 12.5;
            let th = (re.label_lines.len() as f64) * lh;
            let mut ty = lr.y + (lr.h - th) * 0.5 + lh * 0.5;
            for line in &re.label_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"9.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(lr.x + lr.w * 0.5),
                    fmt_num(ty),
                    esc_xml(line),
                );
                ty += lh;
            }
            out.push_str("</g>\n");
        }
    }

    out.push_str("</svg>");
    Ok((
        BuiltSvg {
            svg: out,
            width: layout.svg_w,
            height: layout.svg_h,
        },
        layout,
    ))
}

pub fn render_service_blueprint_svg(
    doc: &ServiceBlueprintDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<BuiltSvg, String> {
    let (built, _) = render_service_blueprint_svg_inner(doc, opts, title)?;
    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", built.svg),
        width: built.width,
        height: built.height,
    })
}

pub fn render_service_blueprint_html(
    doc: &ServiceBlueprintDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    let (built, layout) = render_service_blueprint_svg_inner(doc, opts, title)?;
    let page_title = resolve_title(doc.title.as_deref(), title, "Service Blueprint");
    let fail_cnt = doc.nodes.iter().filter(|n| n.fail).count();
    let subtitle = doc
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} stages · {} touchpoints · {fail_cnt} fail points",
                layout.stage_headers.len(),
                doc.nodes.len()
            )
        });
    let metrics = vec![
        html_metric("Stages", layout.stage_headers.len(), Some("Journey columns".to_string()), false),
        html_metric("Touchpoints", doc.nodes.len(), Some(format!("{} links", doc.edges.len())), true),
        html_metric("Fail Points", fail_cnt, Some("Service bottlenecks".to_string()), fail_cnt > 0),
    ];
    let rows = doc
        .nodes
        .iter()
        .map(|n| {
            let st_name = doc
                .stages
                .get(n.stage)
                .cloned()
                .unwrap_or_else(|| format!("Stage {}", n.stage + 1));
            let risk = if n.fail {
                n.fail_note
                    .clone()
                    .unwrap_or_else(|| "Fail point".to_string())
            } else {
                "—".to_string()
            };
            vec![
                n.label.clone(),
                n.layer.label().to_string(),
                st_name,
                risk,
            ]
        })
        .collect();

    render_single_diagram_html(
        SingleDiagramHtml {
            title: page_title,
            eyebrow: "ELEGANCHART · SERVICE BLUEPRINT",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} stages · {} items · {}×{}",
                layout.stage_headers.len(),
                doc.nodes.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics,
            table_heading: "Service blueprint touchpoint matrix",
            table_headers: &["Touchpoint / Action", "Layer", "Stage", "Fail Risk"],
            table_rows: Some(rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Offline self-contained",
        },
        opts,
    )
}

pub fn build_service_blueprint_excalidraw_doc(
    doc: &ServiceBlueprintDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(opts)?;
    let layout = layout_service_blueprint(doc, &resolved, title);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut ex = ExcalidrawDoc::new(0x424c_5545_5052_494e, pal.paper.clone());

    ex.rect("bp-paper", 0.0, 0.0, layout.svg_w, layout.svg_h, &pal.paper_border, &pal.paper)
        .stroke_width(1.0);
    if let Some(ref t) = layout.title {
        ex.text("bp-title", 24.0, 16.0, layout.svg_w - 48.0, 24.0, t.clone(), 16.0, 2, "left", "top", &pal.ink, None);
    }

    for (si, (sname, sr)) in layout.stage_headers.iter().enumerate() {
        let sid = format!("bp-stage-{si}");
        let tid = format!("bp-stage-txt-{si}");
        ex.rect(sid.clone(), sr.x, sr.y, sr.w, sr.h, &pal.zone_stroke, &pal.zone_fill)
            .stroke_width(1.0)
            .bind_text(tid.clone());
        ex.text(
            tid,
            sr.x + 4.0,
            sr.y + 3.0,
            (sr.w - 8.0).max(20.0),
            (sr.h - 6.0).max(16.0),
            sname.clone(),
            11.0,
            2,
            "center",
            "middle",
            &pal.ink,
            Some(&sid),
        );
    }

    for l in &layout.layers {
        let ht = pal.phase(l.layer.phase_color());
        let br = l.band_rect;
        let hr = l.header_rect;
        ex.rect(format!("bp-band-{}", l.idx), br.x, br.y, br.w, br.h, &pal.zone_stroke, &ht.fill)
            .stroke_width(1.0)
            .opacity(if l.idx % 2 == 0 { 60 } else { 40 });
        let hid = format!("bp-hdr-{}", l.idx);
        let htid = format!("bp-hdr-txt-{}", l.idx);
        ex.rect(hid.clone(), hr.x, hr.y, hr.w, hr.h, &ht.stroke, &ht.pill_fill)
            .stroke_width(1.2)
            .bind_text(htid.clone());
        ex.text(
            htid,
            hr.x + 6.0,
            hr.y + 6.0,
            (hr.w - 12.0).max(20.0),
            (hr.h - 12.0).max(16.0),
            l.label_lines.join("\n"),
            11.0,
            2,
            "center",
            "middle",
            &pal.ink,
            Some(&hid),
        );
    }

    for (di, d) in layout.dividers.iter().enumerate() {
        let stroke = if d.accent { &pal.tone_focal.stroke } else { &pal.muted };
        ex.line(format!("bp-div-{di}"), d.x1, d.y, d.x2, d.y, stroke, if d.accent { 1.8 } else { 1.2 }, "dashed");
        ex.text(
            format!("bp-div-lbl-{di}"),
            d.x1 + 8.0,
            d.y - 8.0,
            180.0,
            16.0,
            d.label.to_string(),
            9.0,
            3,
            "left",
            "middle",
            stroke,
            None,
        );
    }

    for (ni, n) in layout.nodes.iter().enumerate() {
        let ht = if n.raw.fail {
            pal.tone(EditorialTone::Focal)
        } else {
            pal.phase(n.raw.layer.phase_color())
        };
        let r = n.rect;
        let sid = format!("bp-node-{ni}");
        let tid = format!("bp-node-txt-{ni}");
        let mut label_body = n.title_lines.join("\n");
        if n.raw.fail {
            label_body = format!("[! FAIL] {label_body}");
        }
        if !n.sub_lines.is_empty() {
            label_body = format!("{label_body}\n{}", n.sub_lines.join("\n"));
        }
        ex.rect(sid.clone(), r.x, r.y, r.w, r.h, &ht.stroke, &ht.fill)
            .stroke_width(if n.raw.fail { 2.0 } else { 1.4 })
            .bind_text(tid.clone());
        ex.text(
            tid,
            r.x + 6.0,
            r.y + 4.0,
            (r.w - 12.0).max(20.0),
            (r.h - 8.0).max(16.0),
            label_body,
            11.0,
            2,
            "center",
            "middle",
            &ht.text,
            Some(&sid),
        );
    }

    for (ei, re) in layout.edges.iter().enumerate() {
        if re.pts.len() < 2 {
            continue;
        }
        let p0 = re.pts[0];
        let rel: Vec<[f64; 2]> = re
            .pts
            .iter()
            .map(|p| [round4(p.x - p0.x), round4(p.y - p0.y)])
            .collect();
        ex.arrow(
            format!("bp-edge-{ei}"),
            p0.x,
            p0.y,
            rel,
            &pal.edge,
            1.5,
            if re.raw.dashed { "dashed" } else { "solid" },
        )
        .elbowed(true);
        if let Some(lr) = re.label_rect {
            let pid = format!("bp-pill-{ei}");
            let ptid = format!("bp-pill-txt-{ei}");
            ex.rect(pid.clone(), lr.x, lr.y, lr.w, lr.h, &pal.pill_border, &pal.pill_bg)
                .stroke_width(1.0)
                .bind_text(ptid.clone());
            ex.text(
                ptid,
                lr.x + 4.0,
                lr.y + 2.0,
                (lr.w - 8.0).max(16.0),
                (lr.h - 4.0).max(12.0),
                re.label_lines.join("\n"),
                9.5,
                2,
                "center",
                "middle",
                &pal.pill_text,
                Some(&pid),
            );
        }
    }

    Ok(ex)
}

pub fn render_service_blueprint_excalidraw(
    doc: &ServiceBlueprintDiagram,
    opts: Option<&RenderOptions>,
    title: Option<&str>,
) -> Result<String, String> {
    build_service_blueprint_excalidraw_doc(doc, opts, title)?.to_json()
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_svg(svg: &str) {
        assert!(svg.contains("<svg "), "missing <svg opening tag");
        assert!(svg.trim_end().ends_with("</svg>"), "missing </svg> closing tag");
        assert!(!svg.contains("NaN"), "SVG must not contain NaN");
        assert!(!svg.contains("Infinity"), "SVG must not contain Infinity");
    }

    fn assert_valid_excalidraw(raw: &str) {
        assert!(!raw.contains("var(--"), "Excalidraw must not contain CSS vars");
        assert!(!raw.contains("NaN"), "Excalidraw must not contain NaN");
        let v: Value = serde_json::from_str(raw).expect("valid JSON");
        assert_eq!(v["type"], "excalidraw");
        assert_eq!(v["version"], 2);
    }

    #[test]
    fn wardley_parses_dsl_and_json_roundtrips() {
        let src = r#"
wardleyMap
  title Cloud Platform Strategy
  anchor "End User" [0.95]
  component "Web Portal" [0.82, 0.60]
  component "Auth Engine" [0.65, 0.35] inertia
  component Compute [0.30, 0.72]
  evolve "Auth Engine" -> 0.68
  End User -> Web Portal
  Web Portal -> Auth Engine
  Auth Engine -.-> Compute : hosts
"#;
        let doc = parse_mermaid_wardley(src, None).expect("wardley should parse");
        assert_eq!(doc.title.as_deref(), Some("Cloud Platform Strategy"));
        assert_eq!(doc.nodes.len(), 4);
        assert!(doc.nodes[0].anchor);
        assert!(doc.nodes[2].inertia);
        assert_eq!(doc.nodes[2].evolved_to, Some(0.68));
        assert_eq!(doc.edges.len(), 3);

        let val = serde_json::to_value(&doc).unwrap();
        let rt = parse_json_wardley(&val).expect("json roundtrip");
        assert_eq!(rt.nodes.len(), 4);

        let svg = render_wardley_svg(&doc, None, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("Genesis"));
        assert!(svg.svg.contains("Commodity (+utility)"));
        assert!(svg.svg.contains("Auth Engine"));

        let html = render_wardley_html(&doc, None, None).unwrap();
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("ELEGANCHART · WARDLEY MAP"));

        let ex = render_wardley_excalidraw(&doc, None, None).unwrap();
        assert_valid_excalidraw(&ex);
    }

    #[test]
    fn event_model_parses_lanes_and_slices_and_renders() {
        let src = r#"
eventModel
  title Order Checkout Event Model
  slice "Place Order" {
    ui cart[Cart Screen]
    cmd place[PlaceOrder]
    event placed[OrderPlaced]
    view summary[Order Summary]
    auto notify[Send Receipt]
    cart -> place : submit
    place -> placed : emit
    placed -> summary : project
    placed -.-> notify : trigger
  }
"#;
        let doc = parse_mermaid_event_model(src, None).expect("event model should parse");
        assert_eq!(doc.nodes.len(), 5);
        assert_eq!(doc.edges.len(), 4);

        let val = serde_json::to_value(&doc).unwrap();
        let rt = parse_json_event_model(&val).expect("json roundtrip");
        assert_eq!(rt.nodes.len(), 5);

        let svg = render_event_model_svg(&doc, None, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("Domain Events"));
        assert!(svg.svg.contains("PlaceOrder"));

        let html = render_event_model_html(&doc, None, None).unwrap();
        assert!(html.contains("ELEGANCHART · EVENT MODELING"));

        let ex = render_event_model_excalidraw(&doc, None, None).unwrap();
        assert_valid_excalidraw(&ex);
    }

    #[test]
    fn deployment_parses_nested_zones_and_renders_via_editorial() {
        let src = r#"
deployment LR
  title Production Edge Topology
  zone "AWS VPC" {
    host "Edge Cluster" {
      artifact gw "API Gateway" [replicas:3] [port:443]
      api[Core API x2 :8080]
    }
    host "Data Tier" {
      pg[(Postgres x2 :5432)]
    }
  }
  gw --> api : gRPC :8080
  api --> pg : TLS :5432
"#;
        let doc = parse_mermaid_deployment(src, None).expect("deployment should parse");
        assert_eq!(doc.nodes.len(), 3);
        assert_eq!(doc.nodes[0].zone.as_deref(), Some("AWS VPC / Edge Cluster"));
        assert_eq!(doc.nodes[0].replicas, Some(3));
        assert_eq!(doc.nodes[0].port.as_deref(), Some("443"));
        assert_eq!(doc.nodes[1].replicas, Some(2));
        assert_eq!(doc.nodes[2].shape, Some(EditorialNodeShape::Database));

        let sec = doc.to_section();
        assert_eq!(sec.nodes[0].tag.as_deref(), Some("x3"));
        assert_eq!(sec.nodes[0].badges.as_ref().unwrap()[0], ":443");

        let val = serde_json::to_value(&doc).unwrap();
        let rt = parse_json_deployment(&val).expect("json roundtrip");
        assert_eq!(rt.nodes.len(), 3);

        let svg = render_deployment_svg(&doc, None, None).unwrap();
        assert_valid_svg(&svg.svg);
        let lower_svg = svg.svg.to_ascii_lowercase();
        assert!(lower_svg.contains("aws vpc"));
        assert!(lower_svg.contains("edge") && lower_svg.contains("cluster"));

        let html = render_deployment_html(&doc, None, None).unwrap();
        assert!(html.contains("ELEGANCHART · DEPLOYMENT TOPOLOGY"));

        let ex = render_deployment_excalidraw(&doc, None, None).unwrap();
        assert_valid_excalidraw(&ex);
    }

    #[test]
    fn pert_computes_exact_cpm_and_detects_cycles() {
        let src = r#"
pert LR
  title Launch Schedule
  task A "API Spec" 3d
  task B "Backend" 4d after A
  task C "Docs" 2d after A
  task D "Integration" 5d after B, C
"#;
        let doc = parse_mermaid_pert(src, None).expect("pert should parse");
        assert!((doc.critical_path_duration() - 12.0).abs() < 1e-6);
        assert_eq!(doc.critical_task_count(), 3);
        let c = doc.tasks.iter().find(|t| t.id == "C").unwrap();
        assert!(!c.critical);
        assert!((c.float - 2.0).abs() < 1e-6);
        assert!((c.early_start - 3.0).abs() < 1e-6);
        assert!((c.early_finish - 5.0).abs() < 1e-6);

        let sec = doc.to_section();
        let a_node = sec.nodes.iter().find(|n| n.id == "A").unwrap();
        assert_eq!(a_node.tag.as_deref(), Some("CRIT"));
        assert_eq!(a_node.sublabel.as_deref(), Some("3d · 0–3 · 0d float"));

        let val = serde_json::to_value(&doc).unwrap();
        let rt = parse_json_pert(&val).expect("json roundtrip");
        assert!((rt.critical_path_duration() - 12.0).abs() < 1e-6);

        let svg = render_pert_svg(&doc, None, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("CRIT"));

        let html = render_pert_html(&doc, None, None).unwrap();
        assert!(html.contains("ELEGANCHART · PERT / CPM SCHEDULE"));

        let ex = render_pert_excalidraw(&doc, None, None).unwrap();
        assert_valid_excalidraw(&ex);

        let cyclic = "pert\n  task A \"A\" 2d\n  task B \"B\" 3d\n  A -> B\n  B -> A\n";
        assert!(parse_mermaid_pert(cyclic, None).is_err());
    }

    #[test]
    fn service_blueprint_parses_stages_and_renders() {
        let src = r#"
serviceBlueprint
  title Clinic Visit Experience
  stage "Check-in" {
    evidence "Lobby Kiosk"
    customer c1 "Scan QR Code"
    frontstage f1 "Greet & Verify ID"
    backstage b1 "Pull Patient Record"
    support s1 "EHR Database"
    fail f1
  }
  stage "Consult" {
    evidence "Exam Room"
    customer c2 "Describe Symptoms"
    frontstage f2 "Doctor Exam"
    backstage b2 "Update Chart"
    support s2 "Lab Ordering API"
  }
  c1 -> f1 : check-in
  f1 -> b1 : lookup
  b1 -> s1 : query
  c2 -> f2 : consult
"#;
        let doc = parse_mermaid_service_blueprint(src, None).expect("blueprint should parse");
        assert_eq!(doc.stages.len(), 2);
        assert_eq!(doc.nodes.len(), 10);
        let f1 = doc.nodes.iter().find(|n| n.id == "f1").unwrap();
        assert!(f1.fail);

        let val = serde_json::to_value(&doc).unwrap();
        let rt = parse_json_service_blueprint(&val).expect("json roundtrip");
        assert_eq!(rt.nodes.len(), 10);

        let svg = render_service_blueprint_svg(&doc, None, None).unwrap();
        assert_valid_svg(&svg.svg);
        assert!(svg.svg.contains("Line of Interaction"));
        assert!(svg.svg.contains("Line of Visibility"));
        assert!(svg.svg.contains("Line of Internal Interaction"));
        assert!(svg.svg.contains("! FAIL"));

        let html = render_service_blueprint_html(&doc, None, None).unwrap();
        assert!(html.contains("ELEGANCHART · SERVICE BLUEPRINT"));

        let ex = render_service_blueprint_excalidraw(&doc, None, None).unwrap();
        assert_valid_excalidraw(&ex);
    }

    #[test]
    fn deployment_editorial_focus_promotes_primary_node_to_focal() {
        let src = r#"
deployment LR
  title Multi-Region
  zone "VPC" {
    artifact gw "Gateway"
    api[Orders]
    pg[(Ledger)]
  }
  gw --> api : gRPC
  api --> pg : SQL
"#;
        let doc = parse_mermaid_deployment(src, None).expect("deployment should parse");
        let opts = RenderOptions {
            preset: Some("editorial-focus".to_string()),
            ..Default::default()
        };
        let built = render_deployment_svg(&doc, Some(&opts), None).unwrap();
        assert_valid_svg(&built.svg);
        let body = built.svg.split("</style>").nth(1).unwrap_or("");
        assert!(body.contains("--sc-tone-focal"));
    }
}
