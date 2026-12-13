use crate::tla::ir::{ConfigSection, Spec, CHART_STATES, RERUN_STATES};

pub fn config_text(sections: &[ConfigSection], extra: &[String]) -> String {
    let mut lines: Vec<String> = sections
        .iter()
        .map(|s| format!("{} {}", s.key, s.tokens.join(" ")))
        .collect();
    lines.extend(extra.iter().cloned());
    lines.join("\n")
}

pub fn bound_run(module: &str) -> String {
    [
        "---- MODULE ChartBound ----".to_string(),
        format!("EXTENDS {module}"),
        "ChartTLC == INSTANCE TLC".to_string(),
        "ChartNaturals == INSTANCE Naturals".to_string(),
        format!("ChartBound == ChartNaturals!<(ChartTLC!TLCGet(\"distinct\"), {RERUN_STATES})"),
        "====".to_string(),
    ]
    .join("\n")
}

pub fn chart_run(spec: &Spec, tag: &str) -> String {
    let mut every = String::new();
    for name in &spec.invariants {
        every.push_str(&format!("(IF ~{name} THEN {{\"{name}\"}} ELSE {{}}) \\cup "));
    }
    [
        "---- MODULE ChartRun ----".to_string(),
        format!("EXTENDS {}", spec.module),
        "ChartTLC == INSTANCE TLC".to_string(),
        "ChartNaturals == INSTANCE Naturals".to_string(),
        format!("ChartBudget == ChartNaturals!<=(ChartTLC!TLCGet(\"distinct\"), {CHART_STATES})"),
        format!("ChartBroken == {every}{{}}"),
        format!(
            "ChartMark == ChartBroken = {{}} \\/ ChartTLC!PrintT(<<\"{tag}\", <<{}>>, ChartBroken>>)",
            spec.variables.join(", ")
        ),
        "====".to_string(),
    ]
    .join("\n")
}
