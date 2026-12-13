use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{
    clip_line, edge_key, is_synthetic_native_ax, short_name, summarize_doc, BudgetedLemmas,
    DeclKind, Doubt, DoubtKind, Facts, Flow, FlowEdge, FlowGroup, FlowLegendItem, FlowNode,
    FlowShape, LeanView, Through, Trust, LINE_WIDTH,
};

fn display_names<'a>(
    target: &str,
    names: &[String],
    user_names: &BTreeMap<&'a str, &'a str>,
) -> BTreeMap<String, String> {
    let target_user = user_names.get(target).copied().unwrap_or(target);
    let prefix = match target_user.find('.') {
        Some(dot) => &target_user[..dot + 1],
        None => "",
    };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut stripped: BTreeMap<&str, String> = BTreeMap::new();

    for name in names {
        let u = user_names
            .get(name.as_str())
            .copied()
            .unwrap_or(name.as_str());
        let s = if !prefix.is_empty() && u.starts_with(prefix) {
            &u[prefix.len()..]
        } else {
            u
        };
        let s_owned = s.to_string();
        *counts.entry(s_owned.clone()).or_insert(0) += 1;
        stripped.insert(name.as_str(), s_owned);
    }

    let mut out = BTreeMap::new();
    for name in names {
        let s = stripped
            .get(name.as_str())
            .cloned()
            .unwrap_or_else(|| name.clone());
        let val = if counts.get(&s).copied().unwrap_or(0) > 1 {
            user_names
                .get(name.as_str())
                .copied()
                .unwrap_or(name.as_str())
                .to_string()
        } else {
            s
        };
        out.insert(name.clone(), val);
    }
    out
}

fn doubt_summary(doubts: &[Doubt], owner_user_name: &str) -> Option<String> {
    let mut tags: Vec<String> = Vec::new();
    if doubts.iter().any(|d| d.kind() == DoubtKind::Error) {
        tags.push("Failing step".to_string());
    }
    let sorry_owners: Vec<&str> = doubts
        .iter()
        .filter_map(|d| match d {
            Doubt::Sorry { owner, .. } => Some(owner.as_str()),
            _ => None,
        })
        .collect();
    if !sorry_owners.is_empty() {
        let other_owners: BTreeSet<&str> = sorry_owners
            .iter()
            .copied()
            .filter(|&o| o != owner_user_name)
            .collect();
        if !other_owners.is_empty() && sorry_owners.iter().all(|&o| o != owner_user_name) {
            let joined: Vec<&str> = other_owners.into_iter().collect();
            tags.push(clip_line(
                &format!("Unproven gap (sorry in {})", joined.join(", ")),
                LINE_WIDTH,
            ));
        } else {
            tags.push("Unproven gap (sorry)".to_string());
        }
    }
    if doubts.iter().any(|d| d.kind() == DoubtKind::Native) {
        tags.push("Unchecked native code".to_string());
    }
    if doubts.iter().any(|d| d.kind() == DoubtKind::Axiom) {
        tags.push("Custom axiom".to_string());
    }
    if tags.is_empty() {
        None
    } else {
        Some(tags.join(", "))
    }
}

fn doubt_path_legend_label(kinds: &BTreeSet<DoubtKind>) -> String {
    let mut parts: Vec<&str> = Vec::new();
    if kinds.contains(&DoubtKind::Sorry) {
        parts.push("unproven gap");
    }
    if kinds.contains(&DoubtKind::Error) {
        parts.push("failing step");
    }
    if kinds.contains(&DoubtKind::Axiom) {
        parts.push("custom axiom");
    }
    if kinds.contains(&DoubtKind::Native) {
        parts.push("native_decide");
    }
    if parts.is_empty() {
        "Depends on unproven gap".to_string()
    } else {
        format!("Depends on {}", parts.join(" / "))
    }
}

pub fn build_lemma_chart(
    budgeted: &BudgetedLemmas,
    trust: &Trust,
    facts: &Facts,
    hidden_by_view: usize,
    view: Option<&dyn LeanView>,
    view_labels: &BTreeMap<String, String>,
    view_groups: &BTreeMap<String, Option<String>>,
) -> Flow {
    let graph = &budgeted.graph;
    let kept = &budgeted.kept;
    let hidden = &budgeted.hidden;

    let mut ordered: Vec<String> = vec![graph.target.clone()];
    for n in kept {
        if n != &graph.target {
            ordered.push(n.clone());
        }
    }

    let mut user_names: BTreeMap<&str, &str> = BTreeMap::new();
    for name in &ordered {
        if let Some(lemma) = graph.lemmas.get(name) {
            user_names.insert(name.as_str(), lemma.decl.user_name.as_str());
        }
    }
    let short_labels = display_names(&graph.target, &ordered, &user_names);

    let mut doubt_edges: BTreeSet<String> = BTreeSet::new();
    for entry in &trust.paths {
        for win in entry.path.windows(2) {
            doubt_edges.insert(edge_key(&win[0], &win[1]));
        }
    }

    let mut ids: BTreeMap<String, String> = BTreeMap::new();
    let mut next_id = 0usize;
    for name in &ordered {
        ids.insert(name.clone(), format!("n{next_id}"));
        next_id += 1;
    }

    let mut nodes: Vec<FlowNode> = Vec::new();
    let mut edges: Vec<FlowEdge> = Vec::new();
    let mut used_classes: BTreeSet<String> = BTreeSet::new();
    let mut doubt_path_kinds: BTreeSet<DoubtKind> = BTreeSet::new();

    for name in &ordered {
        let Some(lemma) = graph.lemmas.get(name) else {
            continue;
        };
        let id = ids[name].clone();
        let own_doubts = trust.own.get(name).map(Vec::as_slice).unwrap_or(&[]);
        let below_doubts = trust.below.get(name).map(Vec::as_slice).unwrap_or(&[]);
        let custom_label = view_labels.get(name);
        let short_display = short_labels
            .get(name)
            .map(String::as_str)
            .unwrap_or_else(|| short_name(&lemma.decl.user_name));

        let mut lines: Vec<String> = Vec::new();
        if let Some(lbl) = custom_label {
            lines.push(clip_line(lbl, 120));
        } else if is_synthetic_native_ax(&lemma.decl.name) {
            lines.push("native_decide check".to_string());
        } else if let Some(ref doc) = lemma.decl.doc {
            lines.push(summarize_doc(doc, LINE_WIDTH));
            lines.push(clip_line(short_display, LINE_WIDTH));
        } else {
            lines.push(clip_line(short_display, LINE_WIDTH));
        }

        if let Some(badge) = doubt_summary(own_doubts, &lemma.decl.user_name) {
            lines.push(badge);
        }

        let mut classes: Vec<String> = Vec::new();
        if name == &graph.target {
            classes.push("target".to_string());
        }
        if own_doubts.iter().any(|d| d.kind() == DoubtKind::Error) {
            classes.push("error".to_string());
        } else if own_doubts.iter().any(|d| d.kind() == DoubtKind::Sorry) {
            classes.push("sorry".to_string());
        } else if own_doubts.iter().any(|d| d.kind() == DoubtKind::Native) {
            classes.push("native".to_string());
        } else if own_doubts.iter().any(|d| d.kind() == DoubtKind::Axiom) {
            classes.push("axiom".to_string());
        } else if !below_doubts.is_empty() && name != &graph.target {
            classes.push("doubtPath".to_string());
            for d in below_doubts {
                doubt_path_kinds.insert(d.kind());
            }
        }

        for cls in &classes {
            used_classes.insert(cls.clone());
        }

        let shape = if name == &graph.target {
            FlowShape::Round
        } else if !own_doubts.is_empty() || lemma.decl.kind == DeclKind::Axiom {
            FlowShape::Hexagon
        } else {
            FlowShape::Box
        };

        nodes.push(FlowNode {
            id: id.clone(),
            lines,
            shape,
            classes,
        });

        for edge in &lemma.to {
            if !kept.contains(&edge.name) {
                continue;
            }
            let to_id = ids[&edge.name].clone();
            let thick = doubt_edges.contains(&edge_key(name, &edge.name));
            let dotted = edge.through == Through::Definition;
            edges.push(FlowEdge {
                from: id.clone(),
                to: to_id,
                label: if dotted {
                    Some("via def".to_string())
                } else {
                    None
                },
                dotted,
                thick,
            });
        }

        let cut_count = hidden.get(name).copied().unwrap_or(0);
        if cut_count > 0 {
            let stub_id = format!("n{next_id}");
            next_id += 1;
            used_classes.insert("stub".to_string());
            nodes.push(FlowNode {
                id: stub_id.clone(),
                lines: vec![format!(
                    "+{cut_count} {}",
                    if cut_count == 1 { "lemma" } else { "lemmas" }
                )],
                shape: FlowShape::Stub,
                classes: vec!["stub".to_string()],
            });
            edges.push(FlowEdge {
                from: id,
                to: stub_id,
                label: None,
                dotted: true,
                thick: false,
            });
        }
    }

    let mut groups: Vec<FlowGroup> = Vec::new();
    let mut assigned_to_group: BTreeSet<String> = BTreeSet::new();
    let has_custom_groups = !view_groups.is_empty();

    if has_custom_groups {
        let mut by_custom: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for name in &ordered {
            let Some(custom_opt) = view_groups.get(name) else {
                continue;
            };
            assigned_to_group.insert(name.clone());
            let Some(custom) = custom_opt else {
                continue;
            };
            by_custom
                .entry(custom.clone())
                .or_default()
                .push(ids[name].clone());
        }
        for (title, members) in by_custom {
            if !members.is_empty() {
                groups.push(FlowGroup {
                    title,
                    nodes: members,
                });
            }
        }
    }

    let mut mutual_seen: BTreeSet<String> = BTreeSet::new();
    for name in &ordered {
        if assigned_to_group.contains(name) {
            continue;
        }
        let Some(lemma) = graph.lemmas.get(name) else {
            continue;
        };
        if lemma.decl.group.len() <= 1 {
            continue;
        }
        let mut sorted_group = lemma.decl.group.clone();
        sorted_group.sort();
        let key = sorted_group.join("\0");
        if !mutual_seen.insert(key) {
            continue;
        }
        let members: Vec<String> = lemma
            .decl
            .group
            .iter()
            .filter(|m| kept.contains(*m) && !assigned_to_group.contains(*m))
            .map(|m| ids[m].clone())
            .collect();
        if members.len() > 1 {
            for m in &lemma.decl.group {
                if kept.contains(m) {
                    assigned_to_group.insert(m.clone());
                }
            }
            groups.push(FlowGroup {
                title: "Mutual definitions".to_string(),
                nodes: members,
            });
        }
    }

    if !has_custom_groups {
        let mut by_module: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for name in &ordered {
            if assigned_to_group.contains(name) {
                continue;
            }
            let Some(lemma) = graph.lemmas.get(name) else {
                continue;
            };
            by_module
                .entry(lemma.decl.module.as_str())
                .or_default()
                .push(ids[name].clone());
        }
        if by_module.len() > 1 {
            for (mod_name, members) in by_module {
                if !members.is_empty() {
                    groups.push(FlowGroup {
                        title: mod_name.to_string(),
                        nodes: members,
                    });
                }
            }
        }
    }

    let doubt_path_lbl = doubt_path_legend_label(&doubt_path_kinds);
    let legend_specs: [(&str, &str); 7] = [
        ("Theorem", "target"),
        ("Unproven gap (sorry)", "sorry"),
        ("Failing step", "error"),
        ("Unchecked native code", "native"),
        ("Custom axiom", "axiom"),
        (doubt_path_lbl.as_str(), "doubtPath"),
        ("Hidden details", "stub"),
    ];
    let mut legend: Vec<FlowLegendItem> = legend_specs
        .into_iter()
        .filter(|(_, cls)| used_classes.contains(*cls))
        .map(|(text, cls)| FlowLegendItem {
            text: text.to_string(),
            cls: cls.to_string(),
        })
        .collect();
    if !edges.is_empty() {
        legend.push(FlowLegendItem {
            text: "Arrows mean uses".to_string(),
            cls: "note".to_string(),
        });
    }
    if hidden_by_view > 0 {
        legend.push(FlowLegendItem {
            text: format!(
                "View hides {hidden_by_view} supporting {}",
                if hidden_by_view == 1 { "lemma" } else { "lemmas" }
            ),
            cls: "note".to_string(),
        });
    }

    let default_title = format!("{} - lemmas", short_name(&facts.target));
    let title = view
        .and_then(|v| v.title())
        .and_then(|t| t.lemmas.clone())
        .unwrap_or(default_title);

    Flow {
        title: Some(title),
        nodes,
        edges,
        groups,
        legend,
    }
}
