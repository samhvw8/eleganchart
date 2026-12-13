use std::collections::BTreeSet;

use crate::tla::ir::{
    has_section, list_words, Bug, Chart, CheckResult, Outcome, RuleKind, Story, CHART_STATES,
    RERUN_STATES,
};

fn format_commas(n: usize) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

struct ReportStep {
    step: Option<String>,
    state: String,
}

fn steps_of(story: &Story) -> Vec<ReportStep> {
    story
        .iter()
        .map(|entry| {
            let parts: Vec<String> = entry
                .state
                .0
                .iter()
                .map(|(name, names)| {
                    if name.is_empty() {
                        names.join(" / ")
                    } else {
                        format!("{name} {}", names.join(" / "))
                    }
                })
                .collect();
            ReportStep {
                step: entry.step.clone(),
                state: parts.join(", "),
            }
        })
        .collect()
}

fn forever(loop_steps: &[ReportStep], stutters: Option<bool>) -> String {
    let mut runs = Vec::new();
    let mut seen = BTreeSet::new();
    for p in loop_steps {
        let q = format!("\"{}\"", p.state);
        if seen.insert(q.clone()) {
            runs.push(q);
        }
    }
    if stutters == Some(true) {
        return format!("The run stops in {} forever.", runs[0]);
    }
    if runs.len() == 1 {
        format!("The run stays in {} forever.", runs[0])
    } else {
        format!("The run loops through {} forever.", list_words(&runs, "and"))
    }
}

fn fenced(text: &str) -> String {
    format!("```\n{text}\n```")
}

pub fn report(
    result: &CheckResult,
    found: &[Bug],
    chart: Option<&Chart>,
    stories: &[Story],
) -> String {
    let mut size = 0usize;
    let mut arrows = 0usize;
    if let Some(c) = chart {
        for r in &c.regions {
            size += r.states.len();
            arrows += r.steps.len();
        }
    }
    let mut past = 0usize;
    let mut past_steps = 0usize;
    let mut excluded = 0usize;
    for (_, s) in &result.graph.states {
        if s.excluded {
            excluded += 1;
        } else if s.past {
            past += 1;
        }
    }
    for t in &result.graph.steps {
        if result.graph.get_state(&t.to).is_some_and(|s| s.past) {
            past_steps += 1;
        }
    }
    let includes = |n: usize| -> &'static str {
        if chart.is_some() {
            if n == 1 {
                ", and the chart includes it"
            } else {
                ", and the chart includes them"
            }
        } else {
            ""
        }
    };

    let intro = if result.paths.is_some() {
        let count_desc =
            if result.states.complete && !result.states.cut && result.states.distinct > CHART_STATES
            {
                format!("{} states, more than", format_commas(result.states.distinct))
            } else {
                "more states than".to_string()
            };
        let chart_desc = if chart.is_some() {
            format!("the chart draws only the bug paths: {size} states and {arrows} arrows")
        } else {
            "the command wrote no chart.mmd".to_string()
        };
        format!(
            "TLC reached {count_desc} the chart budget of {CHART_STATES}, so {chart_desc}."
        )
    } else {
        format!(
            "TLC reached {} states and {} steps. The chart draws {size} states and {arrows} arrows.",
            result.graph.states.len() - past - excluded,
            result.graph.steps.len() - past_steps
        )
    };

    let mut out = vec![format!("# {}", result.spec.module), String::new(), intro];

    if let Some(ref drawing_status) = result.drawing {
        let st_str = drawing_status
            .map_or_else(|| "null".to_string(), |s| s.to_string());
        out.push(format!(
            "TLC stopped the drawing run with exit {st_str}, so the chart draws only the states that it reached before it stopped."
        ));
    }
    if result.paths.is_none()
        && result.drawing.is_none()
        && result.graph.states.len() == past + excluded
    {
        if result.states.initial > 0 {
            out.push(
                "Every initial state is outside the constraints, so TLC explores none of them."
                    .to_string(),
            );
        } else {
            out.push(
                "TLC found no state that satisfies Init, so no state can break a rule.".to_string(),
            );
        }
    }
    if past > 0 {
        out.push(format!(
            "{}{} TLC checks the rules in a state outside the constraints, but it does not explore past it.",
            if past == 1 {
                "1 state outside the constraints ends".to_string()
            } else {
                format!("{past} states outside the constraints each end")
            },
            format!(" a rule's path{}.", includes(past))
        ));
    }
    if excluded > 0 {
        out.push(format!(
            "{}{} TLC checks the rules after such a step, but it does not take the step.",
            if excluded == 1 {
                "1 step that the constraints exclude ends".to_string()
            } else {
                format!("{excluded} steps that the constraints exclude each end")
            },
            format!(" a rule's path{}.", includes(excluded))
        ));
    }
    if let Some(c) = chart {
        if c.inside > 0 {
            out.push(format!(
                "The chart does not draw {} steps that stay in one chart state.",
                c.inside
            ));
        }
        if c.quiet > 0 {
            out.push(format!(
                "The view hides {} steps, so the chart does not draw them.",
                c.quiet
            ));
        }
    }
    for v in &result.rules {
        if result.paths.is_none()
            && v.rule.kind == RuleKind::Deadlock
            && v.outcome == Outcome::Broken
            && (result.drawing.is_some()
                || has_section(&result.spec, &["CONSTRAINT", "ACTION_CONSTRAINT"]))
        {
            if result.drawing.is_some() {
                out.push("The chart marks only the deadlock that TLC reports, because the drawing run stopped before it reached every state.".to_string());
            } else {
                out.push("The chart marks only the deadlock that TLC reports. Under a CONSTRAINT or an ACTION_CONSTRAINT, a state with no step in the chart can still have steps that the constraints leave out, and TLC does not count it as a deadlock.".to_string());
            }
        }
    }
    if let Some(c) = chart {
        if let Some(ref lie) = c.lie {
            out.push(format!("{lie} So the chart draws parent states in place of regions."));
        }
        out.extend(c.notes.iter().cloned());
    }
    let mut merged = Vec::new();
    for k in ["VIEW", "SYMMETRY"] {
        if has_section(&result.spec, &[k]) {
            merged.push(k.to_string());
        }
    }
    if chart.is_some() && !merged.is_empty() {
        out.push(format!(
            "With {}, TLC keeps one representative for each group of states that it counts as the same. An arrow can lead to the representative rather than to the state that the step reaches.",
            list_words(&merged, "and")
        ));
    }

    for (idx, bug) in found.iter().enumerate() {
        let steps_word = format!(
            "{} step{}",
            bug.path.len(),
            if bug.path.len() == 1 { "" } else { "s" }
        );
        out.push(String::new());
        out.push(format!("## {} breaks", bug.rule.name));
        out.push(if bug.rule.kind == RuleKind::Property {
            format!("TLC's counterexample is in tlc-{}.out. It has {steps_word}:", bug.rule.name)
        } else {
            format!("The shortest path has {steps_word}:")
        });
        let path = steps_of(&stories[idx]);
        for (i, p) in path.iter().enumerate() {
            match &p.step {
                Some(st) => out.push(format!("{i}. {st}: {}", p.state)),
                None => out.push(format!("{i}. {}", p.state)),
            }
        }
        if let Some(loop_idx) = bug.loop_idx {
            if loop_idx <= path.len() {
                out.push(forever(&path[loop_idx..], bug.stutters));
            }
        }
    }

    let drawn: BTreeSet<String> = found.iter().map(|b| b.rule.key()).collect();
    let mut holds = Vec::new();
    let mut unchecked = Vec::new();
    for v in &result.rules {
        match v.outcome {
            Outcome::Holds => holds.push(v.rule.name.clone()),
            Outcome::NotChecked => unchecked.push(v.rule.name.clone()),
            Outcome::Broken => {
                if v.messages.is_some() && !drawn.contains(&v.rule.key()) {
                    out.push(String::new());
                    out.push(format!("## {} breaks", v.rule.name));
                    out.push(format!(
                        "TLC found a counterexample. It is in tlc-{}.out.",
                        v.rule.name
                    ));
                }
            }
        }
    }
    for p in &result.properties {
        match p.outcome {
            Outcome::Holds => holds.push(p.rule.name.clone()),
            Outcome::NotChecked => unchecked.push(p.rule.name.clone()),
            Outcome::Broken => {
                if p.messages.is_some() && !drawn.contains(&p.rule.key()) {
                    out.push(String::new());
                    out.push(format!("## {} breaks", p.rule.name));
                    out.push(format!(
                        "TLC found a counterexample. It is in tlc-{}.out.",
                        p.rule.name
                    ));
                }
            }
        }
    }

    if !holds.is_empty() {
        out.push(String::new());
        out.push("## Rules that hold".to_string());
        out.push(holds.join(", "));
    }
    if !unchecked.is_empty() {
        out.push(String::new());
        out.push("## Rules not checked".to_string());
        out.push(unchecked.join(", "));
    }
    if !unchecked.is_empty() && result.states.cut {
        out.push(format!(
            "After the first break, each TLC run stops at {} distinct states. A run reached that bound before it checked {} in every state.",
            format_commas(RERUN_STATES),
            if unchecked.len() == 1 {
                "this rule"
            } else {
                "these rules"
            }
        ));
    }
    if let Some(ref stop) = result.stop {
        let status_s = stop
            .status
            .map_or_else(|| "null".to_string(), |s| s.to_string());
        if !unchecked.is_empty() {
            out.push(format!(
                "TLC stopped with exit {status_s} before it checked {}:",
                if unchecked.len() == 1 {
                    "this rule"
                } else {
                    "these rules"
                }
            ));
        } else {
            out.push(String::new());
            out.push("## TLC stopped".to_string());
            out.push(format!("TLC stopped with exit {status_s}:"));
        }
        out.push(fenced(&stop.message));
    }
    for p in &result.properties {
        if p.outcome == Outcome::Holds && p.initial_only {
            out.push(format!(
                "TLC checked {} only in the initial states, because it has no [], <>, or ~>. List it as an INVARIANT to check every state.",
                p.rule.name
            ));
        }
    }
    out.join("\n")
}
