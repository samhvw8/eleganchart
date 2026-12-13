use crate::tla::ir::{ec, level, Message, Part};

const MINUTE: u64 = 60_000;
const HOUR: u64 = 3_600_000;
const DAY: u64 = 86_400_000;

pub fn runtime(ms: u64) -> String {
    if ms > DAY {
        let days = (ms - DAY) / DAY + 1;
        let hh = ((ms - DAY) % DAY) / HOUR;
        return format!("{days}d {hh:02}h");
    }
    if ms > HOUR {
        let hh = ms / HOUR;
        let mm = (ms % HOUR) / MINUTE;
        return format!("{hh:02}h {mm:02}min");
    }
    if ms > MINUTE {
        let mm = ms / MINUTE;
        let ss = (ms % MINUTE) / 1000;
        return format!("{mm:02}min {ss:02}s");
    }
    let ss = ms / 1000;
    format!("{ss:02}s")
}

fn level_prefix(lvl: u32) -> &'static str {
    match lvl {
        level::ERROR => "Error: ",
        level::TLCBUG => "TLC Bug: ",
        level::WARNING => "Warning: ",
        level::STATE => "State ",
        _ => "",
    }
}

fn first_line(m: &Message, line: String) -> String {
    if m.code == ec::TLC_BACK_TO_STATE {
        if let Some(pos) = line.find(": Back to state: ") {
            let num = &line[..pos];
            if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) {
                return format!("Back to state {num}: {}", &line[pos + ": Back to state: ".len()..]);
            }
        }
    }
    if m.code == ec::TLC_FINISHED {
        if let Some(rest) = line.strip_prefix("Finished in ") {
            if let Some(ms_end) = rest.find("ms") {
                if let Ok(ms) = rest[..ms_end].parse::<u64>() {
                    return format!("Finished in {}{}", runtime(ms), &rest[ms_end + 2..]);
                }
            }
        }
    }
    format!("{}{line}", level_prefix(m.level))
}

fn render_msg(m: &Message) -> String {
    let body_parts: Vec<String> = m
        .body
        .iter()
        .map(|part| match part {
            Part::Line(s) => s.clone(),
            Part::Message(sub) => render_msg(sub),
        })
        .collect();
    let before = m.before_marker.as_deref().unwrap_or("");
    format!("{before}{}", first_line(m, body_parts.join("\n")))
}

pub fn plain_text_lines(parts: &[Part]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut warned = false;
    let mut progress: Option<&Message> = None;

    for part in parts {
        if let Some(prog) = progress {
            if !prog.body.is_empty()
                && !matches!(part, Part::Message(m) if m.code == ec::TLC_STATS)
            {
                lines.push(render_msg(prog));
            }
        }
        progress = None;
        match part {
            Part::Line(s) => {
                lines.push(s.clone());
            }
            Part::Message(m) => {
                if m.code == ec::TLC_SANY_START || m.code == ec::TLC_SANY_END {
                    continue;
                }
                if m.code == ec::TLC_PROGRESS_STATS {
                    progress = Some(m);
                } else if !m.body.is_empty() {
                    lines.push(render_msg(m));
                }
                if m.level == level::WARNING && !warned {
                    lines.push("(Use the -nowarning option to disable this warning.)".to_string());
                    warned = true;
                }
            }
        }
    }
    if let Some(prog) = progress {
        if !prog.body.is_empty() {
            lines.push(render_msg(prog));
        }
    }
    lines
}

pub fn plain_text(parts: &[Part]) -> String {
    let lines = plain_text_lines(parts);
    if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    }
}
