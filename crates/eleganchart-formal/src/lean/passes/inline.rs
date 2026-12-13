use std::collections::BTreeMap;

use super::super::ir::{
    span_strictly_inside, Block, Goal, GoalClosedBy, GoalId, RootBlock, Script, Step, StepId,
};

pub fn inline_blocks(roots: &[RootBlock], script: &Script) -> Vec<RootBlock> {
    let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
    for g in &script.goals {
        goal_by_id.insert(g.id, g);
    }
    let mut step_by_id: BTreeMap<StepId, &Step> = BTreeMap::new();
    for s in &script.steps {
        step_by_id.insert(s.id, s);
    }

    let is_spawned_one_step = |parent_step: &Step, child: &Block| -> Option<String> {
        if !child.into.is_empty() || child.steps.len() != 1 {
            return None;
        }
        if !child.marks.is_empty() || child.error_label.is_some() {
            return None;
        }
        if let Some(&goal) = goal_by_id.get(&child.last) {
            if goal.closed_by != Some(GoalClosedBy::Proof) {
                return None;
            }
        }
        let &child_step = step_by_id.get(&child.steps[0])?;
        if !span_strictly_inside(parent_step.span, child_step.span) {
            return None;
        }
        Some(child_step.text.clone())
    };

    let is_inside_parent = |parent_step: &Step, child: &Block| -> bool {
        let Some(&first_id) = child.steps.first() else {
            return false;
        };
        step_by_id
            .get(&first_id)
            .map(|first| span_strictly_inside(parent_step.span, first.span))
            .unwrap_or(false)
    };

    fn transform(
        raw: &Block,
        step_by_id: &BTreeMap<StepId, &Step>,
        is_spawned_one_step: &dyn Fn(&Step, &Block) -> Option<String>,
        is_inside_parent: &dyn Fn(&Step, &Block) -> bool,
    ) -> Block {
        let mut block = Block {
            entry: raw.entry,
            steps: raw.steps.clone(),
            inlined: raw.inlined.clone(),
            error_label: raw.error_label.clone(),
            last: raw.last,
            into: raw
                .into
                .iter()
                .map(|c| transform(c, step_by_id, is_spawned_one_step, is_inside_parent))
                .collect(),
            marks: raw.marks.clone(),
            rests_on_kinds: raw.rests_on_kinds.clone(),
        };

        while !block.steps.is_empty() && block.into.len() > 1 {
            let last_step_id = *block.steps.last().unwrap();
            let Some(&parent_step) = step_by_id.get(&last_step_id) else {
                break;
            };

            let has_external_continuation = block
                .into
                .iter()
                .any(|child| !is_inside_parent(parent_step, child));
            if !has_external_continuation {
                break;
            }

            let mut remaining: Vec<Block> = Vec::new();
            let mut folded_texts: Vec<String> =
                block.inlined.get(&last_step_id).cloned().unwrap_or_default();
            let mut did_inline = false;

            for child in block.into.drain(..) {
                if let Some(text) = is_spawned_one_step(parent_step, &child) {
                    folded_texts.push(text);
                    did_inline = true;
                } else {
                    remaining.push(child);
                }
            }

            if !did_inline {
                block.into = remaining;
                break;
            }
            block.inlined.insert(last_step_id, folded_texts);

            if remaining.len() == 1 {
                let cont = remaining.into_iter().next().unwrap();
                block.steps.extend(cont.steps);
                for (k, v) in cont.inlined {
                    block.inlined.entry(k).or_default().extend(v);
                }
                block.marks.extend(cont.marks);
                block.rests_on_kinds.extend(cont.rests_on_kinds);
                if cont.error_label.is_some() {
                    block.error_label = cont.error_label;
                }
                block.last = cont.last;
                block.into = cont.into;
            } else {
                block.into = remaining;
                break;
            }
        }

        block
    }

    roots
        .iter()
        .map(|rb| RootBlock {
            root: rb.root,
            block: transform(&rb.block, &step_by_id, &is_spawned_one_step, &is_inside_parent),
        })
        .collect()
}
