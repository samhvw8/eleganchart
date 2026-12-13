use std::collections::{BTreeMap, BTreeSet};

use eleganchart_core::editorial::types::LegendKind;
use eleganchart_core::{
    Direction, EditorialCard, EditorialEdge, EditorialLegendItem, EditorialMetric, EditorialNode,
    EditorialPage, EditorialPhaseColor, EditorialSection, EditorialTone, RenderOptions,
};

use crate::html_common::{
    joined_or_none, legend_item, legend_kind_item, legend_phase_item, render_formal_html,
    render_formal_svg, OFFLINE_EDITORIAL_FOOTER_RIGHT,
};

use crate::tla::backends::mermaid::drawn_edges;
use crate::tla::ir::{
    tuple_key, Bug, Chart, CheckResult, Outcome, Region, RuleKind, Story,
};

fn parse_phase_color(name: &str) -> Option<EditorialPhaseColor> {
    match name {
        "blue" => Some(EditorialPhaseColor::Blue),
        "teal" => Some(EditorialPhaseColor::Teal),
        "tan" => Some(EditorialPhaseColor::Tan),
        "purple" => Some(EditorialPhaseColor::Purple),
        "yellow" => Some(EditorialPhaseColor::Yellow),
        "orange" => Some(EditorialPhaseColor::Orange),
        "pink" => Some(EditorialPhaseColor::Pink),
        _ => None,
    }
}

fn story_steps(story: &Story) -> Vec<String> {
    story
        .iter()
        .map(|entry| {
            let parts: Vec<String> = entry
                .state
                .0
                .iter()
                .map(|(region_name, names)| {
                    if region_name.is_empty() {
                        names.join(" / ")
                    } else {
                        format!("{region_name}: {}", names.join(" / "))
                    }
                })
                .collect();
            let label = parts.join(", ");
            match &entry.step {
                Some(st) => format!("{st} → {label}"),
                None => label,
            }
        })
        .collect()
}

fn sort_badges(set: &BTreeSet<String>) -> Vec<String> {
    let mut items: Vec<String> = set.iter().cloned().collect();
    items.sort_by_key(|b| b.get(1..).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0));
    items
}

fn build_region_section(
    region: &Region,
    chart: &Chart,
    idx: usize,
    rule_codes: &BTreeMap<String, String>,
    bug_node_badges: &BTreeMap<String, BTreeSet<String>>,
    bug_edge_badges: &BTreeMap<String, BTreeSet<String>>,
) -> EditorialSection {
    let colors_map: BTreeMap<&str, &str> = chart
        .colors
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();

    let mut leaf_by_key = BTreeMap::new();
    for s in &region.states {
        leaf_by_key.insert(tuple_key(&s.path), s);
    }

    let drawn = drawn_edges(region);
    let mut start_targets = BTreeSet::new();
    let mut start_from_parent: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in &drawn {
        if !e.start {
            continue;
        }
        if e.from.is_empty() {
            start_targets.insert(tuple_key(&e.to));
        } else {
            let pk = tuple_key(&e.from);
            start_from_parent
                .entry(pk)
                .or_default()
                .insert(tuple_key(&e.to));
        }
    }

    let mut nodes: Vec<EditorialNode> = Vec::with_capacity(region.states.len());
    let mut used_tones: BTreeSet<&'static str> = BTreeSet::new();
    let mut phase_legend_order: Vec<String> = Vec::new();
    let mut phase_legend: BTreeMap<String, EditorialPhaseColor> = BTreeMap::new();
    let mut has_start_node = false;
    let mut has_healthy_uncolored = false;
    let mut has_dashed_repeat = false;

    for s in &region.states {
        let key = tuple_key(&s.path);
        let parent_zone = (s.path.len() > 1).then(|| s.path[..s.path.len() - 1].join(" · "));
        let label = s.path.last().cloned().unwrap_or_default();

        let always_breaks: Vec<_> = s.breaks.iter().filter(|b| b.always).collect();
        let maybe_breaks: Vec<_> = s.breaks.iter().filter(|b| !b.always && !s.works).collect();

        let mut tone = EditorialTone::Default;
        let mut phase_color: Option<EditorialPhaseColor> = None;
        let mut tag: Option<String> = None;
        let mut rule_names: Vec<String> = Vec::new();
        let mut node_badges: BTreeSet<String> = bug_node_badges
            .get(&key)
            .cloned()
            .unwrap_or_default();

        if let Some(ref g) = s.group {
            if let Some(raw_color) = colors_map.get(g.as_str()) {
                phase_color = parse_phase_color(raw_color);
            }
        }

        if !always_breaks.is_empty() {
            tone = EditorialTone::Focal;
            tag = Some("BREAKS".to_string());
            for b in &always_breaks {
                rule_names.push(b.rule.name.clone());
                if let Some(code) = rule_codes.get(&b.rule.name) {
                    node_badges.insert(code.clone());
                }
            }
        } else if !maybe_breaks.is_empty() {
            tone = EditorialTone::Warn;
            tag = Some("MAY BREAK".to_string());
            for b in &maybe_breaks {
                rule_names.push(b.rule.name.clone());
                if let Some(code) = rule_codes.get(&b.rule.name) {
                    node_badges.insert(code.clone());
                }
            }
        } else if let (Some(ref g), Some(pc)) = (&s.group, phase_color) {
            if !phase_legend.contains_key(g) {
                phase_legend_order.push(g.clone());
                phase_legend.insert(g.clone(), pc);
            }
        } else {
            has_healthy_uncolored = true;
        }

        if s.repeats {
            has_dashed_repeat = true;
            if tag.is_none() {
                tag = Some("CYCLE".to_string());
            }
        }

        let mut detail_parts = Vec::new();
        if let Some(ref g) = s.group {
            detail_parts.push(format!("phase: {g}"));
        }
        if !always_breaks.is_empty() {
            let names: Vec<_> = always_breaks.iter().map(|b| b.rule.name.as_str()).collect();
            detail_parts.push(format!("breaks {}", names.join(", ")));
        } else if !maybe_breaks.is_empty() {
            let names: Vec<_> = maybe_breaks.iter().map(|b| b.rule.name.as_str()).collect();
            detail_parts.push(format!("may break {}", names.join(", ")));
        }
        if s.lead {
            detail_parts.push("on shortest bug path".to_string());
        }
        if s.repeats {
            detail_parts.push("repeats forever".to_string());
        }

        let is_start = start_targets.contains(&key);
        if is_start {
            has_start_node = true;
        }

        used_tones.insert(tone.as_str());
        let ordered_badges = sort_badges(&node_badges);
        let sublabel_lines = if !rule_names.is_empty() {
            Some(rule_names.clone())
        } else {
            s.group.as_ref().map(|g| vec![g.clone()])
        };
        let detail = (!detail_parts.is_empty()).then(|| detail_parts.join(" · "));

        nodes.push(EditorialNode {
            id: key,
            label,
            sublabel: None,
            sublabel_lines,
            tag,
            badges: (!ordered_badges.is_empty()).then_some(ordered_badges),
            shape: None,
            tone: Some(tone),
            phase_color,
            dashed: Some(s.repeats),
            dotted: None,
            start: Some(is_start),
            end: None,
            zone: parent_zone,
            rank_hint: None,
            rules: Some(rule_names),
            detail,
        });
    }

    let resolve_targets = |path: &[String]| -> Vec<String> {
        let k = tuple_key(path);
        if leaf_by_key.contains_key(&k) {
            return vec![k];
        }
        if let Some(children) = start_from_parent.get(&k) {
            if !children.is_empty() {
                return children
                    .iter()
                    .filter(|ck| leaf_by_key.contains_key(*ck))
                    .cloned()
                    .collect();
            }
        }
        region
            .states
            .iter()
            .filter(|s| s.path.len() > path.len() && path.iter().enumerate().all(|(i, p)| s.path[i] == *p))
            .map(|s| tuple_key(&s.path))
            .collect()
    };

    let mut edges: Vec<EditorialEdge> = Vec::new();
    let mut edge_seen = BTreeSet::new();
    for e in &drawn {
        if e.start {
            continue;
        }
        let from_keys = resolve_targets(&e.from);
        let to_keys = resolve_targets(&e.to);
        for fk in &from_keys {
            for tk in &to_keys {
                let dedupe = format!("{fk}->{tk}::{}", e.label.as_deref().unwrap_or(""));
                if !edge_seen.insert(dedupe) {
                    continue;
                }
                let from_node = leaf_by_key.get(fk.as_str()).copied();
                let to_node = leaf_by_key.get(tk.as_str()).copied();
                let is_break_target = to_node.is_some_and(|n| n.breaks.iter().any(|b| b.always));
                let mut edge_badges: BTreeSet<String> = bug_edge_badges
                    .get(&format!("{fk}->{tk}"))
                    .cloned()
                    .unwrap_or_default();
                if is_break_target {
                    if let Some(tn) = to_node {
                        for b in &tn.breaks {
                            if b.always {
                                if let Some(code) = rule_codes.get(&b.rule.name) {
                                    edge_badges.insert(code.clone());
                                }
                            }
                        }
                    }
                }
                let is_bug_path = from_node.is_some_and(|fn_| {
                    fn_.lead && to_node.is_some_and(|tn| tn.lead || !tn.breaks.is_empty())
                }) || !edge_badges.is_empty();
                let tone = if is_break_target {
                    EditorialTone::Focal
                } else if is_bug_path {
                    EditorialTone::Link
                } else {
                    EditorialTone::Muted
                };
                let ordered_edge_badges = sort_badges(&edge_badges);
                edges.push(EditorialEdge {
                    id: None,
                    from: fk.clone(),
                    to: tk.clone(),
                    label: e.label.clone(),
                    badges: (!ordered_edge_badges.is_empty()).then_some(ordered_edge_badges),
                    tone: Some(tone),
                    dashed: None,
                    dotted: None,
                    thick: Some(is_bug_path),
                    bidirectional: None,
                    cross_link: None,
                    rules: to_node.map(|n| n.breaks.iter().map(|b| b.rule.name.clone()).collect()),
                });
            }
        }
    }

    let mut has_end_node = false;
    if nodes.len() > 1 {
        let mut out_count: BTreeMap<String, usize> = BTreeMap::new();
        for ed in &edges {
            *out_count.entry(ed.from.clone()).or_insert(0) += 1;
        }
        for node in &mut nodes {
            if node.start != Some(true) && out_count.get(&node.id).copied().unwrap_or(0) == 0 {
                node.end = Some(true);
                has_end_node = true;
            }
        }
    }

    let mut legend: Vec<EditorialLegendItem> = Vec::new();
    if has_start_node {
        legend.push(legend_kind_item(
            "Initial state",
            EditorialTone::Default,
            LegendKind::Start,
        ));
    }
    if has_end_node {
        legend.push(legend_kind_item(
            "Terminal state",
            EditorialTone::Default,
            LegendKind::End,
        ));
    }
    for g in phase_legend_order {
        if let Some(&pc) = phase_legend.get(&g) {
            legend.push(legend_phase_item(g, pc));
        }
    }
    if (phase_legend.is_empty() || has_healthy_uncolored)
        && (used_tones.contains("default")
            || used_tones.contains("muted")
            || used_tones.contains("closed"))
    {
        legend.push(legend_item("Reachable state", EditorialTone::Default));
    }
    if edges.iter().any(|e| e.tone == Some(EditorialTone::Link)) {
        legend.push(EditorialLegendItem {
            thick: Some(true),
            ..legend_kind_item("Shortest bug path", EditorialTone::Link, LegendKind::Edge)
        });
    }
    if used_tones.contains("warn") {
        legend.push(legend_item("May break rule", EditorialTone::Warn));
    }
    if used_tones.contains("focal") {
        legend.push(legend_item("Always breaks rule", EditorialTone::Focal));
    }
    if has_dashed_repeat {
        legend.push(EditorialLegendItem {
            dashed: Some(true),
            ..legend_item("Liveness cycle", EditorialTone::Muted)
        });
    }

    let region_title = if !region.name.is_empty() {
        format!("Region: {}", region.name)
    } else if chart.regions.len() > 1 {
        format!("Region {}", idx + 1)
    } else {
        "State Machine".to_string()
    };

    EditorialSection {
        id: format!("region-{idx}"),
        title: Some(region_title),
        subtitle: Some(format!(
            "{} states · {} transitions · TLA+ Chart IR",
            region.states.len(),
            edges.len()
        )),
        direction: Direction::LR,
        diagram_kind: None,
        nodes,
        edges,
        legend,
    }
}

pub fn build_tla_page(
    result: &CheckResult,
    found: &[Bug],
    chart: &Chart,
    stories: &[Story],
) -> EditorialPage {
    let mut state_count = 0usize;
    let mut step_count = 0usize;
    for r in &chart.regions {
        state_count += r.states.len();
        step_count += r.steps.len();
    }

    let mut holds = Vec::new();
    let mut broken_names = Vec::new();
    let mut unchecked = Vec::new();
    for v in &result.rules {
        match v.outcome {
            Outcome::Holds => holds.push(v.rule.name.clone()),
            Outcome::Broken => broken_names.push(v.rule.name.clone()),
            Outcome::NotChecked => unchecked.push(v.rule.name.clone()),
        }
    }
    for p in &result.properties {
        match p.outcome {
            Outcome::Holds => holds.push(p.rule.name.clone()),
            Outcome::Broken => broken_names.push(p.rule.name.clone()),
            Outcome::NotChecked => unchecked.push(p.rule.name.clone()),
        }
    }

    let model_states = if result.states.distinct > 0 {
        result.states.distinct
    } else {
        result.graph.states.len()
    };

    let metrics = vec![
        EditorialMetric {
            label: "Model States".to_string(),
            value: model_states.to_string(),
            note: Some(format!("{} transitions explored", result.graph.steps.len())),
            focal: None,
        },
        EditorialMetric {
            label: "Drawn Graph".to_string(),
            value: format!("{state_count} / {step_count}"),
            note: Some(format!(
                "{} {}",
                chart.regions.len(),
                if chart.regions.len() == 1 {
                    "region"
                } else {
                    "regions"
                }
            )),
            focal: None,
        },
        EditorialMetric {
            label: "Broken Rules".to_string(),
            value: broken_names.len().to_string(),
            note: Some(joined_or_none(&broken_names)),
            focal: Some(!broken_names.is_empty()),
        },
        EditorialMetric {
            label: "Rules Hold".to_string(),
            value: holds.len().to_string(),
            note: Some(joined_or_none(&holds)),
            focal: None,
        },
    ];

    let mut cards: Vec<EditorialCard> = Vec::with_capacity(found.len());
    let mut rule_codes: BTreeMap<String, String> = BTreeMap::new();
    for (i, bug) in found.iter().enumerate() {
        let code = format!("R{}", i + 1);
        rule_codes.insert(bug.rule.name.clone(), code.clone());
        let steps = story_steps(&stories[i]);
        let summary = if bug.rule.kind == RuleKind::Property {
            format!("Liveness / temporal counterexample ({} steps):", bug.path.len())
        } else {
            format!("Shortest invariant counterexample ({} steps):", bug.path.len())
        };
        cards.push(EditorialCard {
            id: None,
            title: format!("{code} · {}", bug.rule.name),
            tone: Some(EditorialTone::Focal),
            summary,
            steps: Some(steps),
            note: bug.loop_idx.map(|l| format!("Loops back to step {l}")),
            rule_name: Some(bug.rule.name.clone()),
        });
    }

    let mut sections = Vec::with_capacity(chart.regions.len());
    for (i, r) in chart.regions.iter().enumerate() {
        let mut bug_node_badges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut bug_edge_badges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let leaf_keys: BTreeSet<String> = r.states.iter().map(|s| tuple_key(&s.path)).collect();
        for (b_idx, bug) in found.iter().enumerate() {
            let Some(code) = rule_codes.get(&bug.rule.name) else {
                continue;
            };
            let story = &stories[b_idx];
            let mut prev_key: Option<String> = None;
            for entry in story {
                let Some(path) = entry.state.get(&r.name) else {
                    continue;
                };
                if path.is_empty() {
                    continue;
                }
                let mut k = tuple_key(path);
                if !leaf_keys.contains(&k) {
                    if let Some(matched) = r.states.iter().find(|s| {
                        s.path.len() <= path.len()
                            && s.path.iter().enumerate().all(|(idx2, p)| path[idx2] == *p)
                    }) {
                        k = tuple_key(&matched.path);
                    }
                }
                if leaf_keys.contains(&k) {
                    bug_node_badges
                        .entry(k.clone())
                        .or_default()
                        .insert(code.clone());
                    if let Some(ref pk) = prev_key {
                        if pk != &k {
                            bug_edge_badges
                                .entry(format!("{pk}->{k}"))
                                .or_default()
                                .insert(code.clone());
                        }
                    }
                    prev_key = Some(k);
                }
            }
        }
        sections.push(build_region_section(
            r,
            chart,
            i,
            &rule_codes,
            &bug_node_badges,
            &bug_edge_badges,
        ));
    }

    let mut notes = Vec::new();
    if !holds.is_empty() {
        notes.push(format!("Holding invariants: {}.", holds.join(", ")));
    }
    if !unchecked.is_empty() {
        notes.push(format!(
            "Rules not checked (state cap hit): {}.",
            unchecked.join(", ")
        ));
    }
    if chart.inside > 0 {
        notes.push(format!(
            "{} in-state transitions omitted (same chart label).",
            chart.inside
        ));
    }
    if chart.quiet > 0 {
        notes.push(format!("{} steps hidden by --view.", chart.quiet));
    }
    if let Some(ref lie) = chart.lie {
        notes.push(format!("{lie} Rendered as nested parent states instead of regions."));
    }
    notes.extend(chart.notes.iter().cloned());

    let title = chart
        .title
        .clone()
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| format!("{} Statechart", result.spec.module));
    let subtitle = if !broken_names.is_empty() {
        format!(
            "Model check found {} broken rule(s); counterexamples and reachable phases are rendered directly from the Chart IR.",
            broken_names.len()
        )
    } else {
        format!(
            "All checked invariants hold across {model_states} reachable states."
        )
    };

    EditorialPage {
        title,
        eyebrow: format!("TLA+ Model Check · {}", result.spec.module),
        subtitle,
        metrics,
        sections,
        cards_heading: (!found.is_empty()).then(|| "Broken Invariants & Shortest Paths".to_string()),
        cards_meta: (!found.is_empty()).then(|| format!("{} counterexample(s) from report.md", found.len())),
        cards: (!cards.is_empty()).then_some(cards),
        ledger_heading: None,
        ledger_meta: None,
        ledger: None,
        notes_heading: Some("Model Scope & Notes".to_string()),
        notes: (!notes.is_empty()).then_some(notes),
        transitions_heading: Some("Full Transition Table (untruncated edge labels)".to_string()),
        footer_left: format!("{}.tla · Direct Chart IR → chart.html", result.spec.module),
        footer_right: OFFLINE_EDITORIAL_FOOTER_RIGHT.to_string(),
    }
}

pub fn render_tla_html(
    result: &CheckResult,
    found: &[Bug],
    chart: &Chart,
    stories: &[Story],
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let page = build_tla_page(result, found, chart, stories);
    render_formal_html(&page, options)
}

pub fn render_tla_svg(
    result: &CheckResult,
    found: &[Bug],
    chart: &Chart,
    stories: &[Story],
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let page = build_tla_page(result, found, chart, stories);
    render_formal_svg(&page, "statechart", options)
}
