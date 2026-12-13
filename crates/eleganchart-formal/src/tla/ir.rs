use std::collections::{BTreeMap, BTreeSet};

pub const RERUN_STATES: usize = 100_000;
pub const CHART_STATES: usize = 500;
pub const CHECK_DEADLOCK: &str = "CHECK_DEADLOCK";

pub mod ec {
    pub const TLC_INVARIANT_VIOLATED_INITIAL: u32 = 2107;
    pub const TLC_PROPERTY_VIOLATED_INITIAL: u32 = 2108;
    pub const TLC_INVARIANT_VIOLATED_BEHAVIOR: u32 = 2110;
    pub const TLC_ACTION_PROPERTY_VIOLATED_BEHAVIOR: u32 = 2112;
    pub const TLC_DEADLOCK_REACHED: u32 = 2114;
    pub const TLC_TEMPORAL_PROPERTY_VIOLATED: u32 = 2116;
    pub const TLC_BACK_TO_STATE: u32 = 2122;
    pub const TLC_FINISHED: u32 = 2186;
    pub const TLC_INIT_GENERATED1: u32 = 2190;
    pub const TLC_INIT_GENERATED2: u32 = 2191;
    pub const TLC_STATS: u32 = 2199;
    pub const TLC_PROGRESS_STATS: u32 = 2200;
    pub const TLC_STATE_PRINT2: u32 = 2217;
    pub const TLC_STATE_PRINT3: u32 = 2218;
    pub const TLC_SANY_END: u32 = 2219;
    pub const TLC_SANY_START: u32 = 2220;
}

pub mod level {
    pub const ERROR: u32 = 1;
    pub const TLCBUG: u32 = 2;
    pub const WARNING: u32 = 3;
    pub const STATE: u32 = 4;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrintedAs {
    Tuple,
    Record,
    Pairs,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Value {
    Bool(bool),
    Int(i64),
    String(String),
    Model(String),
    Set(Vec<Value>),
    Interval { lo: i64, hi: i64 },
    Function {
        printed_as: PrintedAs,
        keys: Vec<Value>,
        values: Vec<Value>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vars(pub Vec<(String, Value)>);

impl Vars {
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(k, v)| (k.as_str(), v))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleKind {
    Invariant,
    Deadlock,
    Property,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rule {
    pub kind: RuleKind,
    pub name: String,
}

impl Rule {
    pub fn key(&self) -> String {
        let kind_str = match self.kind {
            RuleKind::Invariant => "invariant",
            RuleKind::Deadlock => "deadlock",
            RuleKind::Property => "property",
        };
        format!("{kind_str}\0{}", self.name)
    }
}

#[derive(Debug, Clone)]
pub struct State {
    pub vars: Vars,
    pub start: bool,
    pub breaks: Vec<Rule>,
    pub ends: Vec<Rule>,
    pub past: bool,
    pub excluded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub from: String,
    pub to: String,
    pub action: String,
}

#[derive(Debug, Clone, Default)]
pub struct Graph {
    /// States in insertion order: `(id, State)`.
    pub states: Vec<(String, State)>,
    pub state_index: BTreeMap<String, usize>,
    pub steps: Vec<Step>,
}

impl Graph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_state(&self, id: &str) -> Option<&State> {
        self.state_index.get(id).map(|&idx| &self.states[idx].1)
    }

    pub fn get_state_mut(&mut self, id: &str) -> Option<&mut State> {
        self.state_index
            .get(id)
            .copied()
            .map(|idx| &mut self.states[idx].1)
    }

    pub fn contains_state(&self, id: &str) -> bool {
        self.state_index.contains_key(id)
    }

    pub fn insert_state(&mut self, id: String, state: State) -> usize {
        if let Some(&idx) = self.state_index.get(&id) {
            self.states[idx].1 = state;
            idx
        } else {
            let idx = self.states.len();
            self.state_index.insert(id.clone(), idx);
            self.states.push((id, state));
            idx
        }
    }
}

#[derive(Debug, Clone)]
pub struct PathStep {
    pub action: String,
    pub state: String,
    pub step_idx: usize,
}

#[derive(Debug, Clone)]
pub struct Lasso {
    pub start: String,
    pub path: Vec<PathStep>,
    pub loop_idx: Option<usize>,
    pub stutters: bool,
}

#[derive(Debug, Clone)]
pub struct Mark {
    pub values: Vec<Value>,
    pub broken: Vec<String>,
}

pub type Past = BTreeMap<String, Vec<Rule>>;

#[derive(Debug, Clone)]
pub struct TraceState {
    pub action: String,
    pub vars: Vars,
}

#[derive(Debug, Clone)]
pub struct TraceEntry {
    pub action: String,
    pub vars: Option<Vars>,
}

#[derive(Debug, Clone)]
pub struct Trace {
    pub seq: Vec<TraceEntry>,
    pub loop_idx: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Bug {
    pub rule: Rule,
    pub start: String,
    pub path: Vec<PathStep>,
    pub loop_idx: Option<usize>,
    pub stutters: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ConfigSection {
    pub key: String,
    pub tokens: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub sections: Vec<ConfigSection>,
    pub invariants: Vec<String>,
    pub properties: Vec<String>,
    pub constraints: Vec<String>,
    pub action_constraints: Vec<String>,
    pub check_deadlock: Option<bool>,
    pub init: Option<String>,
    pub next: Option<String>,
    pub spec: Option<String>,
    pub view: Option<String>,
    pub symmetry: Option<String>,
    pub type_field: Option<String>,
    pub type_constraint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Spec {
    pub module: String,
    pub variables: Vec<String>,
    pub invariants: Vec<String>,
    pub properties: Vec<String>,
    pub deadlock: bool,
    pub written: Vec<ConfigSection>,
    pub folder: String,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub code: u32,
    pub level: u32,
    pub body: Vec<Part>,
    pub before_marker: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Part {
    Line(String),
    Message(Message),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Broken,
    Holds,
    NotChecked,
}

#[derive(Debug, Clone)]
pub struct Verdict {
    pub rule: Rule,
    pub outcome: Outcome,
    pub messages: Option<Vec<Part>>,
}

#[derive(Debug, Clone)]
pub struct Property {
    pub rule: Rule,
    pub outcome: Outcome,
    pub messages: Option<Vec<Part>>,
    pub bug: Option<Lasso>,
    pub initial_only: bool,
}

#[derive(Debug, Clone)]
pub struct Stop {
    pub status: Option<i32>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct CheckStatesSummary {
    pub distinct: usize,
    pub initial: usize,
    pub complete: bool,
    pub cut: bool,
}

#[derive(Debug, Clone)]
pub struct CheckResult {
    pub spec: Spec,
    pub graph: Graph,
    pub paths: Option<Vec<Bug>>,
    pub rules: Vec<Verdict>,
    pub properties: Vec<Property>,
    pub exit: i32,
    pub stop: Option<Stop>,
    pub drawing: Option<Option<i32>>,
    pub states: CheckStatesSummary,
    pub messages: Vec<Part>,
}

#[derive(Debug, Clone, Default)]
pub struct Shape(pub Vec<(String, Vec<String>)>);

impl Shape {
    pub fn get(&self, region: &str) -> Option<&Vec<String>> {
        self.0.iter().find(|(k, _)| k == region).map(|(_, v)| v)
    }

    pub fn region_names(&self) -> Vec<String> {
        self.0.iter().map(|(k, _)| k.clone()).collect()
    }
}

#[derive(Debug, Clone)]
pub struct Walk {
    pub ids: Vec<String>,
    pub states: Vec<State>,
    pub index: BTreeMap<String, usize>,
    pub name_of: Vec<String>,
    pub name_rank: Vec<usize>,
    pub from: Vec<usize>,
    pub to: Vec<usize>,
    pub action: Vec<usize>,
    pub depth: Vec<isize>,
    pub via: Vec<isize>,
    pub reached: Vec<usize>,
    pub starts: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct Answers {
    pub names: Vec<String>,
    pub shapes: Vec<Shape>,
    pub labels: Vec<Option<String>>,
    pub groups: Vec<Option<String>>,
}

#[derive(Debug, Clone)]
pub struct Labels {
    pub names: Vec<String>,
    pub shapes: Vec<Shape>,
    pub groups: Vec<Option<String>>,
    pub drawn_labels: Vec<Option<String>>,
    pub keys: Vec<Vec<String>>,
    pub kinds: Vec<Vec<usize>>,
    pub sizes: Vec<usize>,
    pub sorted: Vec<usize>,
    pub path_step_index: BTreeMap<usize, usize>,
    pub path_steps: Vec<u8>,
    pub together: BTreeSet<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct StoryEntry {
    pub step: Option<String>,
    pub state: Shape,
}

pub type Story = Vec<StoryEntry>;

#[derive(Debug, Clone)]
pub struct ChartBreak {
    pub rule: Rule,
    pub always: bool,
}

#[derive(Debug, Clone)]
pub struct ChartState {
    pub path: Vec<String>,
    pub start: bool,
    pub members: Vec<usize>,
    pub works: bool,
    pub lead: bool,
    pub repeats: bool,
    pub breaks: Vec<ChartBreak>,
    pub group: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Condition {
    And { other_keys: Vec<BTreeSet<String>> },
    Or { other_keys: Vec<BTreeSet<String>> },
    Tuples { other_tuples: BTreeSet<String> },
}

#[derive(Debug, Clone)]
pub struct Arrow {
    pub from: String,
    pub to: String,
    pub label: String,
    pub condition: Condition,
    pub when: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ChartStep {
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub label: String,
    pub when: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Region {
    pub name: String,
    pub states: Vec<ChartState>,
    pub steps: Vec<ChartStep>,
    pub arrows: Vec<Arrow>,
}

#[derive(Debug, Clone)]
pub struct Chart {
    pub title: Option<String>,
    pub regions: Vec<Region>,
    pub notes: Vec<String>,
    pub inside: usize,
    pub quiet: usize,
    pub colors: Vec<(String, String)>,
    pub paths: Vec<String>,
    pub loops: Vec<String>,
    pub lie: Option<String>,
}

pub fn list_words(items: &[String], and: &str) -> String {
    match items.len() {
        0 => String::new(),
        1 => items[0].clone(),
        _ => format!(
            "{} {} {}",
            items[..items.len() - 1].join(", "),
            and,
            items[items.len() - 1]
        ),
    }
}

fn quote_tla_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\x0c' => out.push_str("\\f"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn joined_show(items: &[Value], sep: &str) -> String {
    let mut s = String::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            s.push_str(sep);
        }
        s.push_str(&show(item));
    }
    s
}

pub fn show(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Value::Int(n) => n.to_string(),
        Value::String(s) => quote_tla_string(s),
        Value::Model(name) => name.clone(),
        Value::Interval { lo, hi } => format!("{lo}..{hi}"),
        Value::Set(members) => format!("{{{}}}", joined_show(members, ", ")),
        Value::Function {
            printed_as,
            keys,
            values,
        } => match printed_as {
            PrintedAs::Tuple => format!("<<{}>>", joined_show(values, ", ")),
            PrintedAs::Record => {
                let mut s = String::from("[");
                for i in 0..keys.len() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    let k = match &keys[i] {
                        Value::String(ks) => ks.clone(),
                        other => show(other),
                    };
                    s.push_str(&format!("{k} |-> {}", show(&values[i])));
                }
                s.push(']');
                s
            }
            PrintedAs::Pairs => {
                let mut s = String::from("(");
                for i in 0..keys.len() {
                    if i > 0 {
                        s.push_str(" @@ ");
                    }
                    s.push_str(&format!("{} :> {}", show(&keys[i]), show(&values[i])));
                }
                s.push(')');
                s
            }
        },
    }
}

fn span(lo: i64, hi: i64) -> String {
    if hi > lo {
        format!("{lo}..{hi}")
    } else {
        lo.to_string()
    }
}

fn set_key(members: &[Value]) -> String {
    let mut ints: Vec<i64> = Vec::new();
    let mut others: Vec<String> = Vec::new();
    for m in members {
        match m {
            Value::Int(n) => ints.push(*n),
            other => others.push(key(other)),
        }
    }
    ints.sort_unstable();
    others.sort();
    let mut s = String::from("{");
    let mut i = 0;
    while i < ints.len() {
        let mut j = i;
        while j + 1 < ints.len() && ints[j + 1] - ints[j] <= 1 {
            j += 1;
        }
        if s.len() > 1 {
            s.push(',');
        }
        s.push_str(&span(ints[i], ints[j]));
        i = j + 1;
    }
    for (idx, o) in others.iter().enumerate() {
        if idx == 0 || o != &others[idx - 1] {
            if s.len() > 1 {
                s.push(',');
            }
            s.push_str(o);
        }
    }
    s.push('}');
    s
}

fn function_key(keys: &[Value], values: &[Value]) -> String {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    let key_texts: Vec<String> = keys.iter().map(key).collect();
    let mut ints = 0usize;
    for k in keys {
        if matches!(k, Value::Int(_)) {
            ints += 1;
        }
    }
    order.sort_by(|&a, &b| {
        let ra = match keys[a] {
            Value::Int(n) => (0u8, n),
            _ => (1u8, 0),
        };
        let rb = match keys[b] {
            Value::Int(n) => (0u8, n),
            _ => (1u8, 0),
        };
        ra.cmp(&rb)
            .then_with(|| key_texts[a].cmp(&key_texts[b]))
            .then_with(|| a.cmp(&b))
    });
    let mut tuple = ints == keys.len();
    for (idx, &k) in order.iter().enumerate() {
        if !tuple {
            break;
        }
        tuple = matches!(keys[k], Value::Int(n) if n == (idx as i64) + 1);
    }
    let mut s = String::from(if tuple { "<<" } else { "(" });
    let mut kept = 0usize;
    for i in 0..order.len() {
        let k = order[i];
        if i > 0 && key_texts[k] == key_texts[order[i - 1]] {
            continue;
        }
        let v = key(&values[k]);
        if tuple {
            if kept > 0 {
                s.push(',');
            }
            s.push_str(&v);
        } else {
            if kept > 0 {
                s.push_str("@@");
            }
            s.push_str(&key_texts[k]);
            s.push_str(":>");
            s.push_str(&v);
        }
        kept += 1;
    }
    s.push_str(if tuple { ">>" } else { ")" });
    s
}

pub fn key(v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        Value::Int(n) => n.to_string(),
        Value::String(s) => serde_json::to_string(s).unwrap_or_else(|_| quote_tla_string(s)),
        Value::Model(name) => name.clone(),
        Value::Interval { lo, hi } => {
            if lo > hi {
                "{}".to_string()
            } else {
                format!("{{{}}}", span(*lo, *hi))
            }
        }
        Value::Set(members) => set_key(members),
        Value::Function { keys, values, .. } => function_key(keys, values),
    }
}

pub fn state_key(values: &[Value]) -> String {
    let mut k = String::new();
    for (i, v) in values.iter().enumerate() {
        if i > 0 {
            k.push(',');
        }
        k.push_str(&key(v));
    }
    k
}

pub fn tuple_key(parts: &[String]) -> String {
    serde_json::to_string(parts).unwrap_or_default()
}

pub fn unkey(k: &str) -> Result<Vec<String>, String> {
    serde_json::from_str::<Vec<String>>(k)
        .map_err(|_| format!("The chart cannot read the key {k}."))
}

pub fn holds(condition: &Condition, others: &[String]) -> bool {
    match condition {
        Condition::And { other_keys } => {
            for (j, other) in others.iter().enumerate() {
                if !other_keys[j].contains(other) {
                    return false;
                }
            }
            true
        }
        Condition::Or { other_keys } => {
            for (j, other) in others.iter().enumerate() {
                if other_keys[j].contains(other) {
                    return true;
                }
            }
            false
        }
        Condition::Tuples { other_tuples } => other_tuples.contains(&tuple_key(others)),
    }
}

pub fn has_rule(rules: &[Rule], rule: &Rule) -> bool {
    rules.iter().any(|r| r == rule)
}

pub fn default_state(vars: &Vars) -> String {
    if vars.len() == 1 {
        return show(&vars.0[0].1);
    }
    let parts: Vec<String> = vars
        .iter()
        .map(|(k, v)| format!("{k}={}", show(v)))
        .collect();
    parts.join(" ")
}

pub fn state_text(vars: &Vars) -> String {
    let parts: Vec<String> = vars
        .iter()
        .map(|(k, v)| format!("{k} = {}", show(v)))
        .collect();
    parts.join(" /\\ ")
}

pub fn values_of(vars: &Vars, names: &[String]) -> Result<Vec<Value>, String> {
    let mut values = Vec::with_capacity(names.len());
    for n in names {
        let v = vars
            .get(n)
            .ok_or_else(|| format!("State {} is missing variable {n}.", state_text(vars)))?;
        values.push(v.clone());
    }
    Ok(values)
}

pub fn seq_of(bug: &Bug, index: &BTreeMap<String, usize>) -> Result<Vec<usize>, String> {
    let mut seq = Vec::with_capacity(1 + bug.path.len());
    let start_idx = index
        .get(&bug.start)
        .copied()
        .ok_or_else(|| format!("The chart lost track of {}.", bug.start))?;
    seq.push(start_idx);
    for p in &bug.path {
        let idx = index
            .get(&p.state)
            .copied()
            .ok_or_else(|| format!("The chart lost track of {}.", p.state))?;
        seq.push(idx);
    }
    Ok(seq)
}

pub fn loop_of(bug: &Bug, index: &BTreeMap<String, usize>) -> Result<BTreeSet<usize>, String> {
    let Some(loop_idx) = bug.loop_idx else {
        return Ok(BTreeSet::new());
    };
    let seq = seq_of(bug, index)?;
    Ok(seq.into_iter().skip(loop_idx).collect())
}

pub fn sort_by(items: Vec<usize>, keys: &[&[usize]]) -> Vec<usize> {
    let mut out = items;
    out.sort_by(|&a, &b| {
        for key in keys {
            let ord = key[a].cmp(&key[b]);
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        }
        std::cmp::Ordering::Equal
    });
    out
}

pub fn past_state(vars: Vars, start: bool, marked: &[Rule], excluded: bool) -> State {
    let mut breaks = Vec::new();
    for r in marked {
        if !has_rule(&breaks, r) {
            breaks.push(r.clone());
        }
    }
    State {
        vars,
        start,
        breaks,
        ends: Vec::new(),
        past: true,
        excluded,
    }
}

pub fn deadlock_rule(invariants: &[String], properties: &[String]) -> Rule {
    let has_no_deadlock = invariants.iter().any(|x| x == "NoDeadlock")
        || properties.iter().any(|x| x == "NoDeadlock");
    Rule {
        kind: RuleKind::Deadlock,
        name: if has_no_deadlock {
            CHECK_DEADLOCK.to_string()
        } else {
            "NoDeadlock".to_string()
        },
    }
}

pub fn has_section(spec: &Spec, keys: &[&str]) -> bool {
    spec.written
        .iter()
        .any(|s| keys.iter().any(|k| *k == s.key))
}

pub fn state_rules(spec: &Spec) -> Vec<Rule> {
    let mut rules = Vec::new();
    for name in &spec.invariants {
        rules.push(Rule {
            kind: RuleKind::Invariant,
            name: name.clone(),
        });
    }
    if spec.deadlock {
        rules.push(deadlock_rule(&spec.invariants, &spec.properties));
    }
    rules
}
