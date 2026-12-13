use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{Block, GoalId, ProofTree, RootBlock, StepId};

fn build_from(entry: GoalId, tree: &ProofTree) -> Block {
    let mut steps: Vec<StepId> = Vec::new();
    let mut cur = entry;
    let mut into: Vec<Block> = Vec::new();

    loop {
        let Some(close) = tree.closes.get(&cur) else {
            break;
        };
        steps.push(close.step);
        if close.opens.is_empty() {
            break;
        }
        if close.opens.len() == 1 {
            cur = close.opens[0];
            continue;
        }
        into = close
            .opens
            .iter()
            .map(|&child_goal| build_from(child_goal, tree))
            .collect();
        break;
    }

    Block {
        entry,
        steps,
        inlined: BTreeMap::new(),
        error_label: None,
        last: cur,
        into,
        marks: BTreeSet::new(),
        rests_on_kinds: BTreeSet::new(),
    }
}

pub fn build_blocks(tree: &ProofTree) -> Vec<RootBlock> {
    tree.roots
        .iter()
        .map(|&root| RootBlock {
            root,
            block: build_from(root.goal, tree),
        })
        .collect()
}
