use std::collections::{BTreeMap, BTreeSet, VecDeque};

use eleganchart_core::editorial::types::LegendKind;
use eleganchart_core::{
    Direction, EditorialCard, EditorialEdge, EditorialLedgerEntry, EditorialLegendItem,
    EditorialMetric, EditorialNode, EditorialPage, EditorialSection, EditorialTone, RenderOptions,
};

use crate::html_common::{
    joined_or_none, legend_item, legend_kind_item, render_formal_html, render_formal_svg,
    OFFLINE_EDITORIAL_FOOTER_RIGHT,
};

use super::super::ir::{
    added_hyps, is_synthetic_native_ax, BudgetedBlocks, BudgetedLemmas, DeclKind, DoubtKind,
    Drawn, Facts, Flow, Goal, GoalId, LemmaGraph, Mark, Script, Step, StepId, Through, Trust,
    Verdict,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeanMetaKind {
    Lemmas,
    Proof,
}

pub struct LeanMeta<'a> {
    pub kind: LeanMetaKind,
    pub module: &'a str,
    pub target: &'a str,
    pub verdict: &'a Verdict,
    pub axioms: &'a [String],
    pub hidden_by_view: usize,
    pub facts: Option<&'a Facts>,
    pub graph: Option<&'a LemmaGraph>,
    pub budgeted_lemmas: Option<&'a BudgetedLemmas>,
    pub budgeted_proof: Option<&'a BudgetedBlocks>,
    pub trust: Option<&'a Trust>,
}

struct ToneStyle {
    tone: EditorialTone,
    tag: Option<&'static str>,
    dashed: Option<bool>,
    dotted: Option<bool>,
}

fn tone_of_classes(classes: &[String]) -> ToneStyle {
    let has = |c: &str| classes.iter().any(|x| x == c);
    if has("sorry") {
        return ToneStyle {
            tone: EditorialTone::Focal,
            tag: Some("SORRY"),
            dashed: None,
            dotted: None,
        };
    }
    if has("error") {
        return ToneStyle {
            tone: EditorialTone::Focal,
            tag: Some("ERROR"),
            dashed: None,
            dotted: None,
        };
    }
    if has("native") {
        return ToneStyle {
            tone: EditorialTone::Focal,
            tag: Some("NATIVE"),
            dashed: None,
            dotted: None,
        };
    }
    if has("open") {
        return ToneStyle {
            tone: EditorialTone::Warn,
            tag: Some("OPEN"),
            dashed: None,
            dotted: None,
        };
    }
    if has("axiom") {
        return ToneStyle {
            tone: EditorialTone::Warn,
            tag: Some("AXIOM"),
            dashed: None,
            dotted: None,
        };
    }
    if has("restsOn") {
        return ToneStyle {
            tone: EditorialTone::Warn,
            tag: Some("GAP"),
            dashed: None,
            dotted: None,
        };
    }
    if has("target") {
        return ToneStyle {
            tone: EditorialTone::Link,
            tag: Some("TARGET"),
            dashed: None,
            dotted: None,
        };
    }
    if has("goalRoot") || has("subRoot") || has("termRoot") {
        return ToneStyle {
            tone: EditorialTone::Link,
            tag: Some("GOAL"),
            dashed: None,
            dotted: None,
        };
    }
    if has("closed") {
        return ToneStyle {
            tone: EditorialTone::Closed,
            tag: Some("PROVEN"),
            dashed: None,
            dotted: None,
        };
    }
    if has("stub") {
        return ToneStyle {
            tone: EditorialTone::Muted,
            tag: Some("STUB"),
            dashed: Some(true),
            dotted: None,
        };
    }
    if has("folded") {
        return ToneStyle {
            tone: EditorialTone::Muted,
            tag: Some("FOLDED"),
            dashed: None,
            dotted: None,
        };
    }
    if has("note") {
        return ToneStyle {
            tone: EditorialTone::Muted,
            tag: Some("NOTE"),
            dashed: None,
            dotted: Some(true),
        };
    }
    ToneStyle {
        tone: EditorialTone::Default,
        tag: None,
        dashed: None,
        dotted: None,
    }
}

fn choose_flow_direction(flow: &Flow) -> Direction {
    let mut rank: BTreeMap<&str, isize> = BTreeMap::new();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut indeg: BTreeMap<&str, usize> = BTreeMap::new();
    for n in &flow.nodes {
        adj.insert(n.id.as_str(), Vec::new());
        indeg.insert(n.id.as_str(), 0);
    }
    for e in &flow.edges {
        if e.from == e.to {
            continue;
        }
        if let Some(list) = adj.get_mut(e.from.as_str()) {
            list.push(e.to.as_str());
        }
        *indeg.entry(e.to.as_str()).or_insert(0) += 1;
    }
    let mut queue: VecDeque<&str> = VecDeque::new();
    for n in &flow.nodes {
        if indeg.get(n.id.as_str()).copied().unwrap_or(0) == 0 {
            rank.insert(n.id.as_str(), 0);
            queue.push_back(n.id.as_str());
        }
    }
    while let Some(u) = queue.pop_front() {
        let ru = rank.get(u).copied().unwrap_or(0);
        if let Some(neighbors) = adj.get(u) {
            for &v in neighbors {
                if rank.get(v).copied().unwrap_or(-1) < ru + 1 {
                    rank.insert(v, ru + 1);
                    queue.push_back(v);
                }
            }
        }
    }
    let mut per_rank: BTreeMap<isize, usize> = BTreeMap::new();
    for n in &flow.nodes {
        let r = rank.get(n.id.as_str()).copied().unwrap_or(0);
        *per_rank.entry(r).or_insert(0) += 1;
    }
    let max_width = per_rank.values().copied().max().unwrap_or(0);
    if max_width > 3 {
        Direction::LR
    } else {
        Direction::TD
    }
}

fn is_divider_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.chars().count() >= 3 && trimmed.chars().all(|c| matches!(c, '─' | '-' | '='))
}

fn strip_divider_lines(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !is_divider_line(l))
        .collect()
}

fn build_lemma_ledger(
    facts: &Facts,
    graph: &LemmaGraph,
    budgeted: &BudgetedLemmas,
    trust: &Trust,
) -> (Vec<EditorialLedgerEntry>, BTreeMap<String, String>) {
    let mut ordered: Vec<&str> = vec![graph.target.as_str()];
    for n in &budgeted.kept {
        if n != &graph.target {
            ordered.push(n.as_str());
        }
    }

    let mut badge_by_id: BTreeMap<String, String> = BTreeMap::new();
    let mut ledger: Vec<EditorialLedgerEntry> = Vec::new();
    let mut next_id = 0usize;
    let mut seq = 1usize;

    for name in ordered {
        let Some(lemma) = graph.lemmas.get(name) else {
            continue;
        };
        let flow_id = format!("n{next_id}");
        next_id += 1;
        let idx = format!("#{seq}");
        seq += 1;
        badge_by_id.insert(flow_id, idx.clone());

        let own_doubts = trust.own.get(name).map(Vec::as_slice).unwrap_or(&[]);
        let below_doubts = trust.below.get(name).map(Vec::as_slice).unwrap_or(&[]);
        let (tone, kind) = if name == graph.target {
            (
                if !own_doubts.is_empty() || !below_doubts.is_empty() {
                    EditorialTone::Warn
                } else {
                    EditorialTone::Link
                },
                "TARGET".to_string(),
            )
        } else if own_doubts.iter().any(|d| d.kind() == DoubtKind::Error) {
            (EditorialTone::Focal, "ERROR".to_string())
        } else if own_doubts.iter().any(|d| d.kind() == DoubtKind::Sorry) {
            (EditorialTone::Focal, "SORRY".to_string())
        } else if own_doubts
            .iter()
            .any(|d| matches!(d.kind(), DoubtKind::Native | DoubtKind::Axiom))
        {
            (
                EditorialTone::Warn,
                if lemma.decl.kind == DeclKind::Axiom {
                    "AXIOM".to_string()
                } else {
                    "DOUBT".to_string()
                },
            )
        } else if lemma.decl.kind == DeclKind::Theorem {
            (EditorialTone::Closed, "PROVEN".to_string())
        } else {
            (
                EditorialTone::Closed,
                lemma.decl.kind.as_str().to_uppercase(),
            )
        };

        let uses: Vec<String> = lemma
            .to
            .iter()
            .map(|e| {
                let target_name = graph
                    .lemmas
                    .get(&e.name)
                    .map(|l| l.decl.user_name.as_str())
                    .unwrap_or(e.name.as_str());
                if e.through == Through::Definition {
                    format!("{target_name} (via def)")
                } else {
                    target_name.to_string()
                }
            })
            .collect();

        let mut note_parts: Vec<String> = Vec::new();
        if let Some(ref doc) = lemma.decl.doc {
            note_parts.push(doc.clone());
        }
        if let Some(line) = lemma.decl.line {
            note_parts.push(format!("{}:{line}", facts.file));
        }

        ledger.push(EditorialLedgerEntry {
            index: idx,
            title: lemma.decl.user_name.clone(),
            tone: Some(tone),
            kind: Some(kind),
            statement: if lemma.decl.statement.is_empty() {
                None
            } else {
                Some(lemma.decl.statement.clone())
            },
            given: None,
            uses: if uses.is_empty() { None } else { Some(uses) },
            tactics: None,
            note: if note_parts.is_empty() {
                None
            } else {
                Some(note_parts.join(" — "))
            },
        });
    }

    (ledger, badge_by_id)
}

fn build_proof_ledger(
    facts: &Facts,
    graph: &LemmaGraph,
    budgeted: &BudgetedBlocks,
    flow_nodes: &[super::super::ir::FlowNode],
) -> (Vec<EditorialLedgerEntry>, BTreeMap<String, String>) {
    let mut badge_by_id: BTreeMap<String, String> = BTreeMap::new();
    let mut ledger: Vec<EditorialLedgerEntry> = Vec::new();
    let Some(ref script) = facts.script else {
        return (ledger, badge_by_id);
    };

    let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
    for g in &script.goals {
        goal_by_id.insert(g.id, g);
    }
    let mut step_by_id: BTreeMap<StepId, &Step> = BTreeMap::new();
    for s in &script.steps {
        step_by_id.insert(s.id, s);
    }
    let mut flow_node_by_id: BTreeMap<&str, &super::super::ir::FlowNode> = BTreeMap::new();
    for n in flow_nodes {
        flow_node_by_id.insert(n.id.as_str(), n);
    }

    let target_user = graph
        .lemmas
        .get(&graph.target)
        .map(|l| l.decl.user_name.as_str())
        .unwrap_or(graph.target.as_str());
    let prefix = match target_user.find('.') {
        Some(dot) => &target_user[..dot + 1],
        None => "",
    };

    struct WalkCtx<'a> {
        facts: &'a Facts,
        graph: &'a LemmaGraph,
        script: &'a Script,
        prefix: &'a str,
        goal_by_id: &'a BTreeMap<GoalId, &'a Goal>,
        step_by_id: &'a BTreeMap<StepId, &'a Step>,
        flow_node_by_id: &'a BTreeMap<&'a str, &'a super::super::ir::FlowNode>,
        badge_by_id: &'a mut BTreeMap<String, String>,
        ledger: &'a mut Vec<EditorialLedgerEntry>,
        next_id: usize,
        seq: usize,
    }

    fn walk(
        block: &Drawn,
        parent_last_goal: Option<&Goal>,
        is_root: bool,
        ctx: &mut WalkCtx<'_>,
    ) {
        let id = format!("b{}", ctx.next_id);
        ctx.next_id += 1;
        let flow_node = ctx.flow_node_by_id.get(id.as_str()).copied();
        let entry_goal = ctx.goal_by_id.get(&block.entry).copied();
        let last_goal = ctx.goal_by_id.get(&block.last).copied();

        if block.hidden.is_none() {
            let idx = format!("#{}", ctx.seq);
            ctx.seq += 1;
            ctx.badge_by_id.insert(id.clone(), idx.clone());

            let clean_title = flow_node
                .and_then(|n| strip_divider_lines(&n.lines).into_iter().next())
                .unwrap_or_else(|| {
                    if is_root {
                        ctx.facts.target.clone()
                    } else {
                        "Subcase".to_string()
                    }
                });

            let entry_added = match (entry_goal, block.different_goals) {
                (Some(eg), false) => added_hyps(eg, parent_last_goal, &ctx.script.hyps),
                _ => Vec::new(),
            };
            let mid_added = match (entry_goal, last_goal, block.different_goals) {
                (Some(eg), Some(lg), false) if lg.id != eg.id => {
                    added_hyps(lg, Some(eg), &ctx.script.hyps)
                }
                _ => Vec::new(),
            };
            let all_hyps: Vec<String> = entry_added
                .into_iter()
                .chain(mid_added)
                .map(|h| match &h.value {
                    Some(v) => format!("{} : {} := {v}", h.name, h.ty),
                    None => format!("{} : {}", h.name, h.ty),
                })
                .collect();

            let mut used: BTreeSet<String> = BTreeSet::new();
            let mut tactics: Vec<String> = Vec::new();
            for sid in &block.steps {
                let Some(&st) = ctx.step_by_id.get(sid) else {
                    continue;
                };
                let inl: Vec<String> = block
                    .inlined
                    .get(sid)
                    .map(|v| {
                        v.iter()
                            .filter(|t| !st.text.contains(t.as_str()))
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                if !inl.is_empty() {
                    tactics.push(format!("{}  -- inlined: {}", st.text, inl.join("; ")));
                } else {
                    tactics.push(st.text.clone());
                }
                for name in &st.names {
                    if name == &ctx.graph.target || is_synthetic_native_ax(name) {
                        continue;
                    }
                    let Some(l) = ctx.graph.lemmas.get(name) else {
                        continue;
                    };
                    let u = l.decl.user_name.as_str();
                    let display = if !ctx.prefix.is_empty() && u.starts_with(ctx.prefix) {
                        &u[ctx.prefix.len()..]
                    } else {
                        u
                    };
                    used.insert(display.to_string());
                }
            }

            let (tone, kind) = if block.marks.contains(&Mark::Error) {
                (EditorialTone::Focal, "ERROR".to_string())
            } else if block.marks.contains(&Mark::Sorry) {
                (EditorialTone::Focal, "SORRY".to_string())
            } else if block.marks.contains(&Mark::Open) {
                (EditorialTone::Warn, "OPEN".to_string())
            } else if block.marks.contains(&Mark::RestsOn) {
                (EditorialTone::Warn, "GAP".to_string())
            } else if is_root {
                (EditorialTone::Link, "GOAL".to_string())
            } else if block.times > 1 {
                (EditorialTone::Muted, format!("FOLDED ×{}", block.times))
            } else {
                (EditorialTone::Closed, "PROVEN".to_string())
            };

            let statement = if block.different_goals {
                Some(format!(
                    "({} folded branches with matching steps and distinct goals)",
                    block.times
                ))
            } else {
                entry_goal.map(|g| format!("⊢ {}", g.target))
            };

            ctx.ledger.push(EditorialLedgerEntry {
                index: idx,
                title: clean_title,
                tone: Some(tone),
                kind: Some(kind),
                statement,
                given: if all_hyps.is_empty() {
                    None
                } else {
                    Some(all_hyps)
                },
                uses: if used.is_empty() {
                    None
                } else {
                    Some(used.into_iter().collect())
                },
                tactics: if tactics.is_empty() {
                    None
                } else {
                    Some(tactics)
                },
                note: block
                    .error_label
                    .as_ref()
                    .map(|e| format!("Error: {e}")),
            });
        }

        let next_parent = last_goal.or(entry_goal);
        for child in &block.into {
            walk(child, next_parent, false, ctx);
        }
    }

    let mut ctx = WalkCtx {
        facts,
        graph,
        script,
        prefix,
        goal_by_id: &goal_by_id,
        step_by_id: &step_by_id,
        flow_node_by_id: &flow_node_by_id,
        badge_by_id: &mut badge_by_id,
        ledger: &mut ledger,
        next_id: 0,
        seq: 1,
    };

    for r in &budgeted.roots {
        walk(&r.block, None, true, &mut ctx);
    }

    (ledger, badge_by_id)
}

pub fn build_lean_page(flow: &Flow, meta: &LeanMeta<'_>) -> EditorialPage {
    let mut zone_by_node: BTreeMap<&str, &str> = BTreeMap::new();
    for g in &flow.groups {
        for id in &g.nodes {
            zone_by_node.insert(id.as_str(), g.title.as_str());
        }
    }

    let (ledger, badge_by_id) = match meta.kind {
        LeanMetaKind::Lemmas => {
            if let (Some(facts), Some(graph), Some(budgeted), Some(trust)) =
                (meta.facts, meta.graph, meta.budgeted_lemmas, meta.trust)
            {
                build_lemma_ledger(facts, graph, budgeted, trust)
            } else {
                (Vec::new(), BTreeMap::new())
            }
        }
        LeanMetaKind::Proof => {
            if let (Some(facts), Some(graph), Some(budgeted)) =
                (meta.facts, meta.graph, meta.budgeted_proof)
            {
                build_proof_ledger(facts, graph, budgeted, &flow.nodes)
            } else {
                (Vec::new(), BTreeMap::new())
            }
        }
    };

    let mut used_tones: BTreeSet<&'static str> = BTreeSet::new();
    let nodes: Vec<EditorialNode> = flow
        .nodes
        .iter()
        .map(|n| {
            let style = tone_of_classes(&n.classes);
            used_tones.insert(style.tone.as_str());
            let cleaned = strip_divider_lines(&n.lines);
            let label = cleaned.first().cloned().unwrap_or_else(|| n.id.clone());
            let sublabel_lines = if cleaned.len() > 1 {
                Some(cleaned[1..].to_vec())
            } else {
                None
            };
            let badge = badge_by_id.get(&n.id).cloned();
            EditorialNode {
                id: n.id.clone(),
                label,
                sublabel_lines,
                tag: style.tag.map(str::to_string),
                badges: badge.map(|b| vec![b]),
                tone: Some(style.tone),
                dashed: style.dashed,
                dotted: style.dotted,
                zone: zone_by_node.get(n.id.as_str()).map(|s| s.to_string()),
                detail: Some(cleaned.join(" | ")),
                ..EditorialNode::default()
            }
        })
        .collect();

    let edges: Vec<EditorialEdge> = flow
        .edges
        .iter()
        .map(|e| EditorialEdge {
            from: e.from.clone(),
            to: e.to.clone(),
            label: e.label.clone(),
            dotted: Some(e.dotted),
            thick: Some(e.thick),
            tone: Some(if e.thick {
                EditorialTone::Focal
            } else {
                EditorialTone::Muted
            }),
            ..EditorialEdge::default()
        })
        .collect();

    let mut legend: Vec<EditorialLegendItem> = Vec::new();
    if used_tones.contains("link") {
        legend.push(legend_item("Target / goal", EditorialTone::Link));
    }
    if used_tones.contains("closed") {
        legend.push(legend_item("Proven / clean", EditorialTone::Closed));
    }
    if used_tones.contains("warn") {
        legend.push(legend_item("Axiom / open / gap", EditorialTone::Warn));
    }
    if used_tones.contains("focal") {
        legend.push(legend_item("Sorry / error / native", EditorialTone::Focal));
    }
    if edges.iter().any(|e| e.dotted == Some(true)) {
        legend.push(EditorialLegendItem {
            dotted: Some(true),
            ..legend_kind_item("Via user def", EditorialTone::Muted, LegendKind::Edge)
        });
    }

    let metrics = vec![
        EditorialMetric {
            label: "Audit Verdict".to_string(),
            value: if meta.verdict.clean {
                "Clean".to_string()
            } else {
                "Findings".to_string()
            },
            note: Some(if meta.verdict.clean {
                "closed proof".to_string()
            } else {
                meta.verdict.reasons.join(", ")
            }),
            focal: Some(!meta.verdict.clean),
        },
        EditorialMetric {
            label: "Nodes".to_string(),
            value: flow.nodes.len().to_string(),
            note: Some(match meta.kind {
                LeanMetaKind::Lemmas => "theorem dependencies".to_string(),
                LeanMetaKind::Proof => "proof blocks".to_string(),
            }),
            focal: None,
        },
        EditorialMetric {
            label: "Edges".to_string(),
            value: flow.edges.len().to_string(),
            note: Some(match meta.kind {
                LeanMetaKind::Lemmas => "arrows mean uses".to_string(),
                LeanMetaKind::Proof => "tactic splits".to_string(),
            }),
            focal: None,
        },
        EditorialMetric {
            label: "Axioms".to_string(),
            value: meta.axioms.len().to_string(),
            note: Some(joined_or_none(meta.axioms)),
            focal: None,
        },
    ];

    let axioms_joined = joined_or_none(meta.axioms);
    let cards = vec![EditorialCard {
        id: None,
        title: meta.target.to_string(),
        tone: Some(if meta.verdict.clean {
            EditorialTone::Closed
        } else {
            EditorialTone::Focal
        }),
        summary: if meta.verdict.clean {
            format!("Closed Lean 4 proof resting only on standard axioms ({axioms_joined}).")
        } else {
            format!(
                "Audit detected findings: {}.",
                meta.verdict.reasons.join(", ")
            )
        },
        steps: None,
        note: if meta.hidden_by_view > 0 {
            Some(format!(
                "{} supporting lemma(s) hidden by --view (axioms preserved)",
                meta.hidden_by_view
            ))
        } else {
            None
        },
        rule_name: None,
    }];

    let direction = choose_flow_direction(flow);
    let dir_str = match direction {
        Direction::LR => "LR",
        Direction::TD => "TD",
    };
    let kind_str = match meta.kind {
        LeanMetaKind::Lemmas => "lemmas",
        LeanMetaKind::Proof => "proof",
    };
    let section_title = flow
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(match meta.kind {
            LeanMetaKind::Lemmas => "Lemma Dependency Graph",
            LeanMetaKind::Proof => "Proof Tree",
        })
        .to_string();

    let section = EditorialSection {
        id: kind_str.to_string(),
        title: Some(section_title),
        subtitle: Some(format!(
            "{} nodes · {} edges · {dir_str} · Lean 4 Flow IR",
            flow.nodes.len(),
            flow.edges.len()
        )),
        direction,
        diagram_kind: None,
        nodes,
        edges,
        legend,
    };

    let page_title = flow
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} ({})",
                meta.target,
                match meta.kind {
                    LeanMetaKind::Lemmas => "Lemmas",
                    LeanMetaKind::Proof => "Proof Tree",
                }
            )
        });

    let ledger_meta = if ledger.is_empty() {
        None
    } else {
        Some(format!(
            "{} {}",
            ledger.len(),
            match meta.kind {
                LeanMetaKind::Lemmas => "formal statement(s)",
                LeanMetaKind::Proof => "goal & tactic block(s)",
            }
        ))
    };

    EditorialPage {
        title: page_title,
        eyebrow: format!("Lean 4 Verification · {}", meta.module),
        subtitle: match meta.kind {
            LeanMetaKind::Lemmas => format!(
                "Theorem dependency graph for {}, compiled directly from Lean 4 elaboration facts.",
                meta.target
            ),
            LeanMetaKind::Proof => format!(
                "Tactic proof-tree structure for {}, compiled directly from Lean 4 goal states.",
                meta.target
            ),
        },
        metrics,
        sections: vec![section],
        cards_heading: Some("Audit Summary".to_string()),
        cards_meta: None,
        cards: Some(cards),
        ledger_heading: Some(match meta.kind {
            LeanMetaKind::Lemmas => "Theorem & Dependency Statements".to_string(),
            LeanMetaKind::Proof => "Proof Steps Ledger".to_string(),
        }),
        ledger_meta,
        ledger: if ledger.is_empty() { None } else { Some(ledger) },
        notes_heading: None,
        notes: None,
        transitions_heading: Some("Full Node & Edge Index".to_string()),
        footer_left: format!("{}.lean · Direct Lean IR → {kind_str}.html", meta.module),
        footer_right: OFFLINE_EDITORIAL_FOOTER_RIGHT.to_string(),
    }
}

pub fn render_lean_html(
    flow: &Flow,
    meta: &LeanMeta<'_>,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let page = build_lean_page(flow, meta);
    render_formal_html(&page, options)
}

pub fn render_lean_svg(
    flow: &Flow,
    meta: &LeanMeta<'_>,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let page = build_lean_page(flow, meta);
    render_formal_svg(&page, "lean", options)
}
