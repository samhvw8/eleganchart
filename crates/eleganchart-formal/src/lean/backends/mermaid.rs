use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{normalize_whitespace, Flow, FlowEdge, FlowNode, FlowShape};

fn is_control(code: u32) -> bool {
    code <= 0x1f || (0x7f..=0x9f).contains(&code)
}

fn is_placeholder(ch: char) -> bool {
    matches!(ch, 'ﬂ' | '°' | '¶' | 'ß')
}

fn is_safe_ascii(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
        || matches!(
            ch,
            ' ' | '!'
                | '\''
                | '('
                | ')'
                | '+'
                | ','
                | '-'
                | '.'
                | '/'
                | '='
                | '?'
                | '['
                | ']'
                | '{'
                | '}'
                | ':'
                | ';'
                | '_'
        )
}

fn is_lean_math(ch: char) -> bool {
    matches!(
        ch,
        '⊢' | '∀'
            | '∃'
            | '∈'
            | '∉'
            | '∧'
            | '∨'
            | '¬'
            | '→'
            | '↔'
            | '←'
            | '≤'
            | '≥'
            | '≠'
            | '⟨'
            | '⟩'
            | '·'
            | '▸'
            | '×'
            | '…'
            | '′'
            | '─'
    )
}

fn is_greek(ch: char) -> bool {
    matches!(ch, '\u{0391}'..='\u{03A9}' | '\u{03B1}'..='\u{03C9}')
}

fn is_sub_super(ch: char) -> bool {
    matches!(
        ch,
        '\u{2080}'..='\u{208E}'
            | '\u{2090}'..='\u{209C}'
            | '\u{1D62}'..='\u{1D6A}'
            | '\u{2070}'
            | '\u{00B9}'
            | '\u{00B2}'
            | '\u{00B3}'
            | '\u{2074}'..='\u{2079}'
    )
}

fn is_safe_char(ch: char) -> bool {
    if is_placeholder(ch) {
        return false;
    }
    is_safe_ascii(ch) || is_lean_math(ch) || is_greek(ch) || is_sub_super(ch)
}

pub fn encode_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let code = ch as u32;
        if ch == ' ' || ch.is_whitespace() {
            out.push(' ');
        } else if is_control(code) {
            continue;
        } else if is_safe_char(ch) {
            out.push(ch);
        } else {
            out.push_str(&format!("#{code};"));
        }
    }
    let normalized = normalize_whitespace(&out);
    if normalized.is_empty() {
        return "#32;".to_string();
    }

    let chars: Vec<char> = normalized.chars().collect();
    let mut escaped = String::with_capacity(normalized.len() + 8);
    for idx in 0..chars.len() {
        let ch = chars[idx];
        let next = chars.get(idx + 1).copied();
        if ch == '[' && next == Some('[') {
            escaped.push_str("#91;");
        } else if ch == ']' && next == Some(']') {
            escaped.push_str("#93;");
        } else if ch == '-' && next == Some('-') {
            escaped.push_str("#45;");
        } else {
            escaped.push(ch);
        }
    }

    let dir_escaped = crate::html_common::replace_direction_hazard(&escaped, true);
    crate::html_common::replace_c4_keywords(&dir_escaped)
}

pub fn encode_lines(lines: &[String]) -> String {
    let encoded: Vec<String> = lines
        .iter()
        .map(|l| encode_text(l))
        .filter(|l| !l.is_empty())
        .collect();
    if encoded.is_empty() {
        "#32;".to_string()
    } else {
        encoded.join("<br/>")
    }
}

fn encode_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    for ch in title.chars() {
        let code = ch as u32;
        if ch.is_whitespace() {
            out.push(' ');
        } else if is_control(code) || is_placeholder(ch) {
            continue;
        } else if matches!(ch, '<' | '>' | '&' | '"' | '\\') {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    normalize_whitespace(&out)
}

fn node_decl(node: &FlowNode) -> String {
    let label = format!("\"{}\"", encode_lines(&node.lines));
    match node.shape {
        FlowShape::Box => format!("{}[{label}]", node.id),
        FlowShape::Round => format!("{}({label})", node.id),
        FlowShape::Hexagon => format!("{}{{{{{label}}}}}", node.id),
        FlowShape::Stub => format!("{}([{label}])", node.id),
    }
}

fn edge_decl(edge: &FlowEdge) -> String {
    let arrow = if edge.thick {
        "==>"
    } else if edge.dotted {
        "-.->"
    } else {
        "-->"
    };
    match &edge.label {
        None => format!("{} {arrow} {}", edge.from, edge.to),
        Some(lbl) => format!("{} {arrow}|\"{}\"| {}", edge.from, encode_text(lbl), edge.to),
    }
}

const CLASS_STYLES: &[(&str, &str)] = &[
    (
        "target",
        "fill:#e8f2ff,stroke:#1680f3,stroke-width:2.5px,color:#0d4ea6",
    ),
    (
        "goalRoot",
        "fill:#e8f2ff,stroke:#1680f3,stroke-width:2px,color:#0d4ea6",
    ),
    (
        "subRoot",
        "fill:#eef2ff,stroke:#6366f1,stroke-width:2px,color:#3730a3",
    ),
    (
        "termRoot",
        "fill:#f0fdfa,stroke:#0d9488,stroke-width:2px,color:#115e59",
    ),
    (
        "closed",
        "fill:#e9f7ef,stroke:#229954,stroke-width:1.5px,color:#145a32",
    ),
    (
        "sorry",
        "fill:#ffecee,stroke:#e72e3b,stroke-width:2.5px,color:#cd2834",
    ),
    (
        "error",
        "fill:#ffecee,stroke:#e72e3b,stroke-width:2.5px,color:#cd2834",
    ),
    (
        "open",
        "fill:#fff3e6,stroke:#e8730c,stroke-width:2.5px,color:#b85a06",
    ),
    (
        "axiom",
        "fill:#fff3e6,stroke:#e8730c,stroke-width:2.5px,color:#b85a06",
    ),
    (
        "native",
        "fill:#ffecee,stroke:#e72e3b,stroke-width:2.5px,color:#cd2834",
    ),
    (
        "restsOn",
        "fill:#fff3e6,stroke:#e8730c,stroke-width:2.5px,color:#b85a06",
    ),
    ("doubtPath", "stroke:#e72e3b,stroke-width:2.5px"),
    (
        "folded",
        "fill:#f3ecff,stroke:#8b5cf6,stroke-width:1.5px,color:#5b21b6",
    ),
    (
        "stub",
        "fill:#f4f4f5,stroke:#71717a,stroke-width:1.5px,stroke-dasharray:5 3,color:#52525b",
    ),
    (
        "note",
        "fill:#fafafa,stroke:#d4d4d8,stroke-width:1px,color:#52525b",
    ),
];

pub fn render_flow_lines(flow: &Flow) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    if let Some(ref title) = flow.title {
        let safe_title = encode_title(title);
        if !safe_title.is_empty() {
            let quoted = serde_json::to_string(&safe_title)
                .unwrap_or_else(|_| format!("\"{safe_title}\""));
            lines.push("---".to_string());
            lines.push(format!("title: {quoted}"));
            lines.push("---".to_string());
        }
    }
    lines.push("flowchart TD".to_string());

    let mut grouped: BTreeSet<String> = BTreeSet::new();
    let mut node_by_id: BTreeMap<&str, &FlowNode> = BTreeMap::new();
    for node in &flow.nodes {
        node_by_id.insert(node.id.as_str(), node);
    }

    for (i, group) in flow.groups.iter().enumerate() {
        let members: Vec<&str> = group
            .nodes
            .iter()
            .map(String::as_str)
            .filter(|id| node_by_id.contains_key(id) && !grouped.contains(*id))
            .collect();
        if members.is_empty() {
            continue;
        }
        lines.push(format!("  subgraph g{i} [\"{}\"]", encode_text(&group.title)));
        for id in members {
            grouped.insert(id.to_string());
            lines.push(format!("    {}", node_decl(node_by_id[id])));
        }
        lines.push("  end".to_string());
    }

    for node in &flow.nodes {
        if !grouped.contains(&node.id) {
            lines.push(format!("  {}", node_decl(node)));
        }
    }

    for edge in &flow.edges {
        lines.push(format!("  {}", edge_decl(edge)));
    }

    let mut used_classes: BTreeSet<String> = BTreeSet::new();
    let mut class_assignments: Vec<String> = Vec::new();
    for node in &flow.nodes {
        for cls in &node.classes {
            used_classes.insert(cls.clone());
            class_assignments.push(format!("  class {} {cls}", node.id));
        }
    }

    if !flow.legend.is_empty() {
        lines.push("  subgraph lg [\"Legend\"]".to_string());
        for (i, entry) in flow.legend.iter().enumerate() {
            let lid = format!("lg{i}");
            lines.push(format!("    {lid}[\"{}\"]", encode_text(&entry.text)));
            used_classes.insert(entry.cls.clone());
            class_assignments.push(format!("  class {lid} {}", entry.cls));
        }
        lines.push("  end".to_string());
    }

    for &(cls, style) in CLASS_STYLES {
        if used_classes.contains(cls) {
            lines.push(format!("  classDef {cls} {style}"));
        }
    }
    lines.extend(class_assignments);

    lines
}

pub fn render_flow(flow: &Flow) -> String {
    render_flow_lines(flow).join("\n")
}
