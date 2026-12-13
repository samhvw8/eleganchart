use std::collections::{BTreeMap, BTreeSet};

use super::super::ir::{Close, Event, Goal, GoalFinal, GoalId, ProofTree, Script};

struct WalkResult {
    closed: BTreeSet<GoalId>,
    opened: BTreeSet<GoalId>,
    entered: Vec<GoalId>,
}

fn dedupe(items: &[GoalId]) -> Vec<GoalId> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for &id in items {
        if seen.insert(id) {
            out.push(id);
        }
    }
    out
}

pub fn attribute(script: &Script) -> ProofTree {
    let mut goal_by_id: BTreeMap<GoalId, &Goal> = BTreeMap::new();
    for g in &script.goals {
        goal_by_id.insert(g.id, g);
    }

    let root_set: BTreeSet<GoalId> = script.roots.iter().map(|r| r.goal).collect();
    let mut closes: BTreeMap<GoalId, Close> = BTreeMap::new();
    let mut notes: Vec<String> = Vec::new();

    fn walk(
        ev: &Event,
        goal_by_id: &BTreeMap<GoalId, &Goal>,
        root_set: &BTreeSet<GoalId>,
        closes: &mut BTreeMap<GoalId, Close>,
        notes: &mut Vec<String>,
    ) -> WalkResult {
        let is_gone = |id: GoalId| -> bool {
            goal_by_id
                .get(&id)
                .map(|g| g.final_state == GoalFinal::Gone)
                .unwrap_or(false)
        };

        let mut below_closed: BTreeSet<GoalId> = BTreeSet::new();
        let mut below_opened: BTreeSet<GoalId> = BTreeSet::new();
        let mut child_entered_raw: Vec<GoalId> = Vec::new();

        for child in &ev.children {
            let sub = walk(child, goal_by_id, root_set, closes, notes);
            below_closed.extend(sub.closed);
            below_opened.extend(sub.opened);
            child_entered_raw.extend(sub.entered);
        }

        let after_set: BTreeSet<GoalId> = ev.after.iter().copied().collect();
        for &g in &ev.after {
            if below_closed.remove(&g) {
                closes.remove(&g);
            }
        }

        let child_roots: Vec<GoalId> = dedupe(&child_entered_raw)
            .into_iter()
            .filter(|&g| !below_opened.contains(&g) && !is_gone(g) && !after_set.contains(&g))
            .collect();

        let assigned_set: BTreeSet<GoalId> = ev.assigned.iter().copied().collect();
        let mut before_rank: BTreeMap<GoalId, usize> = BTreeMap::new();
        for (i, &g) in ev.before.iter().enumerate() {
            before_rank.entry(g).or_insert(i);
        }

        let declared_set: BTreeSet<GoalId> = ev.declared.iter().copied().collect();
        let mut reach_map: BTreeMap<GoalId, &[GoalId]> = BTreeMap::new();
        for (from, tos) in &ev.reach {
            reach_map.insert(*from, tos.as_slice());
        }

        let has_gone_reach = |g: GoalId| -> bool {
            reach_map
                .get(&g)
                .map(|rs| rs.iter().any(|&r| is_gone(r)))
                .unwrap_or(false)
        };

        let mut mine: Vec<GoalId> = dedupe(&ev.assigned)
            .into_iter()
            .filter(|&g| {
                !declared_set.contains(&g)
                    && !below_closed.contains(&g)
                    && !after_set.contains(&g)
                    && !is_gone(g)
                    && !has_gone_reach(g)
            })
            .collect();
        mine.sort_by_key(|g| before_rank.get(g).copied().unwrap_or(usize::MAX));

        let mine_set: BTreeSet<GoalId> = mine.iter().copied().collect();
        let mut opened_now: BTreeSet<GoalId> = BTreeSet::new();

        if !mine.is_empty() {
            let mut pool_raw: Vec<GoalId> = Vec::new();
            pool_raw.extend_from_slice(&child_roots);
            pool_raw.extend_from_slice(&ev.after);
            for &g in &mine {
                if let Some(&rs) = reach_map.get(&g) {
                    pool_raw.extend_from_slice(rs);
                }
            }
            let pool: Vec<GoalId> = dedupe(&pool_raw)
                .into_iter()
                .filter(|&c| {
                    declared_set.contains(&c)
                        && !mine_set.contains(&c)
                        && !root_set.contains(&c)
                        && !below_opened.contains(&c)
                        && !is_gone(c)
                })
                .collect();

            let mut claimed: BTreeSet<GoalId> = BTreeSet::new();
            let mut opens_by_goal: BTreeMap<GoalId, Vec<GoalId>> = BTreeMap::new();

            for &g in &mine {
                let mut opens: Vec<GoalId> = Vec::new();
                if let Some(&reach) = reach_map.get(&g) {
                    let reach_set: BTreeSet<GoalId> = reach.iter().copied().collect();
                    for &c in &pool {
                        if reach_set.contains(&c) && !claimed.contains(&c) && c != g {
                            claimed.insert(c);
                            opens.push(c);
                        }
                    }
                } else if mine.len() == 1 {
                    for &c in &pool {
                        if !claimed.contains(&c) && c != g {
                            claimed.insert(c);
                            opens.push(c);
                        }
                    }
                }
                opens_by_goal.insert(g, opens);
            }

            let unclaimed: Vec<GoalId> = pool
                .iter()
                .copied()
                .filter(|c| !claimed.contains(c))
                .collect();
            if !unclaimed.is_empty() {
                let owner = mine[0];
                let list = opens_by_goal.entry(owner).or_default();
                for &c in &unclaimed {
                    if c == owner {
                        continue;
                    }
                    claimed.insert(c);
                    list.push(c);
                }
                if !reach_map.is_empty() && mine.len() > 1 {
                    notes.push(format!(
                        "Step {} attached {} subgoal(s) via fallback to goal {owner}.",
                        ev.step,
                        unclaimed.len()
                    ));
                }
            }

            for &g in &mine {
                let opens = opens_by_goal.remove(&g).unwrap_or_default();
                for &c in &opens {
                    opened_now.insert(c);
                }
                closes.insert(
                    g,
                    Close {
                        step: ev.step,
                        opens,
                    },
                );
            }
        }

        let mut closed = below_closed;
        for &g in &mine {
            closed.insert(g);
        }

        let mut opened = below_opened;
        for &g in &opened_now {
            opened.insert(g);
        }

        let mut entered_raw = Vec::new();
        entered_raw.extend_from_slice(&mine);
        entered_raw.extend_from_slice(&child_roots);
        entered_raw.extend_from_slice(&ev.before);
        let entered: Vec<GoalId> = dedupe(&entered_raw)
            .into_iter()
            .filter(|g| {
                !opened.contains(g)
                    && (assigned_set.contains(g) || closed.contains(g) || ev.before.contains(g))
            })
            .collect();

        WalkResult {
            closed,
            opened,
            entered,
        }
    }

    for ev in &script.events {
        walk(ev, &goal_by_id, &root_set, &mut closes, &mut notes);
    }

    ProofTree {
        roots: script.roots.clone(),
        closes,
        notes,
    }
}
