use std::collections::BTreeMap;

use super::super::ir::{
    added_hyps, has_subtree_mark, hyp_sig, Block, Drawn, FoldedEntry, Goal, GoalId, Hyp,
    RootBlock, RootDrawn, Script, Step, StepId,
};

fn branch_goal_sig(
    entry_goal: Option<&Goal>,
    last_goal: Option<&Goal>,
    parent_last_goal: Option<&Goal>,
    hyps: &[Hyp],
) -> String {
    let Some(entry_goal) = entry_goal else {
        return String::new();
    };
    let mut added: Vec<String> = added_hyps(entry_goal, parent_last_goal, hyps)
        .into_iter()
        .map(|h| format!("e:{}:{}", h.name, hyp_sig(h)))
        .collect();
    if let Some(lg) = last_goal {
        if lg.id != entry_goal.id {
            for h in added_hyps(lg, Some(entry_goal), hyps) {
                added.push(format!("m:{}:{}", h.name, hyp_sig(h)));
            }
        }
    }
    format!("{}\0{}", entry_goal.target, added.join("\n"))
}

fn step_signature(block: &Drawn, step_by_id: &BTreeMap<StepId, &Step>) -> String {
    block
        .steps
        .iter()
        .map(|sid| {
            let text = step_by_id
                .get(sid)
                .map(|s| s.text.clone())
                .unwrap_or_else(|| format!("#{sid}"));
            if let Some(inl) = block.inlined.get(sid) {
                if !inl.is_empty() {
                    return format!("{text}[{}]", inl.join(";"));
                }
            }
            text
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn subtree_signature(block: &Drawn, step_by_id: &BTreeMap<StepId, &Step>) -> String {
    let child_sigs = block
        .into
        .iter()
        .map(|c| format!("{}:{}", c.times, subtree_signature(c, step_by_id)))
        .collect::<Vec<_>>()
        .join(",");
    let err = block.error_label.as_deref().unwrap_or("");
    format!("{}|{err}|({child_sigs})", step_signature(block, step_by_id))
}

fn subtree_goal_sig(
    block: &Drawn,
    parent_last_goal: Option<&Goal>,
    goal_by_id: &BTreeMap<GoalId, &Goal>,
    hyps: &[Hyp],
) -> String {
    let own = branch_goal_sig(
        goal_by_id.get(&block.entry).copied(),
        goal_by_id.get(&block.last).copied(),
        parent_last_goal,
        hyps,
    );
    let own_last = goal_by_id
        .get(&block.last)
        .copied()
        .or_else(|| goal_by_id.get(&block.entry).copied());
    let child_sigs = block
        .into
        .iter()
        .map(|c| subtree_goal_sig(c, own_last, goal_by_id, hyps))
        .collect::<Vec<_>>()
        .join(",");
    format!("{own}|({child_sigs})")
}

fn has_error_in_subtree(block: &Drawn) -> bool {
    block.error_label.is_some() || block.into.iter().any(has_error_in_subtree)
}

fn merge_child_subtree(
    target: &mut Drawn,
    extra: &Drawn,
    target_parent_last: Option<&Goal>,
    extra_parent_last: Option<&Goal>,
    goal_by_id: &BTreeMap<GoalId, &Goal>,
    hyps: &[Hyp],
) {
    let target_sig = branch_goal_sig(
        goal_by_id.get(&target.entry).copied(),
        goal_by_id.get(&target.last).copied(),
        target_parent_last,
        hyps,
    );
    let extra_sig = branch_goal_sig(
        goal_by_id.get(&extra.entry).copied(),
        goal_by_id.get(&extra.last).copied(),
        extra_parent_last,
        hyps,
    );
    if extra.different_goals || target_sig != extra_sig {
        target.different_goals = true;
    }
    for tag in &extra.tags {
        if !target.tags.contains(tag) {
            target.tags.push(tag.clone());
        }
    }
    target
        .folded_entries
        .extend(extra.folded_entries.iter().cloned());
    let next_target_last = goal_by_id
        .get(&target.last)
        .copied()
        .or_else(|| goal_by_id.get(&target.entry).copied());
    let next_extra_last = goal_by_id
        .get(&extra.last)
        .copied()
        .or_else(|| goal_by_id.get(&extra.entry).copied());
    let n = target.into.len().min(extra.into.len());
    for i in 0..n {
        merge_child_subtree(
            &mut target.into[i],
            &extra.into[i],
            next_target_last,
            next_extra_last,
            goal_by_id,
            hyps,
        );
    }
}

fn merge_into(
    target: &mut Drawn,
    extra: Drawn,
    different_goals: bool,
    goal_by_id: &BTreeMap<GoalId, &Goal>,
    hyps: &[Hyp],
) {
    target.times += extra.times;
    if different_goals || extra.different_goals {
        target.different_goals = true;
    }
    for tag in &extra.tags {
        if !target.tags.contains(tag) {
            target.tags.push(tag.clone());
        }
    }
    target.folded_entries.extend(extra.folded_entries);
    let next_target_last = goal_by_id
        .get(&target.last)
        .copied()
        .or_else(|| goal_by_id.get(&target.entry).copied());
    let next_extra_last = goal_by_id
        .get(&extra.last)
        .copied()
        .or_else(|| goal_by_id.get(&extra.entry).copied());
    let n = target.into.len().min(extra.into.len());
    for i in 0..n {
        merge_child_subtree(
            &mut target.into[i],
            &extra.into[i],
            next_target_last,
            next_extra_last,
            goal_by_id,
            hyps,
        );
    }
}

pub fn fold_siblings(roots: &[RootBlock], script: &Script) -> Vec<RootDrawn> {
    let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
    for g in &script.goals {
        goal_by_id.insert(g.id, g);
    }
    let mut step_by_id: BTreeMap<StepId, &Step> = BTreeMap::new();
    for s in &script.steps {
        step_by_id.insert(s.id, s);
    }

    fn convert(
        block: &Block,
        goal_by_id: &BTreeMap<GoalId, &Goal>,
        step_by_id: &BTreeMap<StepId, &Step>,
        hyps: &[Hyp],
    ) -> Drawn {
        let parent_last_goal = goal_by_id
            .get(&block.last)
            .copied()
            .or_else(|| goal_by_id.get(&block.entry).copied());
        let raw_children: Vec<Drawn> = block
            .into
            .iter()
            .map(|c| convert(c, goal_by_id, step_by_id, hyps))
            .collect();

        struct ChildItem {
            drawn: Drawn,
            foldable: bool,
            tactic_sig: String,
            goal_sig: String,
        }

        let items: Vec<ChildItem> = raw_children
            .into_iter()
            .map(|drawn| {
                let foldable = !has_subtree_mark(&drawn) && !has_error_in_subtree(&drawn);
                let tactic_sig = if foldable {
                    subtree_signature(&drawn, step_by_id)
                } else {
                    String::new()
                };
                let goal_sig = if foldable {
                    subtree_goal_sig(&drawn, parent_last_goal, goal_by_id, hyps)
                } else {
                    String::new()
                };
                ChildItem {
                    drawn,
                    foldable,
                    tactic_sig,
                    goal_sig,
                }
            })
            .collect();

        let mut exact_merged: Vec<ChildItem> = Vec::new();
        let mut by_exact: BTreeMap<String, usize> = BTreeMap::new();
        for item in items {
            if !item.foldable {
                exact_merged.push(item);
                continue;
            }
            let key = format!("{}\x01{}", item.tactic_sig, item.goal_sig);
            if let Some(&idx) = by_exact.get(&key) {
                merge_into(
                    &mut exact_merged[idx].drawn,
                    item.drawn,
                    false,
                    goal_by_id,
                    hyps,
                );
            } else {
                let idx = exact_merged.len();
                by_exact.insert(key, idx);
                exact_merged.push(item);
            }
        }

        let mut tactic_group_counts: BTreeMap<String, usize> = BTreeMap::new();
        for item in &exact_merged {
            if !item.foldable {
                continue;
            }
            *tactic_group_counts
                .entry(item.tactic_sig.clone())
                .or_insert(0) += item.drawn.times;
        }

        let mut merged: Vec<Drawn> = Vec::new();
        let mut by_tactic: BTreeMap<String, usize> = BTreeMap::new();
        for item in exact_merged {
            if !item.foldable
                || tactic_group_counts
                    .get(&item.tactic_sig)
                    .copied()
                    .unwrap_or(0)
                    < 3
            {
                merged.push(item.drawn);
                continue;
            }
            if let Some(&idx) = by_tactic.get(&item.tactic_sig) {
                merge_into(&mut merged[idx], item.drawn, true, goal_by_id, hyps);
            } else {
                let idx = merged.len();
                by_tactic.insert(item.tactic_sig, idx);
                merged.push(item.drawn);
            }
        }

        let tag = goal_by_id
            .get(&block.entry)
            .and_then(|g| g.tag.clone());
        let own_entry = FoldedEntry {
            entry: block.entry,
            last: block.last,
            tag: tag.clone(),
            steps: block.steps.clone(),
            inlined: block.inlined.clone(),
            error_label: block.error_label.clone(),
        };

        Drawn {
            entry: block.entry,
            steps: block.steps.clone(),
            inlined: block.inlined.clone(),
            error_label: block.error_label.clone(),
            last: block.last,
            into: merged,
            marks: block.marks.clone(),
            rests_on_kinds: block.rests_on_kinds.clone(),
            times: 1,
            tags: tag.into_iter().collect(),
            different_goals: false,
            folded_entries: vec![own_entry],
            hidden: None,
        }
    }

    roots
        .iter()
        .map(|rb| RootDrawn {
            root: rb.root,
            block: convert(&rb.block, &goal_by_id, &step_by_id, &script.hyps),
        })
        .collect()
}
