use std::collections::{BTreeMap, BTreeSet};

use crate::document::DiagramDocument;
use crate::editorial::types::{
    Direction, EditorialEdge, EditorialNode, EditorialNodeShape, EditorialPhaseColor,
    EditorialSection, EditorialTone,
};
use crate::frontends::json::infer_section_legend;
use crate::frontends::mermaid::MermaidParseOptions;
use crate::parse_util::split_label_and_sublabel;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Ident(String),
    Quoted(String),
    Html(String),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Semi,
    Comma,
    Eq,
    Colon,
    Arrow,
    UndirEdge,
}

fn lex_dot(input: &str) -> Result<Vec<Token>, String> {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut tokens = Vec::new();

    while i < len {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        // Line comments: // or #
        if (b == b'/' && i + 1 < len && bytes[i + 1] == b'/') || b == b'#' {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comments: /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut closed = false;
            while i + 1 < len {
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err("Unterminated /* ... */ block comment in DOT input.".to_string());
            }
            continue;
        }

        match b {
            b'{' => {
                tokens.push(Token::LBrace);
                i += 1;
            }
            b'}' => {
                tokens.push(Token::RBrace);
                i += 1;
            }
            b'[' => {
                tokens.push(Token::LBracket);
                i += 1;
            }
            b']' => {
                tokens.push(Token::RBracket);
                i += 1;
            }
            b';' => {
                tokens.push(Token::Semi);
                i += 1;
            }
            b',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            b'=' => {
                tokens.push(Token::Eq);
                i += 1;
            }
            b':' => {
                tokens.push(Token::Colon);
                i += 1;
            }
            b'-' if i + 1 < len && bytes[i + 1] == b'>' => {
                tokens.push(Token::Arrow);
                i += 2;
            }
            b'-' if i + 1 < len && bytes[i + 1] == b'-' => {
                tokens.push(Token::UndirEdge);
                i += 2;
            }
            b'"' => {
                i += 1;
                let mut s = String::new();
                let mut closed = false;
                while i < len {
                    let ch = input[i..].chars().next().unwrap();
                    i += ch.len_utf8();
                    if ch == '"' {
                        closed = true;
                        break;
                    }
                    if ch == '\\' && i < len {
                        let next = input[i..].chars().next().unwrap();
                        i += next.len_utf8();
                        match next {
                            'n' | 'l' | 'r' => s.push('\n'),
                            't' => s.push(' '),
                            '\\' => s.push('\\'),
                            '"' => s.push('"'),
                            '\n' => {}
                            other => {
                                s.push('\\');
                                s.push(other);
                            }
                        }
                    } else {
                        s.push(ch);
                    }
                }
                if !closed {
                    return Err("Unterminated quoted string in DOT input.".to_string());
                }
                tokens.push(Token::Quoted(s));
            }
            b'<' => {
                i += 1;
                let mut depth = 1usize;
                let mut raw = String::new();
                while i < len && depth > 0 {
                    let ch = input[i..].chars().next().unwrap();
                    i += ch.len_utf8();
                    if ch == '<' {
                        depth += 1;
                        raw.push(ch);
                    } else if ch == '>' {
                        depth -= 1;
                        if depth > 0 {
                            raw.push(ch);
                        }
                    } else {
                        raw.push(ch);
                    }
                }
                if depth > 0 {
                    return Err("Unterminated HTML-like <...> label in DOT input.".to_string());
                }
                tokens.push(Token::Html(strip_html_label(&raw)));
            }
            _ => {
                let start = i;
                while i < len {
                    let ch = input[i..].chars().next().unwrap();
                    if ch.is_ascii_whitespace()
                        || matches!(
                            ch,
                            '{' | '}' | '[' | ']' | ';' | ',' | '=' | ':' | '"' | '<' | '#'
                        )
                        || (ch == '-' && i + 1 < len && matches!(bytes[i + 1], b'>' | b'-'))
                        || (ch == '/' && i + 1 < len && matches!(bytes[i + 1], b'/' | b'*'))
                    {
                        break;
                    }
                    i += ch.len_utf8();
                }
                let word = input[start..i].to_string();
                if word.is_empty() {
                    let ch = input[i..].chars().next().unwrap();
                    return Err(format!("Unexpected character '{ch}' in DOT input."));
                }
                tokens.push(Token::Ident(word));
            }
        }
    }

    Ok(tokens)
}

fn strip_html_label(raw: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag_buf = String::new();

    for ch in raw.chars() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let t = tag_buf.trim().to_ascii_lowercase();
                if t.starts_with("br") || t == "/tr" || t == "/p" {
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                } else if t == "/td" && !out.ends_with(' ') && !out.ends_with('\n') {
                    out.push(' ');
                }
                tag_buf.clear();
            } else {
                tag_buf.push(ch);
            }
        } else if ch == '<' {
            in_tag = true;
            tag_buf.clear();
        } else {
            out.push(ch);
        }
    }

    let decoded = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ");

    decoded
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn token_as_str(tok: &Token) -> Option<&str> {
    match tok {
        Token::Ident(s) | Token::Quoted(s) | Token::Html(s) => Some(s.as_str()),
        _ => None,
    }
}

fn is_keyword(tok: &Token, kw: &str) -> bool {
    matches!(tok, Token::Ident(s) if s.eq_ignore_ascii_case(kw))
}

#[derive(Debug, Clone, Default)]
struct ScopeDefaults {
    node_attrs: BTreeMap<String, String>,
    edge_attrs: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
struct ClusterScope {
    parent: Option<usize>,
    is_visual_zone: bool,
    label: String,
}

#[derive(Debug, Clone, Default)]
struct NodeAccum {
    id: String,
    attrs: BTreeMap<String, String>,
    zone_scope: Option<usize>,
    explicitly_declared: bool,
}

#[derive(Debug, Clone)]
struct EdgeAccum {
    from: String,
    to: String,
    attrs: BTreeMap<String, String>,
    directed: bool,
}

struct DotParser {
    tokens: Vec<Token>,
    pos: usize,
    is_digraph: bool,
    graph_label: Option<String>,
    direction: Direction,
    nodes: Vec<NodeAccum>,
    node_idx: BTreeMap<String, usize>,
    edges: Vec<EdgeAccum>,
    scopes: Vec<ClusterScope>,
}

impl DotParser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_n(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    fn next(&mut self) -> Option<Token> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn skip_semis_and_commas(&mut self) {
        while matches!(self.peek(), Some(Token::Semi | Token::Comma)) {
            self.pos += 1;
        }
    }

    fn parse_attr_list(&mut self) -> Result<BTreeMap<String, String>, String> {
        let mut attrs = BTreeMap::new();
        while matches!(self.peek(), Some(Token::LBracket)) {
            self.pos += 1;
            while let Some(tok) = self.peek() {
                if matches!(tok, Token::RBracket) {
                    self.pos += 1;
                    break;
                }
                if matches!(tok, Token::Comma | Token::Semi) {
                    self.pos += 1;
                    continue;
                }
                let key = match self.next().and_then(|t| token_as_str(&t).map(str::to_string)) {
                    Some(k) => k.to_ascii_lowercase(),
                    None => {
                        return Err("Expected attribute name inside [...] in DOT input.".to_string())
                    }
                };
                let val = if matches!(self.peek(), Some(Token::Eq)) {
                    self.pos += 1;
                    match self.next().and_then(|t| token_as_str(&t).map(str::to_string)) {
                        Some(v) => v,
                        None => {
                            return Err(format!("Expected value after '{key}=' in DOT input."))
                        }
                    }
                } else {
                    "true".to_string()
                };
                attrs.insert(key, val);
            }
        }
        Ok(attrs)
    }

    fn ensure_node(&mut self, id: &str, scope_id: Option<usize>, explicit: bool, defaults: &BTreeMap<String, String>) -> usize {
        if let Some(&idx) = self.node_idx.get(id) {
            if explicit && !self.nodes[idx].explicitly_declared {
                self.nodes[idx].explicitly_declared = true;
                for (k, v) in defaults {
                    self.nodes[idx].attrs.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
            if let Some(sid) = scope_id {
                if self.nodes[idx].zone_scope.is_none() || explicit {
                    self.nodes[idx].zone_scope = Some(sid);
                }
            }
            idx
        } else {
            let idx = self.nodes.len();
            self.node_idx.insert(id.to_string(), idx);
            self.nodes.push(NodeAccum {
                id: id.to_string(),
                attrs: defaults.clone(),
                zone_scope: scope_id,
                explicitly_declared: explicit,
            });
            idx
        }
    }

    fn consume_port_compass(&mut self) {
        while matches!(self.peek(), Some(Token::Colon)) {
            self.pos += 1;
            if self.peek().and_then(token_as_str).is_some() {
                self.pos += 1;
            }
        }
    }

    fn parse_endpoint_group(
        &mut self,
        scope_id: Option<usize>,
        defaults: &ScopeDefaults,
    ) -> Result<Vec<String>, String> {
        if matches!(self.peek(), Some(Token::LBrace)) {
            self.pos += 1;
            let mut ids = Vec::new();
            while let Some(tok) = self.peek() {
                if matches!(tok, Token::RBrace) {
                    self.pos += 1;
                    break;
                }
                if matches!(tok, Token::Semi | Token::Comma) {
                    self.pos += 1;
                    continue;
                }
                if let Some(id) = token_as_str(tok).map(str::to_string) {
                    self.pos += 1;
                    self.consume_port_compass();
                    self.ensure_node(&id, scope_id, false, &defaults.node_attrs);
                    ids.push(id);
                } else {
                    self.pos += 1;
                }
            }
            Ok(ids)
        } else if is_keyword(self.peek().unwrap_or(&Token::Semi), "subgraph") {
            let nodes_before = self.nodes.len();
            self.parse_subgraph(scope_id, defaults)?;
            let added: Vec<String> = self.nodes[nodes_before..]
                .iter()
                .map(|n| n.id.clone())
                .collect();
            Ok(added)
        } else if let Some(id) = self.peek().and_then(token_as_str).map(str::to_string) {
            self.pos += 1;
            self.consume_port_compass();
            Ok(vec![id])
        } else {
            Err("Expected node identifier in DOT edge statement.".to_string())
        }
    }

    fn parse_subgraph(
        &mut self,
        parent_scope: Option<usize>,
        parent_defaults: &ScopeDefaults,
    ) -> Result<(), String> {
        let mut explicit_subgraph = false;
        let mut raw_name: Option<String> = None;

        if self.peek().is_some_and(|t| is_keyword(t, "subgraph")) {
            explicit_subgraph = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(Token::LBrace)) {
                if let Some(name) = self.peek().and_then(token_as_str).map(str::to_string) {
                    raw_name = Some(name);
                    self.pos += 1;
                }
            }
        }

        if !matches!(self.peek(), Some(Token::LBrace)) {
            return Err("Expected '{' to open DOT subgraph block.".to_string());
        }
        self.pos += 1;

        let is_cluster = raw_name
            .as_deref()
            .is_some_and(|n| n.to_ascii_lowercase().starts_with("cluster"));
        let default_label = raw_name
            .as_deref()
            .map(|n| {
                n.strip_prefix("cluster_")
                    .or_else(|| n.strip_prefix("cluster"))
                    .unwrap_or(n)
                    .replace('_', " ")
                    .trim()
                    .to_string()
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_default();

        let new_scope_id = self.scopes.len();
        self.scopes.push(ClusterScope {
            parent: parent_scope,
            is_visual_zone: is_cluster,
            label: default_label,
        });

        let active_scope = if explicit_subgraph || is_cluster {
            Some(new_scope_id)
        } else {
            parent_scope
        };

        let mut defaults = parent_defaults.clone();
        self.parse_block_body(active_scope, Some(new_scope_id), &mut defaults)?;
        Ok(())
    }

    fn apply_graph_attr(&mut self, key: &str, val: &str, current_cluster: Option<usize>) {
        let k = key.to_ascii_lowercase();
        match k.as_str() {
            "rankdir" => match val.trim().to_ascii_uppercase().as_str() {
                "LR" | "RL" => self.direction = Direction::LR,
                "TD" | "TB" | "BT" => self.direction = Direction::TD,
                _ => {}
            },
            "label" => {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    if let Some(cid) = current_cluster {
                        self.scopes[cid].label = clean;
                        self.scopes[cid].is_visual_zone = true;
                    } else if self.graph_label.is_none() {
                        self.graph_label = Some(clean);
                    }
                }
            }
            _ => {}
        }
    }

    fn parse_block_body(
        &mut self,
        node_scope: Option<usize>,
        cluster_scope: Option<usize>,
        defaults: &mut ScopeDefaults,
    ) -> Result<(), String> {
        while let Some(tok) = self.peek().cloned() {
            match tok {
                Token::RBrace => {
                    self.pos += 1;
                    return Ok(());
                }
                Token::Semi | Token::Comma => {
                    self.pos += 1;
                }
                Token::LBrace => {
                    self.parse_subgraph(node_scope, defaults)?;
                }
                _ if is_keyword(&tok, "subgraph") => {
                    self.parse_subgraph(node_scope, defaults)?;
                }
                _ if is_keyword(&tok, "graph") && matches!(self.peek_n(1), Some(Token::LBracket)) => {
                    self.pos += 1;
                    let attrs = self.parse_attr_list()?;
                    for (k, v) in attrs {
                        self.apply_graph_attr(&k, &v, cluster_scope);
                    }
                }
                _ if is_keyword(&tok, "node") && matches!(self.peek_n(1), Some(Token::LBracket)) => {
                    self.pos += 1;
                    let attrs = self.parse_attr_list()?;
                    for (k, v) in attrs {
                        defaults.node_attrs.insert(k, v);
                    }
                }
                _ if is_keyword(&tok, "edge") && matches!(self.peek_n(1), Some(Token::LBracket)) => {
                    self.pos += 1;
                    let attrs = self.parse_attr_list()?;
                    for (k, v) in attrs {
                        defaults.edge_attrs.insert(k, v);
                    }
                }
                _ => {
                    // Check graph attribute statement: key = val
                    if matches!(self.peek_n(1), Some(Token::Eq)) {
                        if let Some(key) = token_as_str(&tok).map(str::to_string) {
                            self.pos += 2;
                            let val = self
                                .next()
                                .and_then(|t| token_as_str(&t).map(str::to_string))
                                .ok_or_else(|| {
                                    format!("Expected value after '{key}=' in DOT input.")
                                })?;
                            self.apply_graph_attr(&key, &val, cluster_scope);
                            self.skip_semis_and_commas();
                            continue;
                        }
                    }

                    // Otherwise node statement or edge chain
                    let first_group = self.parse_endpoint_group(node_scope, defaults)?;
                    if matches!(self.peek(), Some(Token::Arrow | Token::UndirEdge)) {
                        let mut groups = vec![first_group];
                        let mut directed_flags = Vec::new();
                        while matches!(self.peek(), Some(Token::Arrow | Token::UndirEdge)) {
                            let is_arrow = matches!(self.next(), Some(Token::Arrow));
                            directed_flags.push(is_arrow || self.is_digraph);
                            groups.push(self.parse_endpoint_group(node_scope, defaults)?);
                        }
                        let mut edge_attrs = defaults.edge_attrs.clone();
                        if matches!(self.peek(), Some(Token::LBracket)) {
                            for (k, v) in self.parse_attr_list()? {
                                edge_attrs.insert(k, v);
                            }
                        }
                        for g in &groups {
                            for id in g {
                                self.ensure_node(id, node_scope, false, &defaults.node_attrs);
                            }
                        }
                        for pair_idx in 0..directed_flags.len() {
                            for u in &groups[pair_idx] {
                                for v in &groups[pair_idx + 1] {
                                    self.edges.push(EdgeAccum {
                                        from: u.clone(),
                                        to: v.clone(),
                                        attrs: edge_attrs.clone(),
                                        directed: directed_flags[pair_idx],
                                    });
                                }
                            }
                        }
                    } else if first_group.len() == 1 {
                        let id = &first_group[0];
                        let idx = self.ensure_node(id, node_scope, true, &defaults.node_attrs);
                        if matches!(self.peek(), Some(Token::LBracket)) {
                            let attrs = self.parse_attr_list()?;
                            for (k, v) in attrs {
                                self.nodes[idx].attrs.insert(k, v);
                            }
                        }
                    }
                    self.skip_semis_and_commas();
                }
            }
        }

        Err("Unclosed '{' in DOT graph.".to_string())
    }

    fn resolve_zone(&self, scope_id: Option<usize>) -> Option<String> {
        let mut parts = Vec::new();
        let mut cur = scope_id;
        let mut seen = BTreeSet::new();
        while let Some(sid) = cur {
            if !seen.insert(sid) {
                break;
            }
            let sc = &self.scopes[sid];
            if sc.is_visual_zone && !sc.label.is_empty() {
                parts.push(sc.label.clone());
            }
            cur = sc.parent;
        }
        if parts.is_empty() {
            None
        } else {
            parts.reverse();
            Some(parts.join(" / "))
        }
    }
}

fn map_dot_shape(raw: Option<&str>) -> Option<EditorialNodeShape> {
    let s = raw?.trim().to_ascii_lowercase();
    match s.as_str() {
        "diamond" | "mdiamond" => Some(EditorialNodeShape::Diamond),
        "circle" | "doublecircle" | "mcircle" | "point" | "ellipse" | "oval" => {
            Some(EditorialNodeShape::Circle)
        }
        "cylinder" => Some(EditorialNodeShape::Database),
        "hexagon" => Some(EditorialNodeShape::Hexagon),
        "actor" | "person" => Some(EditorialNodeShape::Person),
        "cds" | "queue" | "folder" => Some(EditorialNodeShape::Queue),
        "component" | "tab" | "box3d" | "note" => Some(EditorialNodeShape::Subroutine),
        "plaintext" | "plain" | "none" => Some(EditorialNodeShape::Plain),
        "box" | "rect" | "rectangle" | "square" | "record" | "mrecord" => {
            Some(EditorialNodeShape::Box)
        }
        _ => None,
    }
}

pub(super) fn infer_color_style(raw: &str) -> (Option<EditorialPhaseColor>, Option<EditorialTone>) {
    let s = raw.trim().to_ascii_lowercase();
    if s.contains("red")
        || s.contains("crimson")
        || s.contains("coral")
        || s.contains("salmon")
        || s.contains("tomato")
        || s.starts_with("#f8")
        || s.starts_with("#ef")
        || s.starts_with("#dc")
    {
        return (None, Some(EditorialTone::Focal));
    }
    if s.contains("amber")
        || s.contains("gold")
        || s.contains("orange")
        || s.contains("yellow")
        || s.starts_with("#fb")
        || s.starts_with("#f5")
        || s.starts_with("#d9")
    {
        return (Some(EditorialPhaseColor::Orange), Some(EditorialTone::Warn));
    }
    if s.contains("green")
        || s.contains("emerald")
        || s.contains("mint")
        || s.starts_with("#10")
        || s.starts_with("#05")
        || s.starts_with("#34")
    {
        return (Some(EditorialPhaseColor::Teal), Some(EditorialTone::Closed));
    }
    if s.contains("teal") || s.contains("cyan") || s.contains("aqua") {
        return (Some(EditorialPhaseColor::Teal), None);
    }
    if s.contains("blue")
        || s.contains("navy")
        || s.contains("azure")
        || s.contains("indigo")
        || s.starts_with("#25")
        || s.starts_with("#3b")
        || s.starts_with("#60")
    {
        return (Some(EditorialPhaseColor::Blue), None);
    }
    if s.contains("purple")
        || s.contains("violet")
        || s.contains("lavender")
        || s.contains("plum")
        || s.starts_with("#7c")
        || s.starts_with("#a7")
    {
        return (Some(EditorialPhaseColor::Purple), None);
    }
    if s.contains("pink") || s.contains("magenta") || s.contains("rose") {
        return (Some(EditorialPhaseColor::Pink), None);
    }
    if s.contains("tan") || s.contains("beige") || s.contains("wheat") || s.contains("linen") {
        return (Some(EditorialPhaseColor::Tan), None);
    }
    if s.contains("gray") || s.contains("grey") || s.contains("slate") {
        return (None, Some(EditorialTone::Muted));
    }
    (None, None)
}

fn has_style_flag(style_attr: Option<&str>, flag: &str) -> bool {
    style_attr
        .unwrap_or("")
        .split([',', ' '])
        .any(|tok| tok.trim().eq_ignore_ascii_case(flag))
}

/// Parse Graphviz DOT (`digraph` / `graph`) input into a `DiagramDocument::Section`.
pub fn parse_dot(input: &str, opts: Option<&MermaidParseOptions>) -> Result<DiagramDocument, String> {
    let tokens = lex_dot(input)?;
    if tokens.is_empty() {
        return Err("DOT input is empty.".to_string());
    }

    let mut parser = DotParser {
        tokens,
        pos: 0,
        is_digraph: true,
        graph_label: None,
        direction: Direction::LR,
        nodes: Vec::new(),
        node_idx: BTreeMap::new(),
        edges: Vec::new(),
        scopes: Vec::new(),
    };

    if parser.peek().is_some_and(|t| is_keyword(t, "strict")) {
        parser.pos += 1;
    }

    match parser.peek() {
        Some(t) if is_keyword(t, "digraph") => {
            parser.is_digraph = true;
            parser.pos += 1;
        }
        Some(t) if is_keyword(t, "graph") => {
            parser.is_digraph = false;
            parser.pos += 1;
        }
        _ => {
            return Err("Expected 'digraph' or 'graph' header in DOT input.".to_string());
        }
    }

    let mut graph_id = "dot".to_string();
    if !matches!(parser.peek(), Some(Token::LBrace)) {
        if let Some(name) = parser.next().and_then(|t| token_as_str(&t).map(str::to_string)) {
            if !name.is_empty() {
                graph_id = name;
            }
        }
    }

    if !matches!(parser.next(), Some(Token::LBrace)) {
        return Err("Expected '{' after DOT graph header.".to_string());
    }

    let mut root_defaults = ScopeDefaults::default();
    parser.parse_block_body(None, None, &mut root_defaults)?;

    if parser.nodes.is_empty() {
        return Err("DOT graph contains zero nodes.".to_string());
    }

    let nodes: Vec<EditorialNode> = parser
        .nodes
        .iter()
        .map(|n| {
            let raw_label = n
                .attrs
                .get("label")
                .map(|s| s.as_str())
                .unwrap_or(n.id.as_str());
            let (lbl, sublabel, sublabel_lines) = split_label_and_sublabel(raw_label);
            let label = if lbl.is_empty() { n.id.clone() } else { lbl };

            let raw_shape = n.attrs.get("shape").map(String::as_str);
            let shape = map_dot_shape(raw_shape);
            let style = n.attrs.get("style").map(String::as_str);
            let dashed = has_style_flag(style, "dashed").then_some(true);
            let dotted = has_style_flag(style, "dotted").then_some(true);
            let end = raw_shape
                .is_some_and(|s| s.eq_ignore_ascii_case("doublecircle"))
                .then_some(true);

            let (phase_color, tone) = n
                .attrs
                .get("fillcolor")
                .or_else(|| n.attrs.get("color"))
                .map(|c| infer_color_style(c))
                .unwrap_or((None, None));

            EditorialNode {
                id: n.id.clone(),
                label,
                sublabel,
                sublabel_lines,
                shape,
                tone,
                phase_color,
                dashed,
                dotted,
                end,
                zone: parser.resolve_zone(n.zone_scope),
                ..Default::default()
            }
        })
        .collect();

    let edges: Vec<EditorialEdge> = parser
        .edges
        .iter()
        .map(|e| {
            let dir_attr = e.attrs.get("dir").map(|s| s.trim().to_ascii_lowercase());
            let (from, to, bidirectional) = match dir_attr.as_deref() {
                Some("back") => (e.to.clone(), e.from.clone(), None),
                Some("both") => (e.from.clone(), e.to.clone(), Some(true)),
                _ if !e.directed => (e.from.clone(), e.to.clone(), None),
                _ => (e.from.clone(), e.to.clone(), None),
            };
            let style = e.attrs.get("style").map(String::as_str);
            let dashed = has_style_flag(style, "dashed").then_some(true);
            let dotted = has_style_flag(style, "dotted").then_some(true);
            let penwidth_thick = e
                .attrs
                .get("penwidth")
                .and_then(|p| p.parse::<f64>().ok())
                .is_some_and(|w| w >= 2.2);
            let thick = (has_style_flag(style, "bold") || penwidth_thick).then_some(true);
            let tone = e.attrs.get("color").and_then(|c| {
                let (_, t) = infer_color_style(c);
                match t {
                    Some(EditorialTone::Focal) | Some(EditorialTone::Warn) => t,
                    _ if c.to_ascii_lowercase().contains("blue") => Some(EditorialTone::Link),
                    _ => None,
                }
            });
            let label = e
                .attrs
                .get("label")
                .map(|s| s.replace('\n', " ").trim().to_string())
                .filter(|s| !s.is_empty());

            EditorialEdge {
                from,
                to,
                label,
                tone,
                dashed,
                dotted,
                thick,
                bidirectional,
                ..Default::default()
            }
        })
        .collect();

    let direction = opts.and_then(|o| o.direction).unwrap_or(parser.direction);
    let title = opts
        .and_then(|o| o.title.clone())
        .or(parser.graph_label);

    let mut sec = EditorialSection {
        id: graph_id,
        title,
        subtitle: None,
        direction,
        diagram_kind: None,
        nodes,
        edges,
        legend: Vec::new(),
    };
    sec.legend = infer_section_legend(&sec);

    Ok(DiagramDocument::Section(sec))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::OutputFormat;

    #[test]
    fn parses_digraph_with_nested_clusters_html_labels_and_chains() {
        let src = r#"
        // Service mesh topology
        strict digraph service_mesh {
            rankdir=TD;
            label="Service Mesh";
            node [shape=box];

            subgraph cluster_edge {
                label="Edge Tier";
                gateway [label=<<B>API Gateway</B><BR/>Envoy v1.30>, shape=hexagon, fillcolor=blue];
            }

            subgraph cluster_core {
                label="Core Platform";
                subgraph cluster_data {
                    label="Data Store";
                    pg [label="Postgres", shape=cylinder, fillcolor=teal];
                }
                orders [label="Orders\nService", style=dashed, fillcolor=orange];
            }

            gateway -> orders -> pg [label="gRPC", style=dashed, penwidth=2.5];
        }
        "#;

        let doc = parse_dot(src, None).expect("parse dot");
        let DiagramDocument::Section(sec) = &doc else {
            panic!("expected Section");
        };
        assert_eq!(sec.direction, Direction::TD);
        assert_eq!(sec.title.as_deref(), Some("Service Mesh"));
        assert_eq!(sec.nodes.len(), 3);
        assert_eq!(sec.edges.len(), 2);

        let gw = sec.nodes.iter().find(|n| n.id == "gateway").unwrap();
        assert_eq!(gw.label, "API Gateway");
        assert_eq!(gw.sublabel.as_deref(), Some("Envoy v1.30"));
        assert_eq!(gw.shape, Some(EditorialNodeShape::Hexagon));
        assert_eq!(gw.zone.as_deref(), Some("Edge Tier"));

        let pg = sec.nodes.iter().find(|n| n.id == "pg").unwrap();
        assert_eq!(pg.shape, Some(EditorialNodeShape::Database));
        assert_eq!(pg.zone.as_deref(), Some("Core Platform / Data Store"));

        assert_eq!(sec.edges[0].label.as_deref(), Some("gRPC"));
        assert_eq!(sec.edges[0].dashed, Some(true));
        assert_eq!(sec.edges[0].thick, Some(true));

        let svg = doc.render(OutputFormat::Svg, None, None).expect("render svg");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("API Gateway"));
    }

    #[test]
    fn parses_undirected_graph_and_respects_opts_override() {
        let src = r#"
        /* undirected cluster */
        graph net {
            # comment
            a -- b -- c [label="link", style=dotted];
        }
        "#;
        let opts = MermaidParseOptions {
            direction: Some(Direction::TD),
            title: Some("Override Title".to_string()),
        };
        let doc = parse_dot(src, Some(&opts)).expect("parse undirected dot");
        let DiagramDocument::Section(sec) = &doc else {
            panic!("expected Section");
        };
        assert_eq!(sec.direction, Direction::TD);
        assert_eq!(sec.title.as_deref(), Some("Override Title"));
        assert_eq!(sec.nodes.len(), 3);
        assert_eq!(sec.edges.len(), 2);
        assert_eq!(sec.edges[0].dotted, Some(true));
    }

    #[test]
    fn rejects_invalid_or_empty_dot() {
        assert!(parse_dot("", None).is_err());
        assert!(parse_dot("digraph empty {}", None).is_err());
        assert!(parse_dot("not a dot graph", None).is_err());
    }

    #[test]
    fn parses_and_renders_service_mesh_example() {
        let src = include_str!("../../../../examples/importers/service-mesh.dot");
        let doc = parse_dot(src, None).expect("parse service-mesh.dot");
        let svg = doc.render(OutputFormat::Svg, None, None).expect("render svg");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Envoy Gateway"));
    }
}
