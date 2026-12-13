use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{default_state, sort_by, Bug, Graph, PathStep, Rule, Walk};

pub fn walk(graph: &Graph) -> Result<Walk, String> {
    let n = graph.states.len();
    let mut ids = Vec::with_capacity(n);
    let mut states = Vec::with_capacity(n);
    let mut name_of = Vec::with_capacity(n);
    let mut starts = Vec::new();
    let mut unique = BTreeSet::new();

    for (id, s) in &graph.states {
        let name = default_state(&s.vars);
        if s.start {
            starts.push(ids.len());
        }
        ids.push(id.clone());
        states.push(s.clone());
        unique.insert(name.clone());
        name_of.push(name);
    }

    let mut rank_of = BTreeMap::new();
    for (i, name) in unique.into_iter().enumerate() {
        rank_of.insert(name, i);
    }

    let mut index = BTreeMap::new();
    let mut name_rank = vec![0usize; n];
    for i in 0..n {
        index.insert(ids[i].clone(), i);
        name_rank[i] = *rank_of
            .get(&name_of[i])
            .ok_or_else(|| format!("The chart lost track of {}.", name_of[i]))?;
    }

    let m = graph.steps.len();
    let mut from = vec![0usize; m];
    let mut to = vec![0usize; m];
    let mut action = vec![0usize; m];
    let mut actions: BTreeMap<String, usize> = BTreeMap::new();
    for (j, t) in graph.steps.iter().enumerate() {
        from[j] = *index
            .get(&t.from)
            .ok_or_else(|| format!("The chart lost track of {}.", t.from))?;
        to[j] = *index
            .get(&t.to)
            .ok_or_else(|| format!("The chart lost track of {}.", t.to))?;
        let next_id = actions.len();
        let a = *actions.entry(t.action.clone()).or_insert(next_id);
        action[j] = a;
    }

    let mut action_rank = vec![0usize; actions.len()];
    for (i, (_, orig_idx)) in actions.into_iter().enumerate() {
        action_rank[orig_idx] = i;
    }
    let mut to_name = vec![0usize; m];
    for j in 0..m {
        action[j] = action_rank[action[j]];
        to_name[j] = name_rank[to[j]];
    }

    let mut first = vec![0usize; n + 1];
    for j in 0..m {
        first[from[j] + 1] += 1;
    }
    for i in 0..n {
        first[i + 1] += first[i];
    }
    let mut fill = first[..n].to_vec();
    let mut next = vec![0usize; m];
    let sorted_edges = sort_by((0..m).collect(), &[&action, &to_name]);
    for j in sorted_edges {
        next[fill[from[j]]] = j;
        fill[from[j]] += 1;
    }

    starts.sort_by_key(|&a| name_rank[a]);
    let mut depth = vec![-1isize; n];
    let mut via = vec![-1isize; n];
    let mut reached = Vec::with_capacity(n);
    for &s in &starts {
        depth[s] = 0;
        reached.push(s);
    }
    let mut q = 0usize;
    while q < reached.len() {
        let s = reached[q];
        q += 1;
        for e in first[s]..first[s + 1] {
            let edge_idx = next[e];
            let t = to[edge_idx];
            if depth[t] >= 0 {
                continue;
            }
            depth[t] = depth[s] + 1;
            via[t] = edge_idx as isize;
            reached.push(t);
        }
    }

    Ok(Walk {
        ids,
        states,
        index,
        name_of,
        name_rank,
        from,
        to,
        action,
        depth,
        via,
        reached,
        starts,
    })
}

pub fn draw_order(walk: &Walk) -> (Vec<usize>, Vec<usize>) {
    let n = walk.depth.len();
    let mut deepest = 0isize;
    for &d in &walk.depth {
        if d > deepest {
            deepest = d;
        }
    }
    let level: Vec<usize> = walk
        .depth
        .iter()
        .map(|&d| if d < 0 { (deepest + 1) as usize } else { d as usize })
        .collect();
    let order = sort_by((0..n).collect(), &[&level, &walk.name_rank]);
    let mut rank = vec![0usize; n];
    for (p, &idx) in order.iter().enumerate() {
        rank[idx] = p;
    }
    (order, rank)
}

pub fn bugs(graph: &Graph, walk: &Walk) -> Result<Vec<Bug>, String> {
    let mut ends: BTreeMap<String, String> = BTreeMap::new();
    for (id, s) in &graph.states {
        for rule in &s.ends {
            ends.insert(rule.key(), id.clone());
        }
    }
    let mut first: Vec<(Rule, usize)> = Vec::new();
    let mut seen_keys: BTreeMap<String, usize> = BTreeMap::new();
    for &i in &walk.reached {
        let id = &walk.ids[i];
        let s = graph
            .get_state(id)
            .ok_or_else(|| format!("The chart lost track of {id}."))?;
        let candidates = if s.past { &s.ends } else { &s.breaks };
        for rule in candidates {
            let k = rule.key();
            if !seen_keys.contains_key(&k) && ends.get(&k).map_or(id, |e| e) == id {
                seen_keys.insert(k, first.len());
                first.push((rule.clone(), i));
            }
        }
    }

    let mut found = Vec::with_capacity(first.len());
    for (rule, i) in first {
        let mut path = Vec::new();
        let mut start = i;
        while walk.via[start] >= 0 {
            let j = walk.via[start] as usize;
            let step = &graph.steps[j];
            path.push(PathStep {
                action: step.action.clone(),
                state: step.to.clone(),
                step_idx: j,
            });
            start = walk.from[j];
        }
        path.reverse();
        found.push(Bug {
            rule,
            start: walk.ids[start].clone(),
            path,
            loop_idx: None,
            stutters: None,
        });
    }
    Ok(found)
}
