use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, format_edge_path, rects_overlap, round4, seg_intersects_rect,
    text_width, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{
    Direction, EditorialPhaseColor, EditorialTone, PaletteEntry, Point, Rect, Seg,
};
use crate::excalidraw::{
    resolve_hex_palette, ExcalidrawBoundRef, ExcalidrawDoc, HexPalette,
};
use crate::parse_util::{
    parse_direction_stmt, parse_meta_comment_directives, strip_quotes, strip_ws_inline_comment,
    MetaDirectives,
};
use crate::profiles::{
    resolve_render_options, EdgeStyle, LayoutDensity, RenderOptions, ResolvedRenderOptions,
};
use crate::svg_util::{push_dot_grid_pattern, push_svg_preamble, SvgHeaderSpec, SVG_PAPER_RECT};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ErKind {
    #[default]
    Er,
    Class,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErCardinality {
    #[serde(rename = "1")]
    One,
    #[serde(rename = "0..1")]
    ZeroOrOne,
    #[serde(rename = "1..*")]
    OneOrMore,
    #[serde(rename = "0..*")]
    ZeroOrMore,
    #[serde(untagged)]
    Custom(String),
}

impl ErCardinality {
    pub fn as_str(&self) -> &str {
        match self {
            ErCardinality::One => "1",
            ErCardinality::ZeroOrOne => "0..1",
            ErCardinality::OneOrMore => "1..*",
            ErCardinality::ZeroOrMore => "0..*",
            ErCardinality::Custom(s) => s.as_str(),
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "1" => ErCardinality::One,
            "0..1" => ErCardinality::ZeroOrOne,
            "1..*" => ErCardinality::OneOrMore,
            "0..*" => ErCardinality::ZeroOrMore,
            other => ErCardinality::Custom(other.to_string()),
        }
    }

    pub fn from_crow_foot(s: &str) -> Self {
        match s.trim() {
            "||" => ErCardinality::One,
            "|o" | "o|" => ErCardinality::ZeroOrOne,
            "|{" | "}|" => ErCardinality::OneOrMore,
            "}o" | "o{" => ErCardinality::ZeroOrMore,
            other => ErCardinality::parse(other),
        }
    }
}

impl fmt::Display for ErCardinality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ErRelationKind {
    #[default]
    Er,
    Extends,
    Implements,
    Composition,
    Aggregation,
    Association,
}

impl ErRelationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ErRelationKind::Er => "er",
            ErRelationKind::Extends => "extends",
            ErRelationKind::Implements => "implements",
            ErRelationKind::Composition => "composition",
            ErRelationKind::Aggregation => "aggregation",
            ErRelationKind::Association => "association",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ErField {
    pub name: String,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub field_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keys: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ErEntity {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(default)]
    pub fields: Vec<ErField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ErRelation {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_card: Option<ErCardinality>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_card: Option<ErCardinality>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dashed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<ErRelationKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ErDiagram {
    #[serde(default)]
    pub kind: ErKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<ErKind>,
    pub entities: Vec<ErEntity>,
    #[serde(default)]
    pub relations: Vec<ErRelation>,
}

impl ErDiagram {
    pub fn effective_mode(&self) -> ErKind {
        self.mode.unwrap_or(self.kind)
    }
}

// ============================================================================
// Parsing helpers & frontends (Mermaid erDiagram, classDiagram, JSON)
// ============================================================================

fn is_id_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_id_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')
}

fn is_valid_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    !bytes.is_empty() && is_id_start(bytes[0]) && bytes[1..].iter().all(|&b| is_id_char(b))
}

fn preprocess_mermaid_lines(input: &str) -> Result<(Vec<String>, usize, Vec<(String, usize)>, Option<String>), String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = normalized.split('\n').map(str::to_string).collect();
    let mut directives: Vec<(String, usize)> = Vec::new();
    let mut frontmatter_title: Option<String> = None;
    let mut has_frontmatter = false;
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" && !has_frontmatter && directives.is_empty() {
            has_frontmatter = true;
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                let fm_line = lines[i].trim();
                if fm_line == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                if let Some(rest) = fm_line.strip_prefix("title:") {
                    let t = strip_quotes(rest);
                    if !t.is_empty() {
                        frontmatter_title = Some(t);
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
            directives.push((rest.trim().to_string(), i + 1));
            i += 1;
            continue;
        }
        return Ok((lines, i, directives, frontmatter_title));
    }

    Err("Mermaid input is empty (expected erDiagram or classDiagram).".to_string())
}

fn parse_title_line(clean: &str) -> Option<String> {
    let rest = clean
        .strip_prefix("title")
        .or_else(|| clean.strip_prefix("TITLE"))
        .or_else(|| {
            if clean.len() >= 5 && clean[..5].eq_ignore_ascii_case("title") {
                Some(&clean[5..])
            } else {
                None
            }
        })?;
    let trimmed = rest.trim_start();
    if let Some(after_colon) = trimmed.strip_prefix(':') {
        let val = after_colon.trim();
        if !val.is_empty() {
            return Some(strip_quotes(val));
        }
    } else if !rest.is_empty() && rest.chars().next().is_some_and(char::is_whitespace) {
        let val = trimmed.trim();
        if !val.is_empty() {
            return Some(strip_quotes(val));
        }
    }
    None
}

fn strip_trailing_quoted_comment(s: &str) -> &str {
    let t = s.trim_end();
    if !t.ends_with('"') || t.len() < 2 {
        return t;
    }
    if let Some(open_idx) = t[..t.len() - 1].rfind('"') {
        return t[..open_idx].trim_end();
    }
    t
}

fn parse_er_open_entity(clean: &str) -> Option<(String, Option<String>)> {
    let before_brace = clean.strip_suffix('{')?.trim_end();
    if let Some(bracket_start) = before_brace.find('[') {
        let id = before_brace[..bracket_start].trim();
        let rest = before_brace[bracket_start + 1..].trim();
        let label = rest.strip_suffix(']')?;
        if is_valid_id(id) {
            let lbl = strip_quotes(label);
            return Some((
                id.to_string(),
                if lbl.is_empty() { None } else { Some(lbl) },
            ));
        }
        return None;
    }
    if is_valid_id(before_brace) {
        return Some((before_brace.to_string(), None));
    }
    None
}

fn parse_er_relation_line(clean: &str) -> Option<ErRelation> {
    const CARD_TOKENS: [&str; 7] = ["||", "|o", "o|", "}|", "|{", "}o", "o{"];
    const LINK_TOKENS: [&str; 2] = ["--", ".."];

    let colon_pos = clean.find(':')?;
    let lhs_part = clean[..colon_pos].trim();
    let lbl_raw = clean[colon_pos + 1..].trim();
    if lbl_raw.is_empty() {
        return None;
    }

    let mut parts = lhs_part.split_whitespace();
    let from = parts.next()?;
    let rel_tok = parts.next()?;
    let to = parts.next()?;
    if parts.next().is_some() || !is_valid_id(from) || !is_valid_id(to) {
        return None;
    }

    for left in CARD_TOKENS {
        if let Some(rest) = rel_tok.strip_prefix(left) {
            for link in LINK_TOKENS {
                if let Some(right) = rest.strip_prefix(link) {
                    if CARD_TOKENS.contains(&right) {
                        return Some(ErRelation {
                            from: from.to_string(),
                            to: to.to_string(),
                            label: Some(strip_quotes(lbl_raw)),
                            from_card: Some(ErCardinality::from_crow_foot(left)),
                            to_card: Some(ErCardinality::from_crow_foot(right)),
                            dashed: Some(link == ".."),
                            kind: Some(ErRelationKind::Er),
                        });
                    }
                }
            }
        }
    }

    None
}

struct EntityStore {
    entities: Vec<ErEntity>,
    idx_by_id: BTreeMap<String, usize>,
}

impl EntityStore {
    fn new() -> Self {
        Self {
            entities: Vec::new(),
            idx_by_id: BTreeMap::new(),
        }
    }

    fn ensure(&mut self, id: &str, label: Option<String>) -> usize {
        let key = id.trim();
        if let Some(&idx) = self.idx_by_id.get(key) {
            if let Some(lbl) = label {
                if !lbl.is_empty() {
                    self.entities[idx].label = lbl;
                }
            }
            return idx;
        }
        let idx = self.entities.len();
        self.idx_by_id.insert(key.to_string(), idx);
        self.entities.push(ErEntity {
            id: key.to_string(),
            label: label
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| key.to_string()),
            subtitle: None,
            phase_color: None,
            tone: None,
            fields: Vec::new(),
        });
        idx
    }

    fn apply_meta(&mut self, meta: &MetaDirectives) {
        for (id, (color, sublabel)) in &meta.phases {
            if let Some(&idx) = self.idx_by_id.get(id) {
                self.entities[idx].phase_color = Some(*color);
                if let Some(sub) = sublabel.as_ref().filter(|s| !s.is_empty()) {
                    if self.entities[idx].subtitle.is_none() {
                        self.entities[idx].subtitle = Some(sub.clone());
                    }
                }
            }
        }
        for (id, tone) in &meta.tones {
            if let Some(&idx) = self.idx_by_id.get(id) {
                self.entities[idx].tone = Some(*tone);
            }
        }
    }
}

pub fn parse_mermaid_er(input: &str) -> Result<ErDiagram, String> {
    let (lines, header_idx, mut directives, frontmatter_title) = preprocess_mermaid_lines(input)?;
    let header = lines[header_idx].trim();
    let mut header_parts = header.split_whitespace();
    let kw = header_parts.next().unwrap_or("");
    if !kw.eq_ignore_ascii_case("erdiagram") {
        return Err(format!(
            "Line {}: expected \"erDiagram\" header, found \"{header}\".",
            header_idx + 1
        ));
    }
    let mut direction = match header_parts.next().map(str::to_ascii_uppercase).as_deref() {
        None => Direction::LR,
        Some("TD") | Some("TB") => Direction::TD,
        Some("LR") | Some("RL") => Direction::LR,
        Some(_) => {
            return Err(format!(
                "Line {}: unsupported erDiagram header \"{header}\".",
                header_idx + 1
            ));
        }
    };
    if header_parts.next().is_some() {
        return Err(format!(
            "Line {}: unsupported erDiagram header \"{header}\".",
            header_idx + 1
        ));
    }

    let mut store = EntityStore::new();
    let mut relations: Vec<ErRelation> = Vec::new();
    let mut title_override: Option<String> = None;
    let mut open_idx: Option<usize> = None;

    for (offset, line) in lines.iter().enumerate().skip(header_idx + 1) {
        let line_no = offset + 1;
        let raw = line.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(rest) = raw.strip_prefix("%%") {
            directives.push((rest.trim().to_string(), line_no));
            continue;
        }
        let clean = strip_ws_inline_comment(raw);
        if clean.is_empty() {
            continue;
        }

        if let Some(ent_idx) = open_idx {
            if clean == "}" {
                open_idx = None;
                continue;
            }
            let no_comment = strip_trailing_quoted_comment(clean);
            let parts: Vec<&str> = no_comment.split_whitespace().collect();
            if parts.len() < 2 {
                return Err(format!(
                    "Line {line_no}: expected \"<type> <name> [PK|FK|UK]\" inside {} {{ ... }}.",
                    store.entities[ent_idx].id
                ));
            }
            let field_type = parts[0].to_string();
            let name = parts[1].to_string();
            let keys: Vec<String> = parts[2..]
                .iter()
                .flat_map(|k| k.split(','))
                .map(str::trim)
                .filter(|k| !k.is_empty())
                .map(str::to_string)
                .collect();
            store.entities[ent_idx].fields.push(ErField {
                name,
                field_type: Some(field_type),
                keys: if keys.is_empty() { None } else { Some(keys) },
                visibility: None,
            });
            continue;
        }

        if let Some(dir) = parse_direction_stmt(clean) {
            direction = dir;
            continue;
        }
        if let Some(t) = parse_title_line(clean) {
            title_override = Some(t);
            continue;
        }
        if let Some((id, label)) = parse_er_open_entity(clean) {
            open_idx = Some(store.ensure(&id, label));
            continue;
        }
        if let Some(rel) = parse_er_relation_line(clean) {
            store.ensure(&rel.from, None);
            store.ensure(&rel.to, None);
            relations.push(rel);
            continue;
        }
        if is_valid_id(clean) {
            store.ensure(clean, None);
            continue;
        }

        return Err(format!(
            "Line {line_no}: unsupported erDiagram syntax \"{clean}\"."
        ));
    }

    if let Some(ent_idx) = open_idx {
        return Err(format!(
            "Unclosed entity block \"{}\" (missing \"}}\").",
            store.entities[ent_idx].id
        ));
    }

    let meta = parse_meta_comment_directives(&directives, true)?;
    store.apply_meta(&meta);

    if store.entities.is_empty() {
        return Err("erDiagram contains zero entities.".to_string());
    }

    Ok(ErDiagram {
        kind: ErKind::Er,
        id: Some("er".to_string()),
        title: title_override.or(meta.title).or(frontmatter_title),
        subtitle: None,
        direction: Some(direction),
        mode: Some(ErKind::Er),
        entities: store.entities,
        relations,
    })
}

fn parse_class_header_decl(clean: &str) -> Option<(String, Option<String>, bool)> {
    let rest = clean.strip_prefix("class")?.trim_start();
    if rest.is_empty() || !clean[5..].chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let (body, is_open) = match rest.strip_suffix('{') {
        Some(before) => (before.trim_end(), true),
        None => (rest, false),
    };

    if let Some(lb_idx) = body.find('[') {
        let id = body[..lb_idx].trim();
        let bracket = body[lb_idx + 1..].trim();
        let inner = bracket.strip_suffix(']')?;
        if is_valid_id(id) {
            let lbl = strip_quotes(inner);
            return Some((
                id.to_string(),
                if lbl.is_empty() { None } else { Some(lbl) },
                is_open,
            ));
        }
        return None;
    }

    if is_valid_id(body) {
        return Some((body.to_string(), None, is_open));
    }
    None
}

fn parse_class_relation_line(clean: &str) -> Option<ErRelation> {
    const OPS: [&str; 12] = [
        "<|--", "--|>", "<|..", "..|>", "*--", "--*", "o--", "--o", "-->", "<--", "..>", "<..",
    ];

    let (lhs_rhs, lbl_raw) = match clean.find(':') {
        Some(pos) => (clean[..pos].trim(), Some(clean[pos + 1..].trim())),
        None => (clean, None),
    };

    let mut matched: Option<(&str, &str, &str)> = None;
    for op in OPS {
        if let Some(idx) = lhs_rhs.find(op) {
            let lhs = lhs_rhs[..idx].trim();
            let rhs = lhs_rhs[idx + op.len()..].trim();
            if is_valid_id(lhs) && is_valid_id(rhs) {
                matched = Some((lhs, op, rhs));
                break;
            }
        }
    }
    let (lhs, op, rhs) = matched?;
    let label = lbl_raw
        .map(strip_quotes)
        .filter(|s| !s.is_empty());

    let rel = match op {
        "<|--" | "<|.." => ErRelation {
            from: rhs.to_string(),
            to: lhs.to_string(),
            label,
            from_card: None,
            to_card: None,
            dashed: Some(op == "<|.."),
            kind: Some(if op == "<|.." {
                ErRelationKind::Implements
            } else {
                ErRelationKind::Extends
            }),
        },
        "--|>" | "..|>" => ErRelation {
            from: lhs.to_string(),
            to: rhs.to_string(),
            label,
            from_card: None,
            to_card: None,
            dashed: Some(op == "..|>"),
            kind: Some(if op == "..|>" {
                ErRelationKind::Implements
            } else {
                ErRelationKind::Extends
            }),
        },
        "<--" | "<.." => ErRelation {
            from: rhs.to_string(),
            to: lhs.to_string(),
            label,
            from_card: None,
            to_card: None,
            dashed: Some(op.contains("..")),
            kind: Some(ErRelationKind::Association),
        },
        _ => ErRelation {
            from: lhs.to_string(),
            to: rhs.to_string(),
            label,
            from_card: None,
            to_card: None,
            dashed: Some(op.contains("..")),
            kind: Some(if op.contains('*') {
                ErRelationKind::Composition
            } else if op.contains('o') {
                ErRelationKind::Aggregation
            } else {
                ErRelationKind::Association
            }),
        },
    };
    Some(rel)
}

pub fn parse_mermaid_class(input: &str) -> Result<ErDiagram, String> {
    let (lines, header_idx, mut directives, frontmatter_title) = preprocess_mermaid_lines(input)?;
    let header = lines[header_idx].trim();
    let mut header_parts = header.split_whitespace();
    let kw = header_parts.next().unwrap_or("");
    if !kw.eq_ignore_ascii_case("classdiagram") && !kw.eq_ignore_ascii_case("classdiagram-v2") {
        return Err(format!(
            "Line {}: expected \"classDiagram\" header, found \"{header}\".",
            header_idx + 1
        ));
    }
    let mut direction = match header_parts.next().map(str::to_ascii_uppercase).as_deref() {
        None => Direction::LR,
        Some("TD") | Some("TB") => Direction::TD,
        Some("LR") | Some("RL") => Direction::LR,
        Some(_) => {
            return Err(format!(
                "Line {}: unsupported classDiagram header \"{header}\".",
                header_idx + 1
            ));
        }
    };
    if header_parts.next().is_some() {
        return Err(format!(
            "Line {}: unsupported classDiagram header \"{header}\".",
            header_idx + 1
        ));
    }

    let mut store = EntityStore::new();
    let mut relations: Vec<ErRelation> = Vec::new();
    let mut title_override: Option<String> = None;
    let mut open_idx: Option<usize> = None;

    for (offset, line) in lines.iter().enumerate().skip(header_idx + 1) {
        let line_no = offset + 1;
        let raw = line.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(rest) = raw.strip_prefix("%%") {
            directives.push((rest.trim().to_string(), line_no));
            continue;
        }
        let clean = strip_ws_inline_comment(raw);
        if clean.is_empty() {
            continue;
        }

        if let Some(cls_idx) = open_idx {
            if clean == "}" {
                open_idx = None;
                continue;
            }
            if let Some(inner) = clean.strip_prefix("<<").and_then(|s| s.strip_suffix(">>")) {
                store.entities[cls_idx].subtitle = Some(inner.trim().to_string());
                continue;
            }
            let (vis, body) = match clean.chars().next() {
                Some(ch @ ('+' | '-' | '#' | '~')) => {
                    (Some(ch.to_string()), clean[ch.len_utf8()..].trim())
                }
                _ => (None, clean),
            };
            let tokens: Vec<&str> = body.split_whitespace().collect();
            if tokens.len() == 2 && !tokens[0].contains('(') && !tokens[1].contains('(') {
                store.entities[cls_idx].fields.push(ErField {
                    name: tokens[1].to_string(),
                    field_type: Some(tokens[0].to_string()),
                    keys: None,
                    visibility: vis,
                });
            } else {
                store.entities[cls_idx].fields.push(ErField {
                    name: body.to_string(),
                    field_type: None,
                    keys: None,
                    visibility: vis,
                });
            }
            continue;
        }

        if let Some(dir) = parse_direction_stmt(clean) {
            direction = dir;
            continue;
        }
        if let Some(t) = parse_title_line(clean) {
            title_override = Some(t);
            continue;
        }
        if let Some((id, label, is_open)) = parse_class_header_decl(clean) {
            let idx = store.ensure(&id, label);
            if is_open {
                open_idx = Some(idx);
            }
            continue;
        }
        if let Some(rel) = parse_class_relation_line(clean) {
            store.ensure(&rel.from, None);
            store.ensure(&rel.to, None);
            relations.push(rel);
            continue;
        }
        if let Some(colon_pos) = clean.find(':') {
            let lhs = clean[..colon_pos].trim();
            let rhs = clean[colon_pos + 1..].trim();
            if is_valid_id(lhs) && !rhs.is_empty() {
                let idx = store.ensure(lhs, None);
                store.entities[idx].fields.push(ErField {
                    name: rhs.to_string(),
                    field_type: None,
                    keys: None,
                    visibility: None,
                });
                continue;
            }
        }

        return Err(format!(
            "Line {line_no}: unsupported classDiagram syntax \"{clean}\"."
        ));
    }

    if let Some(cls_idx) = open_idx {
        return Err(format!(
            "Unclosed class block \"{}\" (missing \"}}\").",
            store.entities[cls_idx].id
        ));
    }

    let meta = parse_meta_comment_directives(&directives, true)?;
    store.apply_meta(&meta);

    if store.entities.is_empty() {
        return Err("classDiagram contains zero classes.".to_string());
    }

    Ok(ErDiagram {
        kind: ErKind::Class,
        id: Some("class".to_string()),
        title: title_override.or(meta.title).or(frontmatter_title),
        subtitle: None,
        direction: Some(direction),
        mode: Some(ErKind::Class),
        entities: store.entities,
        relations,
    })
}

pub fn parse_json_er(val: &Value) -> Result<ErDiagram, String> {
    if !val.get("relations").is_some_and(Value::is_array) {
        return Err("JSON ER/Class diagram requires \"entities\" and \"relations\" arrays.".to_string());
    }
    let mut diagram = ErDiagram::deserialize(val)
        .map_err(|e| format!("Invalid JSON ER/Class diagram: {e}"))?;
    if diagram.entities.is_empty() {
        return Err("ER/Class diagram must define at least one entity.".to_string());
    }
    for (idx, ent) in diagram.entities.iter_mut().enumerate() {
        if ent.id.trim().is_empty() {
            return Err(format!("JSON ER/Class diagram: entities[{idx}].id must be a non-empty string."));
        }
        if ent.label.trim().is_empty() {
            ent.label = ent.id.clone();
        }
    }
    if diagram.kind == ErKind::Class {
        diagram.mode = Some(ErKind::Class);
    } else if diagram.mode.is_none() {
        diagram.mode = Some(diagram.kind);
    }
    Ok(diagram)
}

// ============================================================================
// Sugiyama / ranked column layout + orthogonal routing + label placement
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PortSide {
    L,
    R,
    T,
    B,
}

#[derive(Debug, Clone)]
struct SizedEntity {
    raw: ErEntity,
    rank: usize,
    order: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    cx: f64,
    cy: f64,
    header_h: f64,
}

#[derive(Debug, Clone, Default)]
struct GutterZone {
    exit: usize,
    adj: usize,
    enter: usize,
}

#[derive(Debug, Clone)]
struct ErLabelBox {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    text: String,
}

#[derive(Debug, Clone)]
struct ErRoute {
    rel_idx: usize,
    pts: Vec<Point>,
    segs: Vec<Seg>,
    path_d: String,
    label_box: Option<ErLabelBox>,
    from_card_pos: Option<Point>,
    to_card_pos: Option<Point>,
}

struct LaidOutEr {
    entities: Vec<SizedEntity>,
    entity_idx_by_id: BTreeMap<String, usize>,
    routes: Vec<ErRoute>,
    svg_w: f64,
    svg_h: f64,
    field_row_h: f64,
    resolved: ResolvedRenderOptions,
}

fn finite_or(v: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

fn entity_palette(e: &ErEntity) -> PaletteEntry {
    if let Some(pc) = e.phase_color {
        if matches!(
            e.tone,
            None | Some(EditorialTone::Default) | Some(EditorialTone::Muted)
        ) {
            return phase_palette(pc);
        }
    }
    tone_palette(e.tone.unwrap_or(EditorialTone::Default))
}

fn relation_port_sides(dir: Direction, u_rank: usize, v_rank: usize) -> (PortSide, PortSide) {
    let same_rank = u_rank == v_rank;
    let fwd = v_rank > u_rank;
    if dir == Direction::LR {
        (
            if same_rank || fwd { PortSide::R } else { PortSide::L },
            if same_rank || !fwd { PortSide::R } else { PortSide::L },
        )
    } else {
        (
            if same_rank || fwd { PortSide::B } else { PortSide::T },
            if same_rank || !fwd { PortSide::B } else { PortSide::T },
        )
    }
}

fn assign_entity_ranks(entities: &[ErEntity], relations: &[ErRelation]) -> Vec<usize> {
    let n = entities.len();
    let idx_of: BTreeMap<&str, usize> = entities
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for r in relations {
        if let (Some(&u), Some(&v)) = (idx_of.get(r.from.as_str()), idx_of.get(r.to.as_str())) {
            if u != v {
                adj[u].push(v);
            }
        }
    }

    let mut visiting = vec![false; n];
    let mut visited = vec![false; n];
    let mut back_edges: BTreeSet<(usize, usize)> = BTreeSet::new();

    fn dfs(
        u: usize,
        adj: &[Vec<usize>],
        visiting: &mut [bool],
        visited: &mut [bool],
        back_edges: &mut BTreeSet<(usize, usize)>,
    ) {
        visiting[u] = true;
        for &v in &adj[u] {
            if visiting[v] {
                back_edges.insert((u, v));
            } else if !visited[v] {
                dfs(v, adj, visiting, visited, back_edges);
            }
        }
        visiting[u] = false;
        visited[u] = true;
    }

    for i in 0..n {
        if !visited[i] {
            dfs(i, &adj, &mut visiting, &mut visited, &mut back_edges);
        }
    }

    let mut fwd: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg: Vec<isize> = vec![0; n];
    for r in relations {
        if let (Some(&u), Some(&v)) = (idx_of.get(r.from.as_str()), idx_of.get(r.to.as_str())) {
            if u != v && !back_edges.contains(&(u, v)) {
                fwd[u].push(v);
                in_deg[v] += 1;
            }
        }
    }

    let mut rank = vec![0usize; n];
    let mut in_queue = vec![false; n];
    let mut queue: Vec<usize> = Vec::new();
    for i in 0..n {
        if in_deg[i] == 0 {
            queue.push(i);
            in_queue[i] = true;
        }
    }

    let mut head = 0;
    while head < queue.len() {
        let u = queue[head];
        head += 1;
        let ru = rank[u];
        for &v in &fwd[u] {
            rank[v] = rank[v].max(ru + 1);
            in_deg[v] -= 1;
            if in_deg[v] <= 0 && !in_queue[v] {
                queue.push(v);
                in_queue[v] = true;
            }
        }
    }

    rank
}

fn layout_er_diagram(
    diagram: &ErDiagram,
    options: Option<&RenderOptions>,
) -> Result<LaidOutEr, String> {
    if diagram.entities.is_empty() {
        return Err("ER/Class diagram must define at least one entity.".to_string());
    }
    let resolved = resolve_render_options(options)?;
    let density = resolved.density;

    let min_card_w = match density {
        LayoutDensity::Compact => 156.0,
        LayoutDensity::Balanced => 176.0,
        LayoutDensity::Spacious => 196.0,
    };
    let field_row_h = match density {
        LayoutDensity::Compact => 18.0,
        LayoutDensity::Balanced => 21.0,
        LayoutDensity::Spacious => 24.0,
    };
    let margin_x = match density {
        LayoutDensity::Compact => 32.0,
        LayoutDensity::Balanced => 48.0,
        LayoutDensity::Spacious => 56.0,
    };
    let margin_y = match density {
        LayoutDensity::Compact => 28.0,
        LayoutDensity::Balanced => 40.0,
        LayoutDensity::Spacious => 48.0,
    };
    let gap_same_rank = match density {
        LayoutDensity::Compact => 26.0,
        LayoutDensity::Balanced => 40.0,
        LayoutDensity::Spacious => 52.0,
    };
    let min_gutter_lr: f64 = match density {
        LayoutDensity::Compact => 126.0,
        LayoutDensity::Balanced => 164.0,
        LayoutDensity::Spacious => 196.0,
    };
    let lane_step = match density {
        LayoutDensity::Compact => 18.0,
        LayoutDensity::Balanced => 22.0,
        LayoutDensity::Spacious => 26.0,
    };
    let bus_step = match density {
        LayoutDensity::Compact => 22.0,
        LayoutDensity::Balanced => 28.0,
        LayoutDensity::Spacious => 34.0,
    };
    let outer_clearance = if density == LayoutDensity::Compact {
        32.0
    } else {
        36.0
    };

    let dir = diagram.direction.unwrap_or(Direction::LR);
    let ranks = assign_entity_ranks(&diagram.entities, &diagram.relations);
    let entity_idx_by_id: BTreeMap<String, usize> = diagram
        .entities
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.clone(), i))
        .collect();

    // Pre-count ports per entity side so tall hubs get enough vertical edge room
    let mut port_counts: BTreeMap<(usize, PortSide), usize> = BTreeMap::new();
    for r in &diagram.relations {
        let Some(&u) = entity_idx_by_id.get(&r.from) else {
            continue;
        };
        let Some(&v) = entity_idx_by_id.get(&r.to) else {
            continue;
        };
        if u == v {
            continue;
        }
        let (side_u, side_v) = relation_port_sides(dir, ranks[u], ranks[v]);
        *port_counts.entry((u, side_u)).or_default() += 1;
        *port_counts.entry((v, side_v)).or_default() += 1;
    }

    let mut entities: Vec<SizedEntity> = Vec::with_capacity(diagram.entities.len());
    for (idx, e) in diagram.entities.iter().enumerate() {
        let title_w = text_width(&e.label, 12.5, false, 0.0);
        let sub_w = e
            .subtitle
            .as_deref()
            .map_or(0.0, |s| text_width(s, 9.5, false, 0.0));
        let mut max_row_w = (title_w + 32.0).max(sub_w + 28.0).max(min_card_w);
        for f in &e.fields {
            let name_str = match &f.visibility {
                Some(vis) if !vis.is_empty() => format!("{vis} {}", f.name),
                _ => f.name.clone(),
            };
            let name_w = text_width(&name_str, 10.5, true, 0.0);
            let type_w = f
                .field_type
                .as_deref()
                .map_or(0.0, |t| text_width(t, 10.0, true, 0.0) + 18.0);
            let key_w: f64 = f
                .keys
                .as_ref()
                .map(|ks| {
                    ks.iter()
                        .map(|k| ceil4(text_width(k, 7.5, true, 0.05) + 10.0).max(20.0) + 4.0)
                        .sum()
                })
                .unwrap_or(0.0);
            max_row_w = max_row_w.max(name_w + type_w + key_w + 34.0);
        }
        let header_h = if e.subtitle.is_some() {
            if density == LayoutDensity::Compact {
                40.0
            } else {
                44.0
            }
        } else {
            34.0
        };
        let rows_h = if e.fields.is_empty() {
            12.0
        } else {
            (e.fields.len() as f64) * field_row_h + 10.0
        };
        let max_v_port = port_counts
            .get(&(idx, PortSide::L))
            .copied()
            .unwrap_or(0)
            .max(port_counts.get(&(idx, PortSide::R)).copied().unwrap_or(0));
        let max_h_port = port_counts
            .get(&(idx, PortSide::T))
            .copied()
            .unwrap_or(0)
            .max(port_counts.get(&(idx, PortSide::B)).copied().unwrap_or(0));
        let h_port_w = if max_h_port > 1 {
            (max_h_port as f64) * 34.0 + 24.0
        } else {
            0.0
        };
        let v_port_h = if max_v_port > 1 {
            (max_v_port as f64) * (if density == LayoutDensity::Compact { 19.0 } else { 22.0 })
                + 12.0
        } else {
            0.0
        };
        let w = ceil4(max_row_w.max(h_port_w));
        let h = ceil4(header_h + rows_h.max(v_port_h));

        entities.push(SizedEntity {
            raw: e.clone(),
            rank: ranks[idx],
            order: 0,
            x: 0.0,
            y: 0.0,
            w,
            h,
            cx: 0.0,
            cy: 0.0,
            header_h,
        });
    }

    let max_rank = entities.iter().map(|n| n.rank).max().unwrap_or(0);
    let mut by_rank: Vec<Vec<usize>> = vec![Vec::new(); max_rank + 1];
    for (idx, ent) in entities.iter().enumerate() {
        by_rank[ent.rank].push(idx);
    }
    for list in &by_rank {
        for (order, &idx) in list.iter().enumerate() {
            entities[idx].order = order;
        }
    }

    // 4-pass barycenter ordering per rank
    let rel_pairs: Vec<(usize, usize)> = diagram
        .relations
        .iter()
        .filter_map(|r| {
            let u = *entity_idx_by_id.get(&r.from)?;
            let v = *entity_idx_by_id.get(&r.to)?;
            Some((u, v))
        })
        .collect();

    for pass in 0..4 {
        let seq: Vec<usize> = if pass % 2 == 0 {
            (0..=max_rank).collect()
        } else {
            (0..=max_rank).rev().collect()
        };
        for r in seq {
            if by_rank[r].len() < 2 {
                continue;
            }
            let scores: BTreeMap<usize, f64> = by_rank[r]
                .iter()
                .map(|&node_idx| {
                    let node_rank = entities[node_idx].rank;
                    let mut sum = 0.0;
                    let mut count = 0usize;
                    for &(u, v) in &rel_pairs {
                        let peer = if u == node_idx {
                            Some(v)
                        } else if v == node_idx {
                            Some(u)
                        } else {
                            None
                        };
                        if let Some(p_idx) = peer {
                            if entities[p_idx].rank != node_rank {
                                sum += entities[p_idx].order as f64;
                                count += 1;
                            }
                        }
                    }
                    let score = if count == 0 {
                        entities[node_idx].order as f64
                    } else {
                        sum / (count as f64)
                    };
                    (node_idx, score)
                })
                .collect();
            by_rank[r].sort_by(|a, b| {
                let sa = scores[a];
                let sb = scores[b];
                sa.total_cmp(&sb)
            });
            for (order, &idx) in by_rank[r].iter().enumerate() {
                entities[idx].order = order;
            }
        }
    }

    // Estimate required lane counts split into ordered gutter zones: exit -> adj -> enter
    let mut gutter_zones: BTreeMap<usize, GutterZone> = BTreeMap::new();
    let mut gutter_label_max: BTreeMap<usize, f64> = BTreeMap::new();
    let bump_label = |map: &mut BTreeMap<usize, f64>, g_idx: usize, lbl: Option<&str>| {
        let Some(text) = lbl.filter(|s| !s.is_empty()) else {
            return;
        };
        let lw = ceil4(text_width(text, 10.5, false, 0.0) + 22.0);
        let entry = map.entry(g_idx).or_insert(0.0);
        *entry = entry.max(lw);
    };

    for r in &diagram.relations {
        let Some(&u) = entity_idx_by_id.get(&r.from) else {
            continue;
        };
        let Some(&v) = entity_idx_by_id.get(&r.to) else {
            continue;
        };
        if u == v {
            continue;
        }
        let ur = entities[u].rank;
        let vr = entities[v].rank;
        let diff = ur.abs_diff(vr);
        if diff == 0 {
            gutter_zones.entry(ur).or_default().exit += 1;
            bump_label(&mut gutter_label_max, ur, r.label.as_deref());
        } else if diff == 1 {
            let g = ur.min(vr);
            gutter_zones.entry(g).or_default().adj += 1;
            bump_label(&mut gutter_label_max, g, r.label.as_deref());
        } else if vr > ur {
            gutter_zones.entry(ur).or_default().exit += 1;
            gutter_zones.entry(vr.saturating_sub(1)).or_default().enter += 1;
        } else {
            gutter_zones.entry(ur.saturating_sub(1)).or_default().enter += 1;
            gutter_zones.entry(vr).or_default().exit += 1;
        }
    }

    let gutter_size_lr = |r: usize| -> f64 {
        let z = gutter_zones.get(&r).cloned().unwrap_or_default();
        let total = z.exit + z.adj + z.enter;
        let lbl_w = gutter_label_max.get(&r).copied().unwrap_or(0.0).min(200.0);
        let skip_reserve = ((z.exit + z.enter) as f64) * (lane_step + 4.0);
        let adj_need = if z.adj > 0 {
            lbl_w + if density == LayoutDensity::Compact { 32.0 } else { 48.0 }
        } else {
            0.0
        };
        ceil4(
            min_gutter_lr
                .max((total as f64) * lane_step + outer_clearance + 20.0)
                .max(skip_reserve + adj_need),
        )
    };

    let gutter_size_td = |r: usize| -> f64 {
        let z = gutter_zones.get(&r).cloned().unwrap_or_default();
        let total = z.exit + z.adj + z.enter;
        let base: f64 = if density == LayoutDensity::Compact {
            88.0
        } else {
            112.0
        };
        ceil4(base.max((total as f64) * (lane_step + 2.0) + 52.0))
    };

    if dir == Direction::LR {
        let mut x = margin_x;
        let col_heights: Vec<f64> = by_rank
            .iter()
            .map(|list| {
                let sum_h: f64 = list.iter().map(|&idx| entities[idx].h).sum();
                sum_h + (list.len().saturating_sub(1) as f64) * gap_same_rank
            })
            .collect();
        let max_col_h = col_heights.iter().copied().fold(80.0_f64, f64::max);
        for (r, list) in by_rank.iter().enumerate() {
            let max_w = list
                .iter()
                .map(|&idx| entities[idx].w)
                .fold(160.0_f64, f64::max);
            let mut y = ceil4(margin_y + ((max_col_h - col_heights[r]) / 2.0).max(0.0));
            for &idx in list {
                let nw = entities[idx].w;
                let nh = entities[idx].h;
                entities[idx].x = x + ceil4((max_w - nw) / 2.0);
                entities[idx].y = y;
                entities[idx].cx = entities[idx].x + round4(nw / 2.0);
                entities[idx].cy = entities[idx].y + round4(nh / 2.0);
                y += nh + gap_same_rank;
            }
            x += max_w + gutter_size_lr(r);
        }
    } else {
        let mut y = margin_y;
        let row_widths: Vec<f64> = by_rank
            .iter()
            .map(|list| {
                let sum_w: f64 = list.iter().map(|&idx| entities[idx].w).sum();
                sum_w + (list.len().saturating_sub(1) as f64) * gap_same_rank
            })
            .collect();
        let max_row_w = row_widths.iter().copied().fold(240.0_f64, f64::max);
        for (r, list) in by_rank.iter().enumerate() {
            let max_h = list
                .iter()
                .map(|&idx| entities[idx].h)
                .fold(80.0_f64, f64::max);
            let mut x = ceil4(margin_x + ((max_row_w - row_widths[r]) / 2.0).max(0.0));
            for &idx in list {
                let nw = entities[idx].w;
                let nh = entities[idx].h;
                entities[idx].x = x;
                entities[idx].y = y + ceil4((max_h - nh) / 2.0);
                entities[idx].cx = entities[idx].x + round4(nw / 2.0);
                entities[idx].cy = entities[idx].y + round4(nh / 2.0);
                x += nw + gap_same_rank;
            }
            y += max_h + gutter_size_td(r);
        }
    }

    let col_right: Vec<f64> = by_rank
        .iter()
        .map(|list| {
            list.iter()
                .map(|&idx| entities[idx].x + entities[idx].w)
                .fold(0.0_f64, f64::max)
        })
        .collect();
    let col_left: Vec<f64> = by_rank
        .iter()
        .map(|list| {
            if list.is_empty() {
                0.0
            } else {
                list.iter()
                    .map(|&idx| entities[idx].x)
                    .fold(f64::INFINITY, f64::min)
            }
        })
        .collect();
    let row_bottom: Vec<f64> = by_rank
        .iter()
        .map(|list| {
            list.iter()
                .map(|&idx| entities[idx].y + entities[idx].h)
                .fold(0.0_f64, f64::max)
        })
        .collect();
    let row_top: Vec<f64> = by_rank
        .iter()
        .map(|list| {
            if list.is_empty() {
                0.0
            } else {
                list.iter()
                    .map(|&idx| entities[idx].y)
                    .fold(f64::INFINITY, f64::min)
            }
        })
        .collect();

    // Allocate ports sorted by target coordinate
    #[derive(Clone, Copy)]
    struct PortReq {
        rel_idx: usize,
        peer_coord: f64,
        is_u: bool,
    }

    let mut port_reqs: BTreeMap<(usize, PortSide), Vec<PortReq>> = BTreeMap::new();
    for (rel_idx, r) in diagram.relations.iter().enumerate() {
        let Some(&u) = entity_idx_by_id.get(&r.from) else {
            continue;
        };
        let Some(&v) = entity_idx_by_id.get(&r.to) else {
            continue;
        };
        if u == v {
            continue;
        }
        let (side_u, side_v) = relation_port_sides(dir, entities[u].rank, entities[v].rank);
        let u_peer = if dir == Direction::LR { entities[v].cy } else { entities[v].cx };
        let v_peer = if dir == Direction::LR { entities[u].cy } else { entities[u].cx };
        port_reqs.entry((u, side_u)).or_default().push(PortReq {
            rel_idx,
            peer_coord: u_peer,
            is_u: true,
        });
        port_reqs.entry((v, side_v)).or_default().push(PortReq {
            rel_idx,
            peer_coord: v_peer,
            is_u: false,
        });
    }

    let mut resolved_ports: BTreeMap<(usize, bool), Point> = BTreeMap::new();
    for ((node_idx, side), mut list) in port_reqs {
        let n = &entities[node_idx];
        list.sort_by(|a, b| {
            a.peer_coord
                .total_cmp(&b.peer_coord)
                .then_with(|| a.rel_idx.cmp(&b.rel_idx))
        });
        let total = list.len();
        for (idx, req) in list.iter().enumerate() {
            let pt = if side == PortSide::L || side == PortSide::R {
                let usable_top = n.y + (n.header_h + 10.0).min(n.h * 0.36);
                let span = (n.y + n.h - 12.0 - usable_top).max(16.0);
                Point {
                    x: if side == PortSide::L { n.x } else { n.x + n.w },
                    y: round4(usable_top + (span * ((idx + 1) as f64)) / ((total + 1) as f64)),
                }
            } else {
                let span = (n.w - 28.0).max(16.0);
                Point {
                    x: round4(n.x + 14.0 + (span * ((idx + 1) as f64)) / ((total + 1) as f64)),
                    y: if side == PortSide::T { n.y } else { n.y + n.h },
                }
            };
            resolved_ports.insert((req.rel_idx, req.is_u), pt);
        }
    }

    #[derive(Clone, Copy)]
    enum ZoneKind {
        Exit,
        Adj,
        Enter,
    }

    let mut gutter_used: BTreeMap<usize, GutterZone> = BTreeMap::new();
    let mut alloc_gutter_coord = |gutter_idx: usize, zone_kind: ZoneKind| -> f64 {
        let z = gutter_zones.get(&gutter_idx).cloned().unwrap_or_default();
        let used = gutter_used.entry(gutter_idx).or_default();
        let (local_idx, slot_idx) = match zone_kind {
            ZoneKind::Exit => {
                let li = used.exit;
                used.exit += 1;
                (li, li)
            }
            ZoneKind::Adj => {
                let li = used.adj;
                used.adj += 1;
                (li, z.exit + li)
            }
            ZoneKind::Enter => {
                let li = used.enter;
                used.enter += 1;
                (li, z.exit + z.adj + li)
            }
        };
        let total = (z.exit + z.adj + z.enter).max(1);

        if dir == Direction::LR {
            let left_bound = col_right.get(gutter_idx).copied().unwrap_or(0.0) + outer_clearance;
            let right_bound = if gutter_idx + 1 <= max_rank {
                col_left
                    .get(gutter_idx + 1)
                    .copied()
                    .unwrap_or(left_bound + 120.0)
                    - outer_clearance
            } else {
                left_bound + ((total as f64) * lane_step).max(80.0)
            };
            let span = (right_bound - left_bound).max(24.0);
            let exit_reserve = (z.exit as f64) * lane_step;
            let enter_reserve = (z.enter as f64) * lane_step;
            return match zone_kind {
                ZoneKind::Exit => round4(left_bound + (local_idx as f64) * (lane_step - 2.0)),
                ZoneKind::Enter => {
                    let rev_idx = z.enter.saturating_sub(1).saturating_sub(local_idx);
                    round4(right_bound - (rev_idx as f64) * (lane_step - 2.0))
                }
                ZoneKind::Adj => {
                    let adj_left =
                        left_bound + exit_reserve + if z.exit > 0 { 18.0 } else { 0.0 };
                    let adj_right =
                        right_bound - enter_reserve - if z.enter > 0 { 18.0 } else { 0.0 };
                    let adj_span = (adj_right - adj_left).max(16.0);
                    if adj_right <= adj_left {
                        round4(left_bound + (span * ((slot_idx + 1) as f64)) / ((total + 1) as f64))
                    } else {
                        round4(
                            adj_left
                                + (adj_span * ((local_idx + 1) as f64))
                                    / ((z.adj.max(1) + 1) as f64),
                        )
                    }
                }
            };
        }

        let top_bound = row_bottom.get(gutter_idx).copied().unwrap_or(0.0) + 24.0;
        let bot_bound = if gutter_idx + 1 <= max_rank {
            row_top
                .get(gutter_idx + 1)
                .copied()
                .unwrap_or(top_bound + 90.0)
                - 24.0
        } else {
            top_bound + ((total as f64) * 22.0).max(70.0)
        };
        let span = (bot_bound - top_bound).max(16.0);
        round4(top_bound + (span * ((slot_idx + 1) as f64)) / ((total + 1) as f64))
    };

    let mut placed_boxes: Vec<Rect> = entities
        .iter()
        .map(|n| Rect {
            x: n.x,
            y: n.y,
            w: n.w,
            h: n.h,
        })
        .collect();

    let box_min_y = entities.iter().map(|n| n.y).fold(f64::INFINITY, f64::min);
    let box_max_y = entities.iter().map(|n| n.y + n.h).fold(0.0_f64, f64::max);
    let box_min_x = entities.iter().map(|n| n.x).fold(f64::INFINITY, f64::min);
    let box_max_x = entities.iter().map(|n| n.x + n.w).fold(0.0_f64, f64::max);
    let mid_canvas_y = (box_min_y + box_max_y) / 2.0;
    let mid_canvas_x = (box_min_x + box_max_x) / 2.0;
    let has_self_loop = diagram.relations.iter().any(|r| r.from == r.to);
    let mut top_bus_idx = 0usize;
    let mut bot_bus_idx = 0usize;

    let mut routes: Vec<ErRoute> = Vec::new();
    for (rel_idx, rel) in diagram.relations.iter().enumerate() {
        let Some(&u_idx) = entity_idx_by_id.get(&rel.from) else {
            continue;
        };
        let Some(&v_idx) = entity_idx_by_id.get(&rel.to) else {
            continue;
        };
        let u = &entities[u_idx];
        let v = &entities[v_idx];

        let pts: Vec<Point> = if u_idx == v_idx {
            vec![
                Point {
                    x: u.cx - 24.0,
                    y: u.y,
                },
                Point {
                    x: u.cx - 24.0,
                    y: u.y - 34.0,
                },
                Point {
                    x: u.cx + 24.0,
                    y: u.y - 34.0,
                },
                Point {
                    x: u.cx + 24.0,
                    y: u.y,
                },
            ]
        } else {
            let fwd = v.rank > u.rank;
            let same_rank = v.rank == u.rank;
            let p1 = resolved_ports[&(rel_idx, true)];
            let p2 = resolved_ports[&(rel_idx, false)];
            let pt = |p: f64, s: f64| if dir == Direction::LR { Point { x: p, y: s } } else { Point { x: s, y: p } };
            let (p1_p, p1_s) = if dir == Direction::LR { (p1.x, p1.y) } else { (p1.y, p1.x) };
            let (p2_p, p2_s) = if dir == Direction::LR { (p2.x, p2.y) } else { (p2.y, p2.x) };
            if u.rank.abs_diff(v.rank) >= 2 {
                let bus_s = if dir == Direction::LR {
                    if u.cy + v.cy <= 2.0 * mid_canvas_y {
                        let b = box_min_y - (if has_self_loop { 64.0 } else { 32.0 }) - (top_bus_idx as f64) * bus_step;
                        top_bus_idx += 1;
                        b
                    } else {
                        let b = box_max_y + 34.0 + (bot_bus_idx as f64) * bus_step;
                        bot_bus_idx += 1;
                        b
                    }
                } else if u.cx + v.cx >= 2.0 * mid_canvas_x {
                    let b = box_max_x + 36.0 + (top_bus_idx as f64) * bus_step;
                    top_bus_idx += 1;
                    b
                } else {
                    let b = box_min_x - 36.0 - (bot_bus_idx as f64) * bus_step;
                    bot_bus_idx += 1;
                    b
                };
                let g_out = alloc_gutter_coord(
                    if fwd { u.rank } else { u.rank.saturating_sub(1) },
                    if fwd { ZoneKind::Exit } else { ZoneKind::Enter },
                );
                let g_in = alloc_gutter_coord(
                    if fwd { v.rank.saturating_sub(1) } else { v.rank },
                    if fwd { ZoneKind::Enter } else { ZoneKind::Exit },
                );
                vec![p1, pt(g_out, p1_s), pt(g_out, bus_s), pt(g_in, bus_s), pt(g_in, p2_s), p2]
            } else if same_rank {
                let g = alloc_gutter_coord(u.rank, ZoneKind::Exit);
                vec![p1, pt(g, p1_s), pt(g, p2_s), p2]
            } else {
                let min_r = u.rank.min(v.rank);
                let has_skip = dir == Direction::LR
                    && gutter_zones.get(&min_r).is_some_and(|gz| gz.exit > 0 || gz.enter > 0);
                if (p1_s - p2_s).abs() <= 2.0 && !has_skip {
                    let ms = round4((p1_s + p2_s) / 2.0);
                    vec![pt(p1_p, ms), pt(p2_p, ms)]
                } else {
                    let mid = alloc_gutter_coord(min_r, ZoneKind::Adj);
                    vec![p1, pt(mid, p1_s), pt(mid, p2_s), p2]
                }
            }
        };

        let mut segs: Vec<Seg> = Vec::with_capacity(pts.len().saturating_sub(1));
        for i in 0..pts.len().saturating_sub(1) {
            segs.push(Seg {
                x1: pts[i].x,
                y1: pts[i].y,
                x2: pts[i + 1].x,
                y2: pts[i + 1].y,
            });
        }

        let ep1 = pts[0];
        let ep1_next = pts[1];
        let ep2 = pts[pts.len() - 1];
        let ep2_prev = pts[pts.len() - 2];

        let (from_card_pos, to_card_pos) = if u_idx == v_idx {
            (
                rel.from_card.as_ref().map(|_| Point {
                    x: round4(ep1.x - 12.0),
                    y: round4(ep1.y - 11.0),
                }),
                rel.to_card.as_ref().map(|_| Point {
                    x: round4(ep2.x + 14.0),
                    y: round4(ep2.y - 11.0),
                }),
            )
        } else {
            let sign = |d: f64| -> f64 {
                if d > 0.0 {
                    1.0
                } else if d < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            };
            let fc = rel.from_card.as_ref().map(|_| Point {
                x: round4(
                    ep1.x
                        + sign(ep1_next.x - ep1.x) * 14.0
                        + if ep1.x == ep1_next.x { -10.0 } else { 0.0 },
                ),
                y: round4(
                    ep1.y
                        + sign(ep1_next.y - ep1.y) * 12.0
                        - if ep1.y == ep1_next.y { 9.0 } else { 0.0 },
                ),
            });
            let tc = rel.to_card.as_ref().map(|_| Point {
                x: round4(
                    ep2.x
                        + sign(ep2_prev.x - ep2.x) * 15.0
                        + if ep2.x == ep2_prev.x { 10.0 } else { 0.0 },
                ),
                y: round4(
                    ep2.y
                        + sign(ep2_prev.y - ep2.y) * 12.0
                        - if ep2.y == ep2_prev.y { 9.0 } else { 0.0 },
                ),
            });
            (fc, tc)
        };

        for (pos, card) in [
            (from_card_pos, rel.from_card.as_ref()),
            (to_card_pos, rel.to_card.as_ref()),
        ] {
            if let (Some(p), Some(c)) = (pos, card) {
                let cw = ceil4(text_width(c.as_str(), 9.5, true, 0.0) + 4.0).max(14.0);
                placed_boxes.push(Rect {
                    x: p.x - cw / 2.0,
                    y: p.y - 6.0,
                    w: cw,
                    h: 12.0,
                });
            }
        }

        routes.push(ErRoute {
            rel_idx,
            pts,
            segs,
            path_d: String::new(),
            label_box: None,
            from_card_pos,
            to_card_pos,
        });
    }

    // Snapshot all route segments so pill placement can check intersections cleanly without borrow conflicts
    let all_route_segs: Vec<(usize, Vec<Seg>)> = routes
        .iter()
        .enumerate()
        .map(|(i, r)| (i, r.segs.clone()))
        .collect();

    for (r_pos, r) in routes.iter_mut().enumerate() {
        let raw_lbl = diagram.relations[r.rel_idx]
            .label
            .as_deref()
            .unwrap_or("");
        let clean: String = raw_lbl.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean.is_empty() {
            continue;
        }
        let w = ceil4(text_width(&clean, 10.5, false, 0.0) + 18.0).max(46.0);
        let h = 22.0;

        let mut sorted_segs: Vec<(Seg, f64, bool)> = r
            .segs
            .iter()
            .map(|&s| {
                let len = (s.x2 - s.x1).hypot(s.y2 - s.y1);
                let is_horiz = (s.y1 - s.y2).abs() < 0.5;
                (s, len, is_horiz)
            })
            .collect();
        sorted_segs.sort_by(|a, b| {
            let sa = (if a.2 { 10000.0 } else { 0.0 }) + a.1;
            let sb = (if b.2 { 10000.0 } else { 0.0 }) + b.1;
            sb.total_cmp(&sa)
        });

        let mut chosen: Option<Rect> = None;
        'outer: for &(s, len, _) in &sorted_segs {
            if len < 8.0 {
                continue;
            }
            for t in [0.5, 0.35, 0.65, 0.25, 0.75, 0.15, 0.85] {
                let cx = round4(s.x1 + (s.x2 - s.x1) * t);
                let cy = round4(s.y1 + (s.y2 - s.y1) * t);
                let cand = Rect {
                    x: round4(cx - w / 2.0),
                    y: round4(cy - h / 2.0),
                    w,
                    h,
                };
                if placed_boxes.iter().any(|&b| rects_overlap(cand, b, 5.0)) {
                    continue;
                }
                let hits_other = all_route_segs.iter().any(|(oi, osegs)| {
                    *oi != r_pos && osegs.iter().any(|&os| seg_intersects_rect(os, cand, 3.0))
                });
                if !hits_other {
                    chosen = Some(cand);
                    break 'outer;
                }
            }
        }

        if chosen.is_none() && !sorted_segs.is_empty() {
            'search: for require_clean_edge in [true, false] {
                for &(s, _, _) in &sorted_segs {
                    let ax = round4((s.x1 + s.x2) / 2.0);
                    let ay = round4((s.y1 + s.y2) / 2.0);
                    for dy in [0.0, -18.0, 18.0, -32.0, 32.0, -48.0, 48.0, -64.0, 64.0] {
                        for dx in [0.0, -28.0, 28.0, -56.0, 56.0, -84.0, 84.0] {
                            let cand = Rect {
                                x: round4(ax + dx - w / 2.0),
                                y: round4(ay + dy - h / 2.0),
                                w,
                                h,
                            };
                            if placed_boxes.iter().any(|&b| rects_overlap(cand, b, 4.0)) {
                                continue;
                            }
                            if require_clean_edge
                                && all_route_segs.iter().any(|(oi, osegs)| {
                                    *oi != r_pos
                                        && osegs.iter().any(|&os| seg_intersects_rect(os, cand, 3.0))
                                })
                            {
                                continue;
                            }
                            chosen = Some(cand);
                            break 'search;
                        }
                    }
                }
            }
            if chosen.is_none() {
                let s = sorted_segs[0].0;
                chosen = Some(Rect {
                    x: round4((s.x1 + s.x2) / 2.0 - w / 2.0),
                    y: round4((s.y1 + s.y2) / 2.0 - h / 2.0),
                    w,
                    h,
                });
            }
        }

        if let Some(c) = chosen {
            placed_boxes.push(c);
            r.label_box = Some(ErLabelBox {
                x: c.x,
                y: c.y,
                w: c.w,
                h: c.h,
                text: clean,
            });
        }
    }

    // Normalize bounds cleanly
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    let mut include_pt = |x: f64, y: f64| {
        if x.is_finite() && y.is_finite() {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    };

    for n in &entities {
        include_pt(n.x, n.y);
        include_pt(n.x + n.w, n.y + n.h);
    }
    for r in &routes {
        for p in &r.pts {
            include_pt(p.x, p.y);
        }
    }
    for b in &placed_boxes {
        include_pt(b.x, b.y);
        include_pt(b.x + b.w, b.y + b.h);
    }

    let shift_x = ceil4(36.0 - finite_or(min_x, 0.0));
    let shift_y = ceil4(32.0 - finite_or(min_y, 0.0));

    for n in &mut entities {
        n.x += shift_x;
        n.y += shift_y;
        n.cx += shift_x;
        n.cy += shift_y;
    }

    let edge_style = resolved.edge_style;
    for r in &mut routes {
        for p in &mut r.pts {
            p.x += shift_x;
            p.y += shift_y;
        }
        for s in &mut r.segs {
            s.x1 += shift_x;
            s.y1 += shift_y;
            s.x2 += shift_x;
            s.y2 += shift_y;
        }
        r.path_d = format_edge_path(&r.pts, edge_style, 10.0);
        if let Some(ref mut lb) = r.label_box {
            lb.x += shift_x;
            lb.y += shift_y;
        }
        if let Some(ref mut fc) = r.from_card_pos {
            fc.x += shift_x;
            fc.y += shift_y;
        }
        if let Some(ref mut tc) = r.to_card_pos {
            tc.x += shift_x;
            tc.y += shift_y;
        }
    }

    let svg_w = ceil4(finite_or(max_x, 700.0) + shift_x + 36.0).max(760.0);
    let svg_h = ceil4(finite_or(max_y, 200.0) + shift_y + 32.0).max(240.0);

    Ok(LaidOutEr {
        entities,
        entity_idx_by_id,
        routes,
        svg_w,
        svg_h,
        field_row_h,
        resolved,
    })
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        }
    }
    if out.is_empty() {
        "er".to_string()
    } else {
        out
    }
}

// ============================================================================
// SVG, HTML, and Excalidraw v2 renderers
// ============================================================================

pub fn render_er_svg(
    diagram: &ErDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let laid = layout_er_diagram(diagram, options)?;
    let slug_prefix = sanitize_slug(diagram.id.as_deref().unwrap_or("er"));
    let root_id = format!("{slug_prefix}-0-svg");
    let title_id = format!("{slug_prefix}-0-title");
    let desc_id = format!("{slug_prefix}-0-desc");
    let m_prefix = format!("{slug_prefix}-0-");

    let svg_w_str = fmt_num(laid.svg_w);
    let svg_h_str = fmt_num(laid.svg_h);

    let title_text = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Entity & Class Schema");
    let desc_text = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Orthogonal ER/Class diagram generated deterministically.");

    let base_css = svg_theme_style(&root_id, laid.resolved.profile.as_ref());
    let mut out: Vec<String> = Vec::new();
    push_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: true,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: laid.resolved.theme,
            width: laid.svg_w,
            height: laid.svg_h,
            extra_style: None,
            title: title_text,
            desc: desc_text,
            css: &base_css,
        },
    );
    push_dot_grid_pattern(&mut out, &esc_xml(&m_prefix), "0.45");
    out.push(format!(
        "  <filter id=\"{}shadow\" x=\"-6%\" y=\"-8%\" width=\"112%\" height=\"122%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2.2\" flood-color=\"#000000\" flood-opacity=\"0.10\"/></filter>",
        esc_xml(&m_prefix)
    ));
    out.push(format!(
        "  <marker id=\"{}arrow\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"var(--sc-arrow)\"/></marker>",
        esc_xml(&m_prefix)
    ));
    out.push(format!(
        "  <marker id=\"{}inherit\" markerWidth=\"11\" markerHeight=\"9\" refX=\"10\" refY=\"4.5\" orient=\"auto\"><polygon points=\"0 0.8, 10 4.5, 0 8.2\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-arrow)\" stroke-width=\"1.3\"/></marker>",
        esc_xml(&m_prefix)
    ));

    for (ei, n) in laid.entities.iter().enumerate() {
        out.push(format!(
            "  <clipPath id=\"{}eclip-{ei}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\"/></clipPath>",
            esc_xml(&m_prefix),
            fmt_num(n.x),
            fmt_num(n.y),
            fmt_num(n.w),
            fmt_num(n.h),
        ));
    }

    out.push("</defs>".to_string());
    out.push(SVG_PAPER_RECT.to_string());
    out.push(format!(
        "<rect width=\"{svg_w_str}\" height=\"{svg_h_str}\" fill=\"url(#{}grid)\"/>",
        esc_xml(&m_prefix)
    ));

    // Connectors
    for r in &laid.routes {
        let rel = &diagram.relations[r.rel_idx];
        let kind = rel.kind.unwrap_or(ErRelationKind::Er);
        let is_dashed = rel.dashed == Some(true) || kind == ErRelationKind::Implements;
        let dash = if is_dashed {
            " stroke-dasharray=\"5,4\""
        } else {
            ""
        };
        let marker = match kind {
            ErRelationKind::Extends | ErRelationKind::Implements => {
                format!(" marker-end=\"url(#{}inherit)\"", esc_xml(&m_prefix))
            }
            ErRelationKind::Er => String::new(),
            _ => format!(" marker-end=\"url(#{}arrow)\"", esc_xml(&m_prefix)),
        };

        out.push(format!(
            "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\"><path d=\"{}\" fill=\"none\" stroke=\"var(--sc-paper)\" stroke-width=\"5.5\" stroke-linecap=\"round\"/><path class=\"edge-stroke\" d=\"{}\" fill=\"none\" stroke=\"var(--sc-edge)\" stroke-width=\"1.5\" stroke-linecap=\"round\"{dash}{marker}/></g>",
            esc_xml(&rel.from),
            esc_xml(&rel.to),
            esc_xml(&r.path_d),
            esc_xml(&r.path_d),
        ));

        for (pos, card) in [(r.from_card_pos, rel.from_card.as_ref()), (r.to_card_pos, rel.to_card.as_ref())] {
            if let (Some(pos), Some(card)) = (pos, card) {
                out.push(format!(
                    "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(pos.x), fmt_num(pos.y), esc_xml(card.as_str()),
                ));
            }
        }
    }

    // Relation pills
    for r in &laid.routes {
        let Some(ref lb) = r.label_box else {
            continue;
        };
        let rel = &diagram.relations[r.rel_idx];
        out.push(format!(
            "<g class=\"edge-label\" data-from=\"{}\" data-to=\"{}\"><rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"11\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/><text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text></g>",
            esc_xml(&rel.from),
            esc_xml(&rel.to),
            fmt_num(lb.x),
            fmt_num(lb.y),
            fmt_num(lb.w),
            fmt_num(lb.h),
            fmt_num(lb.x + round4(lb.w / 2.0)),
            fmt_num(lb.y + 11.0),
            esc_xml(&lb.text),
        ));
    }

    // Entity / Class cards
    for (ei, n) in laid.entities.iter().enumerate() {
        let pal = entity_palette(&n.raw);
        let clip_id = format!("{}eclip-{ei}", esc_xml(&m_prefix));
        out.push(format!(
            "<g class=\"node {}\" data-id=\"{}\">",
            esc_xml(pal.css_class),
            esc_xml(&n.raw.id)
        ));
        out.push(format!(
            "  <rect class=\"node-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"var(--sc-pill-bg)\" stroke=\"{}\" stroke-width=\"1.35\" filter=\"url(#{}shadow)\"/>",
            fmt_num(n.x),
            fmt_num(n.y),
            fmt_num(n.w),
            fmt_num(n.h),
            esc_xml(pal.stroke),
            esc_xml(&m_prefix),
        ));
        out.push(format!("  <g clip-path=\"url(#{clip_id})\">"));
        out.push(format!(
            "    <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
            fmt_num(n.x),
            fmt_num(n.y),
            fmt_num(n.w),
            fmt_num(n.header_h),
            esc_xml(pal.fill),
        ));
        out.push(format!(
            "    <rect x=\"{}\" y=\"{}\" width=\"4.5\" height=\"{}\" fill=\"{}\"/>",
            fmt_num(n.x),
            fmt_num(n.y),
            fmt_num(n.h),
            esc_xml(pal.accent),
        ));
        out.push("  </g>".to_string());
        out.push(format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"0.9\" stroke-opacity=\"0.45\"/>",
            fmt_num(n.x),
            fmt_num(n.y + n.header_h),
            fmt_num(n.x + n.w),
            fmt_num(n.y + n.header_h),
            esc_xml(pal.stroke),
        ));
        let title_y = n.y + if n.raw.subtitle.is_some() { 15.0 } else { 17.0 };
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"12.5\" font-weight=\"700\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(n.x + 14.0),
            fmt_num(title_y),
            esc_xml(&n.raw.label),
        ));
        if let Some(ref sub) = n.raw.subtitle {
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(n.x + 14.0),
                fmt_num(n.y + 31.0),
                esc_xml(pal.sub_text),
                esc_xml(sub),
            ));
        }

        let mut ry = n.y + n.header_h + 14.0;
        for f in &n.raw.fields {
            let name_str = match &f.visibility {
                Some(vis) if !vis.is_empty() => format!("{vis} {}", f.name),
                _ => f.name.clone(),
            };
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{}</text>",
                fmt_num(n.x + 14.0),
                fmt_num(ry),
                esc_xml(&name_str),
            ));

            let mut cursor_x = n.x + n.w - 10.0;
            if let Some(ref keys) = f.keys {
                for k in keys.iter().rev() {
                    let kw = ceil4(text_width(k, 7.5, true, 0.05) + 10.0).max(20.0);
                    let kx = cursor_x - kw;
                    let is_pk = k.eq_ignore_ascii_case("PK");
                    let (bfill, bstroke, btext) = if is_pk {
                        ("var(--sc-badge-fill)", "var(--sc-badge-stroke)", "var(--sc-badge-text)")
                    } else {
                        ("var(--sc-badge-neutral-fill)", "var(--sc-pill-border)", "var(--sc-muted)")
                    };
                    out.push(format!(
                        "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"14\" rx=\"4\" fill=\"{bfill}\" stroke=\"{bstroke}\" stroke-width=\"0.8\"/>",
                        fmt_num(kx),
                        fmt_num(ry - 7.0),
                        fmt_num(kw),
                    ));
                    out.push(format!(
                        "  <text x=\"{}\" y=\"{}\" fill=\"{btext}\" font-size=\"7.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                        fmt_num(kx + round4(kw / 2.0)),
                        fmt_num(ry),
                        esc_xml(k),
                    ));
                    cursor_x = kx - 4.0;
                }
            }
            if let Some(ref ftype) = f.field_type {
                out.push(format!(
                    "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"10\" font-family=\"{FONT_MONO}\" text-anchor=\"end\" dominant-baseline=\"central\">{}</text>",
                    fmt_num(cursor_x),
                    fmt_num(ry),
                    esc_xml(ftype),
                ));
            }
            ry += laid.field_row_h;
        }

        out.push("</g>".to_string());
    }

    out.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: out.join("\n"),
        width: laid.svg_w,
        height: laid.svg_h,
    })
}

pub fn render_er_html(
    diagram: &ErDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_er_svg(diagram, options)?;
    let name_of: BTreeMap<&str, &str> = diagram
        .entities
        .iter()
        .map(|e| (e.id.as_str(), e.label.as_str()))
        .collect();
    let total_fields: usize = diagram.entities.iter().map(|e| e.fields.len()).sum();
    let is_class = diagram.effective_mode() == ErKind::Class;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(if is_class {
            "Class Diagram"
        } else {
            "Entity Relationship Diagram"
        });
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} entities · {} relationships",
                diagram.entities.len(),
                diagram.relations.len()
            )
        });
    let table_rows = diagram
        .relations
        .iter()
        .map(|r| {
            let from_name = name_of.get(r.from.as_str()).copied().unwrap_or(&r.from).to_string();
            let to_name = name_of.get(r.to.as_str()).copied().unwrap_or(&r.to).to_string();
            let cards: Vec<&str> = [r.from_card.as_ref(), r.to_card.as_ref()]
                .into_iter()
                .flatten()
                .map(ErCardinality::as_str)
                .collect();
            let card_cell = if cards.is_empty() {
                r.kind.unwrap_or(ErRelationKind::Er).as_str().to_string()
            } else {
                cards.join(" → ")
            };
            let rel_cell = r
                .label
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("→")
                .to_string();
            vec![from_name, card_cell, rel_cell, to_name]
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: if is_class {
                "ELEGANCHART · CLASS SCHEMA"
            } else {
                "ELEGANCHART · ER SCHEMA"
            },
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} entities · {} relations · {}×{}",
                diagram.entities.len(),
                diagram.relations.len(),
                fmt_num(built.width),
                fmt_num(built.height),
            ),
            svg: &built.svg,
            metrics: vec![
                html_metric("Entities", diagram.entities.len(), None, false),
                html_metric("Fields", total_fields, None, false),
                html_metric("Relations", diagram.relations.len(), None, false),
            ],
            table_heading: "Full relationship index",
            table_headers: &["From", "Cardinality", "Relation", "To"],
            table_rows: Some(table_rows),
            footer_left: "eleganchart · schema family",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

// ============================================================================
// Excalidraw v2 export
// ============================================================================

fn entity_hex_colors<'a>(pal: &'a HexPalette, e: &ErEntity) -> (&'a str, &'a str, &'a str) {
    let t = pal.resolve_tone_or_phase(e.tone, e.phase_color);
    (&t.fill, &t.stroke, &t.text)
}

pub(crate) fn build_er_excalidraw_doc(
    diagram: &ErDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let laid = layout_er_diagram(diagram, options)?;
    let pal = resolve_hex_palette(laid.resolved.theme, laid.resolved.profile.as_ref());
    let prefix = sanitize_slug(diagram.id.as_deref().unwrap_or("er"));
    let mut doc = ExcalidrawDoc::new(0x4552_4558_4341_4c49, pal.paper.clone());

    let node_elem_id: Vec<String> = (0..laid.entities.len())
        .map(|i| format!("{prefix}-node-{i}"))
        .collect();
    let mut node_bound: Vec<Vec<ExcalidrawBoundRef>> =
        vec![Vec::new(); laid.entities.len()];

    let mut arrow_ids: Vec<String> = Vec::with_capacity(laid.routes.len());
    for (ri, r) in laid.routes.iter().enumerate() {
        let aid = format!("{prefix}-edge-{ri}");
        let rel = &diagram.relations[r.rel_idx];
        if let Some(&u_idx) = laid.entity_idx_by_id.get(&rel.from) {
            node_bound[u_idx].push(ExcalidrawBoundRef {
                id: aid.clone(),
                kind: "arrow".to_string(),
            });
        }
        if let Some(&v_idx) = laid.entity_idx_by_id.get(&rel.to) {
            if rel.from != rel.to {
                node_bound[v_idx].push(ExcalidrawBoundRef {
                    id: aid.clone(),
                    kind: "arrow".to_string(),
                });
            }
        }
        arrow_ids.push(aid);
    }

    for (ni, n) in laid.entities.iter().enumerate() {
        let eid = node_elem_id[ni].clone();
        let hid = format!("{prefix}-node-hdr-{ni}");
        let hdr_tid = format!("{prefix}-node-hdr-txt-{ni}");
        let tid = format!("{prefix}-node-txt-{ni}");
        let card_grp = vec![format!("{prefix}-card-{ni}")];
        let (bg, stroke, fg) = entity_hex_colors(&pal, &n.raw);
        let bound = std::mem::take(&mut node_bound[ni]);

        doc.rect(eid.clone(), n.x, n.y, n.w, n.h, stroke, &pal.pill_bg)
            .bound(bound)
            .groups(card_grp.clone());
        doc.rect(
            hid.clone(),
            n.x,
            n.y,
            n.w,
            n.header_h,
            stroke,
            bg,
        )
        .stroke_width(1.0)
        .bind_text(hdr_tid.clone())
        .groups(card_grp.clone());

        let has_sub = n.raw.subtitle.as_deref().is_some_and(|s| !s.is_empty());
        let hdr_text = if let Some(ref sub) = n.raw.subtitle {
            if !sub.is_empty() {
                format!("{}\n<<{sub}>>", n.raw.label)
            } else {
                n.raw.label.clone()
            }
        } else {
            n.raw.label.clone()
        };
        let hdr_size = if has_sub { 10.5 } else { 11.5 };
        doc.text(
            hdr_tid,
            n.x + 6.0,
            n.y + 4.0,
            (n.w - 12.0).max(24.0),
            (n.header_h - 8.0).max(16.0),
            hdr_text,
            hdr_size,
            3,
            "center",
            "middle",
            fg,
            Some(&hid),
        )
        .groups(card_grp.clone());

        if !n.raw.fields.is_empty() {
            let mut field_lines: Vec<String> = Vec::with_capacity(n.raw.fields.len());
            for f in &n.raw.fields {
                let mut row = match &f.visibility {
                    Some(v) if !v.is_empty() => format!("{v} {}", f.name),
                    _ => f.name.clone(),
                };
                if let Some(ref ft) = f.field_type {
                    row.push_str(": ");
                    row.push_str(ft);
                }
                if let Some(ref ks) = f.keys {
                    if !ks.is_empty() {
                        row.push_str(" [");
                        row.push_str(&ks.join(","));
                        row.push(']');
                    }
                }
                field_lines.push(row);
            }
            let body = field_lines.join("\n");
            let text_h = ((field_lines.len() as f64) * 14.5)
                .min(n.h - n.header_h - 10.0)
                .max(16.0);
            doc.text(
                tid,
                n.x + 8.0,
                n.y + n.header_h + 6.0,
                (n.w - 16.0).max(24.0),
                text_h,
                body,
                10.5,
                2,
                "left",
                "top",
                &pal.ink,
                None,
            )
            .groups(card_grp);
        }
    }

    for (ri, r) in laid.routes.iter().enumerate() {
        if r.pts.len() < 2 {
            continue;
        }
        let rel = &diagram.relations[r.rel_idx];
        let kind = rel.kind.unwrap_or(ErRelationKind::Er);
        let is_dashed = rel.dashed == Some(true) || kind == ErRelationKind::Implements;
        let p0 = r.pts[0];
        let rel_pts: Vec<[f64; 2]> = r.pts.iter().map(|p| [round4(p.x - p0.x), round4(p.y - p0.y)]).collect();
        let is_curved = laid.resolved.edge_style == EdgeStyle::Curved && rel.from != rel.to;
        let roundness = (laid.resolved.edge_style != EdgeStyle::Sharp).then_some(2);
        let start_id = laid.entity_idx_by_id.get(&rel.from).map(|&idx| node_elem_id[idx].clone());
        let end_id = laid.entity_idx_by_id.get(&rel.to).map(|&idx| node_elem_id[idx].clone());
        let end_arrowhead = match kind {
            ErRelationKind::Extends | ErRelationKind::Implements => Some("triangle_outline"),
            ErRelationKind::Er => None,
            _ => Some("arrow"),
        };
        doc.arrow(arrow_ids[ri].clone(), p0.x, p0.y, rel_pts, &pal.edge, 1.5, if is_dashed { "dashed" } else { "solid" })
            .roundness(roundness)
            .start_binding(start_id, 1.0)
            .end_binding(end_id, 1.0)
            .end_arrowhead(end_arrowhead)
            .elbowed(!is_curved);

        for (tag, pos, card) in [("from", r.from_card_pos, rel.from_card.as_ref()), ("to", r.to_card_pos, rel.to_card.as_ref())] {
            if let (Some(pos), Some(card)) = (pos, card) {
                let txt = card.as_str().to_string();
                let cw = ceil4(text_width(&txt, 9.5, true, 0.0) + 4.0).max(16.0);
                doc.text(format!("{prefix}-card-{tag}-{ri}"), pos.x - cw / 2.0, pos.y - 7.0, cw, 14.0, txt, 9.5, 3, "center", "middle", &pal.ink, None);
            }
        }
        if let Some(ref lb) = r.label_box {
            let (pid, ptid) = (format!("{prefix}-pill-{ri}"), format!("{prefix}-pill-txt-{ri}"));
            doc.rect(pid.clone(), lb.x, lb.y, lb.w, lb.h, &pal.pill_border, &pal.pill_bg)
                .stroke_width(1.0)
                .bind_text(ptid.clone());
            let tw = (lb.w - 8.0).max(16.0);
            doc.text(ptid, lb.x + (lb.w - tw) / 2.0, lb.y + (lb.h - 13.5) / 2.0, tw, 13.5, lb.text.clone(), 10.5, 2, "center", "middle", &pal.pill_text, Some(&pid));
        }
    }

    Ok(doc)
}

pub fn render_er_excalidraw(
    diagram: &ErDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_er_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMERCE_ER: &str = include_str!("../../../examples/commerce-er.mmd");
    const SAAS_BILLING_ER: &str = include_str!("../../../examples/complex/saas-billing-er.mmd");
    const ENTERPRISE_ERP_ER: &str =
        include_str!("../../../examples/extreme/enterprise-erp-er.mmd");
    const SHAPES_CLASS: &str = include_str!("../../../examples/shapes-class.mmd");

    fn extract_rects_by_prefix(svg: &str, needle: &str) -> Vec<Rect> {
        let mut rects = Vec::new();
        let mut rest = svg;
        while let Some(idx) = rest.find(needle) {
            rest = &rest[idx + needle.len()..];
            let tag = &rest[..rest.find("/>").unwrap_or(rest.len())];
            let get_num = |attr: &str| -> f64 {
                let pat = format!("{attr}=\"");
                let start = tag.find(&pat).unwrap() + pat.len();
                let tail = &tag[start..];
                tail[..tail.find('"').unwrap()].parse::<f64>().unwrap()
            };
            rects.push(Rect { x: get_num("x"), y: get_num("y"), w: get_num("width"), h: get_num("height") });
        }
        rects
    }

    fn extract_pill_rects(svg: &str) -> Vec<Rect> {
        extract_rects_by_prefix(svg, "<rect class=\"pill-bg\" ")
    }

    fn extract_entity_rects(svg: &str) -> Vec<Rect> {
        extract_rects_by_prefix(svg, "<rect class=\"node-bg\" ")
    }

    fn assert_svg_valid_and_no_nan(svg: &str) {
        assert!(!svg.contains("NaN"), "SVG must not contain NaN");
        assert!(!svg.contains("Infinity"), "SVG must not contain Infinity");
        assert!(svg.contains("<svg ") && svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn er_commerce_mermaid_and_svg() {
        let diagram = parse_mermaid_er(COMMERCE_ER).unwrap();
        assert_eq!(diagram.effective_mode(), ErKind::Er);
        assert_eq!(diagram.entities.len(), 4);
        assert_eq!(diagram.relations.len(), 3);

        let built = render_er_svg(&diagram, None).unwrap();
        assert_svg_valid_and_no_nan(&built.svg);
        assert!(built.width >= 760.0 && built.height >= 240.0);
        assert!(built.svg.contains("CUSTOMER"));
        assert!(built.svg.contains("LINE_ITEM"));
        assert!(built.svg.contains("PK"));
        assert!(built.svg.contains("FK"));
        assert!(built.svg.contains("0..*"));
        assert!(built.svg.contains("1..*"));
    }

    #[test]
    fn er_saas_billing_no_overlapping_pills_or_trunks() {
        let diagram = parse_mermaid_er(SAAS_BILLING_ER).unwrap();
        assert_eq!(diagram.entities.len(), 8);
        assert_eq!(diagram.relations.len(), 13);

        let opts = RenderOptions {
            theme: Some("light".into()),
            ..Default::default()
        };
        let laid = layout_er_diagram(&diagram, Some(&opts)).unwrap();
        let built = render_er_svg(&diagram, Some(&opts)).unwrap();
        assert_svg_valid_and_no_nan(&built.svg);

        let pills = extract_pill_rects(&built.svg);
        assert_eq!(pills.len(), 13);
        let entities = extract_entity_rects(&built.svg);
        assert_eq!(entities.len(), 8);

        for i in 0..pills.len() {
            for j in (i + 1)..pills.len() {
                assert!(
                    !rects_overlap(pills[i], pills[j], 0.0),
                    "ER pills {i} and {j} overlapped"
                );
            }
            for (ei, &ent) in entities.iter().enumerate() {
                assert!(
                    !rects_overlap(pills[i], ent, 0.0),
                    "ER pill {i} overlapped entity {ei}"
                );
            }
        }

        // No two edges share a collinear vertical trunk on long runs
        for i in 0..laid.routes.len() {
            for j in (i + 1)..laid.routes.len() {
                for s1 in &laid.routes[i].segs {
                    for s2 in &laid.routes[j].segs {
                        if (s1.x1 - s1.x2).abs() < 0.5
                            && (s2.x1 - s2.x2).abs() < 0.5
                            && (s1.x1 - s2.x1).abs() < 3.0
                        {
                            let oy = s1.y1.max(s1.y2).min(s2.y1.max(s2.y2))
                                - s1.y1.min(s1.y2).max(s2.y1.min(s2.y2));
                            assert!(
                                oy <= 14.0,
                                "vertical ER trunks overlapped by {oy}px at x={}",
                                s1.x1
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn er_enterprise_erp_extreme_no_pill_overlaps() {
        let diagram = parse_mermaid_er(ENTERPRISE_ERP_ER).unwrap();
        assert_eq!(diagram.entities.len(), 12);
        assert_eq!(diagram.relations.len(), 21);

        let built = render_er_svg(&diagram, None).unwrap();
        assert_svg_valid_and_no_nan(&built.svg);

        let pills = extract_pill_rects(&built.svg);
        assert_eq!(pills.len(), 21);
        let entities = extract_entity_rects(&built.svg);
        assert_eq!(entities.len(), 12);

        for i in 0..pills.len() {
            for j in (i + 1)..pills.len() {
                assert!(
                    !rects_overlap(pills[i], pills[j], 0.0),
                    "ERP pills {i} and {j} overlapped"
                );
            }
            for (ei, &ent) in entities.iter().enumerate() {
                assert!(
                    !rects_overlap(pills[i], ent, 0.0),
                    "ERP pill {i} overlapped entity {ei}"
                );
            }
        }
    }

    #[test]
    fn er_class_diagram_shapes_and_html_inspector() {
        let diagram = parse_mermaid_class(SHAPES_CLASS).unwrap();
        assert_eq!(diagram.effective_mode(), ErKind::Class);
        assert_eq!(diagram.entities.len(), 4);
        assert_eq!(
            diagram
                .relations
                .iter()
                .filter(|r| r.kind == Some(ErRelationKind::Implements))
                .count(),
            3
        );
        assert_eq!(diagram.entities[0].subtitle.as_deref(), Some("interface"));

        let opts = RenderOptions {
            profile: Some(crate::profiles::ProfileSpec::Name("editorial-warm".into())),
            ..Default::default()
        };
        let html = render_er_html(&diagram, Some(&opts)).unwrap();
        assert!(!html.contains("NaN") && !html.contains("Infinity"));
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("Renderer"));
        assert!(html.contains("GraphRenderer"));
        assert!(html.contains("--color-accent: #bf4520;"));
    }

    #[test]
    fn er_json_input_and_excalidraw_v2() {
        let raw: Value = serde_json::from_str(
            r#"{
            "kind": "er",
            "title": "Orders & <Special> \"Schema\"",
            "direction": "TD",
            "entities": [
                {
                    "id": "ACCOUNT",
                    "label": "Account",
                    "phaseColor": "blue",
                    "fields": [
                        { "name": "id", "type": "uuid", "keys": ["PK"] },
                        { "name": "email", "type": "text", "keys": ["UK"] }
                    ]
                },
                {
                    "id": "TOKEN",
                    "label": "API <Token>",
                    "phaseColor": "teal",
                    "fields": [
                        { "name": "id", "type": "uuid", "keys": ["PK"] },
                        { "name": "account_id", "type": "uuid", "keys": ["FK"] }
                    ]
                }
            ],
            "relations": [
                {
                    "from": "ACCOUNT",
                    "to": "TOKEN",
                    "fromCard": "1",
                    "toCard": "0..*",
                    "label": "owns & issues"
                }
            ]
        }"#,
        )
        .unwrap();

        let diagram = parse_json_er(&raw).unwrap();
        assert_eq!(diagram.direction, Some(Direction::TD));
        assert_eq!(diagram.entities.len(), 2);
        assert_eq!(diagram.relations.len(), 1);
        assert_eq!(diagram.relations[0].from_card, Some(ErCardinality::One));
        assert_eq!(diagram.relations[0].to_card, Some(ErCardinality::ZeroOrMore));

        for preset in ["c4", "formal", "executive", "report", "circuit"] {
            let opts = RenderOptions {
                preset: Some(preset.into()),
                ..Default::default()
            };
            let built = render_er_svg(&diagram, Some(&opts)).unwrap();
            assert_svg_valid_and_no_nan(&built.svg);
            assert!(built.svg.contains("API &lt;Token&gt;"));
            assert!(built.svg.contains("owns &amp; issues"));

            let html = render_er_html(&diagram, Some(&opts)).unwrap();
            assert!(!html.contains("NaN") && !html.contains("Infinity"));
            assert!(html.contains("<!doctype html>"));

            let exc_str = render_er_excalidraw(&diagram, Some(&opts)).unwrap();
            let exc_str_2 = render_er_excalidraw(&diagram, Some(&opts)).unwrap();
            assert_eq!(exc_str, exc_str_2, "{preset}: Excalidraw export must be deterministic");
            assert!(!exc_str.contains("NaN") && !exc_str.contains("Infinity"));
            assert!(!exc_str.contains("var(--"), "{preset}: unresolved CSS var in Excalidraw JSON");
            let exc: Value = serde_json::from_str(&exc_str).unwrap();
            assert_eq!(exc["type"], "excalidraw");
            assert_eq!(exc["version"], 2);
            let elems = exc["elements"].as_array().unwrap();
            assert!(!elems.is_empty());

            let ids: BTreeSet<&str> = elems
                .iter()
                .filter_map(|e| e["id"].as_str())
                .collect();
            assert_eq!(ids.len(), elems.len());
            for e in elems {
                if let Some(cid) = e["containerId"].as_str() {
                    assert!(ids.contains(cid), "missing containerId {cid}");
                }
                if let Some(sb) = e["startBinding"]["elementId"].as_str() {
                    assert!(ids.contains(sb), "missing startBinding {sb}");
                }
                if let Some(eb) = e["endBinding"]["elementId"].as_str() {
                    assert!(ids.contains(eb), "missing endBinding {eb}");
                }
            }
        }
    }

    #[test]
    fn er_td_direction_and_profiles_dark_light() {
        let mut diagram = parse_mermaid_er(SAAS_BILLING_ER).unwrap();
        diagram.direction = Some(Direction::TD);

        for (preset, expected_theme_attr) in [
            ("c4", "data-theme=\"light\""),
            ("c4-dark", "data-theme=\"dark\""),
            ("formal", "data-theme=\"dark\""),
            ("executive", "data-theme=\"light\""),
            ("report", "data-theme=\"light\""),
            ("circuit", "data-theme=\"dark\""),
            ("print", "data-theme=\"light\""),
            ("neon", "data-theme=\"dark\""),
        ] {
            let opts = RenderOptions {
                preset: Some(preset.into()),
                ..Default::default()
            };
            let built = render_er_svg(&diagram, Some(&opts)).unwrap();
            assert_svg_valid_and_no_nan(&built.svg);
            assert!(
                built.svg.contains(expected_theme_attr),
                "{preset}: expected {expected_theme_attr}"
            );
            let pills = extract_pill_rects(&built.svg);
            let entities = extract_entity_rects(&built.svg);
            assert_eq!(pills.len(), 13);
            for i in 0..pills.len() {
                for j in (i + 1)..pills.len() {
                    assert!(
                        !rects_overlap(pills[i], pills[j], 0.0),
                        "{preset} TD: pills {i} and {j} overlapped"
                    );
                }
                for (ei, &ent) in entities.iter().enumerate() {
                    assert!(
                        !rects_overlap(pills[i], ent, 0.0),
                        "{preset} TD: pill {i} overlapped entity {ei}"
                    );
                }
            }
        }
    }

    #[test]
    fn er_parser_and_class_parser_variants_and_errors() {
        let er_src = r#"
%% title: Auth & Sessions
erDiagram
  USER ["User Account"] {
    uuid id PK "primary key"
    string email UK,FK
  }
  SESSION {
    uuid id PK
  }
  USER |o..o| SESSION : "may hold"
"#;
        let er = parse_mermaid_er(er_src).unwrap();
        assert_eq!(er.title.as_deref(), Some("Auth & Sessions"));
        assert_eq!(er.entities[0].label, "User Account");
        assert_eq!(
            er.entities[0].fields[1].keys.as_deref(),
            Some(&["UK".to_string(), "FK".to_string()][..])
        );
        assert_eq!(er.relations[0].from_card, Some(ErCardinality::ZeroOrOne));
        assert_eq!(er.relations[0].to_card, Some(ErCardinality::ZeroOrOne));
        assert_eq!(er.relations[0].dashed, Some(true));

        let built = render_er_svg(&er, Some(&RenderOptions {
            edge_style: Some("sharp".into()),
            ..Default::default()
        })).unwrap();
        assert_svg_valid_and_no_nan(&built.svg);
        assert!(built.svg.contains("0..1"));
        assert!(built.svg.contains("UK"));

        let cls_src = r#"
classDiagram
  direction TD
  class Order ["Order Aggregate"] {
    <<aggregate>>
    -UUID id
    +calculateTotal()
  }
  class LineItem {
    #int qty
  }
  Order *-- LineItem : contains
  LineItem <-- Discount : applies
  Service ..> Order : creates
  Base <|-- Order : inherits
  Order : ~String currency
"#;
        let cls = parse_mermaid_class(cls_src).unwrap();
        assert_eq!(cls.direction, Some(Direction::TD));
        assert_eq!(cls.entities[0].label, "Order Aggregate");
        assert_eq!(cls.entities[0].subtitle.as_deref(), Some("aggregate"));
        assert_eq!(cls.entities[0].fields[0].visibility.as_deref(), Some("-"));
        assert_eq!(cls.entities[0].fields[0].field_type.as_deref(), Some("UUID"));
        assert_eq!(cls.entities[0].fields[0].name, "id");
        assert_eq!(cls.relations[0].kind, Some(ErRelationKind::Composition));
        assert_eq!(cls.relations[1].from, "Discount");
        assert_eq!(cls.relations[1].to, "LineItem");
        assert_eq!(cls.relations[2].dashed, Some(true));
        assert_eq!(cls.relations[3].kind, Some(ErRelationKind::Extends));

        let cls_svg = render_er_svg(&cls, Some(&RenderOptions {
            edge_style: Some("curved".into()),
            ..Default::default()
        })).unwrap();
        assert_svg_valid_and_no_nan(&cls_svg.svg);
        assert!(cls_svg.svg.contains("aggregate"));

        let cls_exc = render_er_excalidraw(&cls, None).unwrap();
        let exc_v: Value = serde_json::from_str(&cls_exc).unwrap();
        assert_eq!(exc_v["type"], "excalidraw");
        assert_eq!(exc_v["version"], 2);

        // Error paths
        assert!(parse_mermaid_er("erDiagram\n  A {\n    uuid id\n").is_err());
        assert!(parse_mermaid_class("classDiagram\n  class A {\n").is_err());
        let bad_kind: Value =
            serde_json::from_str(r#"{ "kind": "sequence", "entities": [], "relations": [] }"#)
                .unwrap();
        assert!(parse_json_er(&bad_kind).is_err());
        let cls_kind: Value =
            serde_json::from_str(r#"{ "kind": "class", "entities": [{ "id": "A" }], "relations": [] }"#)
                .unwrap();
        assert!(parse_json_er(&cls_kind).is_ok());
    }
}
