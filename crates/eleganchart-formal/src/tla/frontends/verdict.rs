use crate::tla::frontends::messages::text_of;
use crate::tla::ir::{ec, Part};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Break {
    Deadlock,
    Temporal,
    Invariant(String),
    Property(String),
}

#[derive(Debug, Clone, Default)]
pub struct VerdictInfo {
    pub broke: Option<Break>,
    pub distinct: usize,
    pub initial: usize,
}

fn extract_first_digits(s: &str) -> Option<usize> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let rest = &s[start..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

fn extract_distinct(code: u32, text: &str) -> Option<usize> {
    match code {
        ec::TLC_INIT_GENERATED1 => {
            // /(\d+) distinct states? generated/
            for line in text.lines() {
                if let Some(pos) = line.find(" distinct state") {
                    let before = line[..pos].trim_end();
                    let digits_start = before
                        .rfind(|c: char| !c.is_ascii_digit())
                        .map_or(0, |p| p + 1);
                    if let Ok(n) = before[digits_start..].parse::<usize>() {
                        if line[pos..].contains("generated") {
                            return Some(n);
                        }
                    }
                }
            }
            None
        }
        ec::TLC_INIT_GENERATED2 => {
            // /with (\d+) of them distinct/
            let marker = "with ";
            let pos = text.find(marker)?;
            let after = &text[pos + marker.len()..];
            let end = after
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(after.len());
            if end > 0 && after[end..].starts_with(" of them distinct") {
                after[..end].parse().ok()
            } else {
                None
            }
        }
        ec::TLC_STATS => {
            // /(\d+) distinct states found/
            let pos = text.find(" distinct states found")?;
            let before = text[..pos].trim_end();
            let digits_start = before
                .rfind(|c: char| !c.is_ascii_digit())
                .map_or(0, |p| p + 1);
            before[digits_start..].parse().ok()
        }
        _ => None,
    }
}

fn extract_initial(code: u32, text: &str) -> Option<usize> {
    if code != ec::TLC_INIT_GENERATED1 && code != ec::TLC_INIT_GENERATED2 {
        return None;
    }
    let pos = text.find("generated")?;
    extract_first_digits(&text[..pos])
}

fn extract_named_break(code: u32, text: &str) -> Option<Break> {
    match code {
        ec::TLC_INVARIANT_VIOLATED_INITIAL => {
            let rest = text.strip_prefix("Invariant ")?;
            let pos = rest.find(" is violated by the initial")?;
            Some(Break::Invariant(rest[..pos].to_string()))
        }
        ec::TLC_INVARIANT_VIOLATED_BEHAVIOR => {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("Invariant ") {
                    if let Some(name) = rest.strip_suffix(" is violated.") {
                        return Some(Break::Invariant(name.to_string()));
                    }
                }
            }
            None
        }
        ec::TLC_PROPERTY_VIOLATED_INITIAL => {
            let rest = text.strip_prefix("Property ")?;
            let pos = rest.find(" is violated by the initial")?;
            Some(Break::Property(rest[..pos].to_string()))
        }
        ec::TLC_ACTION_PROPERTY_VIOLATED_BEHAVIOR => {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("Action property ") {
                    if let Some(name) = rest.strip_suffix(" is violated.") {
                        return Some(Break::Property(name.to_string()));
                    }
                }
            }
            None
        }
        _ => None,
    }
}

pub fn read_verdict(messages: &[Part]) -> VerdictInfo {
    let mut info = VerdictInfo::default();
    for part in messages {
        let Part::Message(m) = part else {
            continue;
        };
        let text = text_of(m);
        if let Some(count) = extract_distinct(m.code, &text) {
            info.distinct = info.distinct.max(count);
        }
        if let Some(init) = extract_initial(m.code, &text) {
            info.initial = init;
        }
        if info.broke.is_some() {
            continue;
        }
        if m.code == ec::TLC_DEADLOCK_REACHED {
            info.broke = Some(Break::Deadlock);
        } else if m.code == ec::TLC_TEMPORAL_PROPERTY_VIOLATED {
            info.broke = Some(Break::Temporal);
        } else if let Some(b) = extract_named_break(m.code, &text) {
            info.broke = Some(b);
        }
    }
    info
}
