use std::collections::BTreeMap;

use crate::document::DiagramDocument;
use crate::editorial::types::{
    Direction, EditorialEdge, EditorialNode, EditorialNodeShape, EditorialSection,
};
use crate::er::{ErCardinality, ErDiagram, ErEntity, ErField, ErKind, ErRelation, ErRelationKind};
use crate::frontends::json::infer_section_legend;
use crate::frontends::mermaid::{slugify_id, MermaidParseOptions};
use crate::parse_util::strip_quotes;
use crate::sequence::{
    SequenceArrowKind, SequenceBlock, SequenceBlockKind, SequenceDiagram, SequenceEvent,
    SequenceMessage, SequenceNote, SequenceNotePlacement, SequenceParticipant,
    SequenceParticipantKind,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlantUmlKind {
    Sequence,
    Class,
    StateOrComponent,
}

fn preprocess_plantuml(input: &str) -> Result<(Vec<String>, Option<String>), String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = Vec::new();
    let mut in_block_comment = false;
    let mut in_skinparam_block = false;
    let mut in_title_block = false;
    let mut in_legend_block = false;
    let mut title: Option<String> = None;
    let mut title_lines: Vec<String> = Vec::new();

    for raw in normalized.split('\n') {
        let mut line = raw.trim().to_string();

        if in_block_comment {
            if let Some(end_idx) = line.find("'/") {
                line = line[end_idx + 2..].trim().to_string();
                in_block_comment = false;
                if line.is_empty() {
                    continue;
                }
            } else {
                continue;
            }
        }

        // Handle inline or opening block comment /' ... '/
        while let Some(start_idx) = line.find("/'") {
            if let Some(rel_end) = line[start_idx + 2..].find("'/") {
                let end_idx = start_idx + 2 + rel_end + 2;
                line = format!("{}{}", &line[..start_idx], &line[end_idx..]);
            } else {
                line = line[..start_idx].to_string();
                in_block_comment = true;
                break;
            }
        }

        let trimmed = strip_plantuml_inline_comment(line.trim()).trim().to_string();
        if trimmed.is_empty() {
            continue;
        }

        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("@startuml") || lower.starts_with("@enduml") {
            continue;
        }
        if lower.starts_with('!') {
            // !define, !include, !theme, !pragma
            continue;
        }

        if in_title_block {
            if lower == "end title" || lower == "endtitle" {
                in_title_block = false;
                let joined = title_lines.join(" ").trim().to_string();
                if !joined.is_empty() {
                    title = Some(joined);
                }
                title_lines.clear();
            } else {
                title_lines.push(strip_quotes(&trimmed));
            }
            continue;
        }

        if in_legend_block {
            if lower == "end legend" || lower == "endlegend" {
                in_legend_block = false;
            }
            continue;
        }

        if in_skinparam_block {
            if trimmed.contains('}') {
                in_skinparam_block = false;
            }
            continue;
        }

        if lower == "title" {
            in_title_block = true;
            title_lines.clear();
            continue;
        }
        if let Some(rest) = strip_kw_prefix(&trimmed, "title") {
            let t = strip_quotes(rest.strip_prefix(':').unwrap_or(rest));
            if !t.is_empty() {
                title = Some(t);
            }
            continue;
        }
        if lower == "legend" || lower.starts_with("legend ") {
            in_legend_block = true;
            continue;
        }
        if lower.starts_with("skinparam") {
            if trimmed.contains('{') && !trimmed.contains('}') {
                in_skinparam_block = true;
            }
            continue;
        }
        if lower.starts_with("hide ")
            || lower.starts_with("show ")
            || lower.starts_with("scale ")
            || lower.starts_with("header ")
            || lower.starts_with("footer ")
        {
            continue;
        }

        lines.push(trimmed);
    }

    if lines.is_empty() {
        return Err("PlantUML input is empty.".to_string());
    }
    Ok((lines, title))
}

fn strip_plantuml_inline_comment(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b == b'\'' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            return raw[..i].trim();
        }
        i += 1;
    }
    raw
}

fn strip_kw_prefix<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    if line.len() <= kw.len() {
        return None;
    }
    let prefix = line.get(..kw.len())?;
    if !prefix.eq_ignore_ascii_case(kw) {
        return None;
    }
    let rest = &line[kw.len()..];
    if rest.chars().next().is_some_and(char::is_whitespace) {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn detect_plantuml_kind(lines: &[String]) -> PlantUmlKind {
    let mut has_class_kw = false;
    let mut has_state_or_comp = false;
    let mut has_seq_kw = false;

    for line in lines {
        let lower = line.to_ascii_lowercase();
        if strip_kw_prefix(line, "class").is_some()
            || strip_kw_prefix(line, "interface").is_some()
            || strip_kw_prefix(line, "abstract").is_some()
            || strip_kw_prefix(line, "enum").is_some()
            || lower.contains("--|>")
            || lower.contains("<|--")
            || lower.contains("..|>")
            || lower.contains("<|..")
            || lower.contains("*--")
            || lower.contains("--*")
            || lower.contains("o--")
            || lower.contains("--o")
        {
            has_class_kw = true;
        }
        if lower.contains("[*]")
            || strip_kw_prefix(line, "state").is_some()
            || strip_kw_prefix(line, "package").is_some()
            || strip_kw_prefix(line, "component").is_some()
            || strip_kw_prefix(line, "cloud").is_some()
            || strip_kw_prefix(line, "node").is_some()
            || strip_kw_prefix(line, "rectangle").is_some()
            || strip_kw_prefix(line, "folder").is_some()
            || strip_kw_prefix(line, "frame").is_some()
            || strip_kw_prefix(line, "storage").is_some()
            || (line.starts_with('[') && line.contains(']'))
        {
            has_state_or_comp = true;
        }
        if strip_kw_prefix(line, "participant").is_some()
            || strip_kw_prefix(line, "actor").is_some()
            || strip_kw_prefix(line, "boundary").is_some()
            || strip_kw_prefix(line, "control").is_some()
            || strip_kw_prefix(line, "entity").is_some()
            || strip_kw_prefix(line, "collections").is_some()
            || lower == "autonumber"
            || strip_kw_prefix(line, "activate").is_some()
            || strip_kw_prefix(line, "deactivate").is_some()
            || strip_kw_prefix(line, "alt").is_some()
            || strip_kw_prefix(line, "opt").is_some()
            || strip_kw_prefix(line, "loop").is_some()
            || strip_kw_prefix(line, "par").is_some()
            || strip_kw_prefix(line, "critical").is_some()
            || strip_kw_prefix(line, "break").is_some()
            || lower.starts_with("note left")
            || lower.starts_with("note right")
            || lower.starts_with("note over")
            || lower.contains("->>")
            || lower.contains("-->>")
        {
            has_seq_kw = true;
        }
    }

    if has_class_kw && !has_seq_kw {
        PlantUmlKind::Class
    } else if has_state_or_comp && !has_seq_kw {
        PlantUmlKind::StateOrComponent
    } else if has_seq_kw {
        PlantUmlKind::Sequence
    } else if has_class_kw {
        PlantUmlKind::Class
    } else {
        PlantUmlKind::StateOrComponent
    }
}

fn strip_trailing_stereotype_and_color(s: &str) -> (String, Option<String>) {
    let mut cur = s.trim().to_string();
    // Remove trailing #color token
    if let Some(hash_idx) = cur.rfind('#') {
        let before = cur[..hash_idx].trim_end();
        let after = &cur[hash_idx + 1..];
        if !before.is_empty()
            && !after.contains(char::is_whitespace)
            && !after.contains('"')
            && (cur.as_bytes()[hash_idx - 1].is_ascii_whitespace() || before.ends_with('>'))
        {
            cur = before.to_string();
        }
    }
    let mut stereo = None;
    if let Some(start) = cur.find("<<") {
        if let Some(rel_end) = cur[start + 2..].find(">>") {
            stereo = Some(cur[start + 2..start + 2 + rel_end].trim().to_string());
            cur = format!(
                "{} {}",
                cur[..start].trim(),
                cur[start + 2 + rel_end + 2..].trim()
            )
            .trim()
            .to_string();
        }
    }
    (cur, stereo)
}

fn parse_alias_spec(rest: &str) -> (String, String, Option<String>) {
    let (cleaned, stereo) = strip_trailing_stereotype_and_color(rest);
    // Check `... as ...` outside quotes:
    // PlantUML puts the alias on the right (`"Display" as id` or `Display as id`),
    // unless the right side is quoted (`id as "Display"`).
    if let Some(as_idx) = find_as_keyword(&cleaned) {
        let lhs = cleaned[..as_idx].trim();
        let rhs = cleaned[as_idx + 4..].trim();
        if rhs.starts_with('"') {
            let id = strip_bracket_or_quotes(lhs);
            let label = strip_bracket_or_quotes(rhs);
            return (id, label, stereo);
        } else {
            let label = strip_bracket_or_quotes(lhs);
            let id = strip_bracket_or_quotes(rhs);
            return (id, label, stereo);
        }
    }
    let label = strip_bracket_or_quotes(&cleaned);
    let id = if cleaned.starts_with('"') || cleaned.starts_with('[') || cleaned.contains(' ') {
        slugify_id(&label)
    } else {
        label.clone()
    };
    (id, label, stereo)
}

fn strip_bracket_or_quotes(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('[') && t.ends_with(']') {
        return t[1..t.len() - 1].trim().to_string();
    }
    if t.len() >= 2 && t.starts_with('(') && t.ends_with(')') {
        return t[1..t.len() - 1].trim().to_string();
    }
    strip_quotes(t)
}

fn find_as_keyword(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace()
            && bytes[i + 1].eq_ignore_ascii_case(&b'a')
            && bytes[i + 2].eq_ignore_ascii_case(&b's')
            && bytes[i + 3].is_ascii_whitespace()
        {
            return Some(i);
        }
        i += 1;
    }
    None
}

// ============================================================================
// Sequence parser
// ============================================================================

fn parse_seq_participant_line(
    line: &str,
) -> Option<(SequenceParticipantKind, String, String, Option<String>)> {
    const KWS: [(&str, SequenceParticipantKind, Option<&str>); 8] = [
        ("participant", SequenceParticipantKind::Participant, None),
        ("actor", SequenceParticipantKind::Actor, None),
        ("database", SequenceParticipantKind::Participant, Some("database")),
        ("queue", SequenceParticipantKind::Participant, Some("queue")),
        ("boundary", SequenceParticipantKind::Participant, Some("boundary")),
        ("control", SequenceParticipantKind::Participant, Some("control")),
        ("entity", SequenceParticipantKind::Participant, Some("entity")),
        ("collections", SequenceParticipantKind::Participant, Some("collections")),
    ];
    for (kw, kind, default_sub) in KWS {
        if let Some(rest) = strip_kw_prefix(line, kw) {
            let (id, label, stereo) = parse_alias_spec(rest);
            let sub = stereo.or_else(|| default_sub.map(str::to_string));
            return Some((kind, id, label, sub));
        }
    }
    None
}

fn normalize_puml_arrow(raw_op: &str) -> String {
    // Strip [#color] inside arrow shafts like `-[#red]>` -> `->`
    let mut out = String::with_capacity(raw_op.len());
    let mut in_bracket = false;
    for ch in raw_op.chars() {
        if ch == '[' {
            in_bracket = true;
        } else if ch == ']' {
            in_bracket = false;
        } else if !in_bracket {
            out.push(ch);
        }
    }
    out
}

fn parse_seq_message_line(line: &str) -> Option<(SequenceMessage, Option<String>, Option<String>)> {
    let (lhs_rhs, label) = match line.find(':') {
        Some(pos) => (line[..pos].trim(), line[pos + 1..].trim().to_string()),
        None => (line.trim(), String::new()),
    };

    // Find arrow token span containing `-` and `<` or `>`
    let bytes = lhs_rhs.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;

    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b == b'<' || b == b'-' {
            let mut j = i;
            let mut has_dash = false;
            let mut has_head = false;
            let mut bracket_depth = 0usize;
            while j < len {
                let c = bytes[j];
                if c == b'[' {
                    bracket_depth += 1;
                    j += 1;
                    continue;
                }
                if c == b']' && bracket_depth > 0 {
                    bracket_depth -= 1;
                    j += 1;
                    continue;
                }
                if bracket_depth > 0 {
                    j += 1;
                    continue;
                }
                if c == b'-' {
                    has_dash = true;
                    j += 1;
                } else if matches!(c, b'>' | b'<' | b'x' | b'o' | b'\\' | b'/') {
                    if c == b'>' || c == b'<' {
                        has_head = true;
                    }
                    j += 1;
                } else {
                    break;
                }
            }
            if has_dash && has_head {
                let raw_lhs = lhs_rhs[..i].trim();
                let raw_op = &lhs_rhs[i..j];
                let mut raw_rhs = lhs_rhs[j..].trim();
                let mut activate_target = None;
                let mut deactivate_source = None;
                if let Some(stripped) = raw_rhs.strip_prefix("++") {
                    activate_target = Some(true);
                    raw_rhs = stripped.trim();
                } else if let Some(stripped) = raw_rhs.strip_prefix("--") {
                    deactivate_source = Some(true);
                    raw_rhs = stripped.trim();
                }
                if let Some(stripped) = raw_rhs.strip_suffix("++") {
                    activate_target = Some(true);
                    raw_rhs = stripped.trim();
                } else if let Some(stripped) = raw_rhs.strip_suffix("--") {
                    deactivate_source = Some(true);
                    raw_rhs = stripped.trim();
                }

                let lhs = strip_quotes(raw_lhs);
                let rhs = strip_quotes(raw_rhs);
                if lhs.is_empty() || rhs.is_empty() {
                    return None;
                }

                let norm = normalize_puml_arrow(raw_op);
                let is_reverse = norm.starts_with('<') && !norm.ends_with('>');
                let (from, to) = if is_reverse { (rhs, lhs) } else { (lhs, rhs) };
                let is_dashed = norm.contains("--");
                let is_async = norm.contains(">>") || norm.contains("<<");
                let is_destroy = norm.ends_with('x');

                let arrow_kind = if is_destroy {
                    SequenceArrowKind::Destroy
                } else if is_dashed {
                    SequenceArrowKind::Reply
                } else if is_async {
                    SequenceArrowKind::Async
                } else {
                    SequenceArrowKind::Sync
                };

                let act_id = if activate_target == Some(true) {
                    Some(to.clone())
                } else {
                    None
                };
                let deact_id = if deactivate_source == Some(true) {
                    Some(from.clone())
                } else {
                    None
                };

                return Some((
                    SequenceMessage {
                        from,
                        to,
                        label,
                        arrow_kind: Some(arrow_kind),
                        dashed: is_dashed.then_some(true),
                        thick: None,
                        tone: None,
                        activate_target,
                        deactivate_source,
                    },
                    act_id,
                    deact_id,
                ));
            }
        }
        i += 1;
    }
    None
}

fn ensure_seq_participant(
    participants: &mut Vec<SequenceParticipant>,
    part_idx: &mut BTreeMap<String, usize>,
    id: &str,
    kind: SequenceParticipantKind,
    label: Option<String>,
    sublabel: Option<String>,
) {
    let key = id.trim();
    if let Some(&idx) = part_idx.get(key) {
        if let Some(lbl) = label {
            participants[idx].label = lbl;
            if kind == SequenceParticipantKind::Actor {
                participants[idx].kind = Some(SequenceParticipantKind::Actor);
            }
        }
        if sublabel.is_some() {
            participants[idx].sublabel = sublabel;
        }
    } else {
        let idx = participants.len();
        part_idx.insert(key.to_string(), idx);
        participants.push(SequenceParticipant {
            id: key.to_string(),
            label: label.unwrap_or_else(|| key.to_string()),
            kind: Some(kind),
            phase_color: None,
            tone: None,
            sublabel,
        });
    }
}

fn parse_plantuml_sequence(
    lines: &[String],
    title: Option<String>,
) -> Result<SequenceDiagram, String> {
    let mut participants: Vec<SequenceParticipant> = Vec::new();
    let mut part_idx: BTreeMap<String, usize> = BTreeMap::new();
    let mut events: Vec<SequenceEvent> = Vec::new();
    let mut autonumber = false;
    let mut block_depth = 0usize;

    let mut idx = 0usize;
    while idx < lines.len() {
        let line = lines[idx].trim();
        let lower = line.to_ascii_lowercase();
        idx += 1;

        if lower == "autonumber" || lower.starts_with("autonumber ") {
            autonumber = true;
            continue;
        }
        if lower.starts_with("==") && lower.ends_with("==") {
            continue;
        }

        if let Some((kind, id, label, sublabel)) = parse_seq_participant_line(line) {
            ensure_seq_participant(
                &mut participants,
                &mut part_idx,
                &id,
                kind,
                Some(label),
                sublabel,
            );
            continue;
        }

        if let Some(rest) = strip_kw_prefix(line, "activate") {
            let id = strip_quotes(rest.split_whitespace().next().unwrap_or(""));
            if !id.is_empty() {
                ensure_seq_participant(
                    &mut participants,
                    &mut part_idx,
                    &id,
                    SequenceParticipantKind::Participant,
                    None,
                    None,
                );
                events.push(SequenceEvent::Activate { participant: id });
            }
            continue;
        }
        if let Some(rest) = strip_kw_prefix(line, "deactivate") {
            let id = strip_quotes(rest.split_whitespace().next().unwrap_or(""));
            if !id.is_empty() {
                ensure_seq_participant(
                    &mut participants,
                    &mut part_idx,
                    &id,
                    SequenceParticipantKind::Participant,
                    None,
                    None,
                );
                events.push(SequenceEvent::Deactivate { participant: id });
            }
            continue;
        }
        if let Some(rest) = strip_kw_prefix(line, "destroy") {
            let id = strip_quotes(rest.split_whitespace().next().unwrap_or(""));
            if !id.is_empty() {
                ensure_seq_participant(
                    &mut participants,
                    &mut part_idx,
                    &id,
                    SequenceParticipantKind::Participant,
                    None,
                    None,
                );
                events.push(SequenceEvent::Deactivate { participant: id });
            }
            continue;
        }

        if lower == "end" {
            if block_depth > 0 {
                block_depth -= 1;
                events.push(SequenceEvent::BlockEnd);
            }
            continue;
        }
        if lower == "else" || strip_kw_prefix(line, "else").is_some() {
            let lbl = strip_kw_prefix(line, "else")
                .map(|s| strip_quotes(s))
                .filter(|s| !s.is_empty());
            events.push(SequenceEvent::BlockElse { label: lbl });
            continue;
        }

        let block_match = [
            ("alt", SequenceBlockKind::Alt),
            ("opt", SequenceBlockKind::Opt),
            ("loop", SequenceBlockKind::Loop),
            ("par", SequenceBlockKind::Par),
            ("critical", SequenceBlockKind::Critical),
            ("break", SequenceBlockKind::Break),
            ("group", SequenceBlockKind::Opt),
        ]
        .into_iter()
        .find_map(|(kw, bk)| {
            if lower == kw {
                Some((bk, None))
            } else {
                strip_kw_prefix(line, kw).map(|r| {
                    let t = strip_quotes(r);
                    (bk, if t.is_empty() { None } else { Some(t) })
                })
            }
        });

        if let Some((block_kind, label)) = block_match {
            block_depth += 1;
            events.push(SequenceEvent::BlockStart(SequenceBlock {
                block_kind,
                label,
            }));
            continue;
        }

        if lower.starts_with("note ") {
            let (header_part, inline_text) = match line.find(':') {
                Some(pos) => (line[..pos].trim(), Some(line[pos + 1..].trim().to_string())),
                None => (line, None),
            };
            let note_text = if let Some(t) = inline_text {
                t
            } else {
                let mut body = Vec::new();
                while idx < lines.len() {
                    let nl = lines[idx].trim();
                    idx += 1;
                    if nl.eq_ignore_ascii_case("end note") || nl.eq_ignore_ascii_case("endnote") {
                        break;
                    }
                    body.push(nl.to_string());
                }
                body.join(" ")
            };

            let hlow = header_part.to_ascii_lowercase();
            let (placement, target_str) = if let Some(r) = strip_kw_prefix(header_part, "note left of") {
                (SequenceNotePlacement::Left, r)
            } else if let Some(r) = strip_kw_prefix(header_part, "note right of") {
                (SequenceNotePlacement::Right, r)
            } else if let Some(r) = strip_kw_prefix(header_part, "note over") {
                (SequenceNotePlacement::Over, r)
            } else if hlow.starts_with("note left") {
                (SequenceNotePlacement::Left, "")
            } else if hlow.starts_with("note right") {
                (SequenceNotePlacement::Right, "")
            } else {
                (SequenceNotePlacement::Over, "")
            };

            let mut targets: Vec<String> = target_str
                .split(',')
                .map(|t| strip_quotes(t.trim()))
                .filter(|t| !t.is_empty())
                .collect();
            if targets.is_empty() {
                if let Some(first) = participants.first() {
                    targets.push(first.id.clone());
                }
            }
            for t in &targets {
                ensure_seq_participant(
                    &mut participants,
                    &mut part_idx,
                    t,
                    SequenceParticipantKind::Participant,
                    None,
                    None,
                );
            }
            if !targets.is_empty() && !note_text.is_empty() {
                events.push(SequenceEvent::Note(SequenceNote {
                    placement,
                    targets,
                    text: note_text,
                }));
            }
            continue;
        }

        if let Some((msg, act_id, deact_id)) = parse_seq_message_line(line) {
            ensure_seq_participant(
                &mut participants,
                &mut part_idx,
                &msg.from,
                SequenceParticipantKind::Participant,
                None,
                None,
            );
            ensure_seq_participant(
                &mut participants,
                &mut part_idx,
                &msg.to,
                SequenceParticipantKind::Participant,
                None,
                None,
            );
            events.push(SequenceEvent::Message(msg));
            if let Some(p) = act_id {
                events.push(SequenceEvent::Activate { participant: p });
            }
            if let Some(p) = deact_id {
                events.push(SequenceEvent::Deactivate { participant: p });
            }
        }
    }

    while block_depth > 0 {
        block_depth -= 1;
        events.push(SequenceEvent::BlockEnd);
    }

    if participants.is_empty() {
        return Err("PlantUML sequence diagram contains zero participants.".to_string());
    }

    Ok(SequenceDiagram {
        kind: "sequence".to_string(),
        id: Some("sequence".to_string()),
        title,
        subtitle: None,
        autonumber,
        participants,
        events,
    })
}

// ============================================================================
// Class diagram parser -> ErDiagram (ErKind::Class)
// ============================================================================

fn parse_class_header(line: &str) -> Option<(String, String, Option<String>, bool)> {
    let is_open = line.ends_with('{');
    let body = line.strip_suffix('{').unwrap_or(line).trim();

    let (kw_sub, rest) = if let Some(r) = strip_kw_prefix(body, "abstract class") {
        (Some("abstract"), r)
    } else if let Some(r) = strip_kw_prefix(body, "abstract") {
        (Some("abstract"), r)
    } else if let Some(r) = strip_kw_prefix(body, "interface") {
        (Some("interface"), r)
    } else if let Some(r) = strip_kw_prefix(body, "enum") {
        (Some("enum"), r)
    } else if let Some(r) = strip_kw_prefix(body, "class") {
        (None, r)
    } else {
        return None;
    };

    let (id, label, stereo) = parse_alias_spec(rest);
    if id.is_empty() {
        return None;
    }
    let subtitle = stereo.or_else(|| kw_sub.map(str::to_string));
    Some((id, label, subtitle, is_open))
}

fn parse_class_member_line(raw: &str) -> Option<ErField> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.starts_with("--")
        || trimmed.starts_with("==")
        || trimmed.starts_with("..")
        || trimmed.starts_with("__")
    {
        return None;
    }

    let cleaned = trimmed
        .replace("{static}", "")
        .replace("{abstract}", "")
        .trim()
        .to_string();
    let (vis, body) = match cleaned.chars().next() {
        Some(ch @ ('+' | '-' | '#' | '~')) => {
            (Some(ch.to_string()), cleaned[ch.len_utf8()..].trim())
        }
        _ => (None, cleaned.as_str()),
    };
    if body.is_empty() {
        return None;
    }

    if let Some(colon_idx) = body.find(':') {
        let name = body[..colon_idx].trim().to_string();
        let ftype = body[colon_idx + 1..].trim().to_string();
        return Some(ErField {
            name,
            field_type: (!ftype.is_empty()).then_some(ftype),
            keys: None,
            visibility: vis,
        });
    }

    let tokens: Vec<&str> = body.split_whitespace().collect();
    if tokens.len() == 2 && !tokens[0].contains('(') && !tokens[1].contains('(') {
        return Some(ErField {
            name: tokens[1].to_string(),
            field_type: Some(tokens[0].to_string()),
            keys: None,
            visibility: vis,
        });
    }

    Some(ErField {
        name: body.to_string(),
        field_type: None,
        keys: None,
        visibility: vis,
    })
}

fn split_endpoint_and_card(raw: &str, card_on_right: bool) -> (String, Option<ErCardinality>) {
    let t = raw.trim();
    if card_on_right {
        if let Some(q_start) = t.find('"') {
            if let Some(rel_end) = t[q_start + 1..].find('"') {
                let id_part = strip_quotes(t[..q_start].trim());
                let card_part = t[q_start + 1..q_start + 1 + rel_end].trim();
                if !id_part.is_empty() {
                    let card = (!card_part.is_empty()).then(|| ErCardinality::parse(card_part));
                    return (id_part, card);
                }
            }
        }
    } else if t.starts_with('"') {
        if let Some(rel_end) = t[1..].find('"') {
            let card_part = t[1..1 + rel_end].trim();
            let id_part = strip_quotes(t[1 + rel_end + 1..].trim());
            if !id_part.is_empty() {
                let card = (!card_part.is_empty()).then(|| ErCardinality::parse(card_part));
                return (id_part, card);
            }
        }
    }
    (strip_quotes(t), None)
}

fn parse_puml_class_relation(line: &str) -> Option<ErRelation> {
    const OPS: [&str; 14] = [
        "<|--", "--|>", "<|..", "..|>", "*--", "--*", "o--", "--o", "-->", "<--", "..>", "<..",
        "--", "..",
    ];
    let (lhs_rhs, lbl_raw) = match line.find(':') {
        Some(pos) => (line[..pos].trim(), Some(line[pos + 1..].trim())),
        None => (line, None),
    };

    for op in OPS {
        if let Some(idx) = lhs_rhs.find(op) {
            let lhs_raw = lhs_rhs[..idx].trim();
            let rhs_raw = lhs_rhs[idx + op.len()..].trim();
            let (lhs, lhs_card) = split_endpoint_and_card(lhs_raw, true);
            let (rhs, rhs_card) = split_endpoint_and_card(rhs_raw, false);
            if lhs.is_empty() || rhs.is_empty() {
                continue;
            }
            let label = lbl_raw.map(strip_quotes).filter(|s| !s.is_empty());

            let rel = match op {
                "<|--" | "<|.." => ErRelation {
                    from: rhs,
                    to: lhs,
                    label,
                    from_card: rhs_card,
                    to_card: lhs_card,
                    dashed: Some(op == "<|.."),
                    kind: Some(if op == "<|.." {
                        ErRelationKind::Implements
                    } else {
                        ErRelationKind::Extends
                    }),
                },
                "--|>" | "..|>" => ErRelation {
                    from: lhs,
                    to: rhs,
                    label,
                    from_card: lhs_card,
                    to_card: rhs_card,
                    dashed: Some(op == "..|>"),
                    kind: Some(if op == "..|>" {
                        ErRelationKind::Implements
                    } else {
                        ErRelationKind::Extends
                    }),
                },
                "<--" | "<.." => ErRelation {
                    from: rhs,
                    to: lhs,
                    label,
                    from_card: rhs_card,
                    to_card: lhs_card,
                    dashed: Some(op.contains("..")),
                    kind: Some(ErRelationKind::Association),
                },
                _ => ErRelation {
                    from: lhs,
                    to: rhs,
                    label,
                    from_card: lhs_card,
                    to_card: rhs_card,
                    dashed: Some(op.contains("..")),
                    kind: Some(if op.contains('*') {
                        ErRelationKind::Composition
                    } else if op.contains('o') {
                        ErRelationKind::Aggregation
                    } else {
                        ErRelationKind::Association
                    }),
                },
            };
            return Some(rel);
        }
    }
    None
}

fn ensure_class_entity(
    entities: &mut Vec<ErEntity>,
    ent_idx: &mut BTreeMap<String, usize>,
    id: &str,
    label: Option<String>,
    subtitle: Option<String>,
) -> usize {
    if let Some(&idx) = ent_idx.get(id) {
        if let Some(lbl) = label {
            if !lbl.is_empty() {
                entities[idx].label = lbl;
            }
        }
        if subtitle.is_some() {
            entities[idx].subtitle = subtitle;
        }
        idx
    } else {
        let idx = entities.len();
        ent_idx.insert(id.to_string(), idx);
        entities.push(ErEntity {
            id: id.to_string(),
            label: label.unwrap_or_else(|| id.to_string()),
            subtitle,
            phase_color: None,
            tone: None,
            fields: Vec::new(),
        });
        idx
    }
}

fn parse_plantuml_class(
    lines: &[String],
    title: Option<String>,
    direction: Direction,
) -> Result<ErDiagram, String> {
    let mut entities: Vec<ErEntity> = Vec::new();
    let mut ent_idx: BTreeMap<String, usize> = BTreeMap::new();
    let mut relations: Vec<ErRelation> = Vec::new();
    let mut open_cls: Option<usize> = None;

    for line in lines {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();

        if let Some(cls_idx) = open_cls {
            if trimmed == "}" {
                open_cls = None;
                continue;
            }
            if let Some(field) = parse_class_member_line(trimmed) {
                entities[cls_idx].fields.push(field);
            }
            continue;
        }

        if trimmed == "}" {
            continue;
        }
        if (strip_kw_prefix(trimmed, "package").is_some()
            || strip_kw_prefix(trimmed, "namespace").is_some()
            || lower.starts_with("together"))
            && trimmed.ends_with('{')
        {
            continue;
        }

        if let Some((id, label, subtitle, is_open)) = parse_class_header(trimmed) {
            let idx = ensure_class_entity(&mut entities, &mut ent_idx, &id, Some(label), subtitle);
            if is_open {
                open_cls = Some(idx);
            }
            continue;
        }

        if let Some(rel) = parse_puml_class_relation(trimmed) {
            ensure_class_entity(&mut entities, &mut ent_idx, &rel.from, None, None);
            ensure_class_entity(&mut entities, &mut ent_idx, &rel.to, None, None);
            relations.push(rel);
            continue;
        }

        if let Some(colon_idx) = trimmed.find(':') {
            let lhs = strip_quotes(trimmed[..colon_idx].trim());
            let rhs = trimmed[colon_idx + 1..].trim();
            if !lhs.is_empty() && !lhs.contains(' ') && !rhs.is_empty() {
                let idx = ensure_class_entity(&mut entities, &mut ent_idx, &lhs, None, None);
                if let Some(field) = parse_class_member_line(rhs) {
                    entities[idx].fields.push(field);
                }
            }
        }
    }

    if entities.is_empty() {
        return Err("PlantUML class diagram contains zero classes.".to_string());
    }

    Ok(ErDiagram {
        kind: ErKind::Class,
        id: Some("class".to_string()),
        title,
        subtitle: None,
        direction: Some(direction),
        mode: Some(ErKind::Class),
        entities,
        relations,
    })
}

// ============================================================================
// State / Component parser -> EditorialSection
// ============================================================================

fn map_puml_component_shape(kw: &str) -> EditorialNodeShape {
    match kw.to_ascii_lowercase().as_str() {
        "database" | "storage" => EditorialNodeShape::Database,
        "queue" => EditorialNodeShape::Queue,
        "actor" => EditorialNodeShape::Person,
        "cloud" => EditorialNodeShape::External,
        "component" | "artifact" | "card" => EditorialNodeShape::Subroutine,
        "interface" | "usecase" => EditorialNodeShape::Circle,
        _ => EditorialNodeShape::Box,
    }
}

fn normalize_state_edge_op(raw: &str) -> Option<(bool, bool, bool)> {
    // Returns (is_reverse, is_bidirectional, is_dashed)
    let norm = normalize_puml_arrow(raw)
        .replace("left", "")
        .replace("right", "")
        .replace("up", "")
        .replace("down", "");
    if !norm.contains('-') && !norm.contains('.') {
        return None;
    }
    let has_left = norm.starts_with('<');
    let has_right = norm.ends_with('>');
    let is_dashed = norm.contains('.');
    if !has_left && !has_right && norm != "--" && norm != ".." {
        return None;
    }
    Some((has_left && !has_right, has_left && has_right, is_dashed))
}

fn parse_state_component_edge(line: &str) -> Option<(String, String, Option<String>, bool, bool)> {
    let (lhs_rhs, label) = match line.find(':') {
        Some(pos) => (
            line[..pos].trim(),
            Some(strip_quotes(line[pos + 1..].trim())).filter(|s| !s.is_empty()),
        ),
        None => (line, None),
    };

    // Match arrow operators (with optional directional keywords like -right-> or -[dashed]->)
    let bytes = lhs_rhs.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    let mut bracket: Option<u8> = None;

    while i < len {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if let Some(br) = bracket {
            if (br == b'[' && b == b']') || (br == b'(' && b == b')') {
                bracket = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b == b'[' || b == b'(' {
            bracket = Some(b);
            i += 1;
            continue;
        }
        if matches!(b, b'-' | b'.' | b'<') {
            let mut j = i;
            let mut br_depth = 0usize;
            while j < len {
                let c = bytes[j];
                if c == b'[' {
                    br_depth += 1;
                    j += 1;
                    continue;
                }
                if c == b']' && br_depth > 0 {
                    br_depth -= 1;
                    j += 1;
                    continue;
                }
                if br_depth > 0
                    || matches!(c, b'-' | b'.' | b'<' | b'>')
                    || c.is_ascii_alphabetic()
                {
                    if c.is_ascii_alphabetic() && j == i {
                        break;
                    }
                    j += 1;
                } else {
                    break;
                }
            }
            if j > i + 1 {
                let op_slice = &lhs_rhs[i..j];
                if let Some((is_rev, is_bidir, is_dashed)) = normalize_state_edge_op(op_slice) {
                    let lhs = lhs_rhs[..i].trim().to_string();
                    let rhs = lhs_rhs[j..].trim().to_string();
                    if !lhs.is_empty() && !rhs.is_empty() {
                        let (from, to) = if is_rev { (rhs, lhs) } else { (lhs, rhs) };
                        return Some((from, to, label, is_dashed, is_bidir));
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn ensure_state_endpoint(
    nodes: &mut Vec<EditorialNode>,
    node_idx: &mut BTreeMap<String, usize>,
    raw: &str,
    zone: Option<String>,
    explicit_label: Option<String>,
    shape: Option<EditorialNodeShape>,
) -> String {
    let clean = raw.trim();
    let is_bracketed = clean.starts_with('[') && clean.ends_with(']');
    let is_paren = clean.starts_with('(') && clean.ends_with(')');
    let display = strip_bracket_or_quotes(clean);
    let id = if is_bracketed || is_paren || clean.starts_with('"') || clean.contains(' ') {
        slugify_id(&display)
    } else {
        display.clone()
    };
    let inferred_shape = shape.or_else(|| {
        if is_bracketed {
            Some(EditorialNodeShape::Subroutine)
        } else if is_paren {
            Some(EditorialNodeShape::Circle)
        } else {
            None
        }
    });

    if let Some(&idx) = node_idx.get(&id) {
        if let Some(lbl) = explicit_label {
            if !lbl.is_empty() {
                nodes[idx].label = lbl;
            }
        } else if is_bracketed || is_paren {
            nodes[idx].label = display;
        }
        if nodes[idx].shape.is_none() {
            nodes[idx].shape = inferred_shape;
        }
        if nodes[idx].zone.is_none() {
            nodes[idx].zone = zone;
        }
    } else {
        let idx = nodes.len();
        node_idx.insert(id.clone(), idx);
        nodes.push(EditorialNode {
            id: id.clone(),
            label: explicit_label.unwrap_or(display),
            shape: inferred_shape,
            zone,
            ..Default::default()
        });
    }
    id
}

fn parse_plantuml_state_or_component(
    lines: &[String],
    title: Option<String>,
    initial_dir: Direction,
) -> Result<EditorialSection, String> {
    let mut nodes: Vec<EditorialNode> = Vec::new();
    let mut node_idx: BTreeMap<String, usize> = BTreeMap::new();
    let mut edges: Vec<EditorialEdge> = Vec::new();
    let mut zone_stack: Vec<String> = Vec::new();
    let mut direction = initial_dir;

    let current_zone = |stack: &[String]| -> Option<String> {
        if stack.is_empty() {
            None
        } else {
            Some(stack.join(" / "))
        }
    };

    let decl_kws = [
        "state",
        "package",
        "node",
        "rectangle",
        "database",
        "cloud",
        "component",
        "actor",
        "folder",
        "frame",
        "queue",
        "storage",
        "interface",
        "usecase",
    ];

    let mut i = 0usize;
    while i < lines.len() {
        let line = lines[i].trim();
        let lower = line.to_ascii_lowercase();
        i += 1;

        if lower == "left to right direction" {
            direction = Direction::LR;
            continue;
        }
        if lower == "top to bottom direction" {
            direction = Direction::TD;
            continue;
        }
        if lower == "}" {
            zone_stack.pop();
            continue;
        }
        if lower.starts_with("note ") {
            if !line.contains(':') {
                while i < lines.len() {
                    let nl = lines[i].trim();
                    i += 1;
                    if nl.eq_ignore_ascii_case("end note") || nl.eq_ignore_ascii_case("endnote") {
                        break;
                    }
                }
            }
            continue;
        }

        // Check container / element declaration keyword
        let mut matched_decl = false;
        for kw in decl_kws {
            if let Some(rest) = strip_kw_prefix(line, kw) {
                matched_decl = true;
                let is_container = rest.ends_with('{');
                let body = rest.strip_suffix('{').unwrap_or(rest).trim();
                let (id, label, _stereo) = parse_alias_spec(body);
                if is_container {
                    zone_stack.push(if label.is_empty() { id } else { label });
                } else if !id.is_empty() {
                    let shape = Some(map_puml_component_shape(kw));
                    let z = current_zone(&zone_stack);
                    ensure_state_endpoint(&mut nodes, &mut node_idx, &id, z, Some(label), shape);
                }
                break;
            }
        }
        if matched_decl {
            continue;
        }

        // Edge line (including [*] --> A and A --> [*])
        if let Some((from_raw, to_raw, label, is_dashed, is_bidir)) =
            parse_state_component_edge(line)
        {
            let z = current_zone(&zone_stack);
            if from_raw == "[*]" && to_raw != "[*]" {
                let to_id =
                    ensure_state_endpoint(&mut nodes, &mut node_idx, &to_raw, z, None, None);
                if let Some(&idx) = node_idx.get(&to_id) {
                    nodes[idx].start = Some(true);
                }
                continue;
            }
            if to_raw == "[*]" && from_raw != "[*]" {
                let from_id =
                    ensure_state_endpoint(&mut nodes, &mut node_idx, &from_raw, z, None, None);
                if let Some(&idx) = node_idx.get(&from_id) {
                    nodes[idx].end = Some(true);
                }
                continue;
            }
            let from =
                ensure_state_endpoint(&mut nodes, &mut node_idx, &from_raw, z.clone(), None, None);
            let to = ensure_state_endpoint(&mut nodes, &mut node_idx, &to_raw, z, None, None);
            edges.push(EditorialEdge {
                from,
                to,
                label,
                dashed: is_dashed.then_some(true),
                bidirectional: is_bidir.then_some(true),
                ..Default::default()
            });
            continue;
        }

        // State description: `stateId : description`
        if let Some(colon_idx) = line.find(':') {
            let lhs = line[..colon_idx].trim();
            let rhs = strip_quotes(line[colon_idx + 1..].trim());
            if !lhs.is_empty() && !lhs.contains(' ') && !rhs.is_empty() {
                let z = current_zone(&zone_stack);
                let id = ensure_state_endpoint(&mut nodes, &mut node_idx, lhs, z, None, None);
                if let Some(&idx) = node_idx.get(&id) {
                    if nodes[idx].sublabel.is_none() {
                        nodes[idx].sublabel = Some(rhs);
                    } else {
                        let prev = nodes[idx].sublabel.take().unwrap();
                        nodes[idx]
                            .sublabel_lines
                            .get_or_insert_with(|| vec![prev])
                            .push(rhs);
                    }
                }
            }
        }
    }

    if nodes.is_empty() {
        return Err("PlantUML state/component diagram contains zero nodes.".to_string());
    }

    let mut sec = EditorialSection {
        id: "plantuml".to_string(),
        title,
        subtitle: None,
        direction,
        diagram_kind: None,
        nodes,
        edges,
        legend: Vec::new(),
    };
    sec.legend = infer_section_legend(&sec);
    Ok(sec)
}

/// Parse PlantUML source (auto-detecting Sequence, Class, or State/Component).
pub fn parse_plantuml(
    input: &str,
    opts: Option<&MermaidParseOptions>,
) -> Result<DiagramDocument, String> {
    let (lines, parsed_title) = preprocess_plantuml(input)?;
    let title = opts.and_then(|o| o.title.clone()).or(parsed_title);
    let dir = opts.and_then(|o| o.direction).unwrap_or(Direction::LR);

    match detect_plantuml_kind(&lines) {
        PlantUmlKind::Sequence => {
            let seq = parse_plantuml_sequence(&lines, title)?;
            Ok(DiagramDocument::Sequence(seq))
        }
        PlantUmlKind::Class => {
            let er = parse_plantuml_class(&lines, title, dir)?;
            Ok(DiagramDocument::Er(er))
        }
        PlantUmlKind::StateOrComponent => {
            let sec = parse_plantuml_state_or_component(&lines, title, dir)?;
            Ok(DiagramDocument::Section(sec))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::OutputFormat;

    #[test]
    fn parses_plantuml_sequence_diagram() {
        let src = r#"
        @startuml
        title Checkout Flow
        autonumber
        actor Customer as cust
        participant "API Gateway" as gw
        database "Orders DB" as db

        cust ->> gw : POST /checkout
        alt payment authorized
            gw -> db : INSERT order
            db --> gw : order_id
            gw --> cust : 201 Created
        else declined
            gw --> cust : 402 Payment Required
        end
        note right of gw : Idempotency key checked
        @enduml
        "#;

        let doc = parse_plantuml(src, None).expect("parse sequence");
        let DiagramDocument::Sequence(seq) = &doc else {
            panic!("expected Sequence");
        };
        assert_eq!(seq.title.as_deref(), Some("Checkout Flow"));
        assert!(seq.autonumber);
        assert_eq!(seq.participants.len(), 3);
        assert_eq!(seq.participants[0].kind, Some(SequenceParticipantKind::Actor));
        assert_eq!(seq.participants[2].sublabel.as_deref(), Some("database"));
        assert!(seq.events.len() >= 8);

        let svg = doc.render(OutputFormat::Svg, None, None).expect("render seq svg");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Checkout Flow"));
    }

    #[test]
    fn parses_plantuml_class_diagram() {
        let src = r#"
        @startuml
        title Domain Model
        interface Repository {
            +save(entity): void
        }
        abstract class Entity {
            #id: UUID
        }
        class Order {
            +total: Money
            +confirm(): Receipt
        }
        Order --|> Entity : extends
        Order ..|> Repository : implements
        Order "1" *-- "1..*" LineItem : contains
        @enduml
        "#;

        let doc = parse_plantuml(src, None).expect("parse class");
        let DiagramDocument::Er(er) = &doc else {
            panic!("expected Er");
        };
        assert_eq!(er.effective_mode(), ErKind::Class);
        assert_eq!(er.entities.len(), 4);
        assert_eq!(er.relations.len(), 3);
        assert_eq!(er.relations[0].kind, Some(ErRelationKind::Extends));
        assert_eq!(er.relations[1].kind, Some(ErRelationKind::Implements));
        assert_eq!(er.relations[1].dashed, Some(true));
        assert_eq!(er.relations[2].kind, Some(ErRelationKind::Composition));
        assert_eq!(er.relations[2].from_card, Some(ErCardinality::One));
        assert_eq!(er.relations[2].to_card, Some(ErCardinality::OneOrMore));

        let svg = doc.render(OutputFormat::Svg, None, None).expect("render class svg");
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Order"));
    }

    #[test]
    fn parses_plantuml_state_and_component_diagrams() {
        let state_src = r#"
        @startuml
        left to right direction
        state "Draft" as draft
        state "Processing" as proc {
            state "Validating" as val
            state "Charging" as chg
            val --> chg : valid
        }
        [*] --> draft
        draft --> val : submit
        chg --> [*]
        @enduml
        "#;

        let doc = parse_plantuml(state_src, None).expect("parse state");
        let DiagramDocument::Section(sec) = &doc else {
            panic!("expected Section");
        };
        assert_eq!(sec.direction, Direction::LR);
        let draft = sec.nodes.iter().find(|n| n.id == "draft").unwrap();
        assert_eq!(draft.start, Some(true));
        let val = sec.nodes.iter().find(|n| n.id == "val").unwrap();
        assert_eq!(val.zone.as_deref(), Some("Processing"));
        let chg = sec.nodes.iter().find(|n| n.id == "chg").unwrap();
        assert_eq!(chg.end, Some(true));

        let comp_src = r#"
        @startuml
        package "Edge" {
            [Web UI] --> [Auth Proxy] : HTTPS
        }
        database "Users DB" as db
        [Auth Proxy] ..> db : lookup
        @enduml
        "#;
        let cdoc = parse_plantuml(comp_src, None).expect("parse component");
        let DiagramDocument::Section(csec) = &cdoc else {
            panic!("expected Section");
        };
        assert_eq!(csec.nodes.len(), 3);
        assert_eq!(csec.edges.len(), 2);
        assert_eq!(csec.edges[1].dashed, Some(true));
    }

    #[test]
    fn rejects_empty_plantuml() {
        assert!(parse_plantuml("@startuml\n@enduml", None).is_err());
    }

    #[test]
    fn parses_and_renders_plantuml_examples() {
        let seq_src = include_str!("../../../../examples/importers/checkout-seq.puml");
        let seq_doc = parse_plantuml(seq_src, None).expect("parse checkout-seq.puml");
        assert_eq!(seq_doc.family_name(), "sequence");
        let seq_svg = seq_doc
            .render(OutputFormat::Svg, None, None)
            .expect("render seq svg");
        assert!(seq_svg.contains("<svg"));
        assert!(seq_svg.contains("Orders API"));

        let cls_src = include_str!("../../../../examples/importers/domain-class.puml");
        let cls_doc = parse_plantuml(cls_src, None).expect("parse domain-class.puml");
        assert_eq!(cls_doc.family_name(), "er");
        let cls_svg = cls_doc
            .render(OutputFormat::Svg, None, None)
            .expect("render class svg");
        assert!(cls_svg.contains("<svg"));
        assert!(cls_svg.contains("OrderLine"));
    }
}
