use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value as JsonValue;

use crate::tla::ir::{default_state, list_words, state_text, RuleKind, Shape, State, Step, Vars};

use super::{
    compute_degrees, expr, is_valid_label, register_color, semantic_color_for_label,
    title_case_word, validate_color, value_to_json, value_to_template_str, EvaluatedView,
    THEME_COLORS,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T> OneOrMany<T> {
    fn as_slice(&self) -> &[T] {
        match self { Self::One(x) => std::slice::from_ref(x), Self::Many(xs) => xs }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum JsonStateTemplate {
    Single(String),
    Path(Vec<String>),
    Regions(BTreeMap<String, OneOrMany<String>>),
}

impl JsonStateTemplate {
    fn validate(&self, context: &str) -> Result<(), String> {
        match self {
            Self::Single(_) => Ok(()),
            Self::Path(arr) if arr.is_empty() => Err(format!("The JSON view's {context} array cannot be empty.")),
            Self::Path(_) => Ok(()),
            Self::Regions(map) if map.is_empty() => Err(format!("The JSON view's {context} object cannot be empty.")),
            Self::Regions(map) => {
                for (r, p) in map {
                    if p.as_slice().is_empty() { return Err(format!("The JSON view's {context}.{r} array cannot be empty.")); }
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone)]
enum ConditionClause { Map(BTreeMap<String, JsonValue>), Expr(expr::Expr) }

impl<'de> Deserialize<'de> for ConditionClause {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        match JsonValue::deserialize(d)? {
            JsonValue::String(s) => expr::parse_expr(&s).map(Self::Expr).map_err(serde::de::Error::custom),
            JsonValue::Object(m) => Ok(Self::Map(m.into_iter().collect())),
            _ => Err(serde::de::Error::custom("condition must be an expression string or a match object")),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RuleCondition {
    when: Option<OneOrMany<ConditionClause>>,
    when_any: Option<Vec<ConditionClause>>,
    unless: Option<OneOrMany<ConditionClause>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct RuleDecor {
    tier: Option<String>,
    sublabel: Option<String>,
    badge: Option<String>,
    badges: Option<OneOrMany<String>>,
    group: Option<String>,
    color: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct JsonRule {
    #[serde(flatten)]
    cond: RuleCondition,
    #[serde(flatten)]
    decor: RuleDecor,
    value: Option<String>,
    default: Option<String>,
}

fn de_expr<'de, D: serde::Deserializer<'de>>(d: D) -> Result<expr::Expr, D::Error> {
    expr::parse_expr(&String::deserialize(d)?).map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum RuleSpec<R> {
    Template(String),
    Rules(Vec<R>),
    Match {
        #[serde(rename = "match")]
        rules: Vec<R>,
        default: Option<String>,
    },
    ByMap {
        #[serde(deserialize_with = "de_expr")]
        by: expr::Expr,
        map: Option<BTreeMap<String, String>>,
        default: Option<String>,
    },
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct JsonStateRule {
    #[serde(flatten)]
    cond: RuleCondition,
    #[serde(flatten)]
    decor: RuleDecor,
    state: Option<JsonStateTemplate>,
    label: Option<JsonStateTemplate>,
    default: Option<JsonStateTemplate>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum JsonStateSpec {
    Match {
        #[serde(rename = "match")]
        rules: Vec<JsonStateRule>,
        default: Option<JsonStateTemplate>,
    },
    RegionsWrapper {
        regions: BTreeMap<String, OneOrMany<String>>,
    },
    Template(JsonStateTemplate),
    Rules(Vec<JsonStateRule>),
}

fn default_true() -> bool {
    true
}

fn deserialize_nullable<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<String>>, D::Error> {
    Ok(Some(Option::<String>::deserialize(d)?))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct JsonEdgeRule {
    #[serde(flatten)]
    cond: RuleCondition,
    action: Option<String>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    label: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_nullable")]
    step: Option<Option<String>>,
    default: Option<String>,
    hide: bool,
    style: Option<String>,
    badge: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct StateRoleStyle {
    #[serde(flatten)]
    decor: RuleDecor,
    label: Option<JsonStateTemplate>,
    state: Option<JsonStateTemplate>,
    #[serde(rename = "override", default = "default_true")]
    override_group: bool,
}

impl Default for StateRoleStyle {
    fn default() -> Self {
        Self {
            decor: RuleDecor::default(),
            label: None,
            state: None,
            override_group: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct JsonViewSpec {
    pub title: Option<String>,
    pub colors: Vec<(String, String)>,
    has_colors: bool,
    version: Option<u8>,
    auto_colors: bool,
    state_spec: Option<JsonStateSpec>,
    state_overrides: BTreeMap<String, JsonStateTemplate>,
    tier_spec: Option<RuleSpec<JsonRule>>,
    sublabel_spec: Option<RuleSpec<JsonRule>>,
    badge_specs: Vec<RuleSpec<JsonRule>>,
    color_spec: Option<RuleSpec<JsonRule>>,
    initial_style: Option<StateRoleStyle>,
    terminal_style: Option<StateRoleStyle>,
    error_style: Option<StateRoleStyle>,
    step_template: Option<String>,
    step_map: BTreeMap<String, Option<String>>,
    step_rules: Vec<JsonEdgeRule>,
    edge_style_map: BTreeMap<String, String>,
    group_spec: Option<RuleSpec<JsonRule>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum VersionVal {
    Num(u8),
    Str(String),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StatesField {
    Rules(Vec<JsonStateRule>),
    Overrides(BTreeMap<String, JsonStateTemplate>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BadgesField {
    Strings(Vec<String>),
    Spec(RuleSpec<JsonRule>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StepsField {
    Match { #[serde(rename = "match")] rules: Vec<JsonEdgeRule>, default: Option<String> },
    Rules(Vec<JsonEdgeRule>),
    Map(BTreeMap<String, Option<String>>),
    Template(String),
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct RawJsonView {
    version: Option<VersionVal>,
    title: Option<String>,
    colors: Option<BTreeMap<String, JsonValue>>,
    auto_colors: bool,
    state: Option<JsonStateSpec>,
    states: Option<StatesField>,
    state_labels: Option<StatesField>,
    tier: Option<RuleSpec<JsonRule>>,
    tiers: Option<RuleSpec<JsonRule>>,
    sublabel: Option<RuleSpec<JsonRule>>,
    sublabels: Option<RuleSpec<JsonRule>>,
    badge: Option<RuleSpec<JsonRule>>,
    badges: Option<BadgesField>,
    color: Option<RuleSpec<JsonRule>>,
    node_color: Option<RuleSpec<JsonRule>>,
    initial: Option<StateRoleStyle>,
    terminal: Option<StateRoleStyle>,
    error: Option<StateRoleStyle>,
    step: Option<StepsField>,
    steps: Option<StepsField>,
    step_labels: Option<StepsField>,
    edges: Option<StepsField>,
    edge_style: Option<StepsField>,
    group: Option<RuleSpec<JsonRule>>,
    groups: Option<RuleSpec<JsonRule>>,
    #[serde(flatten)]
    extra: BTreeMap<String, JsonValue>,
}

fn validate_rule_colors(spec: &RuleSpec<JsonRule>, value_key: &str) -> Result<(), String> {
    let (RuleSpec::Rules(rs) | RuleSpec::Match { rules: rs, .. }) = spec else {
        return Ok(());
    };
    for r in rs {
        if let Some(ref c) = r.decor.color {
            let name = match value_key {
                "tier" => r.decor.tier.as_deref(),
                "sublabel" => r.decor.sublabel.as_deref(),
                "badge" => r.decor.badge.as_deref(),
                "group" => r.decor.group.as_deref(),
                _ => None,
            }
            .or(r.default.as_deref())
            .or(r.value.as_deref())
            .unwrap_or(c);
            validate_color(name, c)?;
        }
    }
    Ok(())
}

pub(super) fn parse_json_view(raw: &str, path_str: &str) -> Result<JsonViewSpec, String> {
    let rv: RawJsonView = serde_json::from_str(raw)
        .map_err(|e| format!("Cannot parse JSON view {path_str}: {e}"))?;
    if !rv.extra.is_empty() {
        const ALLOWED: [&str; 25] = [
            "version", "title", "colors", "autoColors", "state", "states", "stateLabels",
            "tier", "tiers", "sublabel", "sublabels", "badge", "badges", "color", "nodeColor",
            "initial", "terminal", "error", "step", "steps", "stepLabels", "edges", "edgeStyle",
            "group", "groups",
        ];
        let extra: Vec<String> = rv.extra.into_keys().collect();
        let allowed_s: Vec<String> = ALLOWED.iter().map(|s| (*s).to_string()).collect();
        return Err(format!(
            "The view exports {}, which the command does not read. Export only {}.",
            list_words(&extra, "and"),
            list_words(&allowed_s, "and")
        ));
    }

    let mut spec = JsonViewSpec {
        title: rv.title,
        auto_colors: rv.auto_colors,
        ..Default::default()
    };

    if let Some(v) = rv.version {
        let ver = match v {
            VersionVal::Num(n) => Some(n),
            VersionVal::Str(s) => s.parse::<u8>().ok(),
        }
        .filter(|&n| n == 1 || n == 2)
        .ok_or_else(|| "The view's version must be 1 or 2.".to_string())?;
        spec.version = Some(ver);
    }

    if let Some(cmap) = rv.colors {
        spec.has_colors = true;
        let allowed: Vec<String> = THEME_COLORS.iter().map(|s| (*s).to_string()).collect();
        for (name, val) in cmap {
            let color = val.as_str().ok_or_else(|| {
                format!(
                    "The view's colors give {name:?} the color {val}. Give each group {}.",
                    list_words(&allowed, "or")
                )
            })?;
            validate_color(&name, color)?;
            spec.colors.push((name, color.to_string()));
        }
    }

    if let Some(ref s) = rv.state {
        match s {
            JsonStateSpec::Template(t) => t.validate("state")?,
            JsonStateSpec::RegionsWrapper { regions } => {
                JsonStateTemplate::Regions(regions.clone()).validate("state.regions")?;
            }
            JsonStateSpec::Rules(rs) | JsonStateSpec::Match { rules: rs, .. } => {
                for r in rs {
                    for t in [&r.state, &r.label, &r.default].into_iter().flatten() {
                        t.validate("state.rule")?;
                    }
                    if let Some(ref c) = r.decor.color {
                        validate_color(r.decor.group.as_deref().unwrap_or(c), c)?;
                    }
                }
                if let JsonStateSpec::Match { default: Some(d), .. } = s {
                    d.validate("state.default")?;
                }
            }
        }
    }
    spec.state_spec = rv.state;

    for (key, field) in [("states", rv.states), ("stateLabels", rv.state_labels)] {
        match field {
            Some(StatesField::Rules(rs)) => {
                for r in &rs {
                    if let Some(ref c) = r.decor.color {
                        validate_color(r.decor.group.as_deref().unwrap_or(c), c)?;
                    }
                }
                spec.state_spec = Some(JsonStateSpec::Rules(rs));
            }
            Some(StatesField::Overrides(map)) => {
                for (k, v) in map {
                    v.validate(&format!("{key}.{k}"))?;
                    spec.state_overrides.insert(k, v);
                }
            }
            None => {}
        }
    }

    spec.tier_spec = rv.tier.or(rv.tiers);
    spec.sublabel_spec = rv.sublabel.or(rv.sublabels);
    spec.color_spec = rv.color.or(rv.node_color);
    if let Some(b) = rv.badge {
        spec.badge_specs.push(b);
    }
    match rv.badges {
        Some(BadgesField::Strings(items)) => {
            spec.badge_specs.extend(items.into_iter().map(RuleSpec::Template));
        }
        Some(BadgesField::Spec(s)) => spec.badge_specs.push(s),
        None => {}
    }
    for (opt, key) in [(&spec.tier_spec, "tier"), (&spec.sublabel_spec, "sublabel"), (&spec.color_spec, "color")] {
        if let Some(s) = opt { validate_rule_colors(s, key)?; }
    }
    for b in &spec.badge_specs { validate_rule_colors(b, "badge")?; }

    for (opt, name) in [(&rv.initial, "initial"), (&rv.terminal, "terminal"), (&rv.error, "error")] {
        if let Some(r) = opt {
            if let Some(ref c) = r.decor.color { validate_color(r.decor.group.as_deref().unwrap_or(name), c)?; }
            if let Some(t) = r.label.as_ref().or(r.state.as_ref()) { t.validate(&format!("{name}.label"))?; }
        }
    }
    spec.initial_style = rv.initial;
    spec.terminal_style = rv.terminal;
    spec.error_style = rv.error;

    for field in [rv.step, rv.steps, rv.step_labels, rv.edges].into_iter().flatten() {
        match field {
            StepsField::Template(s) => spec.step_template = Some(s),
            StepsField::Rules(rs) => spec.step_rules.extend(rs),
            StepsField::Match { rules, default } => {
                spec.step_rules.extend(rules);
                if default.is_some() { spec.step_template = default; }
            }
            StepsField::Map(m) => spec.step_map.extend(m),
        }
    }
    if let Some(es) = rv.edge_style {
        match es {
            StepsField::Rules(rs) => spec.step_rules.extend(rs),
            StepsField::Map(m) => {
                for (k, v) in m {
                    let s = v.ok_or_else(|| format!("The view's edgeStyle.{k} must be a string."))?;
                    spec.edge_style_map.insert(k, s);
                }
            }
            _ => return Err("The view's edgeStyle must be an object or rules array.".to_string()),
        }
    }

    if let Some(gs) = rv.group.or(rv.groups) {
        validate_rule_colors(&gs, "group")?;
        let has_inline = matches!(&gs, RuleSpec::Rules(rs) | RuleSpec::Match { rules: rs, .. } if rs.iter().any(|r| r.decor.color.is_some()));
        if !spec.has_colors && !spec.auto_colors && spec.version != Some(2) && !has_inline && spec.color_spec.is_none() {
            return Err("The view exports group() but no colors. Give each group a color in colors.".to_string());
        }
        spec.group_spec = Some(gs);
    }

    Ok(spec)
}

// --- Evaluation ---

fn eval_template_shape(tmpl: &JsonStateTemplate, ctx: &mut expr::EvalCtx<'_>, vars: &Vars) -> Result<Shape, String> {
    let render = |s: &str, ctx: &mut expr::EvalCtx<'_>| -> Result<String, String> {
        let out = expr::interpolate_template(s, ctx)?;
        if is_valid_label(&out) {
            Ok(out)
        } else {
            Err(format!("The view's state() returned {out:?} for the state {}. Return a string, an array of strings, or an object of those.", state_text(vars)))
        }
    };
    match tmpl {
        JsonStateTemplate::Single(s) => Ok(Shape(vec![(String::new(), vec![render(s, ctx)?])])),
        JsonStateTemplate::Path(arr) => Ok(Shape(vec![(String::new(), arr.iter().map(|s| render(s, ctx)).collect::<Result<_, _>>()?)])),
        JsonStateTemplate::Regions(regions) => Ok(Shape(
            regions.iter().map(|(r, p)| Ok((r.clone(), p.as_slice().iter().map(|s| render(s, ctx)).collect::<Result<_, _>>()?))).collect::<Result<_, String>>()?
        )),
    }
}

fn eval_condition_clause(clause: &ConditionClause, ctx: &mut expr::EvalCtx<'_>) -> Result<bool, String> {
    match clause {
        ConditionClause::Expr(e) => Ok(expr::eval_expr_with_ctx(e, ctx)?.is_truthy()),
        ConditionClause::Map(cond) => {
            for (var_name, expected) in cond {
                if let Some(v) = ctx.vars.and_then(|vs| vs.get(var_name)) {
                    if &value_to_json(v) != expected { return Ok(false); }
                    continue;
                }
                let ev = match ctx.lookup(var_name) {
                    Some(v) => v,
                    None if var_name.contains('.') || var_name.contains('[') => expr::eval_expr(var_name, ctx)?,
                    None => return Ok(false),
                };
                if !ev.eq_val(&expr::ExprVal::from_json(expected)) { return Ok(false); }
            }
            Ok(true)
        }
    }
}

fn eval_rule_condition(cond: &RuleCondition, ctx: &mut expr::EvalCtx<'_>) -> Result<bool, String> {
    for c in cond.when.iter().flat_map(|x| x.as_slice()) {
        if !eval_condition_clause(c, ctx)? { return Ok(false); }
    }
    if let Some(ref any_cs) = cond.when_any {
        let mut hit = false;
        for c in any_cs {
            if eval_condition_clause(c, ctx)? { hit = true; break; }
        }
        if !hit { return Ok(false); }
    }
    for c in cond.unless.iter().flat_map(|x| x.as_slice()) {
        if eval_condition_clause(c, ctx)? { return Ok(false); }
    }
    Ok(true)
}

fn eval_by_map(
    by: &expr::Expr,
    map: Option<&BTreeMap<String, String>>,
    default: Option<&String>,
    ctx: &mut expr::EvalCtx<'_>,
) -> Result<Option<String>, String> {
    let raw = expr::eval_expr_with_ctx(by, ctx)?.to_template_str();
    let mut def = || default.map(|d| expr::interpolate_template(d, ctx)).transpose();
    if let Some(m) = map {
        Ok(m.get(&raw).cloned().or_else(|| def().unwrap_or_else(|_| default.cloned())))
    } else if !raw.is_empty() {
        Ok(Some(raw))
    } else {
        def()
    }
}

struct TextRuleEval { value: Option<String>, color: Option<String>, group: Option<String> }

fn eval_text_spec(spec: &RuleSpec<JsonRule>, value_key: &str, ctx: &mut expr::EvalCtx<'_>) -> Result<TextRuleEval, String> {
    let interp = |s: Option<&str>, ctx: &mut expr::EvalCtx<'_>| -> Result<Option<String>, String> {
        Ok(match s {
            Some(t) => { let r = expr::interpolate_template(t, ctx)?; (!r.is_empty()).then_some(r) }
            None => None,
        })
    };
    let (rules, def) = match spec {
        RuleSpec::Template(t) => return Ok(TextRuleEval { value: interp(Some(t), ctx)?, color: None, group: None }),
        RuleSpec::ByMap { by, map, default } => return Ok(TextRuleEval { value: eval_by_map(by, map.as_ref(), default.as_ref(), ctx)?, color: None, group: None }),
        RuleSpec::Rules(rs) => (rs, None),
        RuleSpec::Match { rules, default } => (rules, default.as_deref()),
    };
    for r in rules {
        if eval_rule_condition(&r.cond, ctx)? {
            let raw_v = match value_key {
                "tier" => r.decor.tier.as_deref(),
                "sublabel" => r.decor.sublabel.as_deref(),
                "badge" => r.decor.badge.as_deref(),
                "color" => r.decor.color.as_deref(),
                _ => None,
            }.or(r.default.as_deref()).or(r.value.as_deref());
            return Ok(TextRuleEval { value: interp(raw_v, ctx)?, color: r.decor.color.clone(), group: r.decor.group.clone() });
        }
    }
    Ok(TextRuleEval { value: interp(def, ctx)?, color: None, group: None })
}

fn state_meta(s: &State, in_d: usize, out_d: usize) -> [(&'static str, expr::ExprVal); 5] {
    [
        ("$init", expr::ExprVal::Bool(s.start)),
        ("$terminal", expr::ExprVal::Bool(out_d == 0)),
        ("$error", expr::ExprVal::Bool(!s.breaks.is_empty() || !s.ends.is_empty())),
        ("$inDegree", expr::ExprVal::Int(in_d as i64)),
        ("$outDegree", expr::ExprVal::Int(out_d as i64)),
    ]
}

fn build_state_ctx<'a>(states: &'a [State], idx: usize, in_deg: &[usize], out_deg: &[usize], step_count: usize) -> expr::EvalCtx<'a> {
    let s = &states[idx];
    let (is_terminal, is_error) = (out_deg[idx] == 0, !s.breaks.is_empty() || !s.ends.is_empty());
    let break_names: Vec<expr::ExprVal> = s.breaks.iter().chain(s.ends.iter()).map(|r| expr::ExprVal::Str(r.name.clone())).collect();
    let mut ctx = expr::EvalCtx::from_vars(&s.vars);
    for (k, v) in state_meta(s, in_deg[idx], out_deg[idx]) { ctx = ctx.with_meta(k, v); }
    ctx.with_meta("$isInitial", expr::ExprVal::Bool(s.start))
        .with_meta("$isTerminal", expr::ExprVal::Bool(is_terminal))
        .with_meta("$isError", expr::ExprVal::Bool(is_error))
        .with_meta("$deadlock", expr::ExprVal::Bool(is_terminal && s.breaks.iter().any(|r| r.kind == RuleKind::Deadlock)))
        .with_meta("$breaks", expr::ExprVal::List(break_names))
        .with_meta("$stateCount", expr::ExprVal::Int(states.len() as i64))
        .with_meta("$stepCount", expr::ExprVal::Int(step_count as i64))
        .with_meta("$index", expr::ExprVal::Int(idx as i64))
}

fn apply_decor(
    decor: &RuleDecor, tier: &mut Option<String>, sublabel: &mut Option<String>,
    badges: &mut Vec<String>, ctx: &mut expr::EvalCtx<'_>, modified: &mut bool,
) -> Result<(), String> {
    for (dst, src) in [(tier, &decor.tier), (sublabel, &decor.sublabel)] {
        if dst.is_none() {
            if let Some(tmpl) = src {
                let v = expr::interpolate_template(tmpl, ctx)?;
                if !v.is_empty() { *dst = Some(v); *modified = true; }
            }
        }
    }
    for b in decor.badge.iter().chain(decor.badges.iter().flat_map(|bs| bs.as_slice())) {
        let v = expr::interpolate_template(b, ctx)?;
        if !v.is_empty() { badges.push(v); *modified = true; }
    }
    Ok(())
}

fn append_decorations_to_shape(shape: &mut Shape, tier: Option<&str>, sublabel: Option<&str>, badges: &[String]) {
    let is_single_region = shape.0.len() == 1;
    if let Some((_, ref mut path)) = shape.0.first_mut() {
        if let Some(leaf) = path.last_mut() {
            if !badges.is_empty() {
                let badge_txt = badges.iter().map(|b| format!("[{b}]")).collect::<Vec<_>>().join(" ");
                match leaf.find('\n') {
                    Some(nl) => *leaf = format!("{} {badge_txt}{}", &leaf[..nl], &leaf[nl..]),
                    None => leaf.push_str(&format!(" {badge_txt}")),
                }
            }
            if let Some(sub) = sublabel.filter(|s| !s.is_empty()) {
                leaf.push('\n');
                leaf.push_str(sub);
            }
        }
        if is_single_region {
            if let Some(t) = tier.filter(|s| !s.is_empty()) { path.insert(0, t.to_string()); }
        }
    }
}

pub(super) fn evaluate_json_view(
    spec: &JsonViewSpec,
    states: &[State],
    steps: &[Step],
    from_idx: &[usize],
    to_idx: &[usize],
) -> Result<EvaluatedView, String> {
    let n = states.len();
    let (in_deg, out_deg) = compute_degrees(n, from_idx, to_idx);

    let mut colors = spec.colors.clone();
    let mut color_map: BTreeMap<String, String> = spec.colors.iter().cloned().collect();
    let mut used_palette: BTreeSet<String> = spec.colors.iter().map(|(_, c)| c.clone()).collect();

    let title = if let Some(ref t) = spec.title {
        let mut title_ctx = expr::EvalCtx::empty()
            .with_meta("stateCount", expr::ExprVal::Int(n as i64))
            .with_meta("stepCount", expr::ExprVal::Int(steps.len() as i64))
            .with_meta("initCount", expr::ExprVal::Int(states.iter().filter(|s| s.start).count() as i64))
            .with_meta("errorCount", expr::ExprVal::Int(states.iter().filter(|s| !s.breaks.is_empty() || !s.ends.is_empty()).count() as i64))
            .with_meta("terminalCount", expr::ExprVal::Int(out_deg.iter().filter(|&&d| d == 0).count() as i64));
        Some(expr::interpolate_template(t, &mut title_ctx)?)
    } else {
        None
    };

    let any_shape_customization = spec.state_spec.is_some()
        || !spec.state_overrides.is_empty()
        || spec.tier_spec.is_some()
        || spec.sublabel_spec.is_some()
        || !spec.badge_specs.is_empty()
        || spec.initial_style.is_some()
        || spec.terminal_style.is_some()
        || spec.error_style.is_some()
        || matches!(spec.group_spec, Some(RuleSpec::Rules(_) | RuleSpec::Match { .. }));

    let has_group_output = spec.group_spec.is_some()
        || spec.color_spec.is_some()
        || [&spec.initial_style, &spec.terminal_style, &spec.error_style]
            .into_iter()
            .flatten()
            .any(|s| s.decor.group.is_some() || s.decor.color.is_some());

    let mut shapes_vec = Vec::with_capacity(n);
    let mut badges_vec = Vec::with_capacity(n);
    let mut groups_vec = Vec::with_capacity(n);
    let mut any_rule_shape_mods = false;

    for (i, s) in states.iter().enumerate() {
        let mut ctx = build_state_ctx(states, i, &in_deg, &out_deg, steps.len());
        let is_error = !s.breaks.is_empty() || !s.ends.is_empty();
        let is_terminal = out_deg[i] == 0;
        let def_name = default_state(&s.vars);
        let txt_name = state_text(&s.vars);

        let mut state_tier = None;
        let mut state_sublabel = None;
        let mut state_badges = Vec::new();
        let mut matched_group = None;
        let mut matched_color = None;

        let mut eval_state_rules = |rules: &[JsonStateRule], default: Option<&JsonStateTemplate>| -> Result<Shape, String> {
            let mut matched_tmpl = None;
            for r in rules {
                if eval_rule_condition(&r.cond, &mut ctx)? {
                    if let Some(t) = r.state.as_ref().or(r.label.as_ref()).or(r.default.as_ref()) {
                        matched_tmpl = Some(eval_template_shape(t, &mut ctx, &s.vars)?);
                    }
                    let mut ignored = false;
                    apply_decor(&r.decor, &mut state_tier, &mut state_sublabel, &mut state_badges, &mut ctx, &mut ignored)?;
                    if let Some(ref g) = r.decor.group {
                        matched_group = Some(expr::interpolate_template(g, &mut ctx)?);
                    }
                    matched_color = r.decor.color.clone();
                    break;
                }
            }
            match (matched_tmpl, default) {
                (Some(sh), _) => Ok(sh),
                (None, Some(def)) => eval_template_shape(def, &mut ctx, &s.vars),
                (None, None) => Ok(Shape(vec![(String::new(), vec![def_name.clone()])])),
            }
        };

        let mut shape = if let Some(ov) = spec.state_overrides.get(&def_name).or_else(|| spec.state_overrides.get(&txt_name)) {
            eval_template_shape(ov, &mut ctx, &s.vars)?
        } else if let Some(ref ss) = spec.state_spec {
            match ss {
                JsonStateSpec::Template(t) => eval_template_shape(t, &mut ctx, &s.vars)?,
                JsonStateSpec::RegionsWrapper { regions } => {
                    eval_template_shape(&JsonStateTemplate::Regions(regions.clone()), &mut ctx, &s.vars)?
                }
                JsonStateSpec::Rules(rules) => eval_state_rules(rules, None)?,
                JsonStateSpec::Match { rules, default } => eval_state_rules(rules, default.as_ref())?,
            }
        } else {
            Shape(vec![(String::new(), vec![def_name.clone()])])
        };

        if let Some(ref gs) = spec.group_spec {
            match gs {
                RuleSpec::Template(t) if matched_group.is_none() => {
                    matched_group = if let Some(v) = s.vars.get(t) {
                        Some(value_to_template_str(v))
                    } else {
                        let r = expr::interpolate_template(t, &mut ctx)?;
                        (!r.is_empty()).then_some(r)
                    };
                }
                RuleSpec::ByMap { by, map, default } if matched_group.is_none() => {
                    matched_group = eval_by_map(by, map.as_ref(), default.as_ref(), &mut ctx)?;
                }
                RuleSpec::Rules(rules) | RuleSpec::Match { rules, .. } => {
                    let default = match gs {
                        RuleSpec::Match { default, .. } => default.as_deref(),
                        _ => None,
                    };
                    let mut hit = false;
                    for r in rules {
                        if eval_rule_condition(&r.cond, &mut ctx)? {
                            hit = true;
                            if matched_group.is_none() {
                                matched_group = r.decor.group.as_ref().or(r.default.as_ref()).map(|g| expr::interpolate_template(g, &mut ctx)).transpose()?;
                            }
                            matched_color = matched_color.or_else(|| r.decor.color.clone());
                            apply_decor(&r.decor, &mut state_tier, &mut state_sublabel, &mut state_badges, &mut ctx, &mut any_rule_shape_mods)?;
                            break;
                        }
                    }
                    if !hit && matched_group.is_none() {
                        if let Some(d) = default {
                            matched_group = Some(expr::interpolate_template(d, &mut ctx)?);
                        }
                    }
                }
                _ => {}
            }
        }

        for (dst, ts, key) in [
            (&mut state_tier, &spec.tier_spec, "tier"),
            (&mut state_sublabel, &spec.sublabel_spec, "sublabel"),
        ] {
            if dst.is_none() {
                if let Some(ref sp) = ts {
                    let res = eval_text_spec(sp, key, &mut ctx)?;
                    *dst = res.value;
                    matched_color = matched_color.or(res.color);
                    matched_group = matched_group.or(res.group);
                }
            }
        }
        for bs in &spec.badge_specs {
            let res = eval_text_spec(bs, "badge", &mut ctx)?;
            if let Some(b) = res.value { state_badges.push(b); }
            matched_color = matched_color.or(res.color);
        }
        if let Some(ref cs) = spec.color_spec {
            let res = eval_text_spec(cs, "color", &mut ctx)?;
            if let Some(c) = res.color.or(res.value) {
                validate_color(res.group.as_deref().unwrap_or(&c), &c)?;
                matched_group = Some(res.group.or(matched_group).unwrap_or_else(|| title_case_word(&c)));
                matched_color = Some(c);
            }
        }

        let mut role_group_locked = false;
        for (active, opt_style, fallback_name) in [
            (is_error, &spec.error_style, "Error"),
            (s.start, &spec.initial_style, "Initial"),
            (is_terminal, &spec.terminal_style, "Terminal"),
        ] {
            let Some(style) = opt_style.as_ref().filter(|_| active) else { continue };
            if let Some(l) = style.label.as_ref().or(style.state.as_ref()) {
                shape = eval_template_shape(l, &mut ctx, &s.vars)?;
                any_rule_shape_mods = true;
            }
            apply_decor(&style.decor, &mut state_tier, &mut state_sublabel, &mut state_badges, &mut ctx, &mut any_rule_shape_mods)?;
            if !role_group_locked && (style.override_group || matched_group.is_none()) {
                if let Some(ref g) = style.decor.group {
                    matched_group = Some(expr::interpolate_template(g, &mut ctx)?);
                    role_group_locked = true;
                } else if style.decor.color.is_some() && matched_group.is_none() {
                    matched_group = Some(fallback_name.to_string());
                    role_group_locked = true;
                }
                if let Some(ref c) = style.decor.color {
                    matched_color = Some(c.clone());
                    role_group_locked = true;
                }
            }
        }

        if let Some(ref gname) = matched_group {
            if let Some(c) = matched_color {
                register_color(&mut colors, &mut color_map, gname, c);
            } else if !color_map.contains_key(gname) {
                if spec.auto_colors || (spec.version == Some(2) && !spec.has_colors) {
                    let chosen = semantic_color_for_label(gname, &used_palette, colors.len());
                    used_palette.insert(chosen.clone());
                    register_color(&mut colors, &mut color_map, gname, chosen);
                } else {
                    return Err(format!("The view's group() returned {gname:?}, which colors does not name. Give each group a color in colors."));
                }
            }
        }

        append_decorations_to_shape(&mut shape, state_tier.as_deref(), state_sublabel.as_deref(), &state_badges);
        shapes_vec.push(shape);
        badges_vec.push(state_badges);
        groups_vec.push(matched_group);
    }

    let has_steps = spec.step_template.is_some() || !spec.step_map.is_empty() || !spec.step_rules.is_empty();
    let has_edge_styles = !spec.edge_style_map.is_empty() || spec.step_rules.iter().any(|r| r.style.is_some());
    let mut step_labels_out = Vec::with_capacity(steps.len());
    let mut edge_styles_out = Vec::with_capacity(steps.len());

    if has_steps || has_edge_styles {
        for (j, st) in steps.iter().enumerate() {
            let (fi, ti) = (from_idx[j], to_idx[j]);
            let mut ectx = expr::EvalCtx::empty()
                .with_meta("action", expr::ExprVal::Str(st.action.clone()))
                .with_meta("from", expr::vars_to_expr_map(&states[fi].vars, &state_meta(&states[fi], in_deg[fi], out_deg[fi])))
                .with_meta("to", expr::vars_to_expr_map(&states[ti].vars, &state_meta(&states[ti], in_deg[ti], out_deg[ti])))
                .with_meta("$fromInit", expr::ExprVal::Bool(states[fi].start))
                .with_meta("$toTerminal", expr::ExprVal::Bool(out_deg[ti] == 0))
                .with_meta("$toError", expr::ExprVal::Bool(!states[ti].breaks.is_empty() || !states[ti].ends.is_empty()))
                .with_meta("$isSelfLoop", expr::ExprVal::Bool(fi == ti));
            let check_step = |s: String| -> Result<String, String> {
                if is_valid_label(&s) { Ok(s) } else { Err(format!("The view's step() returned {:?} for the step {}.", s, st.action)) }
            };
            let mut label_resolved: Option<Option<String>> = None;
            let mut style_resolved = spec.edge_style_map.get(&st.action).cloned();

            if let Some(mapped) = spec.step_map.get(&st.action) {
                label_resolved = Some(mapped.as_ref().map(|s| check_step(expr::interpolate_template(s, &mut ectx)?)).transpose()?);
            }
            if label_resolved.is_none() {
                for r in spec.step_rules.iter().filter(|r| r.action.as_ref().is_none_or(|a| a == &st.action)) {
                    if eval_rule_condition(&r.cond, &mut ectx)? {
                        if r.style.is_some() { style_resolved = r.style.clone(); }
                        let explicit_null = matches!(r.label, Some(None)) || matches!(r.step, Some(None));
                        let lbl = r.label.as_ref().and_then(|o| o.as_ref()).or_else(|| r.step.as_ref().and_then(|o| o.as_ref())).or(r.default.as_ref());
                        if r.hide || explicit_null {
                            label_resolved = Some(None);
                        } else if lbl.is_some() || r.badge.is_some() {
                            let mut base = lbl.map(|l| expr::interpolate_template(l, &mut ectx)).transpose()?.unwrap_or_else(|| st.action.clone());
                            if let Some(ref b) = r.badge {
                                let rb = expr::interpolate_template(b, &mut ectx)?;
                                if !rb.is_empty() { base = format!("{base} [{rb}]"); }
                            }
                            label_resolved = Some(Some(check_step(base)?));
                        }
                        break;
                    }
                }
            }
            if label_resolved.is_none() {
                if let Some(ref tmpl) = spec.step_template {
                    label_resolved = Some(Some(check_step(expr::interpolate_template(tmpl, &mut ectx)?)?));
                }
            }
            step_labels_out.push(label_resolved.unwrap_or_else(|| Some(st.action.clone())));
            edge_styles_out.push(style_resolved);
        }
    }

    Ok(EvaluatedView {
        title,
        colors,
        shapes: (any_shape_customization || any_rule_shape_mods).then_some(shapes_vec),
        step_labels: has_steps.then_some(step_labels_out),
        groups: has_group_output.then_some(groups_vec),
        badges: badges_vec.iter().any(|b| !b.is_empty()).then_some(badges_vec),
        edge_styles: has_edge_styles.then_some(edge_styles_out),
    })
}
