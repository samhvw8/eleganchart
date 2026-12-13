use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::ir::{
    sort_unique, Decl, DeclKind, Facts, Lemma, LemmaEdge, LemmaGraph, LemmaSorry, Outside,
    Through,
};

fn check_acyclic(lemmas: &BTreeMap<String, Lemma>, start: &str) -> Result<(), String> {
    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();

    fn visit(
        name: &str,
        lemmas: &BTreeMap<String, Lemma>,
        state: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
    ) -> Result<(), String> {
        state.insert(name.to_string(), 1);
        stack.push(name.to_string());
        if let Some(lemma) = lemmas.get(name) {
            for edge in &lemma.to {
                match state.get(&edge.name).copied() {
                    Some(1) => {
                        let at = stack.iter().position(|s| s == &edge.name).unwrap_or(0);
                        let mut cycle = stack[at..].to_vec();
                        cycle.push(edge.name.clone());
                        return Err(format!(
                            "Cycle in visible lemma graph: {}.",
                            cycle.join(" -> ")
                        ));
                    }
                    None => visit(&edge.name, lemmas, state, stack)?,
                    _ => {}
                }
            }
        }
        stack.pop();
        state.insert(name.to_string(), 2);
        Ok(())
    }

    visit(start, lemmas, &mut state, &mut stack)
}

pub fn contract(facts: &Facts) -> Result<LemmaGraph, String> {
    let mut decls: BTreeMap<&str, &Decl> = BTreeMap::new();
    for d in &facts.decls {
        decls.insert(d.name.as_str(), d);
    }
    let mut outside: BTreeMap<&str, &Outside> = BTreeMap::new();
    for o in &facts.outside {
        outside.insert(o.name.as_str(), o);
    }

    let root_decl = decls
        .get(facts.target.as_str())
        .copied()
        .ok_or_else(|| format!("Target declaration {} is missing from decls.", facts.target))?;
    if !root_decl.visible {
        return Err(format!(
            "Target declaration {} must be visible in decls.",
            facts.target
        ));
    }

    let mut lemmas: BTreeMap<String, Lemma> = BTreeMap::new();
    let mut queue: VecDeque<String> = VecDeque::from([facts.target.clone()]);
    let mut queued: BTreeSet<String> = BTreeSet::from([facts.target.clone()]);

    while let Some(name) = queue.pop_front() {
        let Some(&decl) = decls.get(name.as_str()) else {
            continue;
        };

        let mut to: BTreeMap<String, Through> = BTreeMap::new();
        let mut library: BTreeSet<String> = BTreeSet::new();
        let mut axioms: BTreeSet<String> = BTreeSet::new();
        let mut sorries: Vec<LemmaSorry> = Vec::new();
        let mut seen_sorries: BTreeSet<String> = BTreeSet::new();

        let mut push_sorry = |entry: LemmaSorry, module_name: &str| {
            let at_str = entry
                .at
                .map(|p| format!("{}:{}", p.line, p.column))
                .unwrap_or_default();
            let key = format!(
                "{module_name}\0{}\0{}\0{at_str}",
                entry.owner, entry.synthetic
            );
            if seen_sorries.insert(key) {
                sorries.push(entry);
            }
        };

        for s in &decl.sorries {
            push_sorry(
                LemmaSorry {
                    owner: s.owner.clone().unwrap_or_else(|| decl.user_name.clone()),
                    synthetic: s.synthetic,
                    at: s.at,
                },
                &decl.module,
            );
        }

        if decl.kind == DeclKind::Axiom {
            axioms.insert(decl.name.clone());
        }

        let mut hidden_through: BTreeMap<String, Through> = BTreeMap::new();
        let mut hidden_sorries_seen: BTreeSet<String> = BTreeSet::new();
        let mut outside_sorries_seen: BTreeSet<String> = BTreeSet::new();
        let mut work: VecDeque<(String, Through)> = decl
            .uses
            .iter()
            .map(|r| (r.clone(), Through::Proof))
            .collect();

        while let Some((item_ref, item_through)) = work.pop_front() {
            if let Some(&sub) = decls.get(item_ref.as_str()) {
                if sub.visible {
                    if sub.name == decl.name {
                        continue;
                    }
                    let update = match to.get(&sub.name) {
                        None => true,
                        Some(_) => item_through == Through::Proof,
                    };
                    if update {
                        to.insert(sub.name.clone(), item_through);
                    }
                    if queued.insert(sub.name.clone()) {
                        queue.push_back(sub.name.clone());
                    }
                } else {
                    let next_through =
                        if item_through == Through::Definition || sub.is_user_def {
                            Through::Definition
                        } else {
                            Through::Proof
                        };
                    if hidden_sorries_seen.insert(sub.name.clone()) {
                        for s in &sub.sorries {
                            let fallback = if sub.is_user_def {
                                &sub.user_name
                            } else {
                                &decl.user_name
                            };
                            push_sorry(
                                LemmaSorry {
                                    owner: s.owner.clone().unwrap_or_else(|| fallback.clone()),
                                    synthetic: s.synthetic,
                                    at: s.at,
                                },
                                &sub.module,
                            );
                        }
                    }
                    let prev = hidden_through.get(&sub.name).copied();
                    if prev == Some(Through::Proof) || prev == Some(next_through) {
                        continue;
                    }
                    hidden_through.insert(sub.name.clone(), next_through);
                    for next_ref in &sub.uses {
                        work.push_back((next_ref.clone(), next_through));
                    }
                }
                continue;
            }
            if let Some(&ext) = outside.get(item_ref.as_str()) {
                if ext.kind == DeclKind::Theorem {
                    library.insert(ext.name.clone());
                }
                for ax in &ext.axioms {
                    axioms.insert(ax.clone());
                }
                if ext.name != "sorryAx"
                    && ext.axioms.iter().any(|a| a == "sorryAx")
                    && outside_sorries_seen.insert(ext.name.clone())
                {
                    push_sorry(
                        LemmaSorry {
                            owner: format!("{} ({})", ext.name, ext.home),
                            synthetic: false,
                            at: None,
                        },
                        &ext.home,
                    );
                }
            }
        }

        let edges: Vec<LemmaEdge> = to
            .into_iter()
            .map(|(edge_name, through)| LemmaEdge {
                name: edge_name,
                through,
            })
            .collect();

        lemmas.insert(
            name,
            Lemma {
                decl: decl.clone(),
                to: edges,
                library: sort_unique(library),
                axioms: sort_unique(axioms),
                sorries,
            },
        );
    }

    check_acyclic(&lemmas, &facts.target)?;
    Ok(LemmaGraph {
        target: facts.target.clone(),
        lemmas,
        reduced_edges: 0,
    })
}
