use crate::tla::frontends::dot::{parse_state, split_lines};
use crate::tla::ir::{Message, Part, Vars};

fn parse_start_marker(line: &str) -> Option<(usize, u32, u32)> {
    const PREFIX: &str = "@!@!@STARTMSG ";
    const SUFFIX: &str = " @!@!@";
    let pos = line.find(PREFIX)?;
    let rest = &line[pos + PREFIX.len()..];
    let numbers = rest.strip_suffix(SUFFIX)?;
    let (code_s, level_s) = numbers.split_once(':')?;
    if code_s.is_empty() || level_s.is_empty() {
        return None;
    }
    let code: u32 = code_s.parse().ok()?;
    let level: u32 = level_s.parse().ok()?;
    Some((pos, code, level))
}

fn is_end_marker(line: &str) -> bool {
    const PREFIX: &str = "@!@!@ENDMSG ";
    const SUFFIX: &str = " @!@!@";
    let Some(rest) = line.strip_prefix(PREFIX) else {
        return false;
    };
    let Some(num) = rest.strip_suffix(SUFFIX) else {
        return false;
    };
    !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())
}

fn cut_message(mut open: Vec<Message>) -> Option<Message> {
    while open.len() > 1 && open.last().is_some_and(|m| m.body.is_empty()) {
        open.pop();
        if let Some(parent) = open.last_mut() {
            parent.body.pop();
        }
    }
    if open.is_empty() {
        return None;
    }
    while open.len() > 1 {
        let child = open.pop().unwrap();
        if let Some(parent) = open.last_mut() {
            parent.body.push(Part::Message(child));
        }
    }
    let root = open.pop().unwrap();
    if root.body.is_empty() {
        None
    } else {
        Some(root)
    }
}

pub fn read_messages(tlc_out: &str) -> Vec<Part> {
    let lines = split_lines(tlc_out);
    let mut out = Vec::new();
    let mut open: Vec<Message> = Vec::new();

    for idx in 0..lines.len() {
        let line = lines[idx];
        let is_last = idx + 1 == lines.len();
        if is_last && (line.is_empty() || line.starts_with("@!@!@")) {
            break;
        }
        if let Some((start_idx, code, level)) = parse_start_marker(line) {
            let msg = Message {
                code,
                level,
                body: Vec::new(),
                before_marker: (start_idx > 0).then(|| line[..start_idx].to_string()),
            };
            open.push(msg);
        } else if is_end_marker(line) {
            if let Some(done) = open.pop() {
                if let Some(parent) = open.last_mut() {
                    parent.body.push(Part::Message(done));
                } else {
                    out.push(Part::Message(done));
                }
            }
        } else if let Some(top) = open.last_mut() {
            top.body.push(Part::Line(line.to_string()));
        } else {
            out.push(Part::Line(line.to_string()));
        }
    }

    if let Some(cut) = cut_message(open) {
        out.push(Part::Message(cut));
    }
    out
}

pub fn text_of(m: &Message) -> String {
    let mut lines = Vec::new();
    for part in &m.body {
        if let Part::Line(s) = part {
            lines.push(s.as_str());
        }
    }
    lines.join("\n")
}

pub fn action_of(m: &Message) -> Option<String> {
    let text = text_of(m);
    let first_line = text.split('\n').next()?;
    let colon = first_line.find(": ")?;
    if colon == 0 || !first_line[..colon].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let rest = &first_line[colon + 2..];
    let rest = rest.strip_prefix("Back to state: ").unwrap_or(rest);
    let after_lt = rest.strip_prefix('<')?;
    let end = after_lt
        .find(|c: char| c.is_whitespace() || c == '>')
        .unwrap_or(after_lt.len());
    if end == 0 {
        None
    } else {
        Some(after_lt[..end].to_string())
    }
}

pub fn message_state(m: &Message) -> Result<Vars, String> {
    let text = text_of(m);
    let mut body = Vec::new();
    for line in text.split('\n').skip(1) {
        if line.trim().is_empty() {
            break;
        }
        body.push(line);
    }
    parse_state(&body.join("\n"))
}
