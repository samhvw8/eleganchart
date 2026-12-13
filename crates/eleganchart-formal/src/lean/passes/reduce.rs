use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{edge_key, Lemma, LemmaEdge, LemmaGraph, Through, Trust};

fn reach_by_kind(graph: &LemmaGraph, kind: Through) -> BTreeMap<String, BTreeSet<String>> {
    let mut memo: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    fn visit(
        name: &str,
        graph: &LemmaGraph,
        kind: Through,
        memo: &mut BTreeMap<String, BTreeSet<String>>,
    ) -> BTreeSet<String> {
        if let Some(cached) = memo.get(name) {
            return cached.clone();
        }
        let mut out = BTreeSet::new();
        if let Some(lemma) = graph.lemmas.get(name) {
            for edge in &lemma.to {
                if edge.through != kind {
                    continue;
                }
                out.insert(edge.name.clone());
                for sub in visit(&edge.name, graph, kind, memo) {
                    out.insert(sub);
                }
            }
        }
        memo.insert(name.to_string(), out.clone());
        out
    }

    for name in graph.lemmas.keys() {
        visit(name, graph, kind, &mut memo);
    }
    memo
}

pub fn reduce_lemmas(graph: &LemmaGraph, trust: &Trust) -> LemmaGraph {
    let mut protected_edges: BTreeSet<String> = BTreeSet::new();
    for entry in &trust.paths {
        for win in entry.path.windows(2) {
            protected_edges.insert(edge_key(&win[0], &win[1]));
        }
    }

    let reach_proof = reach_by_kind(graph, Through::Proof);
    let reach_def = reach_by_kind(graph, Through::Definition);

    let mut lemmas: BTreeMap<String, Lemma> = BTreeMap::new();
    let mut reduced_edges = graph.reduced_edges;

    for (name, lemma) in &graph.lemmas {
        let mut kept: Vec<LemmaEdge> = Vec::new();
        for edge in &lemma.to {
            if protected_edges.contains(&edge_key(name, &edge.name)) {
                kept.push(edge.clone());
                continue;
            }
            let reach = match edge.through {
                Through::Proof => &reach_proof,
                Through::Definition => &reach_def,
            };
            let redundant = lemma.to.iter().any(|other| {
                other.through == edge.through
                    && other.name != edge.name
                    && reach
                        .get(&other.name)
                        .map(|s| s.contains(&edge.name))
                        .unwrap_or(false)
            });
            if redundant {
                reduced_edges += 1;
            } else {
                kept.push(edge.clone());
            }
        }
        let mut next_lemma = lemma.clone();
        next_lemma.to = kept;
        lemmas.insert(name.clone(), next_lemma);
    }

    LemmaGraph {
        target: graph.target.clone(),
        lemmas,
        reduced_edges,
    }
}
