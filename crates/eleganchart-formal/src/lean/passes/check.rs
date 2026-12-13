use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{DeclKind, Facts, Goal, GoalClosedBy, GoalFinal, GoalId, LemmaGraph, ProofTree, Script};

pub fn check_axioms(facts: &Facts, graph: &LemmaGraph) -> Result<(), String> {
    let mut drawn: BTreeSet<String> = BTreeSet::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<String> = vec![graph.target.clone()];

    while let Some(name) = stack.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Some(lemma) = graph.lemmas.get(&name) else {
            continue;
        };
        if lemma.decl.kind == DeclKind::Axiom {
            drawn.insert(lemma.decl.name.clone());
        }
        for ax in &lemma.axioms {
            drawn.insert(ax.clone());
        }
        for edge in &lemma.to {
            stack.push(edge.name.clone());
        }
    }

    let expected: BTreeSet<String> = facts.axioms.iter().cloned().collect();
    let missing: Vec<String> = expected.difference(&drawn).cloned().collect();
    let extra: Vec<String> = drawn.difference(&expected).cloned().collect();
    if !missing.is_empty() || !extra.is_empty() {
        let mut parts: Vec<String> = Vec::new();
        if !missing.is_empty() {
            parts.push(format!("missing [{}]", missing.join(", ")));
        }
        if !extra.is_empty() {
            parts.push(format!("extra [{}]", extra.join(", ")));
        }
        return Err(format!(
            "Axiom check failed for {}: drawn lemma graph disagrees with Lean.collectAxioms ({}).",
            facts.target,
            parts.join("; ")
        ));
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum ParentRef {
    Root,
    Goal(GoalId),
}

impl std::fmt::Display for ParentRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParentRef::Root => write!(f, "root"),
            ParentRef::Goal(id) => write!(f, "{id}"),
        }
    }
}

pub fn check_tree(script: &Script, tree: &ProofTree) -> Result<(), String> {
    let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
    for g in &script.goals {
        goal_by_id.insert(g.id, g);
    }

    let mut parent_of: BTreeMap<GoalId, ParentRef> = BTreeMap::new();
    let mut visiting: BTreeSet<GoalId> = BTreeSet::new();

    fn walk(
        gid: GoalId,
        parent: ParentRef,
        goal_by_id: &BTreeMap<GoalId, &Goal>,
        tree: &ProofTree,
        parent_of: &mut BTreeMap<GoalId, ParentRef>,
        visiting: &mut BTreeSet<GoalId>,
    ) -> Result<(), String> {
        let goal = goal_by_id
            .get(&gid)
            .copied()
            .ok_or_else(|| format!("Proof tree check failed: unknown goal {gid}."))?;
        if goal.final_state == GoalFinal::Gone {
            return Err(format!(
                "Proof tree check failed: reachable goal {gid} is gone in the root MetavarContext."
            ));
        }
        if visiting.contains(&gid) {
            return Err(format!(
                "Proof tree check failed: cycle through goal {gid}."
            ));
        }
        if let Some(existing) = parent_of.get(&gid) {
            return Err(format!(
                "Proof tree check failed: goal {gid} has multiple parents ({existing} and {parent})."
            ));
        }
        parent_of.insert(gid, parent);

        if let Some(close) = tree.closes.get(&gid) {
            if goal.final_state == GoalFinal::Open {
                return Err(format!(
                    "Proof tree check failed: goal {gid} is closed by step {} but remains open in the root MetavarContext.",
                    close.step
                ));
            }
            visiting.insert(gid);
            for &child in &close.opens {
                walk(
                    child,
                    ParentRef::Goal(gid),
                    goal_by_id,
                    tree,
                    parent_of,
                    visiting,
                )?;
            }
            visiting.remove(&gid);
        } else if goal.final_state == GoalFinal::Assigned
            && goal.closed_by == Some(GoalClosedBy::Proof)
        {
            return Err(format!(
                "Proof tree check failed: leaf goal {gid} is proved in the root MetavarContext but has no closing step."
            ));
        }
        Ok(())
    }

    for root in &tree.roots {
        walk(
            root.goal,
            ParentRef::Root,
            &goal_by_id,
            tree,
            &mut parent_of,
            &mut visiting,
        )?;
    }

    Ok(())
}
