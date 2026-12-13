use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{tuple_key, Chart, ChartState, ChartStep, Region};

pub fn lift_to_parents(states: &[ChartState], steps: &[ChartStep]) -> Result<Vec<ChartStep>, String> {
    let mut depths: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    let mut leaves: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    for s in states {
        for i in 1..s.path.len() {
            let prefix = s.path[..i].to_vec();
            depths.insert(prefix.clone(), i);
            *leaves.entry(prefix).or_insert(0) += 1;
        }
    }
    if depths.is_empty() {
        return Ok(steps.to_vec());
    }

    let mut leaving: BTreeMap<Vec<String>, Vec<usize>> = BTreeMap::new();
    for (idx, s) in steps.iter().enumerate() {
        let mut same = 0usize;
        while same < s.from.len() && same < s.to.len() && s.from[same] == s.to[same] {
            same += 1;
        }
        for i in 1..s.from.len() {
            if i <= same && i < s.to.len() {
                continue;
            }
            let prefix = &s.from[..i];
            if depths.contains_key(prefix) {
                leaving.entry(prefix.to_vec()).or_default().push(idx);
            }
        }
    }

    let mut depth_list: Vec<(Vec<String>, usize)> = depths.into_iter().collect();
    depth_list.sort_by_key(|(_, d)| *d);

    let mut removed = BTreeSet::new();
    let mut lifted = Vec::new();
    for (prefix, _) in depth_list {
        type GroupKey = (String, Option<String>, Vec<String>);
        let mut groups_order: Vec<GroupKey> = Vec::new();
        let mut groups: BTreeMap<GroupKey, Vec<usize>> = BTreeMap::new();
        if let Some(step_indices) = leaving.get(&prefix) {
            for &s_idx in step_indices {
                if removed.contains(&s_idx) {
                    continue;
                }
                let s = &steps[s_idx];
                let gk = (s.label.clone(), s.when.clone(), s.to.clone());
                groups
                    .entry(gk.clone())
                    .or_insert_with(|| {
                        groups_order.push(gk);
                        Vec::new()
                    })
                    .push(s_idx);
            }
        }
        let under = *leaves.get(&prefix).unwrap_or(&0);
        for gk in groups_order {
            let group = &groups[&gk];
            if under < 2 || group.len() < under {
                continue;
            }
            for &s_idx in group {
                removed.insert(s_idx);
            }
            let mut new_step = steps[group[0]].clone();
            new_step.from = prefix.clone();
            lifted.push(new_step);
        }
    }

    let mut kept = Vec::with_capacity(steps.len());
    for (idx, s) in steps.iter().enumerate() {
        if !removed.contains(&idx) {
            kept.push(s.clone());
        }
    }
    kept.extend(lifted);
    Ok(kept)
}

pub fn lift(chart: Chart) -> Result<Chart, String> {
    let mut regions = Vec::with_capacity(chart.regions.len());
    for r in chart.regions {
        let mut numbers: BTreeMap<String, usize> = BTreeMap::new();
        for s in &r.states {
            let k = tuple_key(&s.path);
            let next_id = numbers.len();
            numbers.entry(k).or_insert(next_id);
        }
        let mut path_index = |path: &[String]| -> usize {
            let k = tuple_key(path);
            if let Some(&idx) = numbers.get(&k) {
                idx
            } else {
                let idx = numbers.len();
                numbers.insert(k, idx);
                idx
            }
        };

        let mut merged_order: Vec<String> = Vec::new();
        let mut merged: BTreeMap<String, ChartStep> = BTreeMap::new();
        for s in lift_to_parents(&r.states, &r.steps)? {
            let f = path_index(&s.from);
            let t = path_index(&s.to);
            let k = match &s.when {
                None => format!("{f},{t}:none"),
                Some(w) => format!("{f},{t}:some:{w}"),
            };
            if let Some(prior) = merged.get_mut(&k) {
                prior.label.push_str(" or ");
                prior.label.push_str(&s.label);
            } else {
                merged_order.push(k.clone());
                merged.insert(k, s);
            }
        }
        let steps: Vec<ChartStep> = merged_order
            .into_iter()
            .filter_map(|k| merged.remove(&k))
            .collect();
        regions.push(Region {
            name: r.name,
            states: r.states,
            steps,
            arrows: r.arrows,
        });
    }
    Ok(Chart {
        title: chart.title,
        regions,
        notes: chart.notes,
        inside: chart.inside,
        quiet: chart.quiet,
        colors: chart.colors,
        paths: chart.paths,
        loops: chart.loops,
        lie: chart.lie,
    })
}
