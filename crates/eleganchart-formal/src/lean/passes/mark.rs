use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::super::ir::{
    doubt_key, has_subtree_mark, is_native_axiom, is_standard_axiom, span_contains_place,
    span_size, Block, Decl, DeclKind, Doubt, DoubtKind, Event, Facts, Goal, GoalClosedBy,
    GoalFinal, GoalId, Mark, MessageSeverity, Outside, Place, ProofTree, RootBlock, Script, Step,
    StepId, Trust,
};

fn innermost_step_at(steps: &[Step], at: Place) -> Option<StepId> {
    let mut best: Option<&Step> = None;
    let mut best_size = i64::MAX;
    for s in steps {
        if !span_contains_place(s.span, at) {
            continue;
        }
        let sz = span_size(s.span);
        if sz < best_size {
            best = Some(s);
            best_size = sz;
        }
    }
    best.map(|s| s.id)
}

fn collect_events<'a>(events: &'a [Event], out: &mut Vec<&'a Event>) {
    for ev in events {
        out.push(ev);
        collect_events(&ev.children, out);
    }
}

#[derive(Default)]
struct TaintEntry {
    kinds: BTreeSet<DoubtKind>,
    keys: BTreeSet<String>,
}

fn add_taint_entry<K, S>(
    map: &mut BTreeMap<String, TaintEntry>,
    name: &str,
    kinds: K,
    keys: S,
) where
    K: IntoIterator<Item = DoubtKind>,
    S: IntoIterator<Item = String>,
{
    let entry = map.entry(name.to_string()).or_default();
    entry.kinds.extend(kinds);
    entry.keys.extend(keys);
}

fn build_all_taint(
    facts: &Facts,
    trust: &Trust,
    target_doubt_kinds: &BTreeSet<DoubtKind>,
    target_doubt_keys: &BTreeSet<String>,
) -> BTreeMap<String, TaintEntry> {
    let mut decl_by_name: BTreeMap<&str, &Decl> = BTreeMap::new();
    for d in &facts.decls {
        decl_by_name.insert(d.name.as_str(), d);
    }
    let mut outside_by_name: BTreeMap<&str, &Outside> = BTreeMap::new();
    for o in &facts.outside {
        outside_by_name.insert(o.name.as_str(), o);
    }
    let target_user_name = decl_by_name
        .get(facts.target.as_str())
        .map(|d| d.user_name.as_str())
        .unwrap_or(facts.target.as_str());

    let mut taint: BTreeMap<String, TaintEntry> = BTreeMap::new();

    for (name, doubts) in &trust.below {
        if doubts.is_empty() {
            continue;
        }
        add_taint_entry(
            &mut taint,
            name,
            doubts.iter().map(Doubt::kind),
            doubts.iter().map(doubt_key),
        );
    }

    for o in &facts.outside {
        let mut kinds = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for ax in &o.axioms {
            if ax == "sorryAx" {
                kinds.insert(DoubtKind::Sorry);
                if o.name != "sorryAx" {
                    keys.insert(doubt_key(&Doubt::Sorry {
                        owner: format!("{} ({})", o.name, o.home),
                        at: None,
                    }));
                }
            } else if is_standard_axiom(ax) {
                continue;
            } else if is_native_axiom(ax) {
                kinds.insert(DoubtKind::Native);
                keys.insert(doubt_key(&Doubt::Native { name: ax.clone() }));
            } else {
                kinds.insert(DoubtKind::Axiom);
                keys.insert(doubt_key(&Doubt::Axiom { name: ax.clone() }));
            }
        }
        if !kinds.is_empty() {
            add_taint_entry(&mut taint, &o.name, kinds, keys);
        }
    }

    let direct_decl_taint = |d: &Decl| -> (BTreeSet<DoubtKind>, BTreeSet<String>) {
        let mut kinds = BTreeSet::new();
        let mut keys = BTreeSet::new();
        let owner_fallback = if d.visible || d.is_user_def {
            d.user_name.as_str()
        } else {
            target_user_name
        };
        for s in &d.sorries {
            let owner = s.owner.as_deref().unwrap_or(owner_fallback).to_string();
            let doubt = if s.synthetic {
                kinds.insert(DoubtKind::Error);
                Doubt::Error { owner, at: s.at }
            } else {
                kinds.insert(DoubtKind::Sorry);
                Doubt::Sorry { owner, at: s.at }
            };
            keys.insert(doubt_key(&doubt));
        }
        if d.kind == DeclKind::Axiom {
            if d.name == "sorryAx" {
                kinds.insert(DoubtKind::Sorry);
            } else if !is_standard_axiom(&d.name) {
                let doubt = if is_native_axiom(&d.name) {
                    kinds.insert(DoubtKind::Native);
                    Doubt::Native {
                        name: d.name.clone(),
                    }
                } else {
                    kinds.insert(DoubtKind::Axiom);
                    Doubt::Axiom {
                        name: d.name.clone(),
                    }
                };
                keys.insert(doubt_key(&doubt));
            }
        }
        (kinds, keys)
    };

    for d in &facts.decls {
        if d.name == facts.target {
            continue;
        }
        let (mut kinds, mut keys) = direct_decl_taint(d);
        let mut seen: BTreeSet<String> = BTreeSet::from([d.name.clone()]);
        let mut queue: VecDeque<(String, bool)> = d
            .uses
            .iter()
            .map(|r| (r.clone(), !d.sorries.is_empty()))
            .collect();

        while let Some((r, from_has_sorries)) = queue.pop_front() {
            if r == "sorryAx" && from_has_sorries {
                continue;
            }
            if seen.contains(&r) || r == facts.target {
                continue;
            }
            seen.insert(r.clone());
            if let Some(ext) = outside_by_name.get(r.as_str()) {
                if let Some(ext_taint) = taint.get(&ext.name) {
                    kinds.extend(ext_taint.kinds.iter().copied());
                    keys.extend(ext_taint.keys.iter().cloned());
                }
                continue;
            }
            if let Some(sub) = decl_by_name.get(r.as_str()) {
                let (sub_kinds, sub_keys) = direct_decl_taint(sub);
                kinds.extend(sub_kinds);
                keys.extend(sub_keys);
                let sub_has_sorries = !sub.sorries.is_empty();
                for next in &sub.uses {
                    if !seen.contains(next) {
                        queue.push_back((next.clone(), sub_has_sorries));
                    }
                }
            }
        }
        if !kinds.is_empty() {
            add_taint_entry(&mut taint, &d.name, kinds, keys);
        }
    }

    if !target_doubt_kinds.is_empty() {
        if let Some(target_decl) = decl_by_name.get(facts.target.as_str()) {
            for member in &target_decl.group {
                if member != &facts.target && decl_by_name.contains_key(member.as_str()) {
                    continue;
                }
                add_taint_entry(
                    &mut taint,
                    member,
                    target_doubt_kinds.iter().copied(),
                    target_doubt_keys.iter().cloned(),
                );
            }
        }
    }

    taint
}

fn find_matching_error_step(
    goal_id: GoalId,
    all_events: &[&Event],
    step_by_id: &BTreeMap<StepId, &Step>,
    facts: &Facts,
) -> Option<String> {
    let error_msgs: Vec<_> = facts
        .messages
        .iter()
        .filter(|m| {
            m.severity == MessageSeverity::Error && span_contains_place(facts.target_span, m.at)
        })
        .collect();
    let mut best: Option<(&str, i64)> = None;

    for ev in all_events {
        if !ev.assigned.is_empty() || !ev.before.contains(&goal_id) {
            continue;
        }
        let Some(&step) = step_by_id.get(&ev.step) else {
            continue;
        };
        let matches_error = error_msgs
            .iter()
            .any(|msg| span_contains_place(step.span, msg.at));
        if !matches_error {
            continue;
        }
        let sz = span_size(step.span);
        if best.map(|(_, bsz)| sz <= bsz).unwrap_or(true) {
            best = Some((step.text.as_str(), sz));
        }
    }
    best.map(|(t, _)| t.to_string())
}

fn find_failing_step(
    goal_id: GoalId,
    all_events: &[&Event],
    step_by_id: &BTreeMap<StepId, &Step>,
    facts: &Facts,
) -> Option<String> {
    if let Some(matched) = find_matching_error_step(goal_id, all_events, step_by_id, facts) {
        return Some(matched);
    }

    let mut best: Option<(&str, i64)> = None;
    for ev in all_events {
        if !ev.assigned.is_empty() || ev.before.first().copied() != Some(goal_id) {
            continue;
        }
        let Some(&step) = step_by_id.get(&ev.step) else {
            continue;
        };
        let sz = span_size(step.span);
        if best.map(|(_, bsz)| sz <= bsz).unwrap_or(true) {
            best = Some((step.text.as_str(), sz));
        }
    }
    if let Some((text, _)) = best {
        return Some(text.to_string());
    }

    let first_error = facts
        .messages
        .iter()
        .filter(|m| {
            m.severity == MessageSeverity::Error && span_contains_place(facts.target_span, m.at)
        })
        .next();
    if let Some(msg) = first_error {
        if let Some(line) = msg.text.lines().next() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn analyze_proof_marks(
    roots: &[RootBlock],
    script: &Script,
    tree: &ProofTree,
    facts: &Facts,
    trust: &Trust,
) -> (Vec<RootBlock>, bool) {
    let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
    for g in &script.goals {
        goal_by_id.insert(g.id, g);
    }
    let mut step_by_id: BTreeMap<StepId, &Step> = BTreeMap::new();
    for s in &script.steps {
        step_by_id.insert(s.id, s);
    }

    let target_error_msgs: Vec<_> = facts
        .messages
        .iter()
        .filter(|m| {
            m.severity == MessageSeverity::Error && span_contains_place(facts.target_span, m.at)
        })
        .collect();
    let target_doubts = trust
        .below
        .get(&facts.target)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let target_own = trust
        .own
        .get(&facts.target)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let mut target_doubt_kinds: BTreeSet<DoubtKind> = BTreeSet::new();
    let mut target_doubt_keys: BTreeSet<String> = BTreeSet::new();
    let mut required_doubts: Vec<Doubt> = Vec::new();
    for d in target_doubts {
        target_doubt_kinds.insert(d.kind());
        target_doubt_keys.insert(doubt_key(d));
        required_doubts.push(d.clone());
    }
    for p in &trust.paths {
        target_doubt_kinds.insert(p.doubt.kind());
        target_doubt_keys.insert(doubt_key(&p.doubt));
        required_doubts.push(p.doubt.clone());
    }
    if !target_error_msgs.is_empty() {
        target_doubt_kinds.insert(DoubtKind::Error);
    }

    let all_taint = build_all_taint(facts, trust, &target_doubt_kinds, &target_doubt_keys);
    let mut all_events: Vec<&Event> = Vec::new();
    collect_events(&script.events, &mut all_events);

    let mut sorry_steps: BTreeSet<StepId> = BTreeSet::new();
    let mut error_steps: BTreeSet<StepId> = BTreeSet::new();
    let mut step_own_doubt_keys: BTreeMap<StepId, BTreeSet<String>> = BTreeMap::new();

    if let Some(target_decl) = facts.decls.iter().find(|d| d.name == facts.target) {
        for s in &target_decl.sorries {
            let Some(at) = s.at else { continue };
            let Some(sid) = innermost_step_at(&script.steps, at) else {
                continue;
            };
            if s.synthetic {
                error_steps.insert(sid);
            } else {
                sorry_steps.insert(sid);
            }
            let owner = s
                .owner
                .clone()
                .unwrap_or_else(|| target_decl.user_name.clone());
            let key = if s.synthetic {
                doubt_key(&Doubt::Error {
                    owner,
                    at: Some(at),
                })
            } else {
                doubt_key(&Doubt::Sorry {
                    owner,
                    at: Some(at),
                })
            };
            step_own_doubt_keys.entry(sid).or_default().insert(key);
        }
    }
    for d in target_own {
        match d {
            Doubt::Sorry { at: Some(at), .. } | Doubt::Error { at: Some(at), .. } => {
                if let Some(sid) = innermost_step_at(&script.steps, *at) {
                    step_own_doubt_keys
                        .entry(sid)
                        .or_default()
                        .insert(doubt_key(d));
                }
            }
            _ => {}
        }
    }
    for msg in &target_error_msgs {
        if let Some(sid) = innermost_step_at(&script.steps, msg.at) {
            error_steps.insert(sid);
        }
    }

    let mut direct_covered_keys: BTreeSet<String> = BTreeSet::new();

    struct MarkCtx<'a> {
        goal_by_id: &'a BTreeMap<GoalId, &'a Goal>,
        step_by_id: &'a BTreeMap<StepId, &'a Step>,
        tree: &'a ProofTree,
        facts: &'a Facts,
        all_events: &'a [&'a Event],
        all_taint: &'a BTreeMap<String, TaintEntry>,
        sorry_steps: &'a BTreeSet<StepId>,
        error_steps: &'a BTreeSet<StepId>,
        step_own_doubt_keys: &'a BTreeMap<StepId, BTreeSet<String>>,
        direct_covered_keys: &'a mut BTreeSet<String>,
    }

    fn visit(block: &Block, ctx: &mut MarkCtx<'_>) -> Block {
        let mut marks = block.marks.clone();
        let mut rests_on_kinds = block.rests_on_kinds.clone();
        let mut error_label = block.error_label.clone();
        let visited_into: Vec<Block> = block.into.iter().map(|c| visit(c, ctx)).collect();
        let child_has_error = visited_into.iter().any(|c| c.marks.contains(&Mark::Error));

        for &sid in &block.steps {
            if ctx.sorry_steps.contains(&sid) {
                marks.insert(Mark::Sorry);
            }
            if ctx.error_steps.contains(&sid) && !child_has_error {
                marks.insert(Mark::Error);
                if error_label.is_none() {
                    if let Some(&step) = ctx.step_by_id.get(&sid) {
                        error_label = Some(step.text.clone());
                    }
                }
            }
            if let Some(own_keys) = ctx.step_own_doubt_keys.get(&sid) {
                ctx.direct_covered_keys.extend(own_keys.iter().cloned());
            }
        }

        if block.into.is_empty() {
            if let Some(&last_goal) = ctx.goal_by_id.get(&block.last) {
                let closed_by_step = ctx.tree.closes.contains_key(&block.last);
                if !closed_by_step {
                    if let Some(matched_error) = find_matching_error_step(
                        last_goal.id,
                        ctx.all_events,
                        ctx.step_by_id,
                        ctx.facts,
                    ) {
                        marks.insert(Mark::Error);
                        if error_label.is_none() {
                            error_label = Some(matched_error);
                        }
                    } else if last_goal.closed_by == Some(GoalClosedBy::Error) {
                        marks.insert(Mark::Error);
                        if error_label.is_none() {
                            error_label = find_failing_step(
                                last_goal.id,
                                ctx.all_events,
                                ctx.step_by_id,
                                ctx.facts,
                            );
                        }
                    } else if last_goal.final_state == GoalFinal::Open {
                        marks.insert(Mark::Open);
                    } else if last_goal.closed_by == Some(GoalClosedBy::Sorry) {
                        marks.insert(Mark::Sorry);
                    }
                } else if last_goal.closed_by == Some(GoalClosedBy::Sorry) {
                    marks.insert(Mark::Sorry);
                } else if last_goal.closed_by == Some(GoalClosedBy::Error) {
                    marks.insert(Mark::Error);
                }
            }
        }

        let has_own_sorry_or_error = marks.contains(&Mark::Sorry) || marks.contains(&Mark::Error);
        for &sid in &block.steps {
            let Some(&step) = ctx.step_by_id.get(&sid) else {
                continue;
            };
            for name in &step.names {
                if name == "sorryAx" && has_own_sorry_or_error {
                    continue;
                }
                if let Some(entry) = ctx.all_taint.get(name) {
                    if !entry.kinds.is_empty() {
                        marks.insert(Mark::RestsOn);
                        rests_on_kinds.extend(entry.kinds.iter().copied());
                        ctx.direct_covered_keys.extend(entry.keys.iter().cloned());
                    }
                }
            }
        }

        Block {
            entry: block.entry,
            steps: block.steps.clone(),
            inlined: block.inlined.clone(),
            error_label,
            last: block.last,
            into: visited_into,
            marks,
            rests_on_kinds,
        }
    }

    let mut ctx = MarkCtx {
        goal_by_id: &goal_by_id,
        step_by_id: &step_by_id,
        tree,
        facts,
        all_events: &all_events,
        all_taint: &all_taint,
        sorry_steps: &sorry_steps,
        error_steps: &error_steps,
        step_own_doubt_keys: &step_own_doubt_keys,
        direct_covered_keys: &mut direct_covered_keys,
    };

    let direct_marked: Vec<RootBlock> = roots
        .iter()
        .map(|rb| RootBlock {
            root: rb.root,
            block: visit(&rb.block, &mut ctx),
        })
        .collect();

    let target_has_doubt = !trust.paths.is_empty() || !target_doubts.is_empty();
    let target_has_error = !target_error_msgs.is_empty();
    let unattributed_errors: Vec<_> = target_error_msgs
        .iter()
        .copied()
        .filter(|m| innermost_step_at(&script.steps, m.at).is_none())
        .collect();
    let any_direct_mark = direct_marked.iter().any(|r| has_subtree_mark(&r.block));

    let missing_doubt = required_doubts
        .iter()
        .any(|d| !direct_covered_keys.contains(&doubt_key(d)));
    let unattributed_doubt = !unattributed_errors.is_empty()
        || ((target_has_doubt || target_has_error) && !any_direct_mark)
        || ((target_has_doubt || target_has_error) && script.partial)
        || missing_doubt;

    if (target_has_doubt || target_has_error) && !any_direct_mark {
        let first_error = unattributed_errors
            .first()
            .or_else(|| target_error_msgs.first())
            .and_then(|m| m.text.lines().next())
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty());

        let out_roots = direct_marked
            .into_iter()
            .map(|rb| {
                let mut block = rb.block;
                if target_has_error
                    || target_own.iter().any(|d| d.kind() == DoubtKind::Error)
                {
                    block.marks.insert(Mark::Error);
                    if block.error_label.is_none() {
                        block.error_label = first_error.clone();
                    }
                } else if target_own.iter().any(|d| d.kind() == DoubtKind::Sorry) {
                    block.marks.insert(Mark::Sorry);
                } else {
                    block.marks.insert(Mark::RestsOn);
                    for d in target_doubts {
                        block.rests_on_kinds.insert(d.kind());
                    }
                    if block.rests_on_kinds.is_empty() {
                        for p in &trust.paths {
                            block.rests_on_kinds.insert(p.doubt.kind());
                        }
                    }
                }
                RootBlock {
                    root: rb.root,
                    block,
                }
            })
            .collect();
        return (out_roots, unattributed_doubt);
    }

    (direct_marked, unattributed_doubt)
}
