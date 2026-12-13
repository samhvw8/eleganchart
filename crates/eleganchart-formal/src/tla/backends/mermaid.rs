use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{tuple_key, Chart, ChartState, Region};

fn is_safe_char(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(
            c,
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
                | '"'
                | '_'
                | '|'
                | '@'
                | '{'
                | '}'
                | ':'
                | '\\'
                | '^'
                | '%'
                | '<'
                | '>'
        )
}

fn is_undrawn(c: char) -> bool {
    let n = c as u32;
    n == 0 || (0x80..=0x9f).contains(&n)
}

fn first_of_joined(c: char) -> Option<char> {
    match c {
        '°' => Some('ﬂ'),
        'ß' => Some('¶'),
        _ => None,
    }
}

fn encode_mermaid(s: &str, ref_fn: &dyn Fn(u32) -> String) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last: Option<char> = None;
    for c in s.chars() {
        if is_undrawn(c) {
            continue;
        }
        let joined = first_of_joined(c).is_some_and(|first| last == Some(first));
        if joined {
            out.push_str(&ref_fn(0x2060));
        }
        if c == ' ' {
            out.push(' ');
        } else if c.is_whitespace() {
            out.push(' ');
        } else if is_safe_char(c) {
            out.push(c);
        } else {
            out.push_str(&ref_fn(c as u32));
        }
        last = Some(c);
    }
    out
}

fn code_mermaid(s: &str, ref_fn: &dyn Fn(u32) -> String) -> String {
    let encoded = encode_mermaid(s, ref_fn);
    // Replace marker-end=" -> marker-end=\u2060"
    let marker_fixed = encoded.replace("marker-end=\"", &format!("marker-end={}\"", ref_fn(0x2060)));
    // Replace hazards: :(:|$|\S*#), \(?=n), %(?=%), <(?=[\p{L}/!?]), _(?![\p{L}\p{N}]), (?<![\p{L}\p{N}])_
    let chars: Vec<char> = marker_fixed.chars().collect();
    let mut out = String::with_capacity(marker_fixed.len());
    for i in 0..chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let prev = i.checked_sub(1).and_then(|k| chars.get(k).copied());
        let hazard = match c {
            ':' => {
                next.is_none()
                    || next == Some(':')
                    || {
                        let mut k = i + 1;
                        let mut hit = false;
                        while k < chars.len() && !chars[k].is_whitespace() {
                            if chars[k] == '#' {
                                hit = true;
                                break;
                            }
                            k += 1;
                        }
                        hit
                    }
            }
            '\\' => next == Some('n'),
            '%' => next == Some('%'),
            '<' => next.is_some_and(|n| n.is_alphabetic() || matches!(n, '/' | '!' | '?')),
            '_' => {
                let next_alnum = next.is_some_and(|n| n.is_alphanumeric());
                let prev_alnum = prev.is_some_and(|p| p.is_alphanumeric());
                !next_alnum || !prev_alnum
            }
            _ => false,
        };
        if hazard {
            out.push_str(&ref_fn(c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

fn esc_mermaid(s: &str, quoted: bool) -> String {
    let plain = code_mermaid(s, &|n| format!("#{n};"));
    let out = if quoted {
        plain.replace('"', "#34;")
    } else {
        plain
    };
    if out.trim().is_empty() {
        return "#32;".to_string();
    }
    let turned = crate::html_common::replace_direction_hazard(&out, false);
    let opened = if turned.contains("[[") {
        let mut buf = String::with_capacity(turned.len());
        let bytes = turned.as_bytes();
        let mut i = 0usize;
        while i < turned.len() {
            if bytes[i] == b'[' && bytes.get(i + 1).copied() == Some(b'[') {
                buf.push_str("#91;");
                i += 1;
            } else {
                let ch = turned[i..].chars().next().unwrap();
                buf.push(ch);
                i += ch.len_utf8();
            }
        }
        buf
    } else {
        turned
    };
    if opened.contains("C4") {
        crate::html_common::replace_c4_keywords(&opened)
    } else {
        opened
    }
}

fn or_words(names: &BTreeSet<String>) -> String {
    let list: Vec<String> = names.iter().cloned().collect();
    list.join(" or ")
}

#[derive(Debug, Clone)]
pub struct DrawnEdge {
    pub from: Vec<String>,
    pub start: bool,
    pub to: Vec<String>,
    pub label: Option<String>,
}

fn within(parent: &[String], path: &[String]) -> bool {
    path.len() >= parent.len() && parent.iter().enumerate().all(|(i, p)| path[i] == *p)
}

fn way_in(e: &DrawnEdge) -> (bool, &[String]) {
    (e.start, &e.from)
}

pub fn drawn_edges(r: &Region) -> Vec<DrawnEdge> {
    let mut out: Vec<DrawnEdge> = Vec::new();
    for s in &r.states {
        if s.start {
            out.push(DrawnEdge {
                from: Vec::new(),
                start: true,
                to: s.path.clone(),
                label: None,
            });
        }
    }
    for s in &r.steps {
        let label = match &s.when {
            Some(w) => format!("{} [{w}]", s.label),
            None => s.label.clone(),
        };
        out.push(DrawnEdge {
            from: s.from.clone(),
            start: false,
            to: s.to.clone(),
            label: Some(label),
        });
    }

    let mut parents: BTreeSet<Vec<String>> = BTreeSet::new();
    for s in &r.states {
        for i in 1..s.path.len() {
            parents.insert(s.path[..i].to_vec());
        }
    }
    let mut parent_list: Vec<Vec<String>> = parents.into_iter().collect();
    parent_list.sort_by_key(|p| p.len());

    for parent in parent_list {
        let mut into_indices = Vec::new();
        for (idx, e) in out.iter().enumerate() {
            if e.to.len() > parent.len() && within(&parent, &e.to) && !within(&parent, &e.from) {
                into_indices.push(idx);
            }
        }
        if into_indices.is_empty() {
            continue;
        }
        let first_way = way_in(&out[into_indices[0]]);
        if into_indices.iter().any(|&idx| way_in(&out[idx]) != first_way) {
            continue;
        }
        let one = into_indices.len() == 1;
        let at = into_indices[0];
        let into_set: BTreeSet<usize> = into_indices.iter().copied().collect();
        let into_edges: Vec<DrawnEdge> = into_indices.iter().map(|&idx| out[idx].clone()).collect();
        let mut kept: Vec<DrawnEdge> = Vec::with_capacity(out.len());
        let mut insert_at = 0usize;
        for (idx, e) in out.into_iter().enumerate() {
            if idx == at {
                insert_at = kept.len();
            }
            if !into_set.contains(&idx) {
                kept.push(e);
            }
        }
        let mut replacement = Vec::with_capacity(1 + into_edges.len());
        let mut head = into_edges[0].clone();
        head.to = parent.clone();
        head.label = if one { head.label } else { None };
        replacement.push(head);
        for e in into_edges {
            replacement.push(DrawnEdge {
                from: parent.clone(),
                start: true,
                to: e.to,
                label: if one { None } else { e.label },
            });
        }
        kept.splice(insert_at..insert_at, replacement);
        out = kept;
    }

    out
}

pub fn mermaid_lines(chart: &Chart) -> Vec<String> {
    let mut next = 0usize;
    let mut marks: Vec<String> = Vec::new();
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut breaks_rules: BTreeSet<String> = BTreeSet::new();
    let mut may_break_rules: BTreeSet<String> = BTreeSet::new();

    let colors_map: BTreeMap<&str, &str> = chart
        .colors
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();

    let mut render_region = |r: &Region| -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut top_ids: BTreeMap<String, String> = BTreeMap::new();
        let mut nested_ids: BTreeMap<String, String> = BTreeMap::new();
        let mut id_of = |path: &[String]| -> String {
            let top = path.len() == 1;
            let named = if top { &mut top_ids } else { &mut nested_ids };
            let k = if top {
                path[0].clone()
            } else {
                tuple_key(path)
            };
            if let Some(s) = named.get(&k) {
                s.clone()
            } else {
                let s = format!("s{next}");
                next += 1;
                named.insert(k, s.clone());
                s
            }
        };

        let drawn = drawn_edges(r);
        let format_edge = |e: &DrawnEdge, indent: &str, id_of: &mut dyn FnMut(&[String]) -> String| {
            let from_s = if e.start {
                "[*]".to_string()
            } else {
                id_of(&e.from)
            };
            let to_s = id_of(&e.to);
            match &e.label {
                None => format!("{indent}{from_s} --> {to_s}"),
                Some(lbl) => format!("{indent}{from_s} --> {to_s}: {}", esc_mermaid(lbl, false)),
            }
        };

        #[allow(clippy::too_many_arguments)]
        fn build_tree(
            prefix: &[String],
            indent: &str,
            below: &[&ChartState],
            out: &mut Vec<String>,
            drawn: &[DrawnEdge],
            id_of: &mut dyn FnMut(&[String]) -> String,
            colors_map: &BTreeMap<&str, &str>,
            used: &mut BTreeSet<String>,
            marks: &mut Vec<String>,
            breaks_rules: &mut BTreeSet<String>,
            may_break_rules: &mut BTreeSet<String>,
        ) {
            let mut heads_order: Vec<String> = Vec::new();
            let mut heads: BTreeMap<String, Vec<&ChartState>> = BTreeMap::new();
            for &s in below {
                let head = &s.path[prefix.len()];
                if !heads.contains_key(head) {
                    heads_order.push(head.clone());
                }
                heads.entry(head.clone()).or_default().push(s);
            }
            for head in heads_order {
                let under = &heads[&head];
                let mut path = prefix.to_vec();
                path.push(head.clone());
                let mut leaf: Option<&ChartState> = None;
                let mut inner: Vec<&ChartState> = Vec::new();
                for &s in under {
                    if s.path.len() > path.len() {
                        inner.push(s);
                    } else {
                        leaf = Some(s);
                    }
                }
                if !inner.is_empty() {
                    let pid = id_of(&path);
                    out.push(format!("{indent}state \"{}\" as {pid} {{", esc_mermaid(&head, true)));
                    let next_indent = format!("{indent}  ");
                    build_tree(
                        &path,
                        &next_indent,
                        &inner,
                        out,
                        drawn,
                        id_of,
                        colors_map,
                        used,
                        marks,
                        breaks_rules,
                        may_break_rules,
                    );
                    let pk = tuple_key(&path);
                    for e in drawn {
                        if e.start && tuple_key(&e.from) == pk {
                            let from_s = "[*]";
                            let to_s = id_of(&e.to);
                            match &e.label {
                                None => out.push(format!("{indent}  {from_s} --> {to_s}")),
                                Some(lbl) => out.push(format!(
                                    "{indent}  {from_s} --> {to_s}: {}",
                                    esc_mermaid(lbl, false)
                                )),
                            }
                        }
                    }
                    out.push(format!("{indent}}}"));
                } else if let Some(lf) = leaf {
                    let sid = id_of(&lf.path);
                    out.push(format!("{indent}{sid}: {}", esc_mermaid(&head, false)));
                    let mut mark_kind: Option<&str> = if !lf.breaks.is_empty() && !lf.works {
                        Some("mayBreak")
                    } else {
                        None
                    };
                    if mark_kind.is_some() && lf.breaks.iter().any(|b| b.always) {
                        mark_kind = Some("breaks");
                    }
                    if let Some(mk) = mark_kind {
                        for b in &lf.breaks {
                            if mk == "breaks" {
                                breaks_rules.insert(b.rule.name.clone());
                            } else {
                                may_break_rules.insert(b.rule.name.clone());
                            }
                        }
                    }
                    let color = lf
                        .group
                        .as_deref()
                        .and_then(|g| colors_map.get(g).copied());
                    for cls in [
                        color,
                        mark_kind,
                        lf.lead.then_some("bugPath"),
                        lf.repeats.then_some("repeats"),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        used.insert(cls.to_string());
                        marks.push(format!("  class {sid} {cls}"));
                    }
                }
            }
        }

        let refs: Vec<&ChartState> = r.states.iter().collect();
        build_tree(
            &[],
            "  ",
            &refs,
            &mut out,
            &drawn,
            &mut id_of,
            &colors_map,
            &mut used,
            &mut marks,
            &mut breaks_rules,
            &mut may_break_rules,
        );
        for e in &drawn {
            if !e.start || e.from.is_empty() {
                out.push(format_edge(e, "  ", &mut id_of));
            }
        }
        out
    };

    let mut body: Vec<String> = Vec::new();
    if chart.regions.len() > 1 {
        body.push("  state \"At the same time\" as all {".to_string());
        for (i, r) in chart.regions.iter().enumerate() {
            if i > 0 {
                body.push("    --".to_string());
            }
            body.push(format!("    state \"{}\" as r{i} {{", esc_mermaid(&r.name, true)));
            for line in render_region(r) {
                body.push(format!("    {line}"));
            }
            body.push("    }".to_string());
        }
        body.push("  }".to_string());
    } else if let Some(first) = chart.regions.first() {
        body = render_region(first);
    }

    let mut legend: Vec<(String, String)> = Vec::new();
    let paths_set: BTreeSet<String> = chart.paths.iter().cloned().collect();
    let loops_set: BTreeSet<String> = chart.loops.iter().cloned().collect();
    let mut candidates: Vec<(String, String)> = chart.colors.clone();
    candidates.push((
        format!("Breaks {}", or_words(&breaks_rules)),
        "breaks".to_string(),
    ));
    candidates.push((
        format!("Breaks {} in some cases", or_words(&may_break_rules)),
        "mayBreak".to_string(),
    ));
    candidates.push((
        format!("Path to the {} bug", or_words(&paths_set)),
        "bugPath".to_string(),
    ));
    candidates.push((
        format!("Repeats forever, so {} breaks", or_words(&loops_set)),
        "repeats".to_string(),
    ));
    for (text, cls) in candidates {
        if used.contains(&cls) {
            legend.push((text, cls));
        }
    }

    let mut lines = Vec::new();
    if let Some(ref title) = chart.title {
        let encoded = code_mermaid(title, &|n| format!("ﬂ°°{n}¶ß")).replace('<', "ﬂ°°60¶ß");
        lines.push("---".to_string());
        lines.push(format!(
            "title: {}",
            serde_json::to_string(&encoded).unwrap_or_default()
        ));
        lines.push("---".to_string());
    }
    lines.push("stateDiagram-v2".to_string());
    if chart.regions.len() > 1 {
        lines.push("  direction LR".to_string());
    }
    if !legend.is_empty() {
        lines.push("  state \"Legend\" as legend {".to_string());
        for (i, (text, _)) in legend.iter().enumerate() {
            lines.push(format!("    lg{i}: {}", esc_mermaid(text, false)));
        }
        lines.push("  }".to_string());
        for (i, (_, cls)) in legend.iter().enumerate() {
            lines.push(format!("  class lg{i} {cls}"));
        }
    }
    lines.extend(body);
    for (cls, style) in [
        (
            "breaks",
            "fill:#ffecee,stroke:#e72e3b,stroke-width:2.5px,color:#cd2834",
        ),
        (
            "mayBreak",
            "fill:#fff3e6,stroke:#e8730c,stroke-width:2.5px,color:#b85a06",
        ),
    ] {
        if used.contains(cls) {
            lines.push(format!("  classDef {cls} {style}"));
        }
    }
    lines.extend(marks);
    lines
}

pub fn mermaid(chart: &Chart) -> String {
    mermaid_lines(chart).join("\n")
}
