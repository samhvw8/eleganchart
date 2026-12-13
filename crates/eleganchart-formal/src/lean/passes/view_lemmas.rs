use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::ir::{
    short_name, sort_unique, trust_status_of, DeclKind, DoubtKind, LeanView, Lemma, LemmaEdge,
    LemmaGraph, LemmaViewAnswer, LemmaViewApplied, LemmaViewInfo, Through, Trust,
};

fn unhideable_reason(
    name: &str,
    lemma: &Lemma,
    target: &str,
    trust: &Trust,
) -> Option<&'static str> {
    if name == target {
        return Some("is the target theorem");
    }
    let own = trust.own.get(name).map(Vec::as_slice).unwrap_or(&[]);
    if own.iter().any(|d| d.kind() == DoubtKind::Error) {
        return Some("has a failing step");
    }
    if own.iter().any(|d| d.kind() == DoubtKind::Sorry) {
        return Some("has an unproven gap (sorry)");
    }
    if own.iter().any(|d| d.kind() == DoubtKind::Native) {
        return Some("uses unchecked native code");
    }
    if own.iter().any(|d| d.kind() == DoubtKind::Axiom) || lemma.decl.kind == DeclKind::Axiom {
        return Some("is or uses a custom axiom");
    }
    let below = trust.below.get(name).map(Vec::as_slice).unwrap_or(&[]);
    if !below.is_empty() {
        return Some("depends on an unproven gap or axiom");
    }
    None
}

pub fn apply_lemma_view(
    graph: &LemmaGraph,
    trust: &Trust,
    view: Option<&dyn LeanView>,
) -> Result<LemmaViewApplied, String> {
    let labels: BTreeMap<String, String> = BTreeMap::new();
    let groups: BTreeMap<String, Option<String>> = BTreeMap::new();
    let Some(view) = view else {
        return Ok(LemmaViewApplied {
            graph: graph.clone(),
            labels,
            groups,
            hidden_count: 0,
        });
    };

    let mut labels = labels;
    let mut groups = groups;
    let mut hidden: BTreeSet<String> = BTreeSet::new();

    let mut ordered: Vec<String> = vec![graph.target.clone()];
    for n in graph.lemmas.keys() {
        if n != &graph.target {
            ordered.push(n.clone());
        }
    }

    for name in &ordered {
        let Some(lemma) = graph.lemmas.get(name) else {
            continue;
        };
        let own = trust.own.get(name).map(Vec::as_slice).unwrap_or(&[]);
        let below = trust.below.get(name).map(Vec::as_slice).unwrap_or(&[]);
        let info = LemmaViewInfo {
            name: name.clone(),
            user_name: lemma.decl.user_name.clone(),
            short_name: short_name(&lemma.decl.user_name).to_string(),
            kind: lemma.decl.kind,
            module: lemma.decl.module.clone(),
            line: lemma.decl.line,
            doc: lemma.decl.doc.clone(),
            statement: lemma.decl.statement.clone(),
            is_target: name == &graph.target,
            status: trust_status_of(own, below),
            axioms: lemma.axioms.clone(),
            library: lemma.library.clone(),
        };

        let mut group_from_lemma: Option<String> = None;
        if let Some(answer) = view.lemma(&info) {
            match answer {
                LemmaViewAnswer::Hide => {
                    if let Some(reason) = unhideable_reason(name, lemma, &graph.target, trust) {
                        return Err(format!(
                            "The view tried to hide {}, which {reason}. A view can hide only clean supporting lemmas.",
                            lemma.decl.user_name
                        ));
                    }
                    hidden.insert(name.clone());
                    continue;
                }
                LemmaViewAnswer::Show { label, group } => {
                    labels.insert(name.clone(), label);
                    group_from_lemma = group;
                }
            }
        }

        if let Some(g) = group_from_lemma {
            groups.insert(name.clone(), Some(g));
        } else if let Some(g) = view.group(&info) {
            groups.insert(name.clone(), g);
        }
    }

    if hidden.is_empty() {
        return Ok(LemmaViewApplied {
            graph: graph.clone(),
            labels,
            groups,
            hidden_count: 0,
        });
    }

    let mut next_lemmas: BTreeMap<String, Lemma> = BTreeMap::new();
    for name in &ordered {
        if hidden.contains(name) {
            continue;
        }
        let Some(lemma) = graph.lemmas.get(name) else {
            continue;
        };

        let mut to: BTreeMap<String, Through> = BTreeMap::new();
        let mut axioms: BTreeSet<String> = lemma.axioms.iter().cloned().collect();
        let mut library: BTreeSet<String> = lemma.library.iter().cloned().collect();
        let mut seen_hidden: BTreeMap<String, Through> = BTreeMap::new();
        let mut work: VecDeque<(String, Through)> = lemma
            .to
            .iter()
            .map(|e| (e.name.clone(), e.through))
            .collect();

        while let Some((item_ref, item_through)) = work.pop_front() {
            if hidden.contains(&item_ref) {
                let prev = seen_hidden.get(&item_ref).copied();
                if prev == Some(Through::Proof) || prev == Some(item_through) {
                    continue;
                }
                seen_hidden.insert(item_ref.clone(), item_through);
                let Some(sub) = graph.lemmas.get(&item_ref) else {
                    continue;
                };
                for ax in &sub.axioms {
                    axioms.insert(ax.clone());
                }
                for lib in &sub.library {
                    library.insert(lib.clone());
                }
                for edge in &sub.to {
                    let next_through = if item_through == Through::Definition
                        || edge.through == Through::Definition
                    {
                        Through::Definition
                    } else {
                        Through::Proof
                    };
                    work.push_back((edge.name.clone(), next_through));
                }
            } else {
                if &item_ref == name {
                    continue;
                }
                let update = match to.get(&item_ref) {
                    None => true,
                    Some(_) => item_through == Through::Proof,
                };
                if update {
                    to.insert(item_ref, item_through);
                }
            }
        }

        next_lemmas.insert(
            name.clone(),
            Lemma {
                decl: lemma.decl.clone(),
                to: to
                    .into_iter()
                    .map(|(edge_name, through)| LemmaEdge {
                        name: edge_name,
                        through,
                    })
                    .collect(),
                library: sort_unique(library),
                axioms: sort_unique(axioms),
                sorries: lemma.sorries.clone(),
            },
        );
    }

    Ok(LemmaViewApplied {
        graph: LemmaGraph {
            target: graph.target.clone(),
            lemmas: next_lemmas,
            reduced_edges: graph.reduced_edges,
        },
        labels,
        groups,
        hidden_count: hidden.len(),
    })
}
