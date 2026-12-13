use std::collections::BTreeMap;

use crate::document::DiagramDocument;
use crate::editorial::types::{
    Direction, EditorialEdge, EditorialNode, EditorialNodeShape, EditorialPhaseColor,
    EditorialSection, EditorialTone,
};
use crate::frontends::dot::infer_color_style;
use crate::frontends::json::infer_section_legend;
use crate::frontends::mermaid::MermaidParseOptions;
use crate::parse_util::strip_quotes;

#[derive(Debug, Clone)]
struct RawStmt {
    header: String,
    body: Option<Vec<RawStmt>>,
}

fn strip_d2_comments(input: &str) -> Result<String, String> {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;

    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            if b == b'\\' && i < len {
                let next = input[i..].chars().next().unwrap();
                out.push(next);
                i += next.len_utf8();
            } else if b == q {
                quote = None;
            }
            continue;
        }

        // Block comment """ ... """
        if i + 2 < len && &bytes[i..i + 3] == b"\"\"\"" {
            i += 3;
            let mut closed = false;
            while i + 2 < len {
                if &bytes[i..i + 3] == b"\"\"\"" {
                    i += 3;
                    closed = true;
                    break;
                }
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            if !closed {
                return Err("Unterminated \"\"\" block comment in D2 input.".to_string());
            }
            continue;
        }

        if b == b'"' || b == b'\'' {
            quote = Some(b);
            out.push(b as char);
            i += 1;
            continue;
        }

        if b == b'#' {
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    Ok(out)
}

fn parse_stmt_list(src: &str, start: usize) -> Result<(Vec<RawStmt>, usize), String> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = start;
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<u8> = None;

    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            let ch = src[i..].chars().next().unwrap();
            cur.push(ch);
            i += ch.len_utf8();
            if b == b'\\' && i < len {
                let next = src[i..].chars().next().unwrap();
                cur.push(next);
                i += next.len_utf8();
            } else if b == q {
                quote = None;
            }
            continue;
        }

        if b == b'"' || b == b'\'' {
            quote = Some(b);
            cur.push(b as char);
            i += 1;
            continue;
        }

        if b == b'{' {
            let header = cur.trim().to_string();
            cur.clear();
            let (children, next_i) = parse_stmt_list(src, i + 1)?;
            i = next_i;
            if !header.is_empty() || !children.is_empty() {
                stmts.push(RawStmt {
                    header,
                    body: Some(children),
                });
            }
            continue;
        }

        if b == b'}' {
            let header = cur.trim().to_string();
            if !header.is_empty() {
                stmts.push(RawStmt { header, body: None });
            }
            return Ok((stmts, i + 1));
        }

        if b == b';' || b == b'\n' || b == b'\r' {
            let header = cur.trim().to_string();
            cur.clear();
            if !header.is_empty() {
                stmts.push(RawStmt { header, body: None });
            }
            i += 1;
            continue;
        }

        let ch = src[i..].chars().next().unwrap();
        cur.push(ch);
        i += ch.len_utf8();
    }

    if start > 0 {
        return Err("Unclosed '{' block in D2 input.".to_string());
    }
    let header = cur.trim().to_string();
    if !header.is_empty() {
        stmts.push(RawStmt { header, body: None });
    }
    Ok((stmts, i))
}

fn split_top_colon(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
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
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b == b':' {
            return Some((s[..i].trim(), s[i + 1..].trim()));
        }
        i += 1;
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnOp {
    Forward,
    Backward,
    Bidir,
    Undir,
}

fn split_connections(header: &str) -> Option<(Vec<(String, ConnOp, String)>, Option<String>)> {
    let (expr, label) = match split_top_colon(header) {
        Some((lhs, rhs)) if contains_conn_op(lhs) => {
            let lbl = strip_quotes(rhs);
            (
                lhs,
                if lbl.is_empty() { None } else { Some(lbl) },
            )
        }
        _ if contains_conn_op(header) => (header, None),
        _ => return None,
    };

    let bytes = expr.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    let mut endpoints: Vec<String> = Vec::new();
    let mut ops: Vec<ConnOp> = Vec::new();
    let mut seg_start = 0usize;

    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
            continue;
        }
        let op_match = if i + 3 <= len && &bytes[i..i + 3] == b"<->" {
            Some((3, ConnOp::Bidir))
        } else if i + 2 <= len && &bytes[i..i + 2] == b"->" {
            Some((2, ConnOp::Forward))
        } else if i + 2 <= len && &bytes[i..i + 2] == b"<-" {
            Some((2, ConnOp::Backward))
        } else if i + 2 <= len && &bytes[i..i + 2] == b"--" {
            Some((2, ConnOp::Undir))
        } else {
            None
        };

        if let Some((op_len, op)) = op_match {
            let part = strip_quotes(expr[seg_start..i].trim());
            if part.is_empty() {
                return None;
            }
            endpoints.push(part);
            ops.push(op);
            i += op_len;
            seg_start = i;
            continue;
        }
        i += 1;
    }

    let tail = strip_quotes(expr[seg_start..].trim());
    if tail.is_empty() || ops.is_empty() {
        return None;
    }
    endpoints.push(tail);

    let mut pairs = Vec::with_capacity(ops.len());
    for idx in 0..ops.len() {
        pairs.push((endpoints[idx].clone(), ops[idx], endpoints[idx + 1].clone()));
    }
    Some((pairs, label))
}

fn contains_conn_op(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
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
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if (i + 3 <= bytes.len() && &bytes[i..i + 3] == b"<->")
            || (i + 2 <= bytes.len()
                && matches!(&bytes[i..i + 2], b"->" | b"<-" | b"--"))
        {
            return true;
        }
        i += 1;
    }
    false
}

fn map_d2_shape(raw: &str) -> Option<EditorialNodeShape> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "person" => Some(EditorialNodeShape::Person),
        "cylinder" | "sql_table" | "stored_data" => Some(EditorialNodeShape::Database),
        "queue" => Some(EditorialNodeShape::Queue),
        "diamond" => Some(EditorialNodeShape::Diamond),
        "hexagon" => Some(EditorialNodeShape::Hexagon),
        "circle" | "oval" => Some(EditorialNodeShape::Circle),
        "cloud" => Some(EditorialNodeShape::External),
        "page" | "document" | "package" | "class" | "step" | "parallelogram" => {
            Some(EditorialNodeShape::Subroutine)
        }
        "rectangle" | "square" => Some(EditorialNodeShape::Box),
        "text" => Some(EditorialNodeShape::Plain),
        _ => None,
    }
}

fn is_d2_reserved_prop(key: &str) -> bool {
    let k = key.trim().to_ascii_lowercase();
    k.starts_with("style.")
        || matches!(
            k.as_str(),
            "shape"
                | "label"
                | "direction"
                | "near"
                | "tooltip"
                | "link"
                | "icon"
                | "width"
                | "height"
                | "top"
                | "left"
                | "grid-rows"
                | "grid-columns"
                | "grid-gap"
                | "horizontal-gap"
                | "vertical-gap"
                | "constraint"
                | "classes"
                | "class"
                | "style"
                | "source-arrowhead"
                | "target-arrowhead"
        )
}

#[derive(Debug, Clone, Default)]
struct D2NodeBuilder {
    id: String,
    label: String,
    shape: Option<EditorialNodeShape>,
    tone: Option<EditorialTone>,
    phase_color: Option<EditorialPhaseColor>,
    dashed: Option<bool>,
    zone: Option<String>,
    sublabel_lines: Vec<String>,
}

#[derive(Debug, Clone)]
struct D2EdgeBuilder {
    from: String,
    to: String,
    label: Option<String>,
    dashed: Option<bool>,
    thick: Option<bool>,
    bidirectional: Option<bool>,
    tone: Option<EditorialTone>,
}

struct D2Context {
    direction: Direction,
    title: Option<String>,
    nodes: Vec<D2NodeBuilder>,
    node_idx: BTreeMap<String, usize>,
    edges: Vec<D2EdgeBuilder>,
    container_labels: BTreeMap<String, String>,
    container_first_child: BTreeMap<String, String>,
}

impl D2Context {
    fn ensure_node(&mut self, id: &str, default_label: Option<&str>, zone: Option<&str>) -> usize {
        if let Some(&idx) = self.node_idx.get(id) {
            if let Some(lbl) = default_label {
                if !lbl.is_empty() && self.nodes[idx].label == self.nodes[idx].id {
                    self.nodes[idx].label = lbl.to_string();
                }
            }
            if self.nodes[idx].zone.is_none() {
                if let Some(z) = zone {
                    self.nodes[idx].zone = Some(z.to_string());
                }
            }
            idx
        } else {
            let leaf_fallback = id.rsplit('.').next().unwrap_or(id);
            let label = default_label
                .filter(|s| !s.is_empty())
                .unwrap_or(leaf_fallback)
                .to_string();
            let resolved_zone = zone
                .map(str::to_string)
                .or_else(|| self.infer_zone_from_id(id));
            let idx = self.nodes.len();
            self.node_idx.insert(id.to_string(), idx);
            self.nodes.push(D2NodeBuilder {
                id: id.to_string(),
                label,
                zone: resolved_zone,
                ..Default::default()
            });
            idx
        }
    }

    fn infer_zone_from_id(&self, id: &str) -> Option<String> {
        let parts: Vec<&str> = id.split('.').collect();
        if parts.len() <= 1 {
            return None;
        }
        let mut zones = Vec::new();
        for depth in 1..parts.len() {
            let prefix = parts[..depth].join(".");
            let lbl = self
                .container_labels
                .get(&prefix)
                .cloned()
                .unwrap_or_else(|| parts[depth - 1].to_string());
            zones.push(lbl);
        }
        Some(zones.join(" / "))
    }

    fn resolve_qualified_id(&self, scope_prefix: &str, raw_id: &str) -> String {
        let clean = strip_quotes(raw_id.trim());
        if scope_prefix.is_empty() {
            clean
        } else {
            format!("{scope_prefix}.{clean}")
        }
    }

    fn record_first_child(&mut self, scope_prefix: &str, child_id: &str) {
        if !scope_prefix.is_empty() && !self.container_first_child.contains_key(scope_prefix) {
            self.container_first_child
                .insert(scope_prefix.to_string(), child_id.to_string());
        }
    }

    fn apply_node_prop(&mut self, node_id: &str, key: &str, val: &str) {
        let Some(&idx) = self.node_idx.get(node_id) else {
            return;
        };
        let k = key.trim().to_ascii_lowercase();
        let v = strip_quotes(val.trim());
        match k.as_str() {
            "label" if !v.is_empty() => self.nodes[idx].label = v,
            "shape" => {
                if let Some(s) = map_d2_shape(&v) {
                    self.nodes[idx].shape = Some(s);
                }
            }
            "style.stroke-dash" => {
                if v.parse::<f64>().is_ok_and(|n| n > 0.0) {
                    self.nodes[idx].dashed = Some(true);
                }
            }
            "style.fill" | "style.stroke" => {
                let (pc, tone) = infer_color_style(&v);
                if self.nodes[idx].phase_color.is_none() && pc.is_some() {
                    self.nodes[idx].phase_color = pc;
                }
                if self.nodes[idx].tone.is_none() && tone.is_some() {
                    self.nodes[idx].tone = tone;
                }
            }
            _ => {}
        }
    }

    fn extract_edge_props(&self, body: Option<&Vec<RawStmt>>) -> (Option<bool>, Option<bool>, Option<EditorialTone>, Option<String>) {
        let mut dashed = None;
        let mut thick = None;
        let mut tone = None;
        let mut label_override = None;
        let Some(stmts) = body else {
            return (dashed, thick, tone, label_override);
        };
        for stmt in stmts {
            if let Some((k, v)) = split_top_colon(&stmt.header) {
                let kl = k.to_ascii_lowercase();
                let vv = strip_quotes(v);
                match kl.as_str() {
                    "style.stroke-dash" => {
                        if vv.parse::<f64>().is_ok_and(|n| n > 0.0) {
                            dashed = Some(true);
                        }
                    }
                    "style.stroke-width" => {
                        if vv.parse::<f64>().is_ok_and(|n| n >= 3.0) {
                            thick = Some(true);
                        }
                    }
                    "style.stroke" => {
                        let (_, t) = infer_color_style(&vv);
                        if matches!(t, Some(EditorialTone::Focal | EditorialTone::Warn)) {
                            tone = t;
                        } else if vv.to_ascii_lowercase().contains("blue") {
                            tone = Some(EditorialTone::Link);
                        }
                    }
                    "label" if !vv.is_empty() => {
                        label_override = Some(vv);
                    }
                    _ => {}
                }
            }
        }
        (dashed, thick, tone, label_override)
    }

    fn process_stmts(
        &mut self,
        stmts: &[RawStmt],
        scope_prefix: &str,
        zone_parts: &[String],
    ) {
        let current_zone = if zone_parts.is_empty() {
            None
        } else {
            Some(zone_parts.join(" / "))
        };

        for stmt in stmts {
            let hdr = stmt.header.trim();
            if hdr.is_empty() {
                continue;
            }

            // 1. Connections: a -> b: label
            if let Some((pairs, lbl)) = split_connections(hdr) {
                let (dashed, thick, tone, body_lbl) = self.extract_edge_props(stmt.body.as_ref());
                let final_lbl = body_lbl.or(lbl);
                for (u_raw, op, v_raw) in pairs {
                    let u = self.resolve_qualified_id(scope_prefix, &u_raw);
                    let v = self.resolve_qualified_id(scope_prefix, &v_raw);
                    let (from, to, bidir) = match op {
                        ConnOp::Forward => (u, v, None),
                        ConnOp::Backward => (v, u, None),
                        ConnOp::Bidir => (u, v, Some(true)),
                        ConnOp::Undir => (u, v, None),
                    };
                    self.record_first_child(scope_prefix, &from);
                    self.edges.push(D2EdgeBuilder {
                        from,
                        to,
                        label: final_lbl.clone(),
                        dashed,
                        thick,
                        bidirectional: bidir,
                        tone,
                    });
                }
                continue;
            }

            // 2. Declaration / property: `key: val` or `id`
            let (raw_key, raw_val) = match split_top_colon(hdr) {
                Some((k, v)) => (strip_quotes(k), Some(strip_quotes(v))),
                None => (strip_quotes(hdr), None),
            };
            if raw_key.is_empty() {
                continue;
            }
            let key_lower = raw_key.to_ascii_lowercase();

            if scope_prefix.is_empty() {
                if key_lower == "direction" {
                    if let Some(dir_val) = raw_val.as_deref() {
                        match dir_val.trim().to_ascii_lowercase().as_str() {
                            "right" | "left" => self.direction = Direction::LR,
                            "down" | "up" => self.direction = Direction::TD,
                            _ => {}
                        }
                    }
                    continue;
                }
                if key_lower == "title" {
                    if let Some(t) = raw_val.filter(|s| !s.is_empty()) {
                        self.title = Some(t);
                    }
                    continue;
                }
            }

            if is_d2_reserved_prop(&raw_key) {
                continue;
            }

            // Handle dotted property path like `gateway.shape: hexagon` or `gateway.style.fill: blue`
            if let Some((target_part, prop_part)) = raw_key.split_once('.') {
                if is_d2_reserved_prop(prop_part) {
                    let target_id = self.resolve_qualified_id(scope_prefix, target_part);
                    self.ensure_node(&target_id, None, current_zone.as_deref());
                    if let Some(val) = raw_val.as_deref() {
                        self.apply_node_prop(&target_id, prop_part, val);
                    }
                    continue;
                }
            }

            let full_id = self.resolve_qualified_id(scope_prefix, &raw_key);
            let display_label = raw_val.clone().filter(|s| !s.is_empty());

            if let Some(ref body_stmts) = stmt.body {
                let is_sql_or_class = body_stmts.iter().any(|s| {
                    split_top_colon(&s.header).is_some_and(|(k, v)| {
                        k.eq_ignore_ascii_case("shape")
                            && matches!(
                                strip_quotes(v).to_ascii_lowercase().as_str(),
                                "sql_table" | "class"
                            )
                    })
                });

                let has_child_elements = !is_sql_or_class
                    && body_stmts.iter().any(|s| {
                        let h = s.header.trim();
                        if h.is_empty() {
                            return false;
                        }
                        if split_connections(h).is_some() {
                            return true;
                        }
                        let k = split_top_colon(h)
                            .map(|(k, _)| strip_quotes(k))
                            .unwrap_or_else(|| strip_quotes(h));
                        !is_d2_reserved_prop(&k)
                    });

                if has_child_elements {
                    // Container zone!
                    let mut zone_lbl = display_label.unwrap_or_else(|| raw_key.clone());
                    for bs in body_stmts {
                        if let Some((bk, bv)) = split_top_colon(&bs.header) {
                            if bk.eq_ignore_ascii_case("label") && !strip_quotes(bv).is_empty() {
                                zone_lbl = strip_quotes(bv);
                            }
                        }
                    }
                    self.container_labels
                        .insert(full_id.clone(), zone_lbl.clone());
                    let mut next_zones = zone_parts.to_vec();
                    next_zones.push(zone_lbl);
                    self.process_stmts(body_stmts, &full_id, &next_zones);
                } else {
                    // Leaf node with property block (or sql_table/class fields)
                    self.ensure_node(&full_id, display_label.as_deref(), current_zone.as_deref());
                    self.record_first_child(scope_prefix, &full_id);
                    for bs in body_stmts {
                        if let Some((bk, bv)) = split_top_colon(&bs.header) {
                            if is_d2_reserved_prop(bk) {
                                self.apply_node_prop(&full_id, bk, bv);
                            } else if is_sql_or_class {
                                let field_line = format!("{}: {}", strip_quotes(bk), strip_quotes(bv));
                                if let Some(&idx) = self.node_idx.get(&full_id) {
                                    self.nodes[idx].sublabel_lines.push(field_line);
                                }
                            }
                        } else if is_sql_or_class && !bs.header.trim().is_empty() {
                            if let Some(&idx) = self.node_idx.get(&full_id) {
                                self.nodes[idx].sublabel_lines.push(strip_quotes(bs.header.trim()));
                            }
                        }
                    }
                }
            } else {
                self.ensure_node(&full_id, display_label.as_deref(), current_zone.as_deref());
                self.record_first_child(scope_prefix, &full_id);
            }
        }
    }

    fn resolve_edge_endpoint(&mut self, endpoint: &str) -> String {
        if self.node_idx.contains_key(endpoint) {
            return endpoint.to_string();
        }
        if let Some(child) = self.container_first_child.get(endpoint).cloned() {
            return child;
        }
        self.ensure_node(endpoint, None, None);
        endpoint.to_string()
    }
}

/// Parse D2 diagram source into a `DiagramDocument::Section`.
pub fn parse_d2(input: &str, opts: Option<&MermaidParseOptions>) -> Result<DiagramDocument, String> {
    let cleaned = strip_d2_comments(input)?;
    let (stmts, _) = parse_stmt_list(&cleaned, 0)?;
    if stmts.is_empty() {
        return Err("D2 input is empty.".to_string());
    }

    let mut ctx = D2Context {
        direction: Direction::LR,
        title: None,
        nodes: Vec::new(),
        node_idx: BTreeMap::new(),
        edges: Vec::new(),
        container_labels: BTreeMap::new(),
        container_first_child: BTreeMap::new(),
    };

    ctx.process_stmts(&stmts, "", &[]);

    let raw_edges = std::mem::take(&mut ctx.edges);
    let mut edges = Vec::with_capacity(raw_edges.len());
    for e in raw_edges {
        let from = ctx.resolve_edge_endpoint(&e.from);
        let to = ctx.resolve_edge_endpoint(&e.to);
        edges.push(EditorialEdge {
            from,
            to,
            label: e.label,
            tone: e.tone,
            dashed: e.dashed,
            thick: e.thick,
            bidirectional: e.bidirectional,
            ..Default::default()
        });
    }

    if ctx.nodes.is_empty() {
        return Err("D2 diagram contains zero nodes.".to_string());
    }

    let nodes: Vec<EditorialNode> = ctx
        .nodes
        .into_iter()
        .map(|n| {
            let (sublabel, sublabel_lines) = if n.sublabel_lines.len() == 1 {
                (Some(n.sublabel_lines[0].clone()), None)
            } else if n.sublabel_lines.len() > 1 {
                (None, Some(n.sublabel_lines))
            } else {
                (None, None)
            };
            EditorialNode {
                id: n.id,
                label: n.label,
                sublabel,
                sublabel_lines,
                shape: n.shape,
                tone: n.tone,
                phase_color: n.phase_color,
                dashed: n.dashed,
                zone: n.zone,
                ..Default::default()
            }
        })
        .collect();

    let direction = opts.and_then(|o| o.direction).unwrap_or(ctx.direction);
    let title = opts.and_then(|o| o.title.clone()).or(ctx.title);

    let mut sec = EditorialSection {
        id: "d2".to_string(),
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
    fn parses_d2_containers_shapes_styles_and_dot_paths() {
        let src = r#"
        # Cloud architecture
        direction: down

        user: Customer {
            shape: person
        }

        vpc: AWS VPC {
            edge: Ingress Tier {
                alb: Application LB {
                    shape: hexagon
                    style.fill: blue
                }
            }
            data: Persistence {
                db: Orders Table {
                    shape: sql_table
                    id: uuid
                    total_cents: int
                }
                events: Event Bus {
                    shape: queue
                    style.stroke-dash: 3
                }
            }
            edge.alb -> data.db: SQL {
                style.stroke-dash: 4
            }
        }

        ext: Payment Cloud {
            shape: cloud
        }

        user -> vpc.edge.alb: HTTPS; vpc.data.events <-> ext: Webhook
        "#;

        let doc = parse_d2(src, None).expect("parse d2");
        let DiagramDocument::Section(sec) = &doc else {
            panic!("expected Section");
        };
        assert_eq!(sec.direction, Direction::TD);
        assert_eq!(sec.nodes.len(), 5);
        assert_eq!(sec.edges.len(), 3);

        let user = sec.nodes.iter().find(|n| n.id == "user").unwrap();
        assert_eq!(user.shape, Some(EditorialNodeShape::Person));

        let alb = sec.nodes.iter().find(|n| n.id == "vpc.edge.alb").unwrap();
        assert_eq!(alb.label, "Application LB");
        assert_eq!(alb.shape, Some(EditorialNodeShape::Hexagon));
        assert_eq!(alb.zone.as_deref(), Some("AWS VPC / Ingress Tier"));

        let db = sec.nodes.iter().find(|n| n.id == "vpc.data.db").unwrap();
        assert_eq!(db.shape, Some(EditorialNodeShape::Database));
        assert_eq!(db.zone.as_deref(), Some("AWS VPC / Persistence"));
        assert!(db.sublabel_lines.is_some());

        let events = sec.nodes.iter().find(|n| n.id == "vpc.data.events").unwrap();
        assert_eq!(events.shape, Some(EditorialNodeShape::Queue));
        assert_eq!(events.dashed, Some(true));

        let sql_edge = sec.edges.iter().find(|e| e.label.as_deref() == Some("SQL")).unwrap();
        assert_eq!(sql_edge.dashed, Some(true));

        let bidir = sec.edges.iter().find(|e| e.label.as_deref() == Some("Webhook")).unwrap();
        assert_eq!(bidir.bidirectional, Some(true));

        let svg = doc.render(OutputFormat::Svg, None, None).expect("render svg");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Application LB"));
    }

    #[test]
    fn parses_all_d2_shapes_and_semicolons() {
        let src = r#"
        a: A { shape: diamond }; b: B { shape: circle }; c: C { shape: page }; d: D { shape: package }; e: E { shape: rectangle }
        a -> b -> c -> d -> e: flow
        "#;
        let doc = parse_d2(src, None).expect("parse shapes");
        let DiagramDocument::Section(sec) = &doc else {
            panic!("expected Section");
        };
        assert_eq!(sec.nodes.len(), 5);
        assert_eq!(sec.edges.len(), 4);
        assert_eq!(sec.nodes[0].shape, Some(EditorialNodeShape::Diamond));
        assert_eq!(sec.nodes[1].shape, Some(EditorialNodeShape::Circle));
        assert_eq!(sec.nodes[4].shape, Some(EditorialNodeShape::Box));
    }

    #[test]
    fn rejects_empty_d2() {
        assert!(parse_d2("# only comment", None).is_err());
        assert!(parse_d2("direction: right", None).is_err());
    }

    #[test]
    fn parses_and_renders_cloud_arch_example() {
        let src = include_str!("../../../../examples/importers/cloud-arch.d2");
        let doc = parse_d2(src, None).expect("parse cloud-arch.d2");
        let svg = doc.render(OutputFormat::Svg, None, None).expect("render svg");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Multi-Region Order Platform"));
    }
}
