use std::collections::BTreeMap;

use crate::tla::ir::{
    has_rule, state_key, values_of, Bug, Graph, Lasso, PathStep, Rule, State, Step, Trace,
    TraceEntry, TraceState, Vars,
};

pub struct PathGraph {
    names: Vec<String>,
    pub graph: Graph,
    ids: BTreeMap<String, String>,
    taken: BTreeMap<(String, String, String), usize>,
}

impl PathGraph {
    pub fn new(names: Vec<String>) -> Self {
        Self {
            names,
            graph: Graph::new(),
            ids: BTreeMap::new(),
            taken: BTreeMap::new(),
        }
    }

    fn id_of(&mut self, vars: Option<&Vars>, start: bool) -> Result<String, String> {
        let vars = vars.ok_or_else(|| "TLC's trace has a state with no values.".to_string())?;
        let vals = values_of(vars, &self.names)?;
        let k = state_key(&vals);
        if let Some(existing) = self.ids.get(&k).cloned() {
            if start {
                if let Some(st) = self.graph.get_state_mut(&existing) {
                    st.start = true;
                }
            }
            return Ok(existing);
        }
        let id = self.ids.len().to_string();
        self.ids.insert(k, id.clone());
        self.graph.insert_state(
            id.clone(),
            State {
                vars: vars.clone(),
                start,
                breaks: Vec::new(),
                ends: Vec::new(),
                past: false,
                excluded: false,
            },
        );
        Ok(id)
    }

    fn route(&mut self, seq: &[TraceEntry]) -> Result<(String, Vec<PathStep>), String> {
        let start = self.id_of(seq[0].vars.as_ref(), true)?;
        let mut path = Vec::new();
        let mut from = start.clone();
        for entry in seq.iter().skip(1) {
            let to = self.id_of(entry.vars.as_ref(), false)?;
            let key = (from.clone(), to.clone(), entry.action.clone());
            let step_idx = if let Some(&idx) = self.taken.get(&key) {
                idx
            } else {
                let idx = self.graph.steps.len();
                self.graph.steps.push(Step {
                    from: from.clone(),
                    to: to.clone(),
                    action: entry.action.clone(),
                });
                self.taken.insert(key, idx);
                idx
            };
            path.push(PathStep {
                action: entry.action.clone(),
                state: to.clone(),
                step_idx,
            });
            from = to;
        }
        Ok((start, path))
    }

    pub fn bug(&mut self, rule: Rule, trace: &[TraceState]) -> Result<Bug, String> {
        if trace.is_empty() {
            return Err(format!("TLC's trace for {} has no states.", rule.name));
        }
        let entries: Vec<TraceEntry> = trace
            .iter()
            .map(|t| TraceEntry {
                action: t.action.clone(),
                vars: Some(t.vars.clone()),
            })
            .collect();
        let (start, path) = self.route(&entries)?;
        let end_id = path.last().map_or(&start, |p| &p.state).clone();
        let end = self
            .graph
            .get_state_mut(&end_id)
            .ok_or_else(|| format!("The chart lost track of {end_id}."))?;
        if !has_rule(&end.breaks, &rule) {
            end.breaks.push(rule.clone());
        }
        Ok(Bug {
            rule,
            start,
            path,
            loop_idx: None,
            stutters: None,
        })
    }

    pub fn lasso(&mut self, trace: &Trace) -> Result<Option<Lasso>, String> {
        if trace.seq.is_empty() {
            return Ok(None);
        }
        let (start, path) = self.route(&trace.seq)?;
        let stutters = trace.loop_idx == Some(trace.seq.len() - 1);
        Ok(Some(Lasso {
            start,
            path,
            loop_idx: trace.loop_idx,
            stutters,
        }))
    }
}
