use std::collections::BTreeMap;

use super::super::ir::{
    branch_status_of, first_sentence, format_doubt, human_case_tag, is_native_axiom,
    is_standard_axiom, normalize_whitespace, span_contains_place, strip_case_prefix,
    BudgetedBlocks, BudgetedLemmas, Drawn, Facts, FoldedEntry, Goal, GoalId, LemmaGraph,
    ProofTree, RootDrawn, RootWhere, Script, Step, StepId, Trust, Verdict,
};

struct BlockReportEntry<'a> {
    id: String,
    block: &'a Drawn,
    entry: FoldedEntry,
    case_tag: Option<String>,
}

fn collect_all_entries<'a>(
    block: &'a Drawn,
    stable_id: &str,
    ancestor_tags: &[String],
    out: &mut Vec<BlockReportEntry<'a>>,
) {
    let entries: Vec<FoldedEntry> = if !block.folded_entries.is_empty() {
        block.folded_entries.clone()
    } else {
        vec![FoldedEntry {
            entry: block.entry,
            last: block.last,
            tag: block.tags.first().cloned(),
            steps: block.steps.clone(),
            inlined: block.inlined.clone(),
            error_label: block.error_label.clone(),
        }]
    };

    let multi = entries.len() > 1;
    for (idx, entry) in entries.into_iter().enumerate() {
        let id = if multi {
            format!("{stable_id}[{}]", idx + 1)
        } else {
            stable_id.to_string()
        };
        let case_tag = entry
            .tag
            .as_deref()
            .map(|t| human_case_tag(&strip_case_prefix(t, ancestor_tags)));
        out.push(BlockReportEntry {
            id,
            block,
            entry,
            case_tag,
        });
    }

    let mut next_ancestors = ancestor_tags.to_vec();
    if let Some(primary) = block.tags.first() {
        next_ancestors.push(primary.clone());
    }
    for (i, child) in block.into.iter().enumerate() {
        collect_all_entries(child, &format!("{stable_id}.{i}"), &next_ancestors, out);
    }
}

pub fn build_report(
    facts: &Facts,
    graph: &LemmaGraph,
    budgeted_lemmas: &BudgetedLemmas,
    trust: &Trust,
    verdict: &Verdict,
    hidden_by_view: usize,
    script: Option<&Script>,
    tree: Option<&ProofTree>,
    all_blocks: Option<&[RootDrawn]>,
    budgeted_blocks: Option<&BudgetedBlocks>,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("# {}", facts.target));
    lines.push(String::new());

    let mut standard_axioms: Vec<String> = facts
        .axioms
        .iter()
        .filter(|a| is_standard_axiom(a))
        .cloned()
        .collect();
    standard_axioms.sort();

    let target_messages: Vec<_> = facts
        .messages
        .iter()
        .filter(|m| span_contains_place(facts.target_span, m.at))
        .collect();

    if verdict.clean {
        let ax_note = if !standard_axioms.is_empty() {
            format!("standard axioms at most ({})", standard_axioms.join(", "))
        } else {
            "no axioms".to_string()
        };
        lines.push(format!("Clean. Closed proof resting on {ax_note}."));
    } else {
        lines.push(format!("Audit findings: {}.", verdict.reasons.join(", ")));
    }

    lines.push(String::new());
    let mut meta_parts: Vec<String> = vec![
        format!("File: `{}`", facts.file),
        format!("Module: `{}`", facts.module),
    ];
    if let Some(ref pkg) = facts.package {
        meta_parts.push(format!("Package: `{pkg}`"));
    }
    meta_parts.push(format!("Lean: `{}`", facts.lean));
    lines.push(meta_parts.join(" · "));

    let mut lemma_summary: Vec<String> = vec![format!(
        "Lemmas: {} drawn of {}",
        budgeted_lemmas.kept.len(),
        budgeted_lemmas.total
    )];
    if hidden_by_view > 0 {
        lemma_summary.push(format!(
            "view hides {hidden_by_view} supporting {}",
            if hidden_by_view == 1 {
                "lemma"
            } else {
                "lemmas"
            }
        ));
    }
    if budgeted_lemmas.cut > 0 {
        lemma_summary.push(format!("{} cut by budget", budgeted_lemmas.cut));
    }
    if graph.reduced_edges > 0 {
        lemma_summary.push(format!(
            "{} transitive {} reduced",
            graph.reduced_edges,
            if graph.reduced_edges == 1 {
                "edge"
            } else {
                "edges"
            }
        ));
    }
    if let Some(bb) = budgeted_blocks {
        lemma_summary.push(format!(
            "Proof blocks: {} drawn of {}",
            bb.shown_blocks, bb.total_blocks
        ));
        if bb.hidden_blocks > 0 {
            lemma_summary.push(format!("{} summarized by budget", bb.hidden_blocks));
        }
    }
    lines.push(format!("{}.", lemma_summary.join(" · ")));

    let is_partial = script
        .map(|s| {
            s.partial
                || budgeted_blocks
                    .map(|bb| bb.roots.iter().any(|r| r.root.location == RootWhere::Term))
                    .unwrap_or(false)
        })
        .unwrap_or(false);
    if is_partial {
        lines.push(
            "Note: proof.mmd covers only the tactic sub-proofs; term-mode parts of the theorem are omitted from the proof tree."
                .to_string(),
        );
    }

    if !trust.paths.is_empty() {
        lines.push(String::new());
        lines.push("## Doubt paths".to_string());
        for (i, entry) in trust.paths.iter().enumerate() {
            let chain = entry
                .path
                .iter()
                .map(|n| {
                    graph
                        .lemmas
                        .get(n)
                        .map(|l| l.decl.user_name.as_str())
                        .unwrap_or(n.as_str())
                })
                .collect::<Vec<_>>()
                .join(" -> ");
            lines.push(format!("{}. {}: {chain}", i + 1, format_doubt(&entry.doubt)));
        }
    }

    lines.push(String::new());
    lines.push("## Axioms".to_string());
    if facts.axioms.is_empty() {
        lines.push("None.".to_string());
    } else {
        let mut sorted_ax = facts.axioms.clone();
        sorted_ax.sort();
        for ax in sorted_ax {
            let tag = if ax == "sorryAx" {
                "unproven gap (sorry)"
            } else if is_standard_axiom(&ax) {
                "standard"
            } else if is_native_axiom(&ax) {
                "unchecked native code"
            } else {
                "custom axiom"
            };
            lines.push(format!("- `{ax}` ({tag})"));
        }
    }

    let report_roots = all_blocks.or_else(|| budgeted_blocks.map(|bb| bb.roots.as_slice()));
    if let (Some(script), Some(report_roots)) = (script, report_roots) {
        if !report_roots.is_empty() {
            let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
            for g in &script.goals {
                goal_by_id.insert(g.id, g);
            }
            let mut step_by_id: BTreeMap<StepId, &Step> = BTreeMap::new();
            for s in &script.steps {
                step_by_id.insert(s.id, s);
            }

            let mut entries: Vec<BlockReportEntry<'_>> = Vec::new();
            let multi = report_roots.len() > 1;
            for (i, r) in report_roots.iter().enumerate() {
                let root_id = if !multi {
                    "root".to_string()
                } else {
                    format!("root{i}")
                };
                collect_all_entries(&r.block, &root_id, &[], &mut entries);
            }

            if !entries.is_empty() {
                lines.push(String::new());
                lines.push("## Goals".to_string());
                for item in entries {
                    let Some(&g) = goal_by_id.get(&item.entry.entry) else {
                        continue;
                    };
                    let status = branch_status_of(&item.block.marks);
                    let tag_part = item
                        .case_tag
                        .as_deref()
                        .map(|t| format!(" ({t})"))
                        .unwrap_or_default();
                    let closed_part = g
                        .closed_by
                        .map(|c| format!(", {}", c.as_str()))
                        .unwrap_or_default();
                    lines.push(format!(
                        "- **{}{tag_part}** ({}, {}{closed_part})",
                        item.id,
                        status.as_str(),
                        g.final_state.as_str()
                    ));
                    for &hid in &g.hyps {
                        if let Some(h) = script.hyps.get(hid) {
                            let val = h
                                .value
                                .as_deref()
                                .map(|v| format!(" := {v}"))
                                .unwrap_or_default();
                            lines.push(format!("  `{} : {}{val}`", h.name, h.ty));
                        }
                    }
                    lines.push(format!("  `⊢ {}`", g.target));
                    if !item.entry.steps.is_empty() {
                        let step_texts: Vec<String> = item
                            .entry
                            .steps
                            .iter()
                            .filter_map(|sid| {
                                let s = step_by_id.get(sid)?;
                                let inl: Vec<String> = item
                                    .entry
                                    .inlined
                                    .get(sid)
                                    .map(|v| {
                                        v.iter()
                                            .filter(|t| !s.text.contains(t.as_str()))
                                            .cloned()
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                if !inl.is_empty() {
                                    Some(format!("{} [{}]", s.text, inl.join("; ")))
                                } else {
                                    Some(s.text.clone())
                                }
                            })
                            .collect();
                        if !step_texts.is_empty() {
                            let joined = step_texts
                                .iter()
                                .map(|t| format!("`{t}`"))
                                .collect::<Vec<_>>()
                                .join("; ");
                            lines.push(format!("  Tactics: {joined}"));
                        }
                    }
                    if let Some(ref err) = item.entry.error_label {
                        lines.push(format!("  Failing step: `{err}`"));
                    }
                }
            }
        }
    }

    lines.push(String::new());
    lines.push("## Lemmas".to_string());
    let mut lemma_names: Vec<&str> = vec![graph.target.as_str()];
    for n in graph.lemmas.keys() {
        if n != &graph.target {
            lemma_names.push(n.as_str());
        }
    }
    for name in lemma_names {
        let Some(lemma) = graph.lemmas.get(name) else {
            continue;
        };
        let loc = lemma
            .decl
            .line
            .map(|l| format!(":{l}"))
            .unwrap_or_default();
        let doc_part = lemma
            .decl
            .doc
            .as_deref()
            .map(|d| format!(" — {}", first_sentence(d)))
            .unwrap_or_default();
        lines.push(format!(
            "- `{}` ({}, {}{loc}){doc_part}",
            lemma.decl.user_name,
            lemma.decl.kind.as_str(),
            lemma.decl.module
        ));
        if !lemma.decl.statement.is_empty() {
            lines.push(format!("  `{}`", normalize_whitespace(&lemma.decl.statement)));
        }
        if !lemma.library.is_empty() {
            lines.push(format!("  Library: {}", lemma.library.join(", ")));
        }
    }

    if let Some(tree) = tree {
        if !tree.notes.is_empty() {
            lines.push(String::new());
            lines.push("## Notes".to_string());
            for note in &tree.notes {
                lines.push(format!("- {note}"));
            }
        }
    }

    if !target_messages.is_empty() {
        lines.push(String::new());
        lines.push("## Messages".to_string());
        for msg in target_messages {
            lines.push(format!(
                "- {} at {}:{}: {}",
                msg.severity.as_str(),
                msg.at.line,
                msg.at.column,
                msg.text
            ));
        }
    }

    lines.join("\n")
}
