use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::ir::{
    doubt_key, is_native_axiom, is_standard_axiom, Doubt, DoubtPath, Lemma, LemmaGraph, Trust,
};

fn dedupe_doubts(items: Vec<Doubt>) -> Vec<Doubt> {
    let mut seen: BTreeMap<String, Doubt> = BTreeMap::new();
    for item in items {
        let key = doubt_key(&item);
        seen.entry(key).or_insert(item);
    }
    seen.into_values().collect()
}

fn own_doubts_of(lemma: &Lemma) -> Vec<Doubt> {
    let mut out: Vec<Doubt> = Vec::new();
    for s in &lemma.sorries {
        if s.synthetic {
            out.push(Doubt::Error {
                owner: s.owner.clone(),
                at: s.at,
            });
        } else {
            out.push(Doubt::Sorry {
                owner: s.owner.clone(),
                at: s.at,
            });
        }
    }
    for ax in &lemma.axioms {
        if ax == "sorryAx" {
            if lemma.sorries.is_empty() {
                out.push(Doubt::Sorry {
                    owner: lemma.decl.user_name.clone(),
                    at: None,
                });
            }
            continue;
        }
        if is_standard_axiom(ax) {
            continue;
        }
        if is_native_axiom(ax) {
            out.push(Doubt::Native { name: ax.clone() });
        } else {
            out.push(Doubt::Axiom { name: ax.clone() });
        }
    }
    dedupe_doubts(out)
}

fn resolve_below(
    name: &str,
    graph: &LemmaGraph,
    own: &BTreeMap<String, Vec<Doubt>>,
    below: &mut BTreeMap<String, Vec<Doubt>>,
) -> Vec<Doubt> {
    if let Some(cached) = below.get(name) {
        return cached.clone();
    }
    let mut acc: Vec<Doubt> = own.get(name).cloned().unwrap_or_default();
    if let Some(lemma) = graph.lemmas.get(name) {
        for edge in &lemma.to {
            acc.extend(resolve_below(&edge.name, graph, own, below));
        }
    }
    let result = dedupe_doubts(acc);
    below.insert(name.to_string(), result.clone());
    result
}

pub fn analyze_trust(graph: &LemmaGraph) -> Trust {
    let mut own: BTreeMap<String, Vec<Doubt>> = BTreeMap::new();
    for (name, lemma) in &graph.lemmas {
        own.insert(name.clone(), own_doubts_of(lemma));
    }

    let mut below: BTreeMap<String, Vec<Doubt>> = BTreeMap::new();
    for name in graph.lemmas.keys() {
        resolve_below(name, graph, &own, &mut below);
    }

    let mut parent: BTreeMap<String, Option<String>> = BTreeMap::new();
    parent.insert(graph.target.clone(), None);
    let mut order: Vec<String> = Vec::new();
    let mut queue: VecDeque<String> = VecDeque::from([graph.target.clone()]);

    while let Some(cur) = queue.pop_front() {
        order.push(cur.clone());
        let Some(lemma) = graph.lemmas.get(&cur) else {
            continue;
        };
        let mut next_names: Vec<String> = lemma.to.iter().map(|e| e.name.clone()).collect();
        next_names.sort();
        for next in next_names {
            if parent.contains_key(&next) {
                continue;
            }
            parent.insert(next.clone(), Some(cur.clone()));
            queue.push_back(next);
        }
    }

    let path_to = |node: &str| -> Vec<String> {
        let mut rev: Vec<String> = Vec::new();
        let mut cur: Option<String> = Some(node.to_string());
        while let Some(c) = cur {
            rev.push(c.clone());
            cur = parent.get(&c).and_then(|p| p.clone());
        }
        rev.reverse();
        rev
    };

    let mut seen_path: BTreeSet<String> = BTreeSet::new();
    let mut paths: Vec<DoubtPath> = Vec::new();
    for node in &order {
        let Some(doubts) = own.get(node) else {
            continue;
        };
        if doubts.is_empty() {
            continue;
        }
        let path = path_to(node);
        for doubt in doubts {
            let key = doubt_key(doubt);
            if seen_path.insert(key) {
                paths.push(DoubtPath {
                    doubt: doubt.clone(),
                    path: path.clone(),
                });
            }
        }
    }

    paths.sort_by(|a, b| {
        a.path
            .len()
            .cmp(&b.path.len())
            .then_with(|| doubt_key(&a.doubt).cmp(&doubt_key(&b.doubt)))
    });

    Trust { own, below, paths }
}
