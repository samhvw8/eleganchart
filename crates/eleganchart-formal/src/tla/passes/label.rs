use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{
    key, list_words, loop_of, sort_by, state_text, tuple_key, Answers, Bug, Graph, Labels, Rule,
    Shape, Story, StoryEntry, Vars, Walk,
};
use crate::tla::view::{evaluate_view, LoadedView};

fn unlabeled_err(
    action: &str,
    before: &Vars,
    after: &Vars,
    rule: &Rule,
    loop_idx: Option<usize>,
) -> String {
    let mut changed = Vec::new();
    for (k, after_v) in after.iter() {
        let same = before.get(k).is_some_and(|bv| key(bv) == key(after_v));
        if !same {
            changed.push(k.to_string());
        }
    }
    let changed_str = if changed.is_empty() {
        "nothing".to_string()
    } else {
        changed.join(", ")
    };
    let loop_note = if loop_idx.is_none() {
        ""
    } else {
        " or leaves its loop"
    };
    format!(
        "The view's step() returned null for the step {action} that changes {changed_str}. It is on the path to the {} bug{loop_note}, so label it.",
        rule.name
    )
}

pub fn ask(graph: &Graph, walk: &Walk, view: &LoadedView) -> Result<(Answers, Vec<(String, String)>, Option<String>), String> {
    let n = walk.name_of.len();
    let m = walk.from.len();
    let eval = evaluate_view(view, &walk.states, &graph.steps, &walk.from, &walk.to)?;

    let shapes = if let Some(sh) = eval.shapes {
        sh
    } else {
        walk.name_of
            .iter()
            .map(|name| Shape(vec![(String::new(), vec![name.clone()])]))
            .collect()
    };

    let names = shapes
        .first()
        .map_or_else(|| vec![String::new()], |s| s.region_names());
    let regions_key = tuple_key(&names);
    for (i, sh) in shapes.iter().enumerate() {
        let rnames = sh.region_names();
        if tuple_key(&rnames) != regions_key {
            return Err(format!(
                "The view's state() returned the regions {} for one state and {} for the state {}. Return the same regions for every state.",
                names.join(", "),
                rnames.join(", "),
                state_text(&walk.states[i].vars)
            ));
        }
    }

    let labels = if let Some(sl) = eval.step_labels {
        sl
    } else {
        graph
            .steps
            .iter()
            .take(m)
            .map(|s| Some(s.action.clone()))
            .collect()
    };

    let groups = eval.groups.unwrap_or_else(|| vec![None; n]);
    Ok((
        Answers {
            names,
            shapes,
            labels,
            groups,
        },
        eval.colors,
        eval.title,
    ))
}

pub fn as_parents(answers: &Answers) -> Answers {
    let mut parents = Vec::with_capacity(answers.shapes.len());
    for sh in &answers.shapes {
        let mut path = Vec::new();
        for n in &answers.names {
            if let Some(parts) = sh.get(n) {
                for p in parts {
                    path.push(format!("{n} {p}"));
                }
            }
        }
        parents.push(Shape(vec![(String::new(), path)]));
    }
    Answers {
        names: vec![String::new()],
        shapes: parents,
        labels: answers.labels.clone(),
        groups: answers.groups.clone(),
    }
}

pub fn label_graph(
    graph: &Graph,
    walk: &Walk,
    answers: &Answers,
    rank: &[usize],
    found: &[Bug],
) -> Result<Labels, String> {
    let n = answers.shapes.len();
    let m = answers.labels.len();
    let mut on_path: BTreeSet<usize> = BTreeSet::new();
    for b in found {
        for p in &b.path {
            on_path.insert(p.step_idx);
        }
    }
    let mut path_step_index: BTreeMap<usize, usize> = BTreeMap::new();
    if !on_path.is_empty() {
        for j in 0..m {
            if on_path.contains(&j) {
                path_step_index.insert(j, j);
            }
        }
    }

    let r_count = answers.names.len();
    let mut keys: Vec<Vec<String>> = Vec::with_capacity(r_count);
    let mut kinds: Vec<Vec<usize>> = Vec::with_capacity(r_count);
    let mut sizes: Vec<usize> = Vec::with_capacity(r_count);

    for name in &answers.names {
        let mut key_vec = vec![String::new(); n];
        let mut kind_vec = vec![0usize; n];
        let mut tops: BTreeMap<String, usize> = BTreeMap::new();
        let mut nested: BTreeMap<String, usize> = BTreeMap::new();
        let mut key_of: Vec<String> = Vec::new();
        for i in 0..n {
            let path = answers.shapes[i]
                .get(name)
                .ok_or_else(|| format!("Missing region {name} in state shape."))?;
            let top = path.len() == 1;
            let k = if top {
                path[0].clone()
            } else {
                tuple_key(path)
            };
            let seen = if top { &mut tops } else { &mut nested };
            let c = if let Some(&existing) = seen.get(&k) {
                existing
            } else {
                let idx = key_of.len();
                seen.insert(k.clone(), idx);
                key_of.push(if top { tuple_key(path) } else { k });
                idx
            };
            key_vec[i] = key_of[c].clone();
            kind_vec[i] = c;
        }
        keys.push(key_vec);
        kinds.push(kind_vec);
        sizes.push(key_of.len());
    }

    for b in found {
        let mut t_idx: Option<usize> = None;
        for p in &b.path {
            let j = *path_step_index
                .get(&p.step_idx)
                .ok_or_else(|| "The chart lost track of a path step.".to_string())?;
            if answers.labels[j].is_none() {
                t_idx = Some(j);
                break;
            }
        }
        if t_idx.is_none() {
            let in_loop = loop_of(b, &walk.index)?;
            if !in_loop.is_empty() {
                for j in 0..m {
                    if in_loop.contains(&walk.from[j])
                        && !in_loop.contains(&walk.to[j])
                        && answers.labels[j].is_none()
                    {
                        t_idx = Some(j);
                        break;
                    }
                }
            }
        }
        if let Some(j) = t_idx {
            let step = &graph.steps[j];
            let before = &graph
                .get_state(&step.from)
                .ok_or_else(|| format!("The chart lost track of {}.", step.from))?
                .vars;
            let after = &graph
                .get_state(&step.to)
                .ok_or_else(|| format!("The chart lost track of {}.", step.to))?
                .vars;
            return Err(unlabeled_err(&step.action, before, after, &b.rule, b.loop_idx));
        }
    }

    let mut drawn: Vec<usize> = Vec::new();
    let mut drawn_labels: Vec<Option<String>> = vec![None; m];
    for j in 0..m {
        if let Some(ref label) = answers.labels[j] {
            drawn.push(j);
            drawn_labels[j] = Some(label.clone());
        }
    }

    let from_rank: Vec<usize> = (0..m).map(|j| rank[walk.from[j]]).collect();
    let to_rank: Vec<usize> = (0..m).map(|j| rank[walk.to[j]]).collect();
    let sorted = sort_by(drawn, &[&from_rank, &to_rank, &walk.action]);

    let mut path_steps = vec![0u8; m];
    for &j in path_step_index.values() {
        path_steps[j] = 1;
    }

    // Preserve insertion order for label notes
    let mut by_label_order: Vec<String> = Vec::new();
    let mut by_label_changed: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut by_label_sets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if r_count > 1 {
        for &j in &sorted {
            let lbl = drawn_labels[j].as_ref().unwrap();
            if !by_label_changed.contains_key(lbl) {
                by_label_order.push(lbl.clone());
                by_label_changed.insert(lbl.clone(), vec![0u8; r_count]);
                by_label_sets.insert(lbl.clone(), Vec::new());
            }
            let changed_flags = by_label_changed.get_mut(lbl).unwrap();
            let mut changed_names = Vec::new();
            for r in 0..r_count {
                if kinds[r][walk.from[j]] != kinds[r][walk.to[j]] {
                    changed_names.push(answers.names[r].clone());
                    changed_flags[r] = 1;
                }
            }
            if changed_names.len() > 1 {
                let s = list_words(&changed_names, "and");
                let sets = by_label_sets.get_mut(lbl).unwrap();
                if !sets.contains(&s) {
                    sets.push(s);
                }
            }
        }
    }

    let mut together = BTreeSet::new();
    for (text, sets) in &by_label_sets {
        if !sets.is_empty() {
            together.insert(text.clone());
        }
    }

    let mut notes = Vec::new();
    for text in &by_label_order {
        let flags = &by_label_changed[text];
        let mut changed_names = Vec::new();
        for r in 0..r_count {
            if flags[r] != 0 {
                changed_names.push(answers.names[r].clone());
            }
        }
        if changed_names.len() < 2 {
            continue;
        }
        if !together.contains(text) {
            notes.push(format!(
                "The step {text} changes only one of {} at a time.",
                list_words(&changed_names, "and")
            ));
            continue;
        }
        let sets = &by_label_sets[text];
        let joined = if sets.len() > 1 {
            format!("{},", sets.join(", or "))
        } else {
            sets[0].clone()
        };
        notes.push(format!("The step {text} changes {joined} at the same time."));
    }

    Ok(Labels {
        names: answers.names.clone(),
        shapes: answers.shapes.clone(),
        groups: answers.groups.clone(),
        drawn_labels,
        keys,
        kinds,
        sizes,
        sorted,
        path_step_index,
        path_steps,
        together,
        notes,
    })
}

pub fn stories_of(
    graph: &Graph,
    found: &[Bug],
    walk: &Walk,
    labels: &Labels,
) -> Result<Vec<Story>, String> {
    let mut stories = Vec::with_capacity(found.len());
    for bug in found {
        let start_idx = *walk
            .index
            .get(&bug.start)
            .ok_or_else(|| format!("The chart lost track of {}.", bug.start))?;
        let mut story = vec![StoryEntry {
            step: None,
            state: labels.shapes[start_idx].clone(),
        }];
        let mut from = bug.start.clone();
        for p in &bug.path {
            let j = *labels
                .path_step_index
                .get(&p.step_idx)
                .ok_or_else(|| "The chart lost track of a path step.".to_string())?;
            let step_lbl = labels.drawn_labels[j].clone().ok_or_else(|| {
                let before = &graph.get_state(&from).unwrap().vars;
                let after = &graph.get_state(&p.state).unwrap().vars;
                unlabeled_err(&p.action, before, after, &bug.rule, bug.loop_idx)
            })?;
            let next_idx = *walk
                .index
                .get(&p.state)
                .ok_or_else(|| format!("The chart lost track of {}.", p.state))?;
            story.push(StoryEntry {
                step: Some(step_lbl),
                state: labels.shapes[next_idx].clone(),
            });
            from = p.state.clone();
        }
        stories.push(story);
    }
    Ok(stories)
}
