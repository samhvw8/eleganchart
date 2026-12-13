use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{
    has_subtree_mark, BudgetedBlocks, BudgetedLemmas, Drawn, HiddenSummary, LemmaGraph, RootDrawn,
    Trust, LEMMA_NODES, PROOF_BLOCKS,
};

pub fn budget_lemmas(graph: &LemmaGraph, trust: &Trust, limit: Option<usize>) -> BudgetedLemmas {
    let limit = limit.unwrap_or(LEMMA_NODES);
    let mut kept: BTreeSet<String> = BTreeSet::from([graph.target.clone()]);
    for entry in &trust.paths {
        for node in &entry.path {
            kept.insert(node.clone());
        }
    }

    let mut parent: BTreeMap<String, Option<String>> = BTreeMap::new();
    parent.insert(graph.target.clone(), None);
    let mut bfs_order: Vec<String> = vec![graph.target.clone()];
    let mut i = 0;
    while i < bfs_order.len() {
        let cur = bfs_order[i].clone();
        i += 1;
        let Some(lemma) = graph.lemmas.get(&cur) else {
            continue;
        };
        let mut nexts: Vec<String> = lemma.to.iter().map(|e| e.name.clone()).collect();
        nexts.sort();
        for next in nexts {
            if parent.contains_key(&next) {
                continue;
            }
            parent.insert(next.clone(), Some(cur.clone()));
            bfs_order.push(next);
        }
    }

    for (name, own_doubts) in &trust.own {
        if own_doubts.is_empty() || !parent.contains_key(name) {
            continue;
        }
        let mut cur: Option<String> = Some(name.clone());
        while let Some(c) = cur {
            kept.insert(c.clone());
            cur = parent.get(&c).and_then(|p| p.clone());
        }
    }

    let mut frontier: Vec<String> = vec![graph.target.clone()];
    let mut visited: BTreeSet<String> = BTreeSet::from([graph.target.clone()]);
    while !frontier.is_empty() && kept.len() < limit {
        let mut next_level: BTreeSet<String> = BTreeSet::new();
        for node in &frontier {
            let Some(lemma) = graph.lemmas.get(node) else {
                continue;
            };
            for edge in &lemma.to {
                if !visited.contains(&edge.name) {
                    next_level.insert(edge.name.clone());
                }
            }
        }
        let sorted: Vec<String> = next_level.into_iter().collect();
        for node in &sorted {
            visited.insert(node.clone());
            if kept.len() < limit {
                kept.insert(node.clone());
            }
        }
        frontier = sorted;
    }

    let mut hidden: BTreeMap<String, usize> = BTreeMap::new();
    for node in &kept {
        let Some(lemma) = graph.lemmas.get(node) else {
            continue;
        };
        let cut_children = lemma.to.iter().filter(|e| !kept.contains(&e.name)).count();
        if cut_children > 0 {
            hidden.insert(node.clone(), cut_children);
        }
    }

    let total = graph.lemmas.len();
    let cut = total.saturating_sub(kept.len());
    BudgetedLemmas {
        graph: graph.clone(),
        kept,
        hidden,
        total,
        cut,
    }
}

fn count_blocks(node: &Drawn) -> usize {
    1 + node.into.iter().map(count_blocks).sum::<usize>()
}

fn summarize_subtree(node: &Drawn) -> HiddenSummary {
    if let Some(ref h) = node.hidden {
        return h.clone();
    }
    if node.into.is_empty() {
        return HiddenSummary {
            steps: node.steps.len() * node.times,
            cases: node.times,
        };
    }
    let mut steps = node.steps.len() * node.times;
    let mut cases = 0;
    for child in &node.into {
        let sub = summarize_subtree(child);
        steps += sub.steps * node.times;
        cases += sub.cases * node.times;
    }
    HiddenSummary { steps, cases }
}

#[derive(Clone, Copy)]
struct Candidate {
    root_idx: usize,
    size: usize,
    depth: usize,
    child_idx: usize,
}

fn find_best_candidate(
    root_idx: usize,
    node: &Drawn,
    depth: usize,
    path: &mut Vec<usize>,
    best: &mut Option<(Candidate, Vec<usize>)>,
) {
    for (i, child) in node.into.iter().enumerate() {
        if child.hidden.is_some() {
            continue;
        }
        path.push(i);
        if !has_subtree_mark(child) && child.error_label.is_none() {
            let size = count_blocks(child);
            if size > 1 {
                let cand = Candidate {
                    root_idx,
                    size,
                    depth: depth + 1,
                    child_idx: i,
                };
                let replace = match best {
                    None => true,
                    Some((b, _)) => {
                        (cand.size, cand.depth, cand.child_idx) > (b.size, b.depth, b.child_idx)
                    }
                };
                if replace {
                    *best = Some((cand, path.clone()));
                }
            }
        }
        find_best_candidate(root_idx, child, depth + 1, path, best);
        path.pop();
    }
}

fn node_at_path_mut<'a>(root: &'a mut Drawn, path: &[usize]) -> &'a mut Drawn {
    let mut cur = root;
    for &idx in path {
        cur = &mut cur.into[idx];
    }
    cur
}

pub fn budget_blocks(roots: &[RootDrawn], limit: Option<usize>) -> BudgetedBlocks {
    let limit = limit.unwrap_or(PROOF_BLOCKS);
    let mut out_roots: Vec<RootDrawn> = roots.to_vec();
    let total_blocks: usize = out_roots.iter().map(|r| count_blocks(&r.block)).sum();

    let mut shown_blocks = total_blocks;
    while shown_blocks > limit {
        let mut best: Option<(Candidate, Vec<usize>)> = None;
        let mut path = Vec::new();
        for (ri, r) in out_roots.iter().enumerate() {
            find_best_candidate(ri, &r.block, 0, &mut path, &mut best);
        }
        let Some((pick, pick_path)) = best else {
            break;
        };
        let target = node_at_path_mut(&mut out_roots[pick.root_idx].block, &pick_path);
        let summary = summarize_subtree(target);
        target.steps.clear();
        target.inlined.clear();
        target.into.clear();
        target.hidden = Some(summary);
        shown_blocks -= pick.size - 1;
    }

    BudgetedBlocks {
        roots: out_roots,
        total_blocks,
        shown_blocks,
        hidden_blocks: total_blocks.saturating_sub(shown_blocks),
    }
}
