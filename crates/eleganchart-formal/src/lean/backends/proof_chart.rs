use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{
    added_hyps, branch_status_of, clip_line, has_subtree_mark, human_case_tag,
    is_synthetic_native_ax, short_name, strip_case_prefix, BranchViewInfo, BudgetedBlocks,
    CaseLabelInfo, DoubtKind, Drawn, Facts, Flow, FlowEdge, FlowGroup, FlowLegendItem, FlowNode,
    FlowShape, Goal, GoalId, Hyp, LeanView, LemmaGraph, Mark, RootWhere, Script, Step, StepId,
    BLOCK_HYPS, BLOCK_LINES, LINE_WIDTH,
};

fn hyp_line(prefix: &str, h: &Hyp) -> String {
    let raw = match &h.value {
        Some(v) => format!("{prefix}{} : {} := {v}", h.name, h.ty),
        None => format!("{prefix}{} : {}", h.name, h.ty),
    };
    clip_line(&raw, LINE_WIDTH)
}

fn new_assumptions(
    entry_goal: &Goal,
    parent_last_goal: Option<&Goal>,
    hyps: &[Hyp],
) -> Vec<Hyp> {
    added_hyps(entry_goal, parent_last_goal, hyps)
        .into_iter()
        .cloned()
        .collect()
}

fn order_hyps_for_display(hyps: Vec<Hyp>) -> Vec<Hyp> {
    let mut named = Vec::new();
    let mut inaccessible = Vec::new();
    for h in hyps {
        if h.name.contains('✝') {
            inaccessible.push(h);
        } else {
            named.push(h);
        }
    }
    named.extend(inaccessible);
    named
}

fn mid_box_assumptions(
    entry_goal: &Goal,
    last_goal: Option<&Goal>,
    entry_added: &[Hyp],
    hyps: &[Hyp],
) -> Vec<Hyp> {
    let Some(lg) = last_goal else {
        return Vec::new();
    };
    if lg.id == entry_goal.id {
        return Vec::new();
    }
    let entry_added_names: BTreeSet<&str> = entry_added.iter().map(|h| h.name.as_str()).collect();
    let raw: Vec<Hyp> = new_assumptions(lg, Some(entry_goal), hyps)
        .into_iter()
        .filter(|h| !entry_added_names.contains(h.name.as_str()))
        .collect();
    order_hyps_for_display(raw)
}

fn tactic_lines(block: &Drawn, step_by_id: &BTreeMap<StepId, &Step>) -> Vec<String> {
    let mut raw: Vec<String> = Vec::new();
    for sid in &block.steps {
        let Some(&step) = step_by_id.get(sid) else {
            continue;
        };
        let inl: Vec<String> = block
            .inlined
            .get(sid)
            .map(|v| {
                v.iter()
                    .filter(|t| !step.text.contains(t.as_str()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let full = if !inl.is_empty() {
            format!("{} [{}]", step.text, inl.join("; "))
        } else {
            step.text.clone()
        };
        raw.push(clip_line(&full, LINE_WIDTH));
    }
    if raw.len() > BLOCK_LINES {
        let total = raw.len();
        let mut kept: Vec<String> = raw.into_iter().take(BLOCK_LINES - 1).collect();
        kept.push(format!("… +{} steps", total - (BLOCK_LINES - 1)));
        raw = kept;
    }
    if let Some(ref err) = block.error_label {
        raw.push(clip_line(&format!("error: {err}"), LINE_WIDTH));
    }
    raw
}

fn invoked_lemmas(
    block: &Drawn,
    step_by_id: &BTreeMap<StepId, &Step>,
    graph: &LemmaGraph,
) -> Vec<String> {
    let target_user = graph
        .lemmas
        .get(&graph.target)
        .map(|l| l.decl.user_name.as_str())
        .unwrap_or(graph.target.as_str());
    let prefix = match target_user.find('.') {
        Some(dot) => &target_user[..dot + 1],
        None => "",
    };

    let collect_from_steps = |steps: &[StepId]| -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        for sid in steps {
            let Some(&step) = step_by_id.get(sid) else {
                continue;
            };
            for name in &step.names {
                if name == &graph.target || is_synthetic_native_ax(name) {
                    continue;
                }
                let Some(lemma) = graph.lemmas.get(name) else {
                    continue;
                };
                let u = lemma.decl.user_name.as_str();
                let display = if !prefix.is_empty() && u.starts_with(prefix) {
                    &u[prefix.len()..]
                } else {
                    u
                };
                found.insert(display.to_string());
            }
        }
        found
    };

    if block.different_goals && block.folded_entries.len() > 1 {
        let sets: Vec<BTreeSet<String>> = block
            .folded_entries
            .iter()
            .map(|e| collect_from_steps(&e.steps))
            .collect();
        if let Some(first) = sets.first() {
            return first
                .iter()
                .filter(|name| sets[1..].iter().all(|s| s.contains(*name)))
                .cloned()
                .collect();
        }
        return Vec::new();
    }

    collect_from_steps(&block.steps).into_iter().collect()
}

fn rests_on_badge(kinds: Option<&BTreeSet<DoubtKind>>) -> String {
    let Some(kinds) = kinds else {
        return "Depends on unproven gap".to_string();
    };
    if kinds.is_empty() {
        return "Depends on unproven gap".to_string();
    }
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

fn trust_badge_of(block: &Drawn) -> Option<String> {
    if block.marks.contains(&Mark::Error) {
        return Some(match &block.error_label {
            Some(lbl) => clip_line(&format!("Failing step: {lbl}"), LINE_WIDTH),
            None => "Failing step".to_string(),
        });
    }
    if block.marks.contains(&Mark::Sorry) {
        return Some("Unproven gap (sorry)".to_string());
    }
    if block.marks.contains(&Mark::Open) {
        return Some("Open goal".to_string());
    }
    if block.marks.contains(&Mark::RestsOn) {
        return Some(rests_on_badge(Some(&block.rests_on_kinds)));
    }
    None
}

pub fn build_proof_chart(
    budgeted: &BudgetedBlocks,
    script: &Script,
    facts: &Facts,
    graph: &LemmaGraph,
    target_clean: bool,
    allow_proven: bool,
    tactics: bool,
    view: Option<&dyn LeanView>,
) -> Flow {
    let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
    for g in &script.goals {
        goal_by_id.insert(g.id, g);
    }
    let mut step_by_id: BTreeMap<StepId, &Step> = BTreeMap::new();
    for s in &script.steps {
        step_by_id.insert(s.id, s);
    }

    let is_partial = script.partial
        || budgeted
            .roots
            .iter()
            .any(|r| r.root.location == RootWhere::Term);

    struct EmitState<'a> {
        goal_by_id: &'a BTreeMap<GoalId, &'a Goal>,
        step_by_id: &'a BTreeMap<StepId, &'a Step>,
        script: &'a Script,
        graph: &'a LemmaGraph,
        target_clean: bool,
        allow_proven: bool,
        tactics: bool,
        is_partial: bool,
        view: Option<&'a dyn LeanView>,
        nodes: Vec<FlowNode>,
        edges: Vec<FlowEdge>,
        used_classes: BTreeSet<String>,
        used_rests_on_kinds: BTreeSet<DoubtKind>,
        any_different_goal_fold: bool,
        next_id: usize,
    }

    struct EmitCtx<'a> {
        block: &'a Drawn,
        stable_id: String,
        parent_id: Option<String>,
        parent_last_goal: Option<&'a Goal>,
        ancestor_raw_tags: Vec<String>,
        ancestor_tainted: bool,
        depth: usize,
        is_root: bool,
        root_where: RootWhere,
    }

    fn emit_block(ctx: EmitCtx<'_>, state: &mut EmitState<'_>, group_nodes: &mut Vec<String>) {
        let block = ctx.block;
        let id = format!("b{}", state.next_id);
        state.next_id += 1;
        group_nodes.push(id.clone());

        let entry_goal = state.goal_by_id.get(&block.entry).copied();
        let last_goal = state.goal_by_id.get(&block.last).copied();
        let status = branch_status_of(&block.marks);
        let is_leaf = block.into.is_empty();
        let block_allow_proven = state.allow_proven && !ctx.ancestor_tainted;
        let raw_primary_tag = block.tags.first();
        let stripped_primary_tag = raw_primary_tag
            .map(|t| strip_case_prefix(t, &ctx.ancestor_raw_tags));
        let human_primary_tag = stripped_primary_tag.as_deref().map(human_case_tag);

        if block.times > 1 && block.different_goals {
            state.any_different_goal_fold = true;
        }
        if block.marks.contains(&Mark::RestsOn) {
            state
                .used_rests_on_kinds
                .extend(block.rests_on_kinds.iter().copied());
        }

        let mut lines: Vec<String> = Vec::new();

        if let Some(ref hidden) = block.hidden {
            if block.times > 1 {
                lines.push(format!("×{}", block.times));
            }
            let suffix = if state.target_clean && block_allow_proven {
                ", all proven"
            } else {
                ""
            };
            lines.push(format!(
                "{} {}, {} {}{suffix}",
                hidden.steps,
                if hidden.steps == 1 { "step" } else { "steps" },
                hidden.cases,
                if hidden.cases == 1 { "case" } else { "cases" },
            ));
            state.used_classes.insert("stub".to_string());
            state.nodes.push(FlowNode {
                id: id.clone(),
                lines,
                shape: FlowShape::Stub,
                classes: vec!["stub".to_string()],
            });
        } else {
            let entry_added = match (entry_goal, block.different_goals) {
                (Some(eg), false) => order_hyps_for_display(new_assumptions(
                    eg,
                    ctx.parent_last_goal,
                    &state.script.hyps,
                )),
                _ => Vec::new(),
            };
            let mid_added = match (entry_goal, block.different_goals) {
                (Some(eg), false) => {
                    mid_box_assumptions(eg, last_goal, &entry_added, &state.script.hyps)
                }
                _ => Vec::new(),
            };
            let mut all_added = entry_added.clone();
            all_added.extend(mid_added.iter().cloned());

            let used_lemmas = invoked_lemmas(block, state.step_by_id, state.graph);
            let raw_step_texts: Vec<String> = block
                .steps
                .iter()
                .filter_map(|sid| state.step_by_id.get(sid).map(|s| s.text.clone()))
                .collect();

            let branch_view = state.view.and_then(|v| {
                v.branch(&BranchViewInfo {
                    id: ctx.stable_id.clone(),
                    goal: if block.different_goals {
                        String::new()
                    } else {
                        entry_goal.map(|g| g.target.clone()).unwrap_or_default()
                    },
                    new_hyps: all_added.clone(),
                    tactics: raw_step_texts,
                    lemmas: used_lemmas.clone(),
                    status,
                    case_tag: human_primary_tag.clone(),
                    raw_case_tag: raw_primary_tag.cloned(),
                    depth: ctx.depth,
                    is_root: ctx.is_root,
                    is_leaf,
                    times: block.times,
                })
            });

            let badge = trust_badge_of(block);

            if let Some(bv) = branch_view {
                if block.times > 1 {
                    lines.push(format!("×{}", block.times));
                }
                lines.push(clip_line(&bv.label, 120));
                if let Some(ref detail) = bv.detail {
                    lines.push("────────".to_string());
                    lines.push(clip_line(detail, 120));
                }
                if let Some(b) = badge {
                    lines.push(b);
                }
            } else if state.tactics {
                if block.times > 1 {
                    let folded_tags = block
                        .tags
                        .iter()
                        .map(|t| human_case_tag(&strip_case_prefix(t, &ctx.ancestor_raw_tags)))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let suffix = if folded_tags.is_empty() {
                        String::new()
                    } else {
                        format!(" ({folded_tags})")
                    };
                    lines.push(clip_line(&format!("×{}{suffix}", block.times), LINE_WIDTH));
                }
                let mut goal_lines: Vec<String> = Vec::new();
                if !block.different_goals {
                    let shown_entry: Vec<String> = entry_added
                        .iter()
                        .take(BLOCK_HYPS)
                        .map(|h| hyp_line("+ ", h))
                        .collect();
                    let remaining_budget = BLOCK_HYPS.saturating_sub(shown_entry.len());
                    let shown_mid: Vec<String> = mid_added
                        .iter()
                        .take(remaining_budget)
                        .map(|h| hyp_line("+ ", h))
                        .collect();
                    let omitted_hyps = all_added.len() - shown_entry.len() - shown_mid.len();
                    goal_lines.extend(shown_entry);
                    if let Some(eg) = entry_goal {
                        if ctx
                            .parent_last_goal
                            .map(|pl| eg.target != pl.target)
                            .unwrap_or(true)
                        {
                            goal_lines.push(clip_line(&format!("⊢ {}", eg.target), LINE_WIDTH));
                        }
                    }
                    goal_lines.extend(shown_mid);
                    if omitted_hyps > 0 {
                        goal_lines.push(format!(
                            "+{omitted_hyps} more {}",
                            if omitted_hyps == 1 {
                                "assumption"
                            } else {
                                "assumptions"
                            }
                        ));
                    }
                }
                lines.extend(goal_lines.iter().cloned());
                let t_lines = tactic_lines(block, state.step_by_id);
                if !goal_lines.is_empty() && !t_lines.is_empty() {
                    lines.push("────────".to_string());
                }
                lines.extend(t_lines);
                if let Some(b) = badge {
                    lines.push(b);
                }
                if lines.is_empty() {
                    lines.push("Goal".to_string());
                }
            } else {
                if block.times > 1 {
                    let folded_tags = block
                        .tags
                        .iter()
                        .map(|t| human_case_tag(&strip_case_prefix(t, &ctx.ancestor_raw_tags)))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let suffix = if folded_tags.is_empty() {
                        String::new()
                    } else {
                        format!(" ({folded_tags})")
                    };
                    lines.push(clip_line(&format!("×{}{suffix}", block.times), LINE_WIDTH));
                }
                let mut summary_lines: Vec<String> = Vec::new();
                if !used_lemmas.is_empty() {
                    let shown = used_lemmas
                        .iter()
                        .take(3)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ");
                    let extra = if used_lemmas.len() > 3 {
                        format!(" (+{})", used_lemmas.len() - 3)
                    } else {
                        String::new()
                    };
                    summary_lines.push(clip_line(&format!("uses {shown}{extra}"), LINE_WIDTH));
                }
                if let Some(b) = badge {
                    summary_lines.push(b);
                } else if is_leaf && block_allow_proven {
                    summary_lines.push("Proven".to_string());
                }

                let mut claim_lines: Vec<String> = Vec::new();
                if !block.different_goals {
                    let shown_entry: Vec<String> = entry_added
                        .iter()
                        .take(BLOCK_HYPS)
                        .map(|h| hyp_line("+ ", h))
                        .collect();
                    let remaining_budget = BLOCK_HYPS.saturating_sub(shown_entry.len());
                    let shown_mid: Vec<String> = mid_added
                        .iter()
                        .take(remaining_budget)
                        .map(|h| hyp_line("+ ", h))
                        .collect();
                    let omitted_hyps = all_added.len() - shown_entry.len() - shown_mid.len();
                    let shown_empty = shown_entry.is_empty() && shown_mid.is_empty();
                    claim_lines.extend(shown_entry);
                    if let Some(eg) = entry_goal {
                        let target_differs = ctx
                            .parent_last_goal
                            .map(|pl| eg.target != pl.target)
                            .unwrap_or(true);
                        if ctx.is_root
                            || target_differs
                            || (shown_empty && summary_lines.is_empty())
                        {
                            claim_lines.push(clip_line(&eg.target, LINE_WIDTH));
                        }
                    }
                    claim_lines.extend(shown_mid);
                    if omitted_hyps > 0 {
                        claim_lines.push(format!(
                            "+{omitted_hyps} more {}",
                            if omitted_hyps == 1 {
                                "assumption"
                            } else {
                                "assumptions"
                            }
                        ));
                    }
                }
                lines.extend(claim_lines.iter().cloned());
                if (!claim_lines.is_empty() || block.times > 1) && !summary_lines.is_empty() {
                    lines.push("────────".to_string());
                }
                lines.extend(summary_lines);
                if lines.is_empty() {
                    lines.push(if is_leaf {
                        if block_allow_proven {
                            "Proven".to_string()
                        } else {
                            "Unverified".to_string()
                        }
                    } else {
                        "Subcase".to_string()
                    });
                }
            }

            let mut classes: Vec<String> = Vec::new();
            if ctx.is_root {
                if ctx.root_where == RootWhere::Termination {
                    classes.push("termRoot".to_string());
                } else {
                    classes.push(
                        if state.is_partial || ctx.root_where == RootWhere::Term {
                            "subRoot".to_string()
                        } else {
                            "goalRoot".to_string()
                        },
                    );
                }
            }
            if block.marks.contains(&Mark::Error) {
                classes.push("error".to_string());
            } else if block.marks.contains(&Mark::Sorry) {
                classes.push("sorry".to_string());
            } else if block.marks.contains(&Mark::Open) {
                classes.push("open".to_string());
            } else if block.marks.contains(&Mark::RestsOn) {
                classes.push("restsOn".to_string());
            } else if block.times > 1 {
                classes.push("folded".to_string());
            } else if is_leaf && !ctx.is_root && block_allow_proven {
                classes.push("closed".to_string());
            }

            for cls in &classes {
                state.used_classes.insert(cls.clone());
            }

            let shape = if block.marks.contains(&Mark::Error)
                || block.marks.contains(&Mark::Sorry)
                || block.marks.contains(&Mark::Open)
            {
                FlowShape::Hexagon
            } else if ctx.is_root || (is_leaf && block.marks.is_empty()) {
                FlowShape::Round
            } else {
                FlowShape::Box
            };

            state.nodes.push(FlowNode {
                id: id.clone(),
                lines,
                shape,
                classes,
            });
        }

        if let Some(ref pid) = ctx.parent_id {
            let edge_label = if !block.tags.is_empty() {
                let mut has_custom = false;
                let rendered: Vec<String> = block
                    .tags
                    .iter()
                    .map(|raw_tag| {
                        let stripped = strip_case_prefix(raw_tag, &ctx.ancestor_raw_tags);
                        let custom = state.view.and_then(|v| {
                            has_custom = true;
                            v.case_label(
                                &stripped,
                                &CaseLabelInfo {
                                    id: ctx.stable_id.clone(),
                                    raw_tag: raw_tag.clone(),
                                    parent_tag: ctx.ancestor_raw_tags.last().cloned(),
                                    goal: entry_goal.map(|g| g.target.clone()).unwrap_or_default(),
                                    status,
                                    is_leaf,
                                },
                            )
                        });
                        custom.unwrap_or_else(|| human_case_tag(&stripped))
                    })
                    .collect();
                let max_w = if has_custom { 64 } else { 36 };
                Some(clip_line(&rendered.join(", "), max_w))
            } else {
                None
            };
            let thick = has_subtree_mark(block) || block.error_label.is_some();
            state.edges.push(FlowEdge {
                from: pid.clone(),
                to: id.clone(),
                label: edge_label,
                dotted: false,
                thick,
            });
        }

        let mut next_ancestors = ctx.ancestor_raw_tags.clone();
        if let Some(t) = raw_primary_tag {
            next_ancestors.push(t.clone());
        }
        let next_ancestor_tainted =
            ctx.ancestor_tainted || !block.marks.is_empty() || block.error_label.is_some();
        let next_parent_last = last_goal.or(entry_goal);

        for (ci, child) in block.into.iter().enumerate() {
            emit_block(
                EmitCtx {
                    block: child,
                    stable_id: format!("{}.{ci}", ctx.stable_id),
                    parent_id: Some(id.clone()),
                    parent_last_goal: next_parent_last,
                    ancestor_raw_tags: next_ancestors.clone(),
                    ancestor_tainted: next_ancestor_tainted,
                    depth: ctx.depth + 1,
                    is_root: false,
                    root_where: ctx.root_where,
                },
                state,
                group_nodes,
            );
        }
    }

    let mut state = EmitState {
        goal_by_id: &goal_by_id,
        step_by_id: &step_by_id,
        script,
        graph,
        target_clean,
        allow_proven,
        tactics,
        is_partial,
        view,
        nodes: Vec::new(),
        edges: Vec::new(),
        used_classes: BTreeSet::new(),
        used_rests_on_kinds: BTreeSet::new(),
        any_different_goal_fold: false,
        next_id: 0,
    };

    let mut groups: Vec<FlowGroup> = Vec::new();
    let multi_root = budgeted.roots.len() > 1;
    for (i, entry) in budgeted.roots.iter().enumerate() {
        let mut group_nodes: Vec<String> = Vec::new();
        let root_stable_id = if !multi_root {
            "root".to_string()
        } else {
            format!("root{i}")
        };
        emit_block(
            EmitCtx {
                block: &entry.block,
                stable_id: root_stable_id,
                parent_id: None,
                parent_last_goal: None,
                ancestor_raw_tags: Vec::new(),
                ancestor_tainted: false,
                depth: 0,
                is_root: true,
                root_where: entry.root.location,
            },
            &mut state,
            &mut group_nodes,
        );
        if multi_root {
            let title = match entry.root.location {
                RootWhere::Termination => "Termination proof".to_string(),
                RootWhere::Term => format!("Sub-proof {}", i + 1),
                RootWhere::Body => format!("Case {}", i + 1),
            };
            groups.push(FlowGroup {
                title,
                nodes: group_nodes,
            });
        }
    }

    let rests_on_legend = rests_on_badge(Some(&state.used_rests_on_kinds));
    let folded_legend = if state.any_different_goal_fold {
        "Folded branches (same steps)"
    } else {
        "Repeated identical branches"
    };

    let legend_specs: [(&str, &str); 10] = [
        ("Theorem", "goalRoot"),
        ("Sub-proof root", "subRoot"),
        ("Termination goal", "termRoot"),
        ("Proven", "closed"),
        ("Unproven gap (sorry)", "sorry"),
        ("Failing step", "error"),
        ("Open goal", "open"),
        (rests_on_legend.as_str(), "restsOn"),
        (folded_legend, "folded"),
        ("Hidden details", "stub"),
    ];
    let mut legend: Vec<FlowLegendItem> = legend_specs
        .into_iter()
        .filter(|(_, cls)| state.used_classes.contains(*cls))
        .map(|(text, cls)| FlowLegendItem {
            text: text.to_string(),
            cls: cls.to_string(),
        })
        .collect();
    if state.is_partial {
        legend.push(FlowLegendItem {
            text: "Partial proof: term-mode parts omitted".to_string(),
            cls: "note".to_string(),
        });
    }

    let default_title = format!("{} - proof", short_name(&facts.target));
    let title = view
        .and_then(|v| v.title())
        .and_then(|t| t.proof.clone())
        .unwrap_or(default_title);

    Flow {
        title: Some(title),
        nodes: state.nodes,
        edges: state.edges,
        groups,
        legend,
    }
}
