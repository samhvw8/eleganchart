use std::collections::{BTreeMap, BTreeSet};

use crate::tla::ir::{
    has_rule, past_state, state_key, values_of, Graph, Lasso, Mark, Past, PathStep, Rule,
    Step, Trace, TraceState, Value,
};

pub struct Finder<'a> {
    names: &'a [String],
    ids: Option<BTreeMap<String, String>>,
}

impl<'a> Finder<'a> {
    pub fn new(names: &'a [String]) -> Self {
        Self { names, ids: None }
    }

    pub fn find(&mut self, graph: &Graph, values: &[Value]) -> Result<Option<String>, String> {
        if self.ids.is_none() {
            let mut map = BTreeMap::new();
            for (id, s) in &graph.states {
                if !s.excluded {
                    let vals = values_of(&s.vars, self.names)?;
                    map.insert(state_key(&vals), id.clone());
                }
            }
            self.ids = Some(map);
        }
        Ok(self.ids.as_ref().unwrap().get(&state_key(values)).cloned())
    }

    pub fn add(&mut self, id: String, values: &[Value]) {
        if let Some(ref mut map) = self.ids {
            map.insert(state_key(values), id);
        }
    }
}

pub fn mark(
    graph: &mut Graph,
    marks: &[Mark],
    _names: &[String],
    rules: &[Rule],
    finder: &mut Finder<'_>,
) -> Result<Past, String> {
    let mut by_name: BTreeMap<String, Rule> = BTreeMap::new();
    for r in rules {
        by_name.insert(r.name.clone(), r.clone());
    }
    let mut past: Past = BTreeMap::new();
    for m in marks {
        let id = finder.find(graph, &m.values)?;
        let sk = state_key(&m.values);
        for name in &m.broken {
            let rule = by_name
                .get(name)
                .cloned()
                .ok_or_else(|| format!("The chart lost track of {name}."))?;
            if let Some(ref state_id) = id {
                if let Some(st) = graph.get_state_mut(state_id) {
                    st.breaks.push(rule);
                    continue;
                }
            }
            let entry = past.entry(sk.clone()).or_default();
            if !has_rule(entry, &rule) {
                entry.push(rule);
            }
        }
    }
    Ok(past)
}

pub fn dead_ends(graph: &mut Graph, rule: &Rule) {
    let mut from_ids: BTreeSet<String> = BTreeSet::new();
    for t in &graph.steps {
        from_ids.insert(t.from.clone());
    }
    for (id, s) in &mut graph.states {
        if !s.past && !from_ids.contains(id) {
            s.breaks.push(rule.clone());
        }
    }
}

pub fn add_past(
    graph: &mut Graph,
    counterexample: &[TraceState],
    names: &[String],
    rule: &Rule,
    past: &Past,
    excludes: bool,
    finder: &mut Finder<'_>,
) -> Result<(), String> {
    if counterexample.is_empty() {
        return Err(format!("TLC's trace for {} has no states.", rule.name));
    }
    let mut trace_ids = Vec::with_capacity(counterexample.len());
    let mut trace_vals = Vec::with_capacity(counterexample.len());
    for (i, ts) in counterexample.iter().enumerate() {
        let vals = values_of(&ts.vars, names)?;
        let id = finder.find(graph, &vals)?;
        if i + 1 < counterexample.len() && id.is_none() {
            return Err(format!(
                "TLC's trace for {} has a state before its last that the dump does not list.",
                rule.name
            ));
        }
        trace_ids.push(id);
        trace_vals.push(vals);
    }

    let end = counterexample.len() - 1;
    let from = if end > 0 {
        trace_ids[end - 1].clone()
    } else {
        None
    };
    let action = counterexample[end].action.clone();
    let taken = |graph: &Graph, to_opt: Option<&str>| -> bool {
        let (Some(f), Some(t)) = (from.as_deref(), to_opt) else {
            return false;
        };
        graph
            .steps
            .iter()
            .any(|s| s.from == f && s.to == t && s.action == action)
    };

    let mut to = trace_ids[end].clone();
    let reached_info = to.as_deref().and_then(|id| {
        graph
            .get_state(id)
            .map(|s| (s.past, s.breaks.clone()))
    });
    let excluded = excludes
        && reached_info.as_ref().is_some_and(|(p, _)| !*p)
        && end > 0
        && !taken(graph, to.as_deref());
    if excluded {
        let to_s = to.unwrap_or_default();
        let from_s = from.as_deref().unwrap_or("");
        to = Some(format!("past {to_s} {action} {from_s}"));
    }
    let to_id = to.unwrap_or_else(|| format!("past {}", graph.states.len()));
    if !graph.contains_state(&to_id) {
        let marked: Vec<Rule> = if excluded {
            reached_info.map(|(_, b)| b).unwrap_or_default()
        } else {
            past.get(&state_key(&trace_vals[end]))
                .cloned()
                .unwrap_or_default()
        };
        let state = past_state(
            counterexample[end].vars.clone(),
            end == 0,
            &marked,
            excluded,
        );
        graph.insert_state(to_id.clone(), state);
        if !excluded {
            finder.add(to_id.clone(), &trace_vals[end]);
        }
    }
    let last_is_past = {
        let last = graph
            .get_state_mut(&to_id)
            .ok_or_else(|| format!("The chart lost track of {to_id}."))?;
        if !has_rule(&last.breaks, rule) {
            last.breaks.push(rule.clone());
        }
        last.ends.push(rule.clone());
        last.past
    };
    if let Some(ref from_id) = from {
        if last_is_past && !taken(graph, Some(&to_id)) {
            graph.steps.push(Step {
                from: from_id.clone(),
                to: to_id,
                action,
            });
        }
    }
    Ok(())
}

pub fn lasso(
    graph: &Graph,
    trace: &Trace,
    names: &[String],
    finder: &mut Finder<'_>,
) -> Result<Option<Lasso>, String> {
    let mut seq_ids: Vec<Option<String>> = Vec::with_capacity(trace.seq.len());
    for entry in &trace.seq {
        let id = match &entry.vars {
            Some(vars) => {
                let vals = values_of(vars, names)?;
                finder.find(graph, &vals)?
            }
            None => None,
        };
        seq_ids.push(id);
    }
    let Some(start) = seq_ids.first().and_then(|s| s.clone()) else {
        return Ok(None);
    };
    let mut out: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for id in seq_ids.iter().flatten() {
        out.entry(id.clone()).or_default();
    }
    for (idx, step) in graph.steps.iter().enumerate() {
        if let Some(list) = out.get_mut(&step.from) {
            list.push(idx);
        }
    }
    let mut route = Vec::new();
    for i in 1..trace.seq.len() {
        let Some(prev_id) = seq_ids[i - 1].as_deref() else {
            return Ok(None);
        };
        let Some(next_id) = seq_ids[i].as_deref() else {
            return Ok(None);
        };
        let action = &trace.seq[i].action;
        let step_idx = out
            .get(prev_id)
            .and_then(|indices| {
                indices
                    .iter()
                    .copied()
                    .find(|&idx| graph.steps[idx].to == next_id && &graph.steps[idx].action == action)
            });
        let Some(idx) = step_idx else {
            return Ok(None);
        };
        let step = &graph.steps[idx];
        route.push(PathStep {
            action: step.action.clone(),
            state: step.to.clone(),
            step_idx: idx,
        });
    }
    let stutters = trace.loop_idx == Some(trace.seq.len().saturating_sub(1));
    Ok(Some(Lasso {
        start,
        path: route,
        loop_idx: trace.loop_idx,
        stutters,
    }))
}
