use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{
    has_rule, loop_of, seq_of, tuple_key, unkey, Arrow, Bug, Chart, ChartBreak, ChartState,
    ChartStep, Condition, Labels, Region, Rule, Walk,
};

struct RegionMove {
    f: usize,
    t: usize,
    text: String,
    group: Vec<usize>,
}

pub fn draw_regions(
    walk: &Walk,
    labels: &Labels,
    order: &[usize],
    found: &[Bug],
    title: Option<String>,
    colors: Vec<(String, String)>,
) -> Result<Chart, String> {
    let n = labels.shapes.len();
    let m = labels.drawn_labels.len();
    let r_count = labels.names.len();

    let mut lead = vec![0u8; n];
    let mut looped = vec![0u8; n];
    for b in found {
        let seq = seq_of(b, &walk.index)?;
        let prefix_end = b.loop_idx.unwrap_or(seq.len());
        for &i in &seq[..prefix_end] {
            lead[i] = 1;
        }
        for i in loop_of(b, &walk.index)? {
            looped[i] = 1;
        }
    }

    let is_loop = |j: usize| r_count == 1 && labels.path_steps[j] == 1;
    let stays = |j: usize| -> bool {
        for r in 0..r_count {
            if labels.kinds[r][walk.from[j]] != labels.kinds[r][walk.to[j]] {
                return false;
            }
        }
        true
    };

    let mut inside = 0usize;
    for &j in &labels.sorted {
        if stays(j) && !is_loop(j) {
            inside += 1;
        }
    }

    let combo_of = |i: usize| -> String {
        if r_count == 1 {
            labels.kinds[0][i].to_string()
        } else {
            let mut c = String::new();
            for r in 0..r_count {
                if r > 0 {
                    c.push(',');
                }
                c.push_str(&labels.kinds[r][i].to_string());
            }
            c
        }
    };

    let mut dirty_order: Vec<String> = Vec::new();
    let mut dirty: BTreeMap<String, usize> = BTreeMap::new();
    for &i in order {
        if !walk.states[i].breaks.is_empty() {
            let c = combo_of(i);
            if !dirty.contains_key(&c) {
                dirty_order.push(c.clone());
                dirty.insert(c, i);
            }
        }
    }
    let mut clean = vec![1u8; n];
    if !dirty.is_empty() {
        for i in 0..n {
            clean[i] = if dirty.contains_key(&combo_of(i)) { 0 } else { 1 };
        }
    }

    let mut regions: Vec<Region> = Vec::with_capacity(r_count);
    let mut objects_per_region: Vec<Vec<ChartState>> = Vec::with_capacity(r_count);

    for (r, name) in labels.names.iter().enumerate() {
        let key = &labels.keys[r];
        let kind = &labels.kinds[r];
        let size = labels.sizes[r];
        let mut states_order: Vec<ChartState> = Vec::with_capacity(size);
        let mut kind_to_pos: Vec<Option<usize>> = vec![None; size];
        let mut key_of: Vec<String> = vec![String::new(); size];

        for &i in order {
            let s = &walk.states[i];
            let k_idx = kind[i];
            let pos = if let Some(p) = kind_to_pos[k_idx] {
                p
            } else {
                let p = states_order.len();
                kind_to_pos[k_idx] = Some(p);
                key_of[k_idx] = key[i].clone();
                states_order.push(ChartState {
                    path: labels.shapes[i].get(name).cloned().unwrap_or_default(),
                    start: false,
                    members: Vec::new(),
                    works: false,
                    lead: false,
                    repeats: false,
                    breaks: Vec::new(),
                    group: None,
                });
                p
            };
            let o = &mut states_order[pos];
            o.start |= s.start;
            o.works |= clean[i] == 1;
            o.lead |= lead[i] == 1;
            o.repeats |= looped[i] == 1;
            o.members.push(i);
        }

        let mut parents = BTreeSet::new();
        for s in &states_order {
            for i in 1..s.path.len() {
                parents.insert(tuple_key(&s.path[..i]));
            }
        }
        for s in &mut states_order {
            if !parents.is_empty() && parents.contains(&tuple_key(&s.path)) {
                let region_note = if name.is_empty() {
                    String::new()
                } else {
                    format!(" in {name}")
                };
                return Err(format!(
                    "The view's state() returned {} both as a state and as a parent state{region_note}. Give that state a child name of its own.",
                    s.path.join(" / ")
                ));
            }
            let mut rules_map: BTreeMap<String, Rule> = BTreeMap::new();
            for &i in &s.members {
                for rule in &walk.states[i].breaks {
                    rules_map.insert(rule.key(), rule.clone());
                }
            }
            let mut rules_list: Vec<Rule> = rules_map.into_values().collect();
            rules_list.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.kind.cmp(&b.kind)));
            s.breaks = rules_list
                .into_iter()
                .map(|rule| {
                    let always = s
                        .members
                        .iter()
                        .all(|&i| has_rule(&walk.states[i].breaks, &rule));
                    ChartBreak { rule, always }
                })
                .collect();

            let mut groups_seen: BTreeSet<Option<String>> = BTreeSet::new();
            for &i in &s.members {
                groups_seen.insert(labels.groups[i].clone());
            }
            s.group = if groups_seen.len() == 1 {
                groups_seen.into_iter().next().flatten()
            } else {
                None
            };
        }

        let others: Vec<usize> = (0..r_count).filter(|&o| o != r).collect();
        let tuple_at = |i: usize| -> Vec<String> {
            others.iter().map(|&o| labels.keys[o][i].clone()).collect()
        };
        let two = others.len() == 1;
        let words = |vs: &BTreeSet<String>| -> Result<String, String> {
            let mut texts = Vec::with_capacity(vs.len());
            for v in vs {
                texts.push(unkey(v)?.join(" / "));
            }
            texts.sort();
            Ok(texts.join(if two { " or " } else { ", " }))
        };
        let words_slice = |vs: &[String]| -> Result<String, String> {
            let mut texts = Vec::with_capacity(vs.len());
            for v in vs {
                texts.push(unkey(v)?.join(" / "));
            }
            texts.sort();
            Ok(texts.join(if two { " or " } else { ", " }))
        };
        let is_phrase = |o: usize, vs: &BTreeSet<String>| -> Result<String, String> {
            let w = words(vs)?;
            Ok(if two {
                format!("when {w}")
            } else {
                format!(
                    "{} is {}{w}",
                    labels.names[o],
                    if vs.len() > 1 { "one of " } else { "" }
                )
            })
        };
        let is_not_phrase = |o: usize, vs: &[String]| -> Result<String, String> {
            let w = words_slice(vs)?;
            Ok(if two {
                format!("unless {w}")
            } else {
                format!(
                    "{} is {} {w}",
                    labels.names[o],
                    if vs.len() > 1 { "none of" } else { "not" }
                )
            })
        };

        let mut moves: Vec<RegionMove> = Vec::new();
        let mut pair_to_moves: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for &j in &labels.sorted {
            let f = kind[walk.from[j]];
            let t = kind[walk.to[j]];
            if f == t && !is_loop(j) {
                continue;
            }
            let text = labels.drawn_labels[j].as_ref().unwrap();
            let pf = kind_to_pos[f].unwrap();
            let pt = kind_to_pos[t].unwrap();
            let entry = pair_to_moves.entry((pf, pt)).or_default();
            let move_idx = if let Some(&existing) = entry.iter().find(|&&idx| moves[idx].text == *text) {
                existing
            } else {
                let idx = moves.len();
                moves.push(RegionMove {
                    f,
                    t,
                    text: text.clone(),
                    group: Vec::new(),
                });
                entry.push(idx);
                idx
            };
            if r_count > 1 {
                moves[move_idx].group.push(j);
            }
        }

        let mut tuples_at: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut seen_at: BTreeMap<usize, Vec<Vec<String>>> = BTreeMap::new();
        if r_count > 1 {
            for &i in order {
                tuples_at.entry(kind[i]).or_default().push(i);
            }
        }

        let mut arrows: Vec<Arrow> = Vec::with_capacity(moves.len());
        for mv in &moves {
            let from_key = key_of[mv.f].clone();
            let to_key = key_of[mv.t].clone();
            if r_count == 1 {
                arrows.push(Arrow {
                    from: from_key,
                    to: to_key,
                    label: mv.text.clone(),
                    condition: Condition::And {
                        other_keys: Vec::new(),
                    },
                    when: None,
                });
                continue;
            }

            let mut ok = BTreeSet::new();
            for &j in &mv.group {
                ok.insert(tuple_key(&tuple_at(walk.from[j])));
            }
            let seen = if let Some(s) = seen_at.get(&mv.f) {
                s.clone()
            } else {
                let mut s = Vec::new();
                let mut seen_keys = BTreeSet::new();
                let indices = tuples_at
                    .get(&mv.f)
                    .ok_or_else(|| "Missing tuple list for region state.".to_string())?;
                for &i in indices {
                    let t = tuple_at(i);
                    let tk = tuple_key(&t);
                    if seen_keys.insert(tk) {
                        s.push(t);
                    }
                }
                seen_at.insert(mv.f, s.clone());
                s
            };

            let mut all_vals = Vec::with_capacity(others.len());
            let mut and_sets = Vec::with_capacity(others.len());
            let mut or_sets = Vec::with_capacity(others.len());
            for j in 0..others.len() {
                let mut values = BTreeSet::new();
                let mut taken = BTreeSet::new();
                let mut untaken = BTreeSet::new();
                for t in &seen {
                    values.insert(t[j].clone());
                    if ok.contains(&tuple_key(t)) {
                        taken.insert(t[j].clone());
                    } else {
                        untaken.insert(t[j].clone());
                    }
                }
                let only: BTreeSet<String> =
                    values.difference(&untaken).cloned().collect();
                all_vals.push(values);
                and_sets.push(taken);
                or_sets.push(only);
            }

            let and_cond = Condition::And {
                other_keys: and_sets.clone(),
            };
            let or_cond = Condition::Or {
                other_keys: or_sets.clone(),
            };
            let fits = |cond: &Condition| -> bool {
                seen.iter()
                    .all(|t| crate::tla::ir::holds(cond, t) == ok.contains(&tuple_key(t)))
            };

            if fits(&and_cond) {
                let mut parts = Vec::new();
                for j in 0..others.len() {
                    let no: Vec<String> = all_vals[j]
                        .iter()
                        .filter(|v| !and_sets[j].contains(*v))
                        .cloned()
                        .collect();
                    if !no.is_empty() {
                        if and_sets[j].len() <= no.len() {
                            parts.push(is_phrase(others[j], &and_sets[j])?);
                        } else {
                            parts.push(is_not_phrase(others[j], &no)?);
                        }
                    }
                }
                let when = if parts.is_empty() {
                    None
                } else if two {
                    Some(parts[0].clone())
                } else {
                    Some(format!("when {}", parts.join(" and ")))
                };
                arrows.push(Arrow {
                    from: from_key,
                    to: to_key,
                    label: mv.text.clone(),
                    condition: and_cond,
                    when,
                });
            } else if fits(&or_cond) {
                let mut parts = Vec::new();
                for j in 0..others.len() {
                    if !or_sets[j].is_empty() {
                        parts.push(is_phrase(others[j], &or_sets[j])?);
                    }
                }
                arrows.push(Arrow {
                    from: from_key,
                    to: to_key,
                    label: mv.text.clone(),
                    condition: or_cond,
                    when: Some(format!("when {}", parts.join(" or "))),
                });
            } else {
                arrows.push(Arrow {
                    from: from_key,
                    to: to_key,
                    label: mv.text.clone(),
                    condition: Condition::Tuples { other_tuples: ok },
                    when: None,
                });
            }
        }

        let mut object_by_kind: Vec<ChartState> = vec![
            ChartState {
                path: Vec::new(),
                start: false,
                members: Vec::new(),
                works: false,
                lead: false,
                repeats: false,
                breaks: Vec::new(),
                group: None,
            };
            size
        ];
        for (k_idx, pos_opt) in kind_to_pos.iter().enumerate() {
            if let Some(pos) = pos_opt {
                object_by_kind[k_idx] = states_order[*pos].clone();
            }
        }

        let steps: Vec<ChartStep> = arrows
            .iter()
            .enumerate()
            .map(|(k, a)| ChartStep {
                from: object_by_kind[moves[k].f].path.clone(),
                to: object_by_kind[moves[k].t].path.clone(),
                label: a.label.clone(),
                when: if a.label.ends_with(']') {
                    None
                } else {
                    a.when.clone()
                },
            })
            .collect();

        regions.push(Region {
            name: name.clone(),
            states: states_order,
            steps,
            arrows,
        });
        objects_per_region.push(object_by_kind);
    }

    // Reconstruct hidden works=false across regions
    let mut to_clear: Vec<(usize, usize)> = Vec::new();
    for c in &dirty_order {
        let i = dirty[c];
        let mut all_work = true;
        for r in 0..r_count {
            let k_idx = labels.kinds[r][i];
            if !objects_per_region[r][k_idx].works {
                all_work = false;
                break;
            }
        }
        if all_work {
            for r in 0..r_count {
                to_clear.push((r, labels.kinds[r][i]));
            }
        }
    }
    for (r, k_idx) in to_clear {
        let target_path = &objects_per_region[r][k_idx].path;
        for st in &mut regions[r].states {
            if &st.path == target_path {
                st.works = false;
            }
        }
    }

    let mut paths = Vec::new();
    let mut loops = Vec::new();
    for b in found {
        if b.loop_idx != Some(0) {
            paths.push(b.rule.name.clone());
        }
        if b.loop_idx.is_some() {
            loops.push(b.rule.name.clone());
        }
    }

    Ok(Chart {
        title,
        regions,
        notes: labels.notes.clone(),
        inside,
        quiet: m - labels.sorted.len(),
        colors,
        paths,
        loops,
        lie: None,
    })
}
