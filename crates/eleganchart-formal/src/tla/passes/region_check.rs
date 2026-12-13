use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{holds, unkey, Arrow, Condition, Labels, Region, Walk};

#[derive(Clone)]
struct Move {
    from: Vec<String>,
    text: String,
    to: Vec<String>,
}

#[derive(Clone)]
struct Enabled<'a> {
    region_idx: usize,
    arrow: &'a Arrow,
}

pub fn regions_lie(
    regions: &[Region],
    labels: &Labels,
    walk: &Walk,
    order: &[usize],
) -> Result<Option<String>, String> {
    if labels.names.len() < 2 {
        return Ok(None);
    }
    let combo = |i: usize| -> Vec<String> {
        (0..labels.names.len())
            .map(|r| labels.keys[r][i].clone())
            .collect()
    };
    let words = |c: &[String]| -> Result<String, String> {
        let mut parts = Vec::with_capacity(labels.names.len());
        for (i, item) in c.iter().enumerate() {
            parts.push(format!("{} {}", labels.names[i], unkey(item)?.join(" / ")));
        }
        Ok(parts.join(", "))
    };
    let move_key = |m: &Move| (m.from.clone(), m.text.clone(), m.to.clone());

    let mut product: Vec<Vec<String>> = vec![Vec::new()];
    for r in regions {
        let mut next = Vec::new();
        for c in &product {
            for s in &r.states {
                if s.start {
                    let mut nc = c.clone();
                    nc.push(crate::tla::ir::tuple_key(&s.path));
                    next.push(nc);
                }
            }
        }
        product = next;
    }

    let mut real_starts: BTreeSet<Vec<String>> = BTreeSet::new();
    for &i in &walk.starts {
        real_starts.insert(combo(i));
    }
    for c in &product {
        if !real_starts.contains(c) {
            return Ok(Some(format!(
                "The regions chart starts at {}, where the model never starts.",
                words(c)?
            )));
        }
    }

    for (i, r) in regions.iter().enumerate() {
        for a in &r.arrows {
            if matches!(a.condition, Condition::Tuples { .. }) {
                return Ok(Some(format!(
                    "In {}, {} from {} depends on the other regions in a way that one \"and\" or \"or\" condition cannot say.",
                    labels.names[i],
                    a.label,
                    unkey(&a.from)?.join(" / ")
                )));
            }
        }
    }

    type MoveKey = (Vec<String>, String, Vec<String>);
    let mut real: BTreeMap<MoveKey, Move> = BTreeMap::new();
    for &j in &labels.sorted {
        let before = combo(walk.from[j]);
        let after = combo(walk.to[j]);
        if before != after {
            let text = labels.drawn_labels[j].clone().unwrap_or_default();
            let mv = Move {
                from: before,
                text,
                to: after,
            };
            real.insert(move_key(&mv), mv);
        }
    }

    let mut combos: BTreeSet<Vec<String>> = BTreeSet::new();
    for &i in order {
        combos.insert(combo(i));
    }

    let mut drawn: BTreeMap<MoveKey, Move> = BTreeMap::new();
    for c in &combos {
        let mut enabled: BTreeMap<String, Vec<Enabled<'_>>> = BTreeMap::new();
        for (i, r) in regions.iter().enumerate() {
            let rest: Vec<String> = c
                .iter()
                .enumerate()
                .filter(|&(k, _)| k != i)
                .map(|(_, v)| v.clone())
                .collect();
            for a in &r.arrows {
                if a.from == c[i] && holds(&a.condition, &rest) {
                    enabled
                        .entry(a.label.clone())
                        .or_default()
                        .push(Enabled {
                            region_idx: i,
                            arrow: a,
                        });
                }
            }
        }
        for (text, list) in enabled {
            let mut groups: Vec<Vec<Enabled<'_>>> = Vec::new();
            if labels.together.contains(&text) {
                let mut by_region: BTreeMap<usize, Vec<Enabled<'_>>> = BTreeMap::new();
                for m in list {
                    by_region.entry(m.region_idx).or_default().push(m);
                }
                groups.push(Vec::new());
                for opts in by_region.into_values() {
                    let mut next = Vec::new();
                    for g in &groups {
                        for m in &opts {
                            let mut ng = g.clone();
                            ng.push(m.clone());
                            next.push(ng);
                        }
                    }
                    groups = next;
                }
            } else {
                for m in list {
                    groups.push(vec![m]);
                }
            }
            for group in groups {
                let mut to = c.clone();
                for e in group {
                    to[e.region_idx] = e.arrow.to.clone();
                }
                let mv = Move {
                    from: c.clone(),
                    text: text.clone(),
                    to,
                };
                drawn.insert(move_key(&mv), mv);
            }
        }
    }

    for (k, extra) in &drawn {
        if !real.contains_key(k) {
            return Ok(Some(format!(
                "The regions chart lets {} go to {} by {}, which the model never does.",
                words(&extra.from)?,
                words(&extra.to)?,
                extra.text
            )));
        }
    }
    for (k, missing) in &real {
        if !drawn.contains_key(k) {
            return Ok(Some(format!(
                "The model goes from {} to {} by {}, which the regions chart cannot show.",
                words(&missing.from)?,
                words(&missing.to)?,
                missing.text
            )));
        }
    }

    Ok(None)
}
