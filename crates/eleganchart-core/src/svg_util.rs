use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use crate::editorial::geometry::{esc_xml, fmt_num, FONT_MONO, FONT_SANS};
use crate::editorial::theme::{
    base_theme_var_index, emit_base_theme_css, BASE_THEME_CSS_MARKER,
};
use crate::profiles::ThemeMode;

static NEXT_SVG_SEQ: AtomicUsize = AtomicUsize::new(1);

pub(crate) fn next_svg_seq() -> usize {
    NEXT_SVG_SEQ.fetch_add(1, Ordering::Relaxed)
}

pub(crate) const SVG_PAPER_RECT: &str = "<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>";

pub(crate) fn push_dot_grid_pattern(out: &mut Vec<String>, prefix: &str, opacity: &str) {
    out.push(format!(
        "  <pattern id=\"{prefix}grid\" width=\"20\" height=\"20\" patternUnits=\"userSpaceOnUse\"><circle cx=\"1\" cy=\"1\" r=\"0.85\" fill=\"var(--sc-grid)\" opacity=\"{opacity}\"/></pattern>"
    ));
}

pub(crate) fn write_dot_grid_pattern(out: &mut String, prefix: &str, opacity: &str) {
    let _ = writeln!(
        out,
        "  <pattern id=\"{prefix}grid\" width=\"20\" height=\"20\" patternUnits=\"userSpaceOnUse\"><circle cx=\"1\" cy=\"1\" r=\"0.85\" fill=\"var(--sc-grid)\" opacity=\"{opacity}\"/></pattern>"
    );
}

pub(crate) struct SvgHeaderSpec<'a> {
    pub xml_decl: bool,
    pub root_id: &'a str,
    pub title_id: &'a str,
    pub desc_id: &'a str,
    pub theme: ThemeMode,
    pub width: f64,
    pub height: f64,
    pub extra_style: Option<&'a str>,
    pub title: &'a str,
    pub desc: &'a str,
    pub css: &'a str,
}

fn write_svg_open_tag(out: &mut String, spec: &SvgHeaderSpec<'_>) {
    let w_s = fmt_num(spec.width);
    let h_s = fmt_num(spec.height);
    let theme_attr = spec.theme.data_theme_attr();
    let _ = write!(
        out,
        "<svg id=\"{}\"{theme_attr} viewBox=\"0 0 {w_s} {h_s}\" width=\"{w_s}\" height=\"{h_s}\" style=\"min-width:min(100%,{w_s}px)",
        esc_xml(spec.root_id)
    );
    if let Some(extra) = spec.extra_style {
        out.push(';');
        out.push_str(extra);
    }
    let _ = write!(
        out,
        "\" xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"{} {}\">",
        esc_xml(spec.title_id),
        esc_xml(spec.desc_id),
    );
}

fn format_svg_open_tag(spec: &SvgHeaderSpec<'_>) -> String {
    let mut s = String::with_capacity(192);
    write_svg_open_tag(&mut s, spec);
    s
}

pub(crate) fn write_svg_preamble(out: &mut String, spec: &SvgHeaderSpec<'_>) {
    if spec.xml_decl {
        out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    }
    write_svg_open_tag(out, spec);
    let _ = writeln!(
        out,
        "\n<title id=\"{}\">{}</title>",
        esc_xml(spec.title_id),
        esc_xml(spec.title),
    );
    let _ = writeln!(
        out,
        "<desc id=\"{}\">{}</desc>",
        esc_xml(spec.desc_id),
        esc_xml(spec.desc),
    );
    out.push_str("<defs>\n  <style>");
    out.push_str(spec.css);
    out.push_str("</style>\n");
}

pub(crate) fn push_svg_preamble(out: &mut Vec<String>, spec: &SvgHeaderSpec<'_>) {
    if spec.xml_decl {
        out.push("<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_string());
    }
    out.push(format_svg_open_tag(spec));
    out.push(format!(
        "<title id=\"{}\">{}</title>",
        esc_xml(spec.title_id),
        esc_xml(spec.title),
    ));
    out.push(format!(
        "<desc id=\"{}\">{}</desc>",
        esc_xml(spec.desc_id),
        esc_xml(spec.desc),
    ));
    out.push("<defs>".to_string());
    out.push(format!("  <style>{}</style>", spec.css));
}

fn find_matching_brace(s: &str, open_idx: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut quote: Option<u8> = None;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'{' => depth += 1,
                b'}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

struct LiveVars<'a> {
    mask: u128,
    extra: Vec<&'a str>,
}

impl<'a> LiveVars<'a> {
    fn new() -> Self {
        let mut mask = 0u128;
        for core in [
            "--sc-paper",
            "--sc-ink",
            "--sc-muted",
            "--sc-accent",
            "--sc-phase-blue-stroke",
        ] {
            if let Some(idx) = base_theme_var_index(core) {
                mask |= 1u128 << idx;
            }
        }
        Self {
            mask,
            extra: Vec::new(),
        }
    }

    fn total_len(&self) -> usize {
        (self.mask.count_ones() as usize) + self.extra.len()
    }

    #[inline]
    fn insert(&mut self, tok: &'a str) {
        if let Some(idx) = base_theme_var_index(tok) {
            self.mask |= 1u128 << idx;
        } else if !tok.is_empty() && !self.extra.contains(&tok) {
            self.extra.push(tok);
        }
    }

    #[inline]
    fn contains(&self, tok: &str) -> bool {
        if let Some(idx) = base_theme_var_index(tok) {
            (self.mask & (1u128 << idx)) != 0
        } else {
            self.extra.contains(&tok)
        }
    }
}

#[inline]
fn push_unique_str<'a>(out: &mut Vec<&'a str>, tok: &'a str) {
    if !tok.is_empty() && !out.contains(&tok) {
        out.push(tok);
    }
}

fn scan_sc_tokens<'a>(s: &'a str, out: &mut LiveVars<'a>) {
    let mut rest = s;
    while let Some(pos) = rest.find("--sc-") {
        let candidate = &rest[pos..];
        let end = candidate.as_bytes()[5..]
            .iter()
            .position(|&b| !(b.is_ascii_alphanumeric() || b == b'-'))
            .map_or(candidate.len(), |p| 5 + p);
        if end > 5 {
            out.insert(&candidate[..end]);
        }
        rest = &candidate[end..];
    }
}

fn scan_url_refs<'a>(s: &'a str, used_ids: &mut Vec<&'a str>) {
    let mut rest = s;
    while let Some(pos) = rest.find("url(#") {
        let after = &rest[pos + 5..];
        let Some(end) = after.find(')') else { break };
        push_unique_str(used_ids, &after[..end]);
        rest = &after[end + 1..];
    }
}

fn push_replaced_prefix(out: &mut String, s: &str, pat: &str, repl: &str) {
    if pat.is_empty() || pat == repl || !s.contains(pat) {
        out.push_str(s);
        return;
    }
    let mut rest = s;
    while let Some(pos) = rest.find(pat) {
        out.push_str(&rest[..pos]);
        out.push_str(repl);
        rest = &rest[pos + pat.len()..];
    }
    out.push_str(rest);
}

#[inline]
fn push_id_rewritten(
    out: &mut String,
    id: &str,
    rewrite: Option<(&str, &str, &str)>,
) {
    if let Some((old_root, old_base, new_id)) = rewrite {
        if let Some(rest) = id.strip_prefix(old_root) {
            out.push_str(new_id);
            out.push_str(rest);
            return;
        }
        if !old_base.is_empty() {
            if let Some(rest) = id.strip_prefix(old_base) {
                out.push_str(new_id);
                out.push_str(rest);
                return;
            }
        }
    }
    out.push_str(id);
}

fn push_head_compacted(
    out: &mut String,
    head: &str,
    rewrite: Option<(&str, &str, &str)>,
) {
    let bytes = head.as_bytes();
    let mut pos = 0usize;
    while let Some(rel_lt) = head[pos..].find('<') {
        let lt = pos + rel_lt;
        if lt > pos {
            let between = &head[pos..lt];
            if !(pos > 0 && bytes[pos - 1] == b'>' && between.bytes().all(|b| b.is_ascii_whitespace())) {
                out.push_str(between);
            }
        }
        let Some(rel_gt) = head[lt..].find('>') else {
            out.push_str(&head[lt..]);
            return;
        };
        let gt = lt + rel_gt;
        let tag = &head[lt..=gt];
        if let Some((old_root, _, new_id)) = rewrite {
            push_replaced_prefix(out, tag, old_root, new_id);
        } else {
            out.push_str(tag);
        }
        pos = gt + 1;
    }
    if pos < head.len() {
        out.push_str(&head[pos..]);
    }
}

fn push_trimmed_inter_tag(out: &mut String, s: &str) {
    let bytes = s.as_bytes();
    let mut chunk_start = 0usize;
    let mut pos = 0usize;
    while let Some(rel_gt) = s[pos..].find('>') {
        let gt = pos + rel_gt;
        let mut j = gt + 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j > gt + 1 && j < bytes.len() && bytes[j] == b'<' {
            out.push_str(&s[chunk_start..=gt]);
            chunk_start = j;
            pos = j;
        } else {
            pos = gt + 1;
        }
    }
    if chunk_start < s.len() {
        out.push_str(&s[chunk_start..]);
    }
}

fn font_consts() -> &'static (&'static str, &'static str) {
    static FONTS: OnceLock<(&'static str, &'static str)> = OnceLock::new();
    FONTS.get_or_init(|| (FONT_SANS, FONT_MONO))
}

#[inline]
fn is_path_sep_token(b: u8) -> bool {
    matches!(
        b,
        b'M' | b'L'
            | b'C'
            | b'Q'
            | b'H'
            | b'V'
            | b'S'
            | b'T'
            | b'A'
            | b'Z'
            | b'm'
            | b'l'
            | b'c'
            | b'q'
            | b'h'
            | b'v'
            | b's'
            | b't'
            | b'a'
            | b'z'
            | b','
    )
}

fn push_compacted_path_d(out: &mut String, d: &str) {
    let bytes = d.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut end = bytes.len();
    while end > i && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    let mut prev: u8 = 0;
    while i < end {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            while i < end && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < end && prev != 0 && !is_path_sep_token(prev) && !is_path_sep_token(bytes[i]) {
                out.push(' ');
                prev = b' ';
            }
            continue;
        }
        let seg_start = i;
        i += 1;
        while i < end && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut tok = &d[seg_start..i];
        if tok.ends_with(".0") && tok.len() >= 3 {
            let prefix = &tok.as_bytes()[..tok.len() - 2];
            let num_body = prefix.strip_prefix(b"-").unwrap_or(prefix);
            if !num_body.is_empty() && num_body.iter().all(u8::is_ascii_digit) {
                tok = &tok[..tok.len() - 2];
            }
        }
        out.push_str(tok);
        prev = tok.as_bytes()[tok.len() - 1];
    }
}

const C_SANS: u64 = 1 << 0;
const C_FM: u64 = 1 << 1;
const C_TC: u64 = 1 << 2;
const C_TM: u64 = 1 << 3;
const C_BC: u64 = 1 << 4;
const C_CI: u64 = 1 << 5;
const C_CM: u64 = 1 << 6;
const C_CP: u64 = 1 << 7;
const C_W5: u64 = 1 << 8;
const C_W6: u64 = 1 << 9;
const C_W7: u64 = 1 << 10;
const C_S9: u64 = 1 << 11;
const C_S10: u64 = 1 << 12;
const C_S11: u64 = 1 << 13;
const C_S12: u64 = 1 << 14;
const C_FN: u64 = 1 << 15;
const C_SR: u64 = 1 << 16;
const C_SW1: u64 = 1 << 17;
const C_SB: u64 = 1 << 18;
const C_SZ: u64 = 1 << 19;
const C_SP: u64 = 1 << 20;
const C_SW2: u64 = 1 << 21;
const C_SW5: u64 = 1 << 22;
const C_S100: u64 = 1 << 23;
const C_S13: u64 = 1 << 24;
const C_TE: u64 = 1 << 25;
const C_SW9: u64 = 1 << 26;
const C_SW4: u64 = 1 << 27;
const C_S115: u64 = 1 << 28;
const C_SG: u64 = 1 << 29;
const C_SPB: u64 = 1 << 30;
const C_FPB: u64 = 1 << 31;
const C_SE: u64 = 1 << 32;
const C_SW3: u64 = 1 << 33;
const C_SW6: u64 = 1 << 34;
const C_ZF: u64 = 1 << 35;
const C_DF: u64 = 1 << 36;
const C_DS: u64 = 1 << 37;
const C_BF: u64 = 1 << 38;
const C_BS: u64 = 1 << 39;
const C_TF: u64 = 1 << 40;
const C_TS: u64 = 1 << 41;
const C_PF: u64 = 1 << 42;
const C_PS: u64 = 1 << 43;
const C_OF: u64 = 1 << 44;
const C_OS: u64 = 1 << 45;

fn append_class_names(out: &mut String, mask: u64, existing: Option<&str>) {
    let bits = mask & !C_SANS;
    if bits == 0 && existing.is_none() {
        return;
    }
    out.push_str(" class=\"");
    let mut first = true;
    if let Some(ex) = existing {
        if !ex.is_empty() {
            out.push_str(ex);
            first = false;
        }
    }
    const MAP: &[(u64, &str)] = &[
        (C_FM, "fm"),
        (C_TC, "tc"),
        (C_TM, "tm"),
        (C_TE, "te"),
        (C_BC, "bc"),
        (C_CI, "ci"),
        (C_CM, "cm"),
        (C_CP, "cp"),
        (C_W5, "w5"),
        (C_W6, "w6"),
        (C_W7, "w7"),
        (C_S9, "s9"),
        (C_S10, "s10"),
        (C_S11, "s11"),
        (C_S115, "s115"),
        (C_S12, "s12"),
        (C_S100, "s100"),
        (C_S13, "s13"),
        (C_FN, "fn"),
        (C_FPB, "fpb"),
        (C_ZF, "zf"),
        (C_DF, "df"),
        (C_BF, "bf"),
        (C_TF, "tf"),
        (C_PF, "pf"),
        (C_OF, "of"),
        (C_SR, "sr"),
        (C_SW9, "sw9"),
        (C_SW1, "sw1"),
        (C_SW2, "sw2"),
        (C_SW3, "sw3"),
        (C_SW4, "sw4"),
        (C_SW5, "sw5"),
        (C_SW6, "sw6"),
        (C_SB, "sb"),
        (C_SZ, "sz"),
        (C_SP, "sp"),
        (C_SG, "sg"),
        (C_SPB, "spb"),
        (C_SE, "se"),
        (C_DS, "ds"),
        (C_BS, "bs"),
        (C_TS, "ts"),
        (C_PS, "ps"),
        (C_OS, "os"),
    ];
    for &(bit, name) in MAP {
        if (bits & bit) != 0 {
            if !first {
                out.push(' ');
            }
            out.push_str(name);
            first = false;
        }
    }
    out.push('"');
}

fn prune_defs_items_by_ids<'a>(
    defs_items: &'a str,
    used_ids: &[&'a str],
    rewrite: Option<(&str, &str, &str)>,
    out: &mut String,
) {
    let mut pos = 0usize;
    while let Some(rel_lt) = defs_items[pos..].find('<') {
        let lt = pos + rel_lt;
        let Some(rel_gt) = defs_items[lt..].find('>') else {
            out.push_str(&defs_items[lt..]);
            break;
        };
        let gt = lt + rel_gt;
        let tag_slice = &defs_items[lt + 1..gt];
        let tag_name = tag_slice
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        let self_closing = tag_slice.ends_with('/');
        let elem_end = if self_closing {
            gt + 1
        } else {
            let close_pat_len = 3 + tag_name.len();
            let mut search = gt + 1;
            let mut found_end = None;
            while let Some(rel_c) = defs_items[search..].find("</") {
                let c_pos = search + rel_c;
                if defs_items[c_pos + 2..].starts_with(tag_name)
                    && defs_items.as_bytes().get(c_pos + 2 + tag_name.len()) == Some(&b'>')
                {
                    found_end = Some(c_pos + close_pat_len);
                    break;
                }
                search = c_pos + 2;
            }
            match found_end {
                Some(e) => e,
                None => {
                    out.push_str(&defs_items[lt..]);
                    break;
                }
            }
        };
        let prunable = matches!(
            tag_name,
            "marker" | "filter" | "pattern" | "clipPath" | "linearGradient" | "radialGradient"
        );
        let id_bounds = defs_items[lt..gt].find(" id=\"").and_then(|id_pos| {
            let s = lt + id_pos + 5;
            defs_items[s..gt].find('"').map(|q| (s, s + q))
        });
        let keep = if !prunable {
            true
        } else if let Some((s, e)) = id_bounds {
            let id = &defs_items[s..e];
            used_ids.contains(&id)
        } else {
            true
        };
        if keep {
            if let (Some((s, e)), Some(rw)) = (id_bounds, rewrite) {
                push_trimmed_inter_tag(out, &defs_items[lt..s]);
                push_id_rewritten(out, &defs_items[s..e], Some(rw));
                push_trimmed_inter_tag(out, &defs_items[e..elem_end]);
            } else {
                push_trimmed_inter_tag(out, &defs_items[lt..elem_end]);
            }
        }
        pos = elem_end;
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum ElemKind {
    Text,
    Path,
    Shape,
    Other,
}

#[inline]
fn classify_tag(tag_after_lt: &[u8]) -> (ElemKind, usize) {
    if tag_after_lt.is_empty() || tag_after_lt[0] == b'/' || tag_after_lt[0] == b'!' || tag_after_lt[0] == b'?' {
        return (ElemKind::Other, 0);
    }
    let mut name_end = 0usize;
    while name_end < tag_after_lt.len()
        && !tag_after_lt[name_end].is_ascii_whitespace()
        && tag_after_lt[name_end] != b'/'
    {
        name_end += 1;
    }
    let kind = match &tag_after_lt[..name_end] {
        b"text" => ElemKind::Text,
        b"path" => ElemKind::Path,
        b"rect" | b"line" | b"circle" | b"polygon" | b"polyline" => ElemKind::Shape,
        _ => ElemKind::Other,
    };
    (kind, name_end)
}

fn compact_body_single_pass<'a>(
    body: &'a str,
    live_vars: &mut LiveVars<'a>,
    used_ids: &mut Vec<&'a str>,
    rewrite: Option<(&str, &str, &str)>,
) -> (String, u64, bool) {
    let &(font_sans, font_mono) = font_consts();
    let mut all_mask = 0u64;
    let mut has_edge_class = false;
    let mut out = String::with_capacity((body.len() * 3) / 4 + 64);
    let bytes = body.as_bytes();
    let mut pos = 0usize;

    while let Some(rel_lt) = body[pos..].find('<') {
        let lt = pos + rel_lt;
        if lt > pos {
            let between = &body[pos..lt];
            if !(pos > 0 && bytes[pos - 1] == b'>' && between.bytes().all(|b| b.is_ascii_whitespace())) {
                out.push_str(between);
            }
        }
        let Some(rel_gt) = body[lt..].find('>') else {
            out.push_str(&body[lt..]);
            return (out, all_mask, has_edge_class);
        };
        let gt = lt + rel_gt;
        let tag = &body[lt..gt];
        let tb = tag.as_bytes();
        if tb.len() >= 2 && tb[1] == b'/' {
            out.push_str(tag);
            out.push('>');
            pos = gt + 1;
            continue;
        }
        let (kind, name_len) = classify_tag(&tb[1..]);

        if kind == ElemKind::Other {
            if !has_edge_class && tag.starts_with("<g ") && tag.contains("class=\"edge") {
                has_edge_class = true;
            }
            let has_hash = tb.contains(&b'#');
            if has_hash {
                scan_url_refs(tag, used_ids);
            }
            if tag.contains("--sc-") {
                scan_sc_tokens(tag, live_vars);
            }
            let raw_tag = tag.strip_suffix(" /").map_or(tag, |t| t);
            if has_hash {
                if let Some((old_root, old_base, new_id)) = rewrite {
                    let mut r = raw_tag;
                    while let Some(u_pos) = r.find("url(#") {
                        out.push_str(&r[..u_pos + 5]);
                        let after = &r[u_pos + 5..];
                        if let Some(c_pos) = after.find(')') {
                            push_id_rewritten(&mut out, &after[..c_pos], Some((old_root, old_base, new_id)));
                            out.push(')');
                            r = &after[c_pos + 1..];
                        } else {
                            out.push_str(after);
                            r = "";
                            break;
                        }
                    }
                    out.push_str(r);
                } else {
                    out.push_str(raw_tag);
                }
            } else {
                out.push_str(raw_tag);
            }
            if raw_tag.len() < tag.len() {
                out.push('/');
            }
            out.push('>');
            pos = gt + 1;
            continue;
        }

        let mut k = 1 + name_len;
        let mut end = tb.len();
        let mut self_close = false;
        while end > k && tb[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        if end > k && tb[end - 1] == b'/' {
            self_close = true;
            end -= 1;
            while end > k && tb[end - 1].is_ascii_whitespace() {
                end -= 1;
            }
        }

        out.push_str(&tag[..k]);
        let mut tag_mask = 0u64;
        let mut existing_cls: Option<&'a str> = None;
        let mut saw_ta_mid = false;
        let mut saw_db_cen = false;

        while k < end {
            while k < end && tb[k].is_ascii_whitespace() {
                k += 1;
            }
            if k >= end {
                break;
            }
            let attr_start = k;
            while k < end && tb[k] != b'=' && !tb[k].is_ascii_whitespace() {
                k += 1;
            }
            if k >= end || tb[k] != b'=' {
                out.push(' ');
                out.push_str(&tag[attr_start..end]);
                break;
            }
            let name = &tag[attr_start..k];
            k += 1;
            if k >= end || (tb[k] != b'"' && tb[k] != b'\'') {
                out.push(' ');
                out.push_str(&tag[attr_start..end]);
                break;
            }
            let q = tb[k];
            k += 1;
            let val_start = k;
            while k < end && tb[k] != q {
                k += 1;
            }
            let val_end = k;
            if k < end {
                k += 1;
            }
            let val = &tag[val_start..val_end];
            let vbytes = val.as_bytes();
            let v0 = vbytes.first().copied().unwrap_or(0);

            if matches!(
                name,
                "x" | "y" | "r" | "cx" | "cy" | "x1" | "y1" | "x2" | "y2" | "width" | "height"
                    | "dx" | "dy" | "points" | "transform"
            ) || name.starts_with("data-")
            {
                out.push(' ');
                out.push_str(name);
                out.push('=');
                out.push(q as char);
                out.push_str(val);
                out.push(q as char);
                continue;
            }
            if kind == ElemKind::Shape && (name == "rx" || name == "ry") {
                if val == "0" {
                    continue;
                }
                out.push(' ');
                out.push_str(name);
                out.push('=');
                out.push(q as char);
                out.push_str(val);
                out.push(q as char);
                continue;
            }
            if matches!(name, "opacity" | "fill-opacity" | "stroke-opacity") {
                if val == "1" {
                    continue;
                }
                out.push(' ');
                out.push_str(name);
                out.push('=');
                out.push(q as char);
                out.push_str(val);
                out.push(q as char);
                continue;
            }

            if v0 == b'u' && val.starts_with("url(#") && val.ends_with(')') {
                let id_ref = &val[5..val.len() - 1];
                push_unique_str(used_ids, id_ref);
                out.push(' ');
                out.push_str(name);
                out.push('=');
                out.push(q as char);
                out.push_str("url(#");
                push_id_rewritten(&mut out, id_ref, rewrite);
                out.push(')');
                out.push(q as char);
                continue;
            } else if v0 == b'#' && (name == "href" || name == "xlink:href") {
                let id_ref = &val[1..];
                push_unique_str(used_ids, id_ref);
                out.push(' ');
                out.push_str(name);
                out.push('=');
                out.push(q as char);
                out.push('#');
                push_id_rewritten(&mut out, id_ref, rewrite);
                out.push(q as char);
                continue;
            }

            if name == "class" {
                existing_cls = Some(val);
                continue;
            }

            match kind {
                ElemKind::Text => match name {
                    "font-family" => {
                        if val == font_sans {
                            all_mask |= C_SANS;
                            continue;
                        } else if val == font_mono {
                            tag_mask |= C_FM;
                            continue;
                        }
                    }
                    "text-anchor" => match val {
                        "middle" => {
                            saw_ta_mid = true;
                            continue;
                        }
                        "end" => {
                            tag_mask |= C_TE;
                            continue;
                        }
                        _ => {}
                    },
                    "dominant-baseline" if val == "central" => {
                        saw_db_cen = true;
                        continue;
                    }
                    "fill" if v0 == b'v' => match val {
                        "var(--sc-ink)" => {
                            tag_mask |= C_CI;
                            live_vars.insert("--sc-ink");
                            continue;
                        }
                        "var(--sc-muted)" => {
                            tag_mask |= C_CM;
                            live_vars.insert("--sc-muted");
                            continue;
                        }
                        "var(--sc-pill-text)" => {
                            tag_mask |= C_CP;
                            live_vars.insert("--sc-pill-text");
                            continue;
                        }
                        _ => {}
                    },
                    "font-weight" => match val {
                        "500" => {
                            tag_mask |= C_W5;
                            continue;
                        }
                        "600" => {
                            tag_mask |= C_W6;
                            continue;
                        }
                        "700" => {
                            tag_mask |= C_W7;
                            continue;
                        }
                        _ => {}
                    },
                    "font-size" => match val {
                        "9.5" => {
                            tag_mask |= C_S9;
                            continue;
                        }
                        "10" => {
                            tag_mask |= C_S100;
                            continue;
                        }
                        "10.5" => {
                            tag_mask |= C_S10;
                            continue;
                        }
                        "11" => {
                            tag_mask |= C_S11;
                            continue;
                        }
                        "11.5" => {
                            tag_mask |= C_S115;
                            continue;
                        }
                        "12" => {
                            tag_mask |= C_S12;
                            continue;
                        }
                        "13" => {
                            tag_mask |= C_S13;
                            continue;
                        }
                        _ => {}
                    },
                    _ => {}
                },
                ElemKind::Path | ElemKind::Shape => match name {
                    "d" if kind == ElemKind::Path => {
                        out.push_str(" d=\"");
                        push_compacted_path_d(&mut out, val);
                        out.push('"');
                        continue;
                    }
                    "fill" => match val {
                        "none" => {
                            tag_mask |= C_FN;
                            continue;
                        }
                        "var(--sc-pill-bg)" => {
                            tag_mask |= C_FPB;
                            live_vars.insert("--sc-pill-bg");
                            continue;
                        }
                        "var(--sc-zone-fill)" => {
                            tag_mask |= C_ZF;
                            live_vars.insert("--sc-zone-fill");
                            continue;
                        }
                        "var(--sc-tone-default-fill)" => {
                            tag_mask |= C_DF;
                            live_vars.insert("--sc-tone-default-fill");
                            continue;
                        }
                        "var(--sc-phase-blue-fill)" => {
                            tag_mask |= C_BF;
                            live_vars.insert("--sc-phase-blue-fill");
                            continue;
                        }
                        "var(--sc-phase-teal-fill)" => {
                            tag_mask |= C_TF;
                            live_vars.insert("--sc-phase-teal-fill");
                            continue;
                        }
                        "var(--sc-phase-purple-fill)" => {
                            tag_mask |= C_PF;
                            live_vars.insert("--sc-phase-purple-fill");
                            continue;
                        }
                        "var(--sc-phase-orange-fill)" => {
                            tag_mask |= C_OF;
                            live_vars.insert("--sc-phase-orange-fill");
                            continue;
                        }
                        _ => {}
                    },
                    "stroke-linecap" if val == "round" => {
                        tag_mask |= C_SR;
                        continue;
                    }
                    "stroke-width" => match val {
                        "0.9" => {
                            tag_mask |= C_SW9;
                            continue;
                        }
                        "1" => {
                            tag_mask |= C_SW1;
                            continue;
                        }
                        "1.2" => {
                            tag_mask |= C_SW2;
                            continue;
                        }
                        "1.3" => {
                            tag_mask |= C_SW3;
                            continue;
                        }
                        "1.4" => {
                            tag_mask |= C_SW4;
                            continue;
                        }
                        "1.5" => {
                            tag_mask |= C_SW5;
                            continue;
                        }
                        "1.6" => {
                            tag_mask |= C_SW6;
                            continue;
                        }
                        _ => {}
                    },
                    "stroke" if v0 == b'v' => match val {
                        "var(--sc-paper-border)" => {
                            tag_mask |= C_SB;
                            live_vars.insert("--sc-paper-border");
                            continue;
                        }
                        "var(--sc-zone-stroke)" => {
                            tag_mask |= C_SZ;
                            live_vars.insert("--sc-zone-stroke");
                            continue;
                        }
                        "var(--sc-paper)" => {
                            tag_mask |= C_SP;
                            live_vars.insert("--sc-paper");
                            continue;
                        }
                        "var(--sc-grid)" => {
                            tag_mask |= C_SG;
                            live_vars.insert("--sc-grid");
                            continue;
                        }
                        "var(--sc-pill-border)" => {
                            tag_mask |= C_SPB;
                            live_vars.insert("--sc-pill-border");
                            continue;
                        }
                        "var(--sc-edge)" => {
                            tag_mask |= C_SE;
                            live_vars.insert("--sc-edge");
                            continue;
                        }
                        "var(--sc-tone-default-stroke)" => {
                            tag_mask |= C_DS;
                            live_vars.insert("--sc-tone-default-stroke");
                            continue;
                        }
                        "var(--sc-phase-blue-stroke)" => {
                            tag_mask |= C_BS;
                            live_vars.insert("--sc-phase-blue-stroke");
                            continue;
                        }
                        "var(--sc-phase-teal-stroke)" => {
                            tag_mask |= C_TS;
                            live_vars.insert("--sc-phase-teal-stroke");
                            continue;
                        }
                        "var(--sc-phase-purple-stroke)" => {
                            tag_mask |= C_PS;
                            live_vars.insert("--sc-phase-purple-stroke");
                            continue;
                        }
                        "var(--sc-phase-orange-stroke)" => {
                            tag_mask |= C_OS;
                            live_vars.insert("--sc-phase-orange-stroke");
                            continue;
                        }
                        _ => {}
                    },
                    _ => {}
                },
                ElemKind::Other => unreachable!(),
            }

            if v0 == b'v' && val.contains("--sc-") {
                scan_sc_tokens(val, live_vars);
            } else if vbytes.len() > 8 && vbytes.contains(&b'-') && val.contains("--sc-") {
                scan_sc_tokens(val, live_vars);
            }
            out.push(' ');
            out.push_str(name);
            out.push('=');
            out.push(q as char);
            out.push_str(val);
            out.push(q as char);
        }

        if saw_ta_mid && saw_db_cen {
            tag_mask |= C_TC;
        } else if saw_ta_mid {
            tag_mask |= C_TM;
        } else if saw_db_cen {
            tag_mask |= C_BC;
        }
        all_mask |= tag_mask;
        append_class_names(&mut out, tag_mask, existing_cls);
        if self_close {
            out.push('/');
        }
        out.push('>');
        pos = gt + 1;
    }
    if pos < body.len() {
        out.push_str(&body[pos..]);
    }
    (out, all_mask, has_edge_class)
}

fn push_compact_css_val(out: &mut String, val: &str) {
    match val {
        "#ffffff" | "#FFFFFF" => {
            out.push_str("#fff");
            return;
        }
        "#000000" => {
            out.push_str("#000");
            return;
        }
        _ => {}
    }
    if val.contains(",0.") {
        let mut rest = val;
        while let Some(pos) = rest.find(",0.") {
            out.push_str(&rest[..pos]);
            out.push_str(",.");
            rest = &rest[pos + 3..];
        }
        out.push_str(rest);
    } else {
        out.push_str(val);
    }
}

fn selector_kept_for_theme<'a>(
    header: &'a str,
    is_theme_var_rule: bool,
    root_id: &str,
    theme: ThemeMode,
    buf: &mut String,
) -> Option<&'a str> {
    if theme == ThemeMode::Auto && !header.contains(", ") {
        return Some(header);
    }
    buf.clear();
    for s in header.split(',').map(str::trim) {
        if s.is_empty() {
            continue;
        }
        let keep = match theme {
            ThemeMode::Light => !s.contains("[data-theme=\"dark\"]"),
            ThemeMode::Dark => {
                if s.contains("[data-theme=\"light\"]") {
                    false
                } else if is_theme_var_rule && !s.contains("[data-theme=\"dark\"]") {
                    let after_hash = s.strip_prefix('#').unwrap_or("");
                    after_hash == root_id
                        || (after_hash.starts_with(root_id)
                            && after_hash.as_bytes().get(root_id.len()) == Some(&b':'))
                } else {
                    true
                }
            }
            ThemeMode::Auto => true,
        };
        if keep {
            if !buf.is_empty() {
                buf.push(',');
            }
            buf.push_str(s);
        }
    }
    if buf.is_empty() {
        None
    } else {
        Some("")
    }
}

fn collect_css_live_vars<'a>(
    css: &'a str,
    root_id: &str,
    theme: ThemeMode,
    live_vars: &mut LiveVars<'a>,
    sel_buf: &mut String,
    pass: u8,
) {
    let bytes = css.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let Some(rel_open) = css[i..].find('{') else {
            break;
        };
        let header = css[i..i + rel_open].trim();
        let abs_open = i + rel_open;
        let Some(abs_close) = find_matching_brace(css, abs_open) else {
            break;
        };
        let body = &css[abs_open + 1..abs_close];
        i = abs_close + 1;

        if header.starts_with('@') {
            if header.starts_with("@media")
                && header.contains("prefers-color-scheme")
                && theme == ThemeMode::Auto
            {
                collect_css_live_vars(body, root_id, theme, live_vars, sel_buf, pass);
            }
            continue;
        }
        if selector_kept_for_theme(header, body.contains("--sc-"), root_id, theme, sel_buf).is_none()
        {
            continue;
        }
        if !body.contains("--sc-") {
            continue;
        }
        let mut s_pos = 0usize;
        let bbytes = body.as_bytes();
        let mut depth = 0usize;
        let mut quote: Option<u8> = None;
        let mut idx = 0usize;
        while idx <= bbytes.len() {
            let at_end = idx == bbytes.len();
            let split = if at_end {
                true
            } else {
                let b = bbytes[idx];
                if let Some(q) = quote {
                    if b == b'\\' {
                        idx += 2;
                        continue;
                    }
                    if b == q {
                        quote = None;
                    }
                    false
                } else {
                    match b {
                        b'"' | b'\'' => {
                            quote = Some(b);
                            false
                        }
                        b'(' => {
                            depth += 1;
                            false
                        }
                        b')' => {
                            depth = depth.saturating_sub(1);
                            false
                        }
                        b';' if depth == 0 => true,
                        _ => false,
                    }
                }
            };
            if split {
                if let Some((p, v)) = body[s_pos..idx].split_once(':') {
                    let p = p.trim();
                    let v = v.trim();
                    if !p.is_empty() && v.contains("--sc-") {
                        if pass == 0 {
                            if !p.starts_with("--sc-") {
                                scan_sc_tokens(v, live_vars);
                            }
                        } else if p.starts_with("--sc-") && live_vars.contains(&p) {
                            scan_sc_tokens(v, live_vars);
                        }
                    }
                }
                s_pos = idx + 1;
            }
            idx += 1;
        }
    }
}

fn stream_compacted_css<'a>(
    css: &'a str,
    root_id: &str,
    active_id: &str,
    theme: ThemeMode,
    live_vars: &LiveVars<'a>,
    sel_buf: &mut String,
    out: &mut String,
) {
    let bytes = css.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let Some(rel_open) = css[i..].find('{') else {
            break;
        };
        let header = css[i..i + rel_open].trim();
        let abs_open = i + rel_open;
        let Some(abs_close) = find_matching_brace(css, abs_open) else {
            break;
        };
        let body = &css[abs_open + 1..abs_close];
        i = abs_close + 1;

        if header.starts_with('@') {
            if header.starts_with("@media") && header.contains("prefers-color-scheme") {
                if theme == ThemeMode::Auto {
                    let mark = out.len();
                    out.push_str(header);
                    out.push('{');
                    let body_start = out.len();
                    stream_compacted_css(body, root_id, active_id, theme, live_vars, sel_buf, out);
                    if out.len() == body_start {
                        out.truncate(mark);
                    } else {
                        out.push('}');
                    }
                }
            } else {
                out.push_str(header);
                out.push('{');
                out.push_str(body.trim());
                out.push('}');
            }
            continue;
        }

        let Some(static_sel) =
            selector_kept_for_theme(header, body.contains("--sc-"), root_id, theme, sel_buf)
        else {
            continue;
        };
        let sel_str = if static_sel.is_empty() {
            sel_buf.as_str()
        } else {
            static_sel
        };

        let mark = out.len();
        push_replaced_prefix(out, sel_str, root_id, active_id);
        out.push('{');
        let body_start = out.len();
        let mut first = true;

        let bbytes = body.as_bytes();
        let mut s_pos = 0usize;
        let mut depth = 0usize;
        let mut quote: Option<u8> = None;
        let mut idx = 0usize;
        while idx <= bbytes.len() {
            let at_end = idx == bbytes.len();
            let split = if at_end {
                true
            } else {
                let b = bbytes[idx];
                if let Some(q) = quote {
                    if b == b'\\' {
                        idx += 2;
                        continue;
                    }
                    if b == q {
                        quote = None;
                    }
                    false
                } else {
                    match b {
                        b'"' | b'\'' => {
                            quote = Some(b);
                            false
                        }
                        b'(' => {
                            depth += 1;
                            false
                        }
                        b')' => {
                            depth = depth.saturating_sub(1);
                            false
                        }
                        b';' if depth == 0 => true,
                        _ => false,
                    }
                }
            };
            if split {
                if let Some((p, v)) = body[s_pos..idx].split_once(':') {
                    let p = p.trim();
                    let v = v.trim();
                    if !p.is_empty()
                        && !v.is_empty()
                        && (!p.starts_with("--sc-") || live_vars.contains(&p))
                    {
                        if !first {
                            out.push(';');
                        }
                        out.push_str(p);
                        out.push(':');
                        push_compact_css_val(out, v);
                        first = false;
                    }
                }
                s_pos = idx + 1;
            }
            idx += 1;
        }
        if out.len() == body_start {
            out.truncate(mark);
        } else {
            out.push('}');
        }
    }
}

/// Compact a rendered standalone SVG document by:
/// 1. Materializing only used `--sc-*` base theme variables (or pruning legacy CSS),
/// 2. Shortening verbose document-scoped IDs and pruning unreferenced `<defs>` entries,
/// 3. Factoring repeated font/alignment/paint attributes into compact CSS classes + compacting paths, and
/// 4. Trimming inter-tag formatting whitespace without mutating text nodes.
pub(crate) fn compact_svg(svg: String) -> String {
    let Some(svg_open) = svg.find("<svg") else {
        return svg;
    };
    let Some(svg_tag_end_rel) = svg[svg_open..].find('>') else {
        return svg;
    };
    let open_tag = &svg[svg_open..svg_open + svg_tag_end_rel];
    let root_id = open_tag
        .find(" id=\"")
        .and_then(|pos| {
            let rest = &open_tag[pos + 5..];
            rest.find('"').map(|end| &rest[..end])
        })
        .unwrap_or("");
    if root_id.is_empty() {
        return svg;
    }
    let theme = if open_tag.contains("data-theme=\"dark\"") {
        ThemeMode::Dark
    } else if open_tag.contains("data-theme=\"light\"") {
        ThemeMode::Light
    } else {
        ThemeMode::Auto
    };

    let Some(style_start) = svg.find("<style>") else {
        let mut out = String::with_capacity(svg.len());
        push_trimmed_inter_tag(&mut out, &svg);
        return out;
    };
    let css_start = style_start + "<style>".len();
    let Some(style_end_rel) = svg[css_start..].find("</style>") else {
        return svg;
    };
    let css_end = css_start + style_end_rel;

    let raw_css = &svg[css_start..css_end];
    let rest_after_style = &svg[css_end..];

    let mut short_buf = [0u8; 24];
    let id_base = root_id.strip_suffix("-svg").unwrap_or(root_id);
    let (active_id, rewrite) = if root_id.len() > 4 {
        let mut n = next_svg_seq();
        let mut digits = [0u8; 20];
        let mut dlen = 0usize;
        if n == 0 {
            digits[0] = b'0';
            dlen = 1;
        } else {
            while n > 0 {
                digits[dlen] = b'0' + (n % 10) as u8;
                n /= 10;
                dlen += 1;
            }
        }
        short_buf[0] = b'e';
        for j in 0..dlen {
            short_buf[1 + j] = digits[dlen - 1 - j];
        }
        let short_id = std::str::from_utf8(&short_buf[..1 + dlen]).unwrap_or("e0");
        (short_id, Some((root_id, id_base, short_id)))
    } else {
        (root_id, None)
    };

    let (between_style_and_defs, defs_items, body_to_compact) =
        if let Some(defs_close_rel) = rest_after_style.find("</defs>") {
            let before_close = &rest_after_style[..defs_close_rel];
            let body_slice = &rest_after_style[defs_close_rel..];
            if let Some(defs_open_rel) = before_close.find("<defs>") {
                let items_start = defs_open_rel + "<defs>".len();
                (&before_close[..items_start], &before_close[items_start..], body_slice)
            } else {
                let style_close_len = "</style>".len();
                ("</style>", &before_close[style_close_len..], body_slice)
            }
        } else {
            ("", "", rest_after_style)
        };

    let mut live_vars = LiveVars::new();
    let mut used_ids: Vec<&str> = Vec::with_capacity(32);

    let (after_body, class_mask, has_edge_class) =
        compact_body_single_pass(body_to_compact, &mut live_vars, &mut used_ids, rewrite);

    let mut kept_defs = String::with_capacity(defs_items.len().min(2048));
    if !defs_items.is_empty() {
        prune_defs_items_by_ids(defs_items, &used_ids, rewrite, &mut kept_defs);
        scan_sc_tokens(&kept_defs, &mut live_vars);
    }

    let (deferred_base, css_tail) = if let Some(rest) = raw_css.strip_prefix(BASE_THEME_CSS_MARKER) {
        (true, rest)
    } else {
        (false, raw_css)
    };

    let mut sel_buf = String::with_capacity(128);
    if css_tail.contains("--sc-") {
        collect_css_live_vars(css_tail, root_id, theme, &mut live_vars, &mut sel_buf, 0);
        for _ in 0..3 {
            let before = live_vars.total_len();
            collect_css_live_vars(css_tail, root_id, theme, &mut live_vars, &mut sel_buf, 1);
            if live_vars.total_len() == before {
                break;
            }
        }
    }

    let mut out = String::with_capacity(css_start + after_body.len() + kept_defs.len() + 2048);
    push_head_compacted(&mut out, &svg[..css_start], rewrite);

    if deferred_base {
        emit_base_theme_css(&mut out, active_id, theme, live_vars.mask);
        if has_edge_class {
            let _ = write!(
                out,
                "#{active_id} .edge,#{active_id} .edge-label{{cursor:pointer}}#{active_id} .edge:hover path.edge-stroke{{stroke-width:2.8px}}"
            );
        }
        if !css_tail.is_empty() {
            stream_compacted_css(
                css_tail,
                root_id,
                active_id,
                theme,
                &live_vars,
                &mut sel_buf,
                &mut out,
            );
        }
    } else if !css_tail.is_empty() {
        stream_compacted_css(
            css_tail,
            root_id,
            active_id,
            theme,
            &live_vars,
            &mut sel_buf,
            &mut out,
        );
    }

    let &(font_sans, font_mono) = font_consts();
    if (class_mask & C_SANS) != 0 {
        let _ = write!(out, "#{active_id} text{{font-family:{font_sans}}}");
    }
    const CLASS_CSS: &[(u64, &str, &str)] = &[
        (C_TC, "tc", "text-anchor:middle;dominant-baseline:central"),
        (C_TM, "tm", "text-anchor:middle"),
        (C_TE, "te", "text-anchor:end"),
        (C_BC, "bc", "dominant-baseline:central"),
        (C_CI, "ci", "fill:var(--sc-ink)"),
        (C_CM, "cm", "fill:var(--sc-muted)"),
        (C_CP, "cp", "fill:var(--sc-pill-text)"),
        (C_W5, "w5", "font-weight:500"),
        (C_W6, "w6", "font-weight:600"),
        (C_W7, "w7", "font-weight:700"),
        (C_S9, "s9", "font-size:9.5px"),
        (C_S10, "s10", "font-size:10.5px"),
        (C_S11, "s11", "font-size:11px"),
        (C_S115, "s115", "font-size:11.5px"),
        (C_S12, "s12", "font-size:12px"),
        (C_S100, "s100", "font-size:10px"),
        (C_S13, "s13", "font-size:13px"),
        (C_FN, "fn", "fill:none"),
        (C_FPB, "fpb", "fill:var(--sc-pill-bg)"),
        (C_ZF, "zf", "fill:var(--sc-zone-fill)"),
        (C_DF, "df", "fill:var(--sc-tone-default-fill)"),
        (C_BF, "bf", "fill:var(--sc-phase-blue-fill)"),
        (C_TF, "tf", "fill:var(--sc-phase-teal-fill)"),
        (C_PF, "pf", "fill:var(--sc-phase-purple-fill)"),
        (C_OF, "of", "fill:var(--sc-phase-orange-fill)"),
        (C_SR, "sr", "stroke-linecap:round"),
        (C_SW9, "sw9", "stroke-width:.9"),
        (C_SW1, "sw1", "stroke-width:1"),
        (C_SW2, "sw2", "stroke-width:1.2"),
        (C_SW3, "sw3", "stroke-width:1.3"),
        (C_SW4, "sw4", "stroke-width:1.4"),
        (C_SW5, "sw5", "stroke-width:1.5"),
        (C_SW6, "sw6", "stroke-width:1.6"),
        (C_SB, "sb", "stroke:var(--sc-paper-border)"),
        (C_SZ, "sz", "stroke:var(--sc-zone-stroke)"),
        (C_SP, "sp", "stroke:var(--sc-paper)"),
        (C_SG, "sg", "stroke:var(--sc-grid)"),
        (C_SPB, "spb", "stroke:var(--sc-pill-border)"),
        (C_SE, "se", "stroke:var(--sc-edge)"),
        (C_DS, "ds", "stroke:var(--sc-tone-default-stroke)"),
        (C_BS, "bs", "stroke:var(--sc-phase-blue-stroke)"),
        (C_TS, "ts", "stroke:var(--sc-phase-teal-stroke)"),
        (C_PS, "ps", "stroke:var(--sc-phase-purple-stroke)"),
        (C_OS, "os", "stroke:var(--sc-phase-orange-stroke)"),
    ];
    if (class_mask & C_FM) != 0 {
        let _ = write!(out, "#{active_id} .fm{{font-family:{font_mono}}}");
    }
    for &(bit, cls, decl) in CLASS_CSS {
        if (class_mask & bit) != 0 {
            let _ = write!(out, "#{active_id} .{cls}{{{decl}}}");
        }
    }

    push_trimmed_inter_tag(&mut out, between_style_and_defs);
    out.push_str(&kept_defs);
    out.push_str(&after_body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_svg_prunes_dead_vars_opposite_theme_and_fonts() {
        let sample = format!(
            "<svg id=\"s1\" data-theme=\"light\" viewBox=\"0 0 100 40\" width=\"100\" height=\"40\" xmlns=\"http://www.w3.org/2000/svg\">\n\
             <defs>\n  <style>#s1,#s1[data-theme=\"light\"] {{ --sc-paper:#f8fafc; --sc-ink:#0f172a; --sc-muted:#475569; --sc-accent:#dc2626; --sc-unused:#123456; }}\n\
             @media (prefers-color-scheme: dark) {{ #s1 {{ --sc-paper:#0f172a; --sc-unused:#654321; }} }}\n\
             #s1[data-theme=\"dark\"] {{ --sc-paper:#0f172a; }}</style>\n\
             </defs>\n\
             <text x=\"10\" y=\"20\" fill=\"var(--sc-ink)\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">Hi</text>\n\
             <text class=\"tnum\" x=\"50\" y=\"20\" fill=\"var(--sc-muted)\" font-family=\"{FONT_MONO}\">42</text>\n\
             </svg>"
        );
        let out = compact_svg(sample.clone());
        assert!(out.len() < sample.len());
        assert!(!out.contains("--sc-unused"));
        assert!(!out.contains("prefers-color-scheme"));
        assert!(!out.contains("[data-theme=\"dark\"]"));
        assert!(out.contains("#s1 text{font-family:"));
        assert!(out.contains("#s1 .fm{font-family:"));
        assert!(out.contains("#s1 .tc{text-anchor:middle;dominant-baseline:central}"));
        assert!(out.contains("#s1 .ci{fill:var(--sc-ink)}"));
        assert!(out.contains("#s1 .cm{fill:var(--sc-muted)}"));
        assert!(out.contains("class=\"tc ci\""));
        assert!(out.contains("class=\"tnum fm cm\""));
    }

    #[test]
    fn compact_svg_prunes_unreferenced_defs_and_compacts_paths() {
        let sample = "<svg id=\"d1\" viewBox=\"0 0 120 60\" width=\"120\" height=\"60\" xmlns=\"http://www.w3.org/2000/svg\">\n\
            <defs>\n  <style>#d1 { --sc-paper:#fff; --sc-ink:#000; --sc-muted:#555; --sc-accent:#c00; --sc-bus-0:#2563eb; --sc-arrow:#444; }</style>\n\
              <marker id=\"d1-arrow\" markerWidth=\"8\" markerHeight=\"6\"><polygon points=\"0 0, 8 3, 0 6\" fill=\"var(--sc-arrow)\"/></marker>\n\
              <marker id=\"d1-bus-0\" markerWidth=\"8\" markerHeight=\"6\"><polygon points=\"0 0, 8 3, 0 6\" fill=\"var(--sc-bus-0)\"/></marker>\n\
              <filter id=\"d1-shadow\"><feDropShadow dx=\"0\" dy=\"1\" stdDeviation=\"2\"/></filter>\n\
              <clipPath id=\"d1-clip-0\"><rect x=\"0\" y=\"0\" width=\"10\" height=\"10\"/></clipPath>\n\
            </defs>\n\
            <path d=\"M 10 20 C 30 20, 40 40, 60 40 Z\" marker-end=\"url(#d1-arrow)\" />\n\
            </svg>";
        let out = compact_svg(sample.to_string());
        assert!(out.contains("id=\"d1-arrow\""));
        assert!(out.contains("--sc-arrow"));
        assert!(!out.contains("d1-bus-0"));
        assert!(!out.contains("--sc-bus-0"));
        assert!(!out.contains("d1-shadow"));
        assert!(!out.contains("d1-clip-0"));
        assert!(out.contains("d=\"M10 20C30 20,40 40,60 40Z\""));
        assert!(out.contains("marker-end=\"url(#d1-arrow)\"/>"));
    }

    #[test]
    fn compact_svg_deferred_base_theme_shortens_long_ids() {
        let long_root = "checkout-v2-very-long-architecture-0-svg";
        let long_base = "checkout-v2-very-long-architecture-0";
        let css = {
            let _g = crate::editorial::theme::DeferBaseThemeGuard::enter();
            crate::editorial::theme::svg_theme_style(long_root, None)
        };
        assert!(css.starts_with(BASE_THEME_CSS_MARKER));
        let svg = format!(
            "<svg id=\"{long_root}\" viewBox=\"0 0 100 60\" width=\"100\" height=\"60\" xmlns=\"http://www.w3.org/2000/svg\" aria-labelledby=\"{long_root}-title {long_root}-desc\">\
             <title id=\"{long_root}-title\">T</title><desc id=\"{long_root}-desc\">D</desc>\
             <defs><style>{css}</style><marker id=\"{long_base}-arrow\"><polygon points=\"0 0,8 3,0 6\" fill=\"var(--sc-arrow)\"/></marker><clipPath id=\"{long_base}-clip-0\"><rect x=\"0\" y=\"0\" width=\"10\" height=\"10\"/></clipPath></defs>\
             <g class=\"edge\"><path d=\"M 0 0 L 10 10\" marker-end=\"url(#{long_base}-arrow)\"/></g>\
             <rect x=\"1\" y=\"1\" width=\"10\" height=\"10\" clip-path=\"url(#{long_base}-clip-0)\"/></svg>"
        );
        let out = compact_svg(svg);
        assert!(!out.contains(long_root));
        assert!(!out.contains(long_base));
        assert!(!out.contains(BASE_THEME_CSS_MARKER));
        assert!(out.contains("clip-"));
        assert!(out.contains("--sc-arrow"));
        assert!(out.contains("--sc-phase-blue-stroke"));
        assert!(out.contains("id=\"e"));
    }
}
