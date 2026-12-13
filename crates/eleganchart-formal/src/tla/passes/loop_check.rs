use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{holds, loop_of, tuple_key, unkey, Arrow, Bug, Chart, Labels, Walk};

pub fn loop_check(
    chart: &Chart,
    labels: &Labels,
    walk: &Walk,
    found: &[Bug],
) -> Result<(), String> {
    let r_count = labels.names.len();
    let combo = |i: usize| -> String {
        let parts: Vec<String> = (0..r_count).map(|r| labels.keys[r][i].clone()).collect();
        tuple_key(&parts)
    };

    let mut steps_from: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut arrows_from: Vec<BTreeMap<String, Vec<&Arrow>>> = Vec::new();
    if !chart.loops.is_empty() {
        for &j in &labels.sorted {
            steps_from.entry(walk.from[j]).or_default().push(j);
        }
        for r in &chart.regions {
            let mut out: BTreeMap<String, Vec<&Arrow>> = BTreeMap::new();
            for a in &r.arrows {
                out.entry(a.from.clone()).or_default().push(a);
            }
            arrows_from.push(out);
        }
    }

    for b in found {
        if b.loop_idx.is_none() {
            continue;
        }
        let loop_set = loop_of(b, &walk.index)?;
        let mut in_loop = BTreeSet::new();
        let mut twins_of: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for &i in &loop_set {
            let c = combo(i);
            in_loop.insert(c.clone());
            twins_of.entry(c).or_default().push(i);
        }

        for &i in &loop_set {
            let c = combo(i);
            let twins = twins_of
                .get(&c)
                .ok_or_else(|| "The chart lost track of loop twins.".to_string())?;
            for (r, name) in labels.names.iter().enumerate() {
                let takes = |a: &Arrow| -> bool {
                    for &s in twins {
                        if let Some(edges) = steps_from.get(&s) {
                            for &j in edges {
                                if labels.drawn_labels[j].as_deref() == Some(a.label.as_str())
                                    && labels.keys[r][walk.to[j]] == a.to
                                {
                                    return true;
                                }
                            }
                        }
                    }
                    false
                };
                let rest: Vec<String> = (0..r_count)
                    .filter(|&o| o != r)
                    .map(|o| labels.keys[o][i].clone())
                    .collect();
                if let Some(arrows) = arrows_from.get(r).and_then(|m| m.get(&labels.keys[r][i])) {
                    for &a in arrows {
                        if !holds(&a.condition, &rest) {
                            continue;
                        }
                        let next: Vec<String> = (0..r_count)
                            .map(|o| {
                                if o == r {
                                    a.to.clone()
                                } else {
                                    labels.keys[o][i].clone()
                                }
                            })
                            .collect();
                        if !in_loop.contains(&tuple_key(&next)) && !takes(a) {
                            let prefix = if name.is_empty() {
                                String::new()
                            } else {
                                format!("{name} ")
                            };
                            return Err(format!(
                                "The chart draws the step {} out of {prefix}{}, but the {} loop cannot take it there. Show in a label what stops it.",
                                a.label,
                                unkey(&a.from)?.join(" / "),
                                b.rule.name
                            ));
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
