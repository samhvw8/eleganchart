use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, collapse_ws, esc_xml, fmt_num, round4, text_width, wrap_text, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{EditorialPhaseColor, EditorialTone, PaletteEntry};
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc, HexPalette};
use crate::parse_util::{
    parse_meta_comment_directives, slugify, strip_quotes, strip_ws_inline_comment,
};
use crate::profiles::{
    resolve_render_options, LayoutDensity, RenderOptions, ResolvedRenderOptions,
};
use crate::svg_util::{next_svg_seq, write_svg_preamble, SvgHeaderSpec};

fn default_sequence_kind() -> String {
    "sequence".to_string()
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Visual role of a sequence lifeline participant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SequenceParticipantKind {
    #[default]
    Participant,
    Actor,
}

/// Participant or actor header in a sequence diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceParticipant {
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<SequenceParticipantKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sublabel: Option<String>,
}

/// Arrow semantics for a sequence message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SequenceArrowKind {
    #[default]
    Sync,
    Async,
    Reply,
    Destroy,
    Thick,
}

/// Structural frame kind for sequence control blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SequenceBlockKind {
    Alt,
    Opt,
    Loop,
    Par,
    Critical,
    Break,
}

impl SequenceBlockKind {
    pub fn as_upper_str(self) -> &'static str {
        match self {
            SequenceBlockKind::Alt => "ALT",
            SequenceBlockKind::Opt => "OPT",
            SequenceBlockKind::Loop => "LOOP",
            SequenceBlockKind::Par => "PAR",
            SequenceBlockKind::Critical => "CRITICAL",
            SequenceBlockKind::Break => "BREAK",
        }
    }
}

/// Note placement relative to one or more lifelines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SequenceNotePlacement {
    Left,
    Right,
    Over,
}

/// Message event between two participants (or a self-call).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceMessage {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrow_kind: Option<SequenceArrowKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dashed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thick: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activate_target: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deactivate_source: Option<bool>,
}

/// Annotation note attached to one or more participants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceNote {
    pub placement: SequenceNotePlacement,
    pub targets: Vec<String>,
    pub text: String,
}

/// Opening header for a sequence control block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceBlock {
    pub block_kind: SequenceBlockKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Ordered timeline event inside a sequence diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SequenceEvent {
    Message(SequenceMessage),
    Note(SequenceNote),
    BlockStart(SequenceBlock),
    BlockElse {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
    },
    BlockEnd,
    #[serde(rename = "activate")]
    Activate {
        participant: String,
    },
    #[serde(rename = "deactivate")]
    Deactivate {
        participant: String,
    },
}

/// Intermediate representation of a sequence diagram.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SequenceDiagram {
    #[serde(default = "default_sequence_kind")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub autonumber: bool,
    pub participants: Vec<SequenceParticipant>,
    pub events: Vec<SequenceEvent>,
}

// ---------------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------------

fn is_seq_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && (b[0].is_ascii_alphabetic() || b[0] == b'_')
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

fn split_keyword_rest<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    if line.len() < kw.len() {
        return None;
    }
    let (head, tail) = line.split_at(kw.len());
    if !head.eq_ignore_ascii_case(kw) {
        return None;
    }
    if tail.is_empty() || tail.starts_with(char::is_whitespace) {
        Some(tail.trim())
    } else {
        None
    }
}

fn parse_participant_decl(clean: &str) -> Option<(SequenceParticipantKind, String, Option<String>)> {
    let (kind, rest) = if let Some(r) = split_keyword_rest(clean, "participant") {
        (SequenceParticipantKind::Participant, r)
    } else if let Some(r) = split_keyword_rest(clean, "actor") {
        (SequenceParticipantKind::Actor, r)
    } else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    let id_end = rest
        .find(char::is_whitespace)
        .unwrap_or(rest.len());
    let id = &rest[..id_end];
    if !is_seq_id(id) {
        return None;
    }
    let after_id = rest[id_end..].trim();
    if after_id.is_empty() {
        return Some((kind, id.to_string(), None));
    }
    let label_rest = split_keyword_rest(after_id, "as")?;
    if label_rest.is_empty() {
        return None;
    }
    Some((kind, id.to_string(), Some(strip_quotes(label_rest))))
}

fn parse_note_line(clean: &str) -> Option<(SequenceNotePlacement, Vec<String>, String)> {
    let rest = split_keyword_rest(clean, "note")?;
    let (placement, after_place) = if let Some(r) = split_keyword_rest(rest, "left") {
        (SequenceNotePlacement::Left, split_keyword_rest(r, "of")?)
    } else if let Some(r) = split_keyword_rest(rest, "right") {
        (SequenceNotePlacement::Right, split_keyword_rest(r, "of")?)
    } else if let Some(r) = split_keyword_rest(rest, "over") {
        (SequenceNotePlacement::Over, r)
    } else {
        return None;
    };
    let (targets_raw, text_raw) = after_place.split_once(':')?;
    let targets: Vec<String> = targets_raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if targets.is_empty() || !targets.iter().all(|t| is_seq_id(t)) {
        return None;
    }
    Some((placement, targets, strip_quotes(text_raw)))
}

fn parse_message_line(clean: &str) -> Option<SequenceMessage> {
    const OPS: &[(&str, SequenceArrowKind, bool, bool)] = &[
        ("-->>", SequenceArrowKind::Reply, true, false),
        ("-->", SequenceArrowKind::Reply, true, false),
        ("--x", SequenceArrowKind::Destroy, true, false),
        ("--)", SequenceArrowKind::Async, true, false),
        ("->>", SequenceArrowKind::Sync, false, false),
        ("==>", SequenceArrowKind::Thick, false, true),
        ("->", SequenceArrowKind::Sync, false, false),
        ("-x", SequenceArrowKind::Destroy, false, false),
        ("-)", SequenceArrowKind::Async, false, false),
    ];

    // Find the earliest arrow operator whose left side is a valid participant ID.
    let mut best: Option<(usize, &str, SequenceArrowKind, bool, bool)> = None;
    for &(op, kind, dashed, thick) in OPS {
        let mut search_from = 0usize;
        while let Some(rel) = clean[search_from..].find(op) {
            let pos = search_from + rel;
            let left = clean[..pos].trim();
            if is_seq_id(left) {
                let replace = match best {
                    None => true,
                    Some((b_pos, b_op, _, _, _)) => {
                        pos < b_pos || (pos == b_pos && op.len() > b_op.len())
                    }
                };
                if replace {
                    best = Some((pos, op, kind, dashed, thick));
                }
                break;
            }
            search_from = pos + 1;
        }
    }

    let (pos, op, kind, dashed, thick) = best?;
    let from = clean[..pos].trim().to_string();
    let after_op = clean[pos + op.len()..].trim_start();
    let (activate_target, deactivate_source, after_mod) = if let Some(rest) = after_op.strip_prefix('+') {
        (Some(true), None, rest.trim_start())
    } else if let Some(rest) = after_op.strip_prefix('-') {
        (None, Some(true), rest.trim_start())
    } else {
        (None, None, after_op)
    };

    let (to_raw, label_raw) = after_mod.split_once(':')?;
    let to = to_raw.trim().to_string();
    if !is_seq_id(&to) {
        return None;
    }

    Some(SequenceMessage {
        from,
        to,
        label: strip_quotes(label_raw),
        arrow_kind: Some(kind),
        dashed: Some(dashed),
        thick: Some(thick),
        tone: if thick {
            Some(EditorialTone::Link)
        } else {
            None
        },
        activate_target,
        deactivate_source,
    })
}

/// Parse a Mermaid `sequenceDiagram` text into a `SequenceDiagram` IR.
pub fn parse_mermaid_sequence(input: &str) -> Result<SequenceDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();

    let mut header_idx: Option<usize> = None;
    let mut directives: Vec<(String, usize)> = Vec::new();
    let mut frontmatter_title: Option<String> = None;
    let mut i = 0usize;

    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" && directives.is_empty() && frontmatter_title.is_none() {
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                let fm_line = lines[i].trim();
                if fm_line == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                if let Some((k, v)) = fm_line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("title") && !v.trim().is_empty() {
                        frontmatter_title = Some(strip_quotes(v));
                    }
                }
                i += 1;
            }
            if !closed {
                return Err("Unclosed YAML frontmatter \"---\" block.".to_string());
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            directives.push((rest.trim().to_string(), i + 1));
            i += 1;
            continue;
        }
        header_idx = Some(i);
        break;
    }

    let Some(h_idx) = header_idx else {
        return Err("Mermaid sequence input is empty (expected sequenceDiagram).".to_string());
    };
    let header = lines[h_idx].trim();
    if !header.eq_ignore_ascii_case("sequencediagram") {
        return Err(format!(
            "Line {}: expected \"sequenceDiagram\" header, got \"{header}\".",
            h_idx + 1
        ));
    }

    let mut participants: Vec<SequenceParticipant> = Vec::new();
    let mut part_idx: BTreeMap<String, usize> = BTreeMap::new();
    let mut events: Vec<SequenceEvent> = Vec::new();
    let mut title_override: Option<String> = frontmatter_title;
    let mut autonumber = false;
    let mut block_depth = 0usize;

    let mut ensure_part =
        |id: &str, kind: SequenceParticipantKind, label: Option<String>| -> usize {
            let key = id.trim();
            if let Some(&idx) = part_idx.get(key) {
                if let Some(lbl) = label {
                    participants[idx].label = lbl;
                    if kind == SequenceParticipantKind::Actor {
                        participants[idx].kind = Some(SequenceParticipantKind::Actor);
                    }
                }
                idx
            } else {
                let idx = participants.len();
                part_idx.insert(key.to_string(), idx);
                participants.push(SequenceParticipant {
                    id: key.to_string(),
                    label: label.unwrap_or_else(|| key.to_string()),
                    kind: Some(kind),
                    phase_color: None,
                    tone: None,
                    sublabel: None,
                });
                idx
            }
        };

    for (offset, raw_line) in lines[h_idx + 1..].iter().enumerate() {
        let line_no = h_idx + 2 + offset;
        let raw = raw_line.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(rest) = raw.strip_prefix("%%") {
            directives.push((rest.trim().to_string(), line_no));
            continue;
        }
        let clean = strip_ws_inline_comment(raw);
        if clean.is_empty() {
            continue;
        }

        if let Some(rest) = split_keyword_rest(clean, "title") {
            let val = rest.strip_prefix(':').unwrap_or(rest).trim();
            if !val.is_empty() {
                title_override = Some(strip_quotes(val));
                continue;
            }
        }
        if clean.eq_ignore_ascii_case("title:") {
            continue;
        }
        if clean.eq_ignore_ascii_case("autonumber") {
            autonumber = true;
            continue;
        }

        if let Some(id_raw) = split_keyword_rest(clean, "activate") {
            let id = id_raw.trim();
            if is_seq_id(id) {
                ensure_part(id, SequenceParticipantKind::Participant, None);
                events.push(SequenceEvent::Activate {
                    participant: id.to_string(),
                });
                continue;
            }
        }
        if let Some(id_raw) = split_keyword_rest(clean, "deactivate") {
            let id = id_raw.trim();
            if is_seq_id(id) {
                ensure_part(id, SequenceParticipantKind::Participant, None);
                events.push(SequenceEvent::Deactivate {
                    participant: id.to_string(),
                });
                continue;
            }
        }

        if let Some((kind, id, label)) = parse_participant_decl(clean) {
            ensure_part(&id, kind, label);
            continue;
        }

        let block_match = [
            ("alt", SequenceBlockKind::Alt),
            ("opt", SequenceBlockKind::Opt),
            ("loop", SequenceBlockKind::Loop),
            ("par", SequenceBlockKind::Par),
            ("critical", SequenceBlockKind::Critical),
            ("break", SequenceBlockKind::Break),
        ]
        .into_iter()
        .find_map(|(kw, bk)| split_keyword_rest(clean, kw).map(|r| (bk, r)));

        if let Some((block_kind, label_raw)) = block_match {
            block_depth += 1;
            let label = if label_raw.is_empty() {
                None
            } else {
                Some(strip_quotes(label_raw))
            };
            events.push(SequenceEvent::BlockStart(SequenceBlock { block_kind, label }));
            continue;
        }

        let divider_match = ["else", "and", "option"]
            .into_iter()
            .find_map(|kw| split_keyword_rest(clean, kw));
        if let Some(label_raw) = divider_match {
            if block_depth == 0 {
                return Err(format!(
                    "Line {line_no}: \"{clean}\" used outside any sequence block."
                ));
            }
            let label = if label_raw.is_empty() {
                None
            } else {
                Some(strip_quotes(label_raw))
            };
            events.push(SequenceEvent::BlockElse { label });
            continue;
        }

        if clean.eq_ignore_ascii_case("end") {
            if block_depth == 0 {
                return Err(format!(
                    "Line {line_no}: unmatched \"end\" outside any sequence block."
                ));
            }
            block_depth -= 1;
            events.push(SequenceEvent::BlockEnd);
            continue;
        }

        if let Some((placement, targets, text)) = parse_note_line(clean) {
            for t in &targets {
                ensure_part(t, SequenceParticipantKind::Participant, None);
            }
            events.push(SequenceEvent::Note(SequenceNote {
                placement,
                targets,
                text,
            }));
            continue;
        }

        if let Some(msg) = parse_message_line(clean) {
            ensure_part(&msg.from, SequenceParticipantKind::Participant, None);
            ensure_part(&msg.to, SequenceParticipantKind::Participant, None);
            events.push(SequenceEvent::Message(msg));
            continue;
        }

        return Err(format!(
            "Line {line_no}: unsupported sequenceDiagram syntax \"{clean}\"."
        ));
    }

    if block_depth > 0 {
        return Err("Unclosed sequence block (missing \"end\").".to_string());
    }

    let meta = parse_meta_comment_directives(&directives, false)?;
    for (id, (color, sublabel)) in meta.phases {
        if let Some(&idx) = part_idx.get(&id) {
            participants[idx].phase_color = Some(color);
            if let Some(sub) = sublabel {
                if participants[idx].sublabel.is_none() {
                    participants[idx].sublabel = Some(sub);
                }
            }
        }
    }

    if participants.is_empty() {
        return Err("sequenceDiagram contains zero participants.".to_string());
    }

    Ok(SequenceDiagram {
        kind: "sequence".to_string(),
        id: Some("sequence".to_string()),
        title: title_override.or(meta.title),
        subtitle: None,
        autonumber,
        participants,
        events,
    })
}

/// Parse a JSON `Value` describing a sequence diagram into `SequenceDiagram`.
pub fn parse_json_sequence(val: &Value) -> Result<SequenceDiagram, String> {
    let mut diagram = SequenceDiagram::deserialize(val)
        .map_err(|e| format!("Invalid JSON sequence diagram: {e}"))?;
    if diagram.kind != "sequence" {
        return Err(format!("Expected JSON diagram kind \"sequence\", got \"{}\".", diagram.kind));
    }
    for (idx, p) in diagram.participants.iter_mut().enumerate() {
        if p.id.trim().is_empty() {
            return Err(format!("JSON sequence diagram: participants[{idx}].id must be a non-empty string."));
        }
        if p.label.trim().is_empty() {
            p.label = p.id.clone();
        }
    }
    Ok(diagram)
}

// ---------------------------------------------------------------------------
// Layout & Geometry
// ---------------------------------------------------------------------------

fn fmt_coord(n: f64) -> String {
    fmt_num(if n.is_finite() { n } else { 0.0 }).to_string()
}

fn palette_of(p: &SequenceParticipant) -> PaletteEntry {
    if let Some(pc) = p.phase_color {
        if matches!(
            p.tone,
            None | Some(EditorialTone::Default) | Some(EditorialTone::Muted)
        ) {
            return phase_palette(pc);
        }
    }
    tone_palette(p.tone.unwrap_or(EditorialTone::Default))
}

fn resolve_message_arrow(msg: &SequenceMessage) -> (SequenceArrowKind, bool, bool, Option<EditorialTone>) {
    let kind = msg.arrow_kind.unwrap_or_else(|| {
        if msg.thick == Some(true) {
            SequenceArrowKind::Thick
        } else if msg.dashed == Some(true) {
            SequenceArrowKind::Reply
        } else {
            SequenceArrowKind::Sync
        }
    });
    let dashed = msg
        .dashed
        .unwrap_or(matches!(kind, SequenceArrowKind::Reply));
    let thick = msg.thick.unwrap_or(kind == SequenceArrowKind::Thick);
    let tone = msg.tone.or_else(|| {
        if thick {
            Some(EditorialTone::Link)
        } else {
            None
        }
    });
    (kind, dashed, thick, tone)
}

struct BoxSpec<'a> {
    participant: &'a SequenceParticipant,
    title_lines: Vec<String>,
    sub_lines: Vec<String>,
    w: f64,
    h: f64,
}

struct BlockDivider {
    y: f64,
    label: Option<String>,
}

struct PlacedBlock {
    block_kind: &'static str,
    label: Option<String>,
    y_start: f64,
    y_end: f64,
    depth: usize,
    dividers: Vec<BlockDivider>,
}

struct PlacedMessage {
    from_idx: usize,
    to_idx: usize,
    from_id: String,
    to_id: String,
    label: String,
    y: f64,
    arrow_kind: SequenceArrowKind,
    dashed: bool,
    thick: bool,
    tone: Option<EditorialTone>,
    pill_w: f64,
}

struct PlacedNote {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    lines: Vec<String>,
}

struct PlacedActivation {
    col_idx: usize,
    y_start: f64,
    y_end: f64,
    depth: usize,
}

struct SequenceLayout<'a> {
    box_specs: Vec<BoxSpec<'a>>,
    col_cx: Vec<f64>,
    top_box_y: f64,
    bot_box_y: f64,
    head_h: f64,
    svg_w: f64,
    svg_h: f64,
    blocks: Vec<PlacedBlock>,
    activations: Vec<PlacedActivation>,
    messages: Vec<PlacedMessage>,
    notes: Vec<PlacedNote>,
}

fn format_message_label(raw: &str, autonumber: bool, seq_num: usize) -> String {
    let clean = collapse_ws(raw);
    if !autonumber {
        clean
    } else if clean.is_empty() {
        format!("{seq_num}")
    } else {
        format!("{seq_num}. {clean}")
    }
}

fn layout_sequence<'a>(
    diagram: &'a SequenceDiagram,
    resolved: &ResolvedRenderOptions,
) -> Result<SequenceLayout<'a>, String> {
    if diagram.participants.is_empty() {
        return Err("Sequence diagram must define at least one participant.".to_string());
    }

    let density = resolved.density;
    let col_min_w: f64 = match density {
        LayoutDensity::Compact => 112.0,
        LayoutDensity::Spacious => 148.0,
        LayoutDensity::Balanced => 132.0,
    };
    let col_gap_pad = match density {
        LayoutDensity::Compact => 30.0,
        LayoutDensity::Spacious => 68.0,
        LayoutDensity::Balanced => 52.0,
    };
    let msg_pad_need = match density {
        LayoutDensity::Compact => 28.0,
        LayoutDensity::Spacious => 56.0,
        LayoutDensity::Balanced => 44.0,
    };
    let row_step_msg = match density {
        LayoutDensity::Compact => 25.0,
        LayoutDensity::Spacious => 42.0,
        LayoutDensity::Balanced => 34.0,
    };
    let row_pre_msg = match density {
        LayoutDensity::Compact => 10.0,
        LayoutDensity::Spacious => 18.0,
        LayoutDensity::Balanced => 14.0,
    };
    let block_start_pad = match density {
        LayoutDensity::Compact => 26.0,
        LayoutDensity::Spacious => 40.0,
        LayoutDensity::Balanced => 34.0,
    };
    let self_step_y = match density {
        LayoutDensity::Compact => 44.0,
        LayoutDensity::Spacious => 64.0,
        LayoutDensity::Balanced => 56.0,
    };
    let margin_x = match density {
        LayoutDensity::Compact => 28.0,
        LayoutDensity::Spacious => 48.0,
        LayoutDensity::Balanced => 40.0,
    };
    let margin_top = match density {
        LayoutDensity::Compact => 20.0,
        LayoutDensity::Spacious => 34.0,
        LayoutDensity::Balanced => 28.0,
    };

    let mut col_index: BTreeMap<&str, usize> = BTreeMap::new();
    for (idx, p) in diagram.participants.iter().enumerate() {
        col_index.insert(p.id.as_str(), idx);
    }

    let title_wrap_cols = if density == LayoutDensity::Compact {
        18
    } else {
        22
    };
    let box_specs: Vec<BoxSpec<'a>> = diagram
        .participants
        .iter()
        .map(|p| {
            let title_lines = wrap_text(&p.label, title_wrap_cols, 2);
            let sub_lines = match p.sublabel.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(sub) => wrap_text(sub, 24, 1),
                None => Vec::new(),
            };
            let max_title_w = title_lines
                .iter()
                .map(|l| text_width(l, 12.5, false, 0.0))
                .fold(0.0_f64, f64::max);
            let max_sub_w = sub_lines
                .first()
                .map(|s| text_width(s, 9.5, false, 0.0) + 18.0)
                .unwrap_or(0.0);
            let actor_pad = if p.kind == Some(SequenceParticipantKind::Actor) {
                18.0
            } else {
                0.0
            };
            let w = ceil4(
                col_min_w
                    .max(max_title_w + 28.0 + actor_pad)
                    .max(max_sub_w + 22.0),
            );
            let h = ceil4(
                22.0 + (title_lines.len() as f64) * 16.0
                    + if sub_lines.is_empty() { 0.0 } else { 22.0 },
            );
            BoxSpec {
                participant: p,
                title_lines,
                sub_lines,
                w,
                h,
            }
        })
        .collect();

    let min_head_h = if density == LayoutDensity::Compact {
        50.0
    } else {
        56.0
    };
    let head_h = box_specs
        .iter()
        .map(|b| b.h)
        .fold(min_head_h, f64::max);

    let col_count = diagram.participants.len();
    let mut gaps: Vec<f64> = (0..col_count.saturating_sub(1))
        .map(|i| ceil4(box_specs[i].w / 2.0 + box_specs[i + 1].w / 2.0 + col_gap_pad))
        .collect();

    // Expand column gaps to fit message pills without touching lifelines
    let mut right_self_pad = 0.0_f64;
    let mut seq_num = 0usize;
    for ev in &diagram.events {
        let SequenceEvent::Message(msg) = ev else {
            continue;
        };
        seq_num += 1;
        let (Some(&fi), Some(&ti)) = (
            col_index.get(msg.from.as_str()),
            col_index.get(msg.to.as_str()),
        ) else {
            continue;
        };
        let clean = format_message_label(&msg.label, diagram.autonumber, seq_num);
        let pill_w = ceil4(text_width(&clean, 10.5, false, 0.0) + 22.0).max(54.0);
        if fi == ti {
            let need_right = ceil4(46.0 + 10.0 + pill_w + 24.0);
            if fi == col_count - 1 {
                right_self_pad = right_self_pad.max(need_right);
            } else {
                gaps[fi] = gaps[fi].max(need_right + 16.0);
            }
            continue;
        }
        let lo = fi.min(ti);
        let hi = fi.max(ti);
        let cur_span: f64 = gaps[lo..hi].iter().sum();
        let need = pill_w + msg_pad_need;
        if cur_span < need {
            let extra = ((need - cur_span) / ((hi - lo) as f64)).ceil();
            for g in &mut gaps[lo..hi] {
                *g = ceil4(*g + extra);
            }
        }
    }

    // Reserve note widths on outer edges and inner columns
    let mut left_note_pad = 0.0_f64;
    let mut right_note_pad = 0.0_f64;
    for ev in &diagram.events {
        let SequenceEvent::Note(note) = ev else {
            continue;
        };
        let indices: Vec<usize> = note
            .targets
            .iter()
            .filter_map(|id| col_index.get(id.as_str()).copied())
            .collect();
        if indices.is_empty() {
            continue;
        }
        let lines = wrap_text(&note.text, 26, 3);
        let max_lw = lines
            .iter()
            .map(|l| text_width(l, 10.0, false, 0.0))
            .fold(0.0_f64, f64::max);
        let nw = ceil4((max_lw + 24.0).max(112.0));
        match note.placement {
            SequenceNotePlacement::Left => {
                if indices[0] == 0 {
                    left_note_pad = left_note_pad.max(nw + 24.0);
                } else {
                    gaps[indices[0] - 1] = gaps[indices[0] - 1].max(ceil4(nw + 40.0));
                }
            }
            SequenceNotePlacement::Right => {
                if indices[0] == col_count - 1 {
                    right_note_pad = right_note_pad.max(nw + 24.0);
                } else {
                    gaps[indices[0]] = gaps[indices[0]].max(ceil4(nw + 40.0));
                }
            }
            SequenceNotePlacement::Over => {
                let min_c = *indices.iter().min().unwrap_or(&0);
                let max_c = *indices.iter().max().unwrap_or(&0);
                if min_c == 0 && max_c == 0 {
                    left_note_pad = left_note_pad.max(ceil4(nw / 2.0 + 12.0));
                }
                if min_c == col_count - 1 && max_c == col_count - 1 {
                    right_note_pad = right_note_pad.max(ceil4(nw / 2.0 + 12.0));
                }
            }
        }
    }

    let first_cx = margin_x + ceil4(box_specs[0].w / 2.0).max(left_note_pad);
    let mut col_cx = Vec::with_capacity(col_count);
    col_cx.push(first_cx);
    for (i, g) in gaps.iter().enumerate() {
        col_cx.push(col_cx[i] + g);
    }

    // Layout vertical timeline rows
    let top_box_y = margin_top;
    let lifeline_top = top_box_y + head_h;
    let mut y = lifeline_top
        + if density == LayoutDensity::Compact {
            20.0
        } else {
            26.0
        };

    let mut block_stack: Vec<PlacedBlock> = Vec::new();
    let mut blocks: Vec<PlacedBlock> = Vec::new();
    let mut act_stacks: Vec<Vec<(f64, usize)>> = vec![Vec::new(); col_count];
    let mut activations: Vec<PlacedActivation> = Vec::new();
    let mut messages: Vec<PlacedMessage> = Vec::new();
    let mut notes: Vec<PlacedNote> = Vec::new();
    let mut msg_counter = 0usize;

    for ev in &diagram.events {
        match ev {
            SequenceEvent::BlockStart(blk) => {
                y += if density == LayoutDensity::Compact {
                    8.0
                } else {
                    12.0
                };
                block_stack.push(PlacedBlock {
                    block_kind: blk.block_kind.as_upper_str(),
                    label: blk.label.clone(),
                    y_start: y,
                    y_end: y + 38.0,
                    depth: block_stack.len(),
                    dividers: Vec::new(),
                });
                y += block_start_pad;
            }
            SequenceEvent::BlockElse { label } => {
                if let Some(top) = block_stack.last_mut() {
                    y += if density == LayoutDensity::Compact {
                        6.0
                    } else {
                        8.0
                    };
                    top.dividers.push(BlockDivider {
                        y,
                        label: label.clone(),
                    });
                    y += if density == LayoutDensity::Compact {
                        24.0
                    } else {
                        28.0
                    };
                }
            }
            SequenceEvent::BlockEnd => {
                if let Some(mut done) = block_stack.pop() {
                    y += if density == LayoutDensity::Compact {
                        8.0
                    } else {
                        10.0
                    };
                    done.y_end = y;
                    blocks.push(done);
                    y += if density == LayoutDensity::Compact {
                        10.0
                    } else {
                        14.0
                    };
                }
            }
            SequenceEvent::Activate { participant } => {
                if let Some(&ci) = col_index.get(participant.as_str()) {
                    let depth = act_stacks[ci].len();
                    act_stacks[ci].push((y.max(lifeline_top + 6.0), depth));
                }
            }
            SequenceEvent::Deactivate { participant } => {
                if let Some(&ci) = col_index.get(participant.as_str()) {
                    if let Some((y_start, depth)) = act_stacks[ci].pop() {
                        activations.push(PlacedActivation {
                            col_idx: ci,
                            y_start,
                            y_end: y.max(y_start + 16.0),
                            depth,
                        });
                    }
                }
            }
            SequenceEvent::Message(msg) => {
                msg_counter += 1;
                let (Some(&fi), Some(&ti)) = (
                    col_index.get(msg.from.as_str()),
                    col_index.get(msg.to.as_str()),
                ) else {
                    continue;
                };
                let clean = format_message_label(&msg.label, diagram.autonumber, msg_counter);
                let pill_w = ceil4(text_width(&clean, 10.5, false, 0.0) + 22.0).max(54.0);
                let (arrow_kind, dashed, thick, tone) = resolve_message_arrow(msg);
                if fi == ti {
                    y += 6.0;
                    if msg.activate_target == Some(true) {
                        let depth = act_stacks[ti].len();
                        act_stacks[ti].push((y, depth));
                    }
                    messages.push(PlacedMessage {
                        from_idx: fi,
                        to_idx: ti,
                        from_id: msg.from.clone(),
                        to_id: msg.to.clone(),
                        label: clean,
                        y,
                        arrow_kind,
                        dashed,
                        thick,
                        tone,
                        pill_w,
                    });
                    y += self_step_y;
                    if msg.deactivate_source == Some(true) {
                        if let Some((y_start, depth)) = act_stacks[fi].pop() {
                            activations.push(PlacedActivation {
                                col_idx: fi,
                                y_start,
                                y_end: y.max(y_start + 16.0),
                                depth,
                            });
                        }
                    }
                } else {
                    y += row_pre_msg;
                    if msg.activate_target == Some(true) {
                        let depth = act_stacks[ti].len();
                        act_stacks[ti].push((y, depth));
                    }
                    messages.push(PlacedMessage {
                        from_idx: fi,
                        to_idx: ti,
                        from_id: msg.from.clone(),
                        to_id: msg.to.clone(),
                        label: clean,
                        y,
                        arrow_kind,
                        dashed,
                        thick,
                        tone,
                        pill_w,
                    });
                    if msg.deactivate_source == Some(true) {
                        if let Some((y_start, depth)) = act_stacks[fi].pop() {
                            activations.push(PlacedActivation {
                                col_idx: fi,
                                y_start,
                                y_end: y.max(y_start + 16.0),
                                depth,
                            });
                        }
                    }
                    y += row_step_msg;
                }
            }
            SequenceEvent::Note(note) => {
                let indices: Vec<usize> = note
                    .targets
                    .iter()
                    .filter_map(|id| col_index.get(id.as_str()).copied())
                    .collect();
                if indices.is_empty() {
                    continue;
                }
                let lines = wrap_text(&note.text, 28, 4);
                let max_lw = lines
                    .iter()
                    .map(|l| text_width(l, 10.0, false, 0.0))
                    .fold(0.0_f64, f64::max);
                let w = ceil4((max_lw + 24.0).max(112.0));
                let h = ceil4((lines.len() as f64) * 14.0 + 14.0);
                let nx = match note.placement {
                    SequenceNotePlacement::Left => round4(col_cx[indices[0]] - w - 16.0),
                    SequenceNotePlacement::Right => round4(col_cx[indices[0]] + 16.0),
                    SequenceNotePlacement::Over => {
                        let min_c = *indices.iter().min().unwrap_or(&0);
                        let max_c = *indices.iter().max().unwrap_or(&0);
                        let mid_x = (col_cx[min_c] + col_cx[max_c]) / 2.0;
                        round4(mid_x - w / 2.0)
                    }
                };
                notes.push(PlacedNote {
                    x: nx,
                    y,
                    w,
                    h,
                    lines,
                });
                y += h + 16.0;
            }
        }
    }

    // Close unclosed blocks gracefully
    while let Some(mut done) = block_stack.pop() {
        y += 8.0;
        done.y_end = y;
        blocks.push(done);
        y += 12.0;
    }

    // Close any open activations before bottom headers
    let act_end_y = y.max(lifeline_top + 18.0);
    for (ci, stack) in act_stacks.into_iter().enumerate() {
        for (y_start, depth) in stack {
            activations.push(PlacedActivation {
                col_idx: ci,
                y_start,
                y_end: act_end_y.max(y_start + 16.0),
                depth,
            });
        }
    }

    let bot_box_y = y + if density == LayoutDensity::Compact {
        12.0
    } else {
        18.0
    };
    let max_box_right = box_specs
        .iter()
        .enumerate()
        .map(|(i, b)| col_cx[i] + b.w / 2.0)
        .fold(0.0_f64, f64::max);
    let max_note_right = notes
        .iter()
        .map(|n| n.x + n.w)
        .fold(0.0_f64, f64::max);
    let max_self_right = col_cx[col_count - 1] + right_self_pad;
    let content_right = ceil4(
        max_box_right
            .max(max_note_right)
            .max(max_self_right)
            .max(col_cx[col_count - 1] + right_note_pad)
            + margin_x,
    );
    let svg_w = content_right.max(720.0);
    let svg_h = ceil4(bot_box_y + head_h + margin_top);

    // Outer-to-inner Z-order for blocks; stable sort preserves document order within same depth
    blocks.sort_by_key(|b| b.depth);
    // Lower depth activation bars draw first, nested bars draw on top
    activations.sort_by_key(|a| a.depth);

    Ok(SequenceLayout {
        box_specs,
        col_cx,
        top_box_y,
        bot_box_y,
        head_h,
        svg_w,
        svg_h,
        blocks,
        activations,
        messages,
        notes,
    })
}

// ---------------------------------------------------------------------------
// SVG Renderer
// ---------------------------------------------------------------------------

fn message_colors(tone: Option<EditorialTone>, m_prefix: &str, is_async: bool) -> (&'static str, String, &'static str, &'static str, &'static str) {
    let suffix = match tone {
        Some(EditorialTone::Focal) => "-focal",
        Some(EditorialTone::Link) => "-link",
        Some(EditorialTone::Warn) => "-warn",
        Some(EditorialTone::Closed) => "-closed",
        _ => "",
    };
    let stroke = match tone {
        Some(EditorialTone::Focal) => "var(--sc-tone-focal-stroke)",
        Some(EditorialTone::Link) => "var(--sc-tone-link-stroke)",
        Some(EditorialTone::Warn) => "var(--sc-tone-warn-stroke)",
        Some(EditorialTone::Closed) => "var(--sc-tone-closed-stroke)",
        _ => "var(--sc-edge)",
    };
    let marker = if is_async {
        format!("{m_prefix}arrow-open{suffix}")
    } else {
        format!("{m_prefix}arrow{suffix}")
    };
    let (pill_bg, pill_border, pill_text) = match tone {
        Some(t @ (EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link | EditorialTone::Closed)) => {
            let p = tone_palette(t);
            (p.pill_fill, p.stroke, p.text)
        }
        _ => ("var(--sc-pill-bg)", "var(--sc-pill-border)", "var(--sc-pill-text)"),
    };
    (stroke, marker, pill_bg, pill_border, pill_text)
}

fn has_active_bar_at(activations: &[PlacedActivation], col_idx: usize, y: f64) -> bool {
    activations
        .iter()
        .any(|a| a.col_idx == col_idx && y >= a.y_start && y <= a.y_end)
}

/// Render a `SequenceDiagram` into a self-contained editorial SVG (`BuiltSvg`).
pub fn render_sequence_svg(
    diagram: &SequenceDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_sequence(diagram, &resolved)?;

    let seq_idx = next_svg_seq();
    let slug = {
        let s = slugify(diagram.id.as_deref().unwrap_or("sequence"), "sequence");
        if !s.as_bytes()[0].is_ascii_alphabetic() {
            format!("seq-{s}")
        } else {
            s
        }
    };
    let root_id = format!("{slug}-{seq_idx}-svg");
    let title_id = format!("{slug}-{seq_idx}-title");
    let desc_id = format!("{slug}-{seq_idx}-desc");
    let m_prefix = format!("{slug}-{seq_idx}-");

    let w_s = fmt_coord(layout.svg_w);
    let h_s = fmt_coord(layout.svg_h);

    let css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let mut out = String::with_capacity(8192);
    write_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: true,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: if layout.svg_w.is_finite() { layout.svg_w } else { 0.0 },
            height: if layout.svg_h.is_finite() { layout.svg_h } else { 0.0 },
            extra_style: None,
            title: diagram
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Sequence diagram"),
            desc: diagram
                .subtitle
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or("Editorial sequence diagram rendered deterministically."),
            css: &css,
        },
    );
    let _ = writeln!(
        out,
        "  <pattern id=\"{m_prefix}grid\" width=\"20\" height=\"20\" patternUnits=\"userSpaceOnUse\"><circle cx=\"1\" cy=\"1\" r=\"0.85\" fill=\"var(--sc-grid)\" opacity=\"0.45\"/></pattern>"
    );
    let _ = writeln!(
        out,
        "  <filter id=\"{m_prefix}shadow\" x=\"-6%\" y=\"-8%\" width=\"112%\" height=\"122%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2.2\" flood-color=\"#000000\" flood-opacity=\"0.10\"/></filter>"
    );

    for (suffix, color) in [
        ("", "var(--sc-arrow)"),
        ("-link", "var(--sc-tone-link-stroke)"),
        ("-focal", "var(--sc-tone-focal-stroke)"),
        ("-warn", "var(--sc-tone-warn-stroke)"),
        ("-closed", "var(--sc-tone-closed-stroke)"),
    ] {
        let _ = writeln!(
            out,
            "  <marker id=\"{m_prefix}arrow{suffix}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polygon points=\"0 0.5, 8.5 3.5, 0 6.5, 2 3.5\" fill=\"{color}\"/></marker>"
        );
        let _ = writeln!(
            out,
            "  <marker id=\"{m_prefix}arrow-open{suffix}\" markerWidth=\"9\" markerHeight=\"7\" refX=\"7.5\" refY=\"3.5\" orient=\"auto\"><polyline points=\"0.5 0.5, 8 3.5, 0.5 6.5\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></marker>"
        );
    }

    // Scoped clipPaths for participant accent strips (top clone=0, bottom clone=1)
    for (i, spec) in layout.box_specs.iter().enumerate() {
        let bx = round4(layout.col_cx[i] - spec.w / 2.0);
        for (clone_idx, by) in [(0usize, layout.top_box_y), (1usize, layout.bot_box_y)] {
            let _ = writeln!(
                out,
                "  <clipPath id=\"{m_prefix}pclip-{i}-{clone_idx}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\"/></clipPath>",
                fmt_coord(bx),
                fmt_coord(by),
                fmt_coord(spec.w),
                fmt_coord(layout.head_h)
            );
        }
    }
    let _ = writeln!(out, "</defs>");

    let _ = writeln!(
        out,
        "<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>"
    );
    let _ = writeln!(
        out,
        "<rect width=\"{w_s}\" height=\"{h_s}\" fill=\"url(#{m_prefix}grid)\"/>"
    );

    // 1. Structural block frames (outer -> inner Z-order)
    let col_count = layout.box_specs.len();
    let frame_left_base = (layout.col_cx[0] - layout.box_specs[0].w / 2.0 - 16.0).max(20.0);
    let frame_right_base = (layout.col_cx[col_count - 1]
        + layout.box_specs[col_count - 1].w / 2.0
        + 16.0)
        .min(layout.svg_w - 20.0);

    for b in &layout.blocks {
        let bx = frame_left_base + (b.depth as f64) * 12.0;
        let bw = (frame_right_base - (b.depth as f64) * 12.0 - bx).max(120.0);
        let bh = (b.y_end - b.y_start).max(36.0);
        let (bg_fill, bg_op, sw) = if b.depth > 0 {
            ("var(--sc-paper)", " fill-opacity=\"0.72\"", "1.15")
        } else {
            ("var(--sc-zone-fill)", "", "1")
        };
        let _ = writeln!(
            out,
            "<g class=\"seq-block\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{bg_fill}\"{bg_op} stroke=\"var(--sc-zone-stroke)\" stroke-width=\"{sw}\"/>",
            fmt_coord(bx),
            fmt_coord(b.y_start),
            fmt_coord(bw),
            fmt_coord(bh),
        );
        for d in &b.dividers {
            let _ = writeln!(
                out,
                "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\" stroke-dasharray=\"4,3\"/>",
                fmt_coord(bx),
                fmt_coord(d.y),
                fmt_coord(bx + bw),
                fmt_coord(d.y),
            );
        }
        let _ = writeln!(out, "</g>");
    }

    // 2. Vertical lifelines
    let life_y1 = fmt_coord(layout.top_box_y + layout.head_h);
    let life_y2 = fmt_coord(layout.bot_box_y);
    for &cx in &layout.col_cx {
        let cxs = fmt_coord(cx);
        let _ = writeln!(
            out,
            "<line x1=\"{cxs}\" y1=\"{life_y1}\" x2=\"{cxs}\" y2=\"{life_y2}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1.5\" stroke-dasharray=\"5,4\"/>"
        );
    }

    // 3. Activation bars on lifelines
    for act in &layout.activations {
        let pal = palette_of(layout.box_specs[act.col_idx].participant);
        let act_w = 10.0;
        let ax = round4(layout.col_cx[act.col_idx] - act_w / 2.0 + (act.depth as f64) * 5.0);
        let ah = (act.y_end - act.y_start).max(14.0);
        let _ = writeln!(
            out,
            "<rect class=\"seq-activation\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"3\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.2\"/>",
            fmt_coord(ax),
            fmt_coord(act.y_start),
            fmt_coord(act_w),
            fmt_coord(ah),
            pal.pill_fill,
            pal.stroke
        );
    }

    // 4. Block badges & condition labels painted ABOVE lifelines
    for b in &layout.blocks {
        let bx = frame_left_base + (b.depth as f64) * 12.0;
        let kw = ceil4(text_width(b.block_kind, 8.0, true, 0.1) + 14.0);
        let _ = writeln!(out, "<g class=\"seq-block-labels\">");
        let _ = writeln!(
            out,
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"18\" rx=\"6\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-zone-stroke)\" stroke-width=\"1\"/>",
            fmt_coord(bx),
            fmt_coord(b.y_start),
            fmt_coord(kw),
        );
        let _ = writeln!(
            out,
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"8\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\" letter-spacing=\"0.08em\">{}</text>",
            fmt_coord(bx + round4(kw / 2.0)),
            fmt_coord(b.y_start + 9.0),
            esc_xml(b.block_kind),
        );
        let mut emit_cond_badge = |lbl: &str, cx: f64, cy: f64, font_sz: f64| {
            let cond_text = format!("[{lbl}]");
            let cw = ceil4(text_width(&cond_text, font_sz, true, 0.0) + 14.0);
            let _ = writeln!(
                out,
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"5\" fill=\"var(--sc-paper)\" fill-opacity=\"0.96\" stroke=\"var(--sc-zone-stroke)\" stroke-opacity=\"0.55\" stroke-width=\"0.7\"/>\n  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"{}\" font-weight=\"600\" font-family=\"{FONT_MONO}\" dominant-baseline=\"central\">{}</text>",
                fmt_coord(cx), fmt_coord(cy), fmt_coord(cw), fmt_coord(cx + 7.0), fmt_coord(cy + 8.0), fmt_coord(font_sz), esc_xml(&cond_text),
            );
        };
        if let Some(ref lbl) = b.label {
            emit_cond_badge(lbl, bx + kw + 6.0, b.y_start + 2.0, 10.0);
        }
        for d in &b.dividers {
            if let Some(ref lbl) = d.label {
                emit_cond_badge(lbl, bx + 10.0, d.y + 4.0, 9.5);
            }
        }
        let _ = writeln!(out, "</g>");
    }

    // 5. Notes
    for note in &layout.notes {
        let _ = writeln!(
            out,
            "<g class=\"seq-note\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"var(--sc-tone-warn-fill)\" stroke=\"var(--sc-tone-warn-stroke)\" stroke-width=\"1.1\"/>",
            fmt_coord(note.x),
            fmt_coord(note.y),
            fmt_coord(note.w),
            fmt_coord(note.h),
        );
        let mut ny = note.y + 15.0;
        let tx = fmt_coord(note.x + round4(note.w / 2.0));
        for line in &note.lines {
            let _ = writeln!(
                out,
                "  <text x=\"{tx}\" y=\"{}\" fill=\"var(--sc-tone-warn-text)\" font-size=\"10\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
                fmt_coord(ny),
                esc_xml(line),
            );
            ny += 14.0;
        }
        let _ = writeln!(out, "</g>");
    }

    // 6. Messages + semantic pill labels
    for m in &layout.messages {
        let is_async = m.arrow_kind == SequenceArrowKind::Async;
        let is_destroy = m.arrow_kind == SequenceArrowKind::Destroy;
        let (stroke, marker, pill_bg, pill_border, pill_text) =
            message_colors(m.tone, &m_prefix, is_async);
        let sw = if m.thick { "2.1" } else { "1.5" };
        let dash = if m.dashed {
            " stroke-dasharray=\"5,4\""
        } else {
            ""
        };
        let marker_attr = if is_destroy {
            String::new()
        } else {
            format!(" marker-end=\"url(#{marker})\"")
        };
        let from_esc = esc_xml(&m.from_id);
        let to_esc = esc_xml(&m.to_id);

        if m.from_idx == m.to_idx {
            let cx = layout.col_cx[m.from_idx];
            let loop_w = 46.0;
            let loop_h = 30.0;
            let x_end = if is_destroy { cx + 6.0 } else { cx + 2.0 };
            let d = format!(
                "M {cx_s} {y0} L {r10} {y0} Q {r} {y0} {r} {y10} L {r} {yh10} Q {r} {yh} {r10} {yh} L {xe} {yh}",
                cx_s = fmt_coord(cx),
                y0 = fmt_coord(m.y),
                r10 = fmt_coord(cx + loop_w - 10.0),
                r = fmt_coord(cx + loop_w),
                y10 = fmt_coord(m.y + 10.0),
                yh10 = fmt_coord(m.y + loop_h - 10.0),
                yh = fmt_coord(m.y + loop_h),
                xe = fmt_coord(x_end),
            );
            let _ = write!(
                out,
                "<g class=\"edge\" data-from=\"{from_esc}\" data-to=\"{to_esc}\"><path d=\"{d}\" fill=\"none\" stroke=\"var(--sc-paper)\" stroke-width=\"5\"/><path class=\"edge-stroke\" d=\"{d}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{sw}\"{dash}{marker_attr}/>"
            );
            if is_destroy {
                let (dx, dy) = (cx + 6.0, m.y + loop_h);
                let _ = write!(
                    out,
                    "<path d=\"M {} {} L {} {} M {} {} L {} {}\" stroke=\"{stroke}\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
                    fmt_coord(dx - 5.0), fmt_coord(dy - 5.0), fmt_coord(dx + 5.0), fmt_coord(dy + 5.0),
                    fmt_coord(dx + 5.0), fmt_coord(dy - 5.0), fmt_coord(dx - 5.0), fmt_coord(dy + 5.0),
                );
            }
            let _ = writeln!(out, "</g>");
            if !m.label.is_empty() {
                let px = round4(cx + loop_w + 10.0);
                let py = round4(m.y + loop_h / 2.0 - 11.0);
                let _ = writeln!(
                    out,
                    "<g class=\"edge-label\" data-from=\"{from_esc}\" data-to=\"{to_esc}\"><rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"22\" rx=\"11\" fill=\"{pill_bg}\" stroke=\"{pill_border}\" stroke-width=\"1\"/><text x=\"{}\" y=\"{}\" fill=\"{pill_text}\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text></g>",
                    fmt_coord(px),
                    fmt_coord(py),
                    fmt_coord(m.pill_w),
                    fmt_coord(px + round4(m.pill_w / 2.0)),
                    fmt_coord(py + 11.0),
                    esc_xml(&m.label),
                );
            }
            continue;
        }

        let dir_sign = if m.to_idx > m.from_idx { -1.0 } else { 1.0 };
        let from_off = if has_active_bar_at(&layout.activations, m.from_idx, m.y) {
            if m.to_idx > m.from_idx { 5.0 } else { -5.0 }
        } else {
            0.0
        };
        let to_pad = if is_destroy {
            if has_active_bar_at(&layout.activations, m.to_idx, m.y) { 8.0 } else { 5.0 }
        } else if has_active_bar_at(&layout.activations, m.to_idx, m.y) {
            6.0
        } else {
            2.0
        };
        let x1 = layout.col_cx[m.from_idx] + from_off;
        let x2 = layout.col_cx[m.to_idx] + dir_sign * to_pad;
        let y_s = fmt_coord(m.y);
        let x1_s = fmt_coord(x1);
        let x2_s = fmt_coord(x2);

        let _ = write!(
            out,
            "<g class=\"edge\" data-from=\"{from_esc}\" data-to=\"{to_esc}\"><line x1=\"{x1_s}\" y1=\"{y_s}\" x2=\"{x2_s}\" y2=\"{y_s}\" stroke=\"var(--sc-paper)\" stroke-width=\"5\"/><line class=\"edge-stroke\" x1=\"{x1_s}\" y1=\"{y_s}\" x2=\"{x2_s}\" y2=\"{y_s}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"{dash}{marker_attr}/>"
        );
        if is_destroy {
            let cx_x = layout.col_cx[m.to_idx];
            let _ = write!(
                out,
                "<path d=\"M {} {} L {} {} M {} {} L {} {}\" stroke=\"{stroke}\" stroke-width=\"2\" stroke-linecap=\"round\"/>",
                fmt_coord(cx_x - 5.0), fmt_coord(m.y - 5.0), fmt_coord(cx_x + 5.0), fmt_coord(m.y + 5.0),
                fmt_coord(cx_x + 5.0), fmt_coord(m.y - 5.0), fmt_coord(cx_x - 5.0), fmt_coord(m.y + 5.0),
            );
        }
        let _ = writeln!(out, "</g>");

        if !m.label.is_empty() {
            let mid_x = round4((x1 + x2) / 2.0);
            let px = round4(mid_x - m.pill_w / 2.0);
            let py = round4(m.y - 11.0);
            let _ = writeln!(
                out,
                "<g class=\"edge-label\" data-from=\"{from_esc}\" data-to=\"{to_esc}\"><rect class=\"pill-bg\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"22\" rx=\"11\" fill=\"{pill_bg}\" stroke=\"{pill_border}\" stroke-width=\"1\"/><text x=\"{}\" y=\"{y_s}\" fill=\"{pill_text}\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text></g>",
                fmt_coord(px),
                fmt_coord(py),
                fmt_coord(m.pill_w),
                fmt_coord(mid_x),
                esc_xml(&m.label),
            );
        }
    }

    // 7. Top & Bottom participant headers
    for (i, spec) in layout.box_specs.iter().enumerate() {
        let pal = palette_of(spec.participant);
        let bx = round4(layout.col_cx[i] - spec.w / 2.0);
        let bx_s = fmt_coord(bx);
        let bw_s = fmt_coord(spec.w);
        let bh_s = fmt_coord(layout.head_h);
        let pid_esc = esc_xml(&spec.participant.id);
        let is_actor = spec.participant.kind == Some(SequenceParticipantKind::Actor);
        let text_cx = layout.col_cx[i] + if is_actor { 8.0 } else { 2.0 };
        let text_cx_s = fmt_coord(text_cx);
        let total_h = (spec.title_lines.len() as f64) * 16.0
            + if spec.sub_lines.is_empty() { 0.0 } else { 20.0 };

        for (clone_idx, by) in [(0usize, layout.top_box_y), (1usize, layout.bot_box_y)] {
            let by_s = fmt_coord(by);
            let clip_id = format!("{m_prefix}pclip-{i}-{clone_idx}");
            let _ = writeln!(out, "<g class=\"node {}\" data-id=\"{pid_esc}\">", pal.css_class);
            let _ = writeln!(
                out,
                "  <rect class=\"node-bg\" x=\"{bx_s}\" y=\"{by_s}\" width=\"{bw_s}\" height=\"{bh_s}\" rx=\"10\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\" filter=\"url(#{m_prefix}shadow)\"/>",
                pal.fill, pal.stroke
            );
            let _ = writeln!(
                out,
                "  <rect x=\"{bx_s}\" y=\"{by_s}\" width=\"4.5\" height=\"{bh_s}\" fill=\"{}\" clip-path=\"url(#{clip_id})\"/>",
                pal.accent
            );
            if is_actor {
                let ax = bx + 16.0;
                let ay = by + round4(layout.head_h / 2.0) - 6.0;
                let _ = writeln!(
                    out,
                    "  <circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.3\"/>",
                    fmt_coord(ax),
                    fmt_coord(ay),
                    pal.stroke
                );
                let _ = writeln!(
                    out,
                    "  <path d=\"M {} {} Q {} {} {} {}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.3\"/>",
                    fmt_coord(ax - 6.0),
                    fmt_coord(ay + 12.0),
                    fmt_coord(ax),
                    fmt_coord(ay + 6.0),
                    fmt_coord(ax + 6.0),
                    fmt_coord(ay + 12.0),
                    pal.stroke
                );
            }
            let mut ty = by + ((layout.head_h - total_h) / 2.0).round().add_min_18();
            for line in &spec.title_lines {
                let _ = writeln!(
                    out,
                    "  <text x=\"{text_cx_s}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"12.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">{}</text>",
                    fmt_coord(ty),
                    esc_xml(line),
                );
                ty += 16.0;
            }
            if let Some(sub) = spec.sub_lines.first() {
                let pw = ceil4(text_width(sub, 9.5, false, 0.02) + 18.0).max(44.0);
                let px = round4(text_cx - pw / 2.0);
                let py = ty - 9.0;
                let _ = writeln!(
                    out,
                    "  <rect class=\"phase-pill\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"17\" rx=\"8.5\" fill=\"{}\"/>",
                    fmt_coord(px),
                    fmt_coord(py),
                    fmt_coord(pw),
                    pal.pill_fill
                );
                let _ = writeln!(
                    out,
                    "  <text x=\"{text_cx_s}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                    fmt_coord(py + 8.5),
                    pal.sub_text,
                    esc_xml(sub)
                );
            }
            let _ = writeln!(out, "</g>");
        }
    }

    let _ = write!(out, "</svg>");
    Ok(BuiltSvg {
        svg: out,
        width: layout.svg_w,
        height: layout.svg_h,
    })
}

trait AddMin18 {
    fn add_min_18(self) -> f64;
}
impl AddMin18 for f64 {
    fn add_min_18(self) -> f64 {
        (self + 12.0).max(18.0)
    }
}

// ---------------------------------------------------------------------------
// HTML Shell Renderer
// ---------------------------------------------------------------------------

/// Render a `SequenceDiagram` into a standalone interactive HTML document.
pub fn render_sequence_html(
    diagram: &SequenceDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_sequence_svg(diagram, options)?;
    let name_of: BTreeMap<&str, &str> = diagram
        .participants
        .iter()
        .map(|p| (p.id.as_str(), p.label.as_str()))
        .collect();
    let mut msgs: Vec<&SequenceMessage> = Vec::new();
    let mut block_count = 0usize;
    for ev in &diagram.events {
        match ev {
            SequenceEvent::Message(m) => msgs.push(m),
            SequenceEvent::BlockStart(_) => block_count += 1,
            _ => {}
        }
    }
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Sequence Diagram");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} participants · {} messages",
                diagram.participants.len(),
                msgs.len()
            )
        });
    let table_rows = msgs
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let from_name = name_of.get(m.from.as_str()).copied().unwrap_or(&m.from);
            let to_name = name_of.get(m.to.as_str()).copied().unwrap_or(&m.to);
            let lbl = if m.label.trim().is_empty() { "→" } else { m.label.trim() };
            vec![
                (idx + 1).to_string(),
                from_name.to_string(),
                lbl.to_string(),
                to_name.to_string(),
            ]
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "ELEGANCHART · SEQUENCE",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} lifelines · {} messages · {}×{}",
                diagram.participants.len(),
                msgs.len(),
                fmt_coord(built.width),
                fmt_coord(built.height)
            ),
            svg: &built.svg,
            metrics: vec![
                html_metric("Participants", diagram.participants.len(), None, false),
                html_metric("Messages", msgs.len(), None, false),
                html_metric("Control Blocks", block_count, None, false),
            ],
            table_heading: "Full message trace",
            table_headers: &["#", "From", "Message", "To"],
            table_rows: Some(table_rows),
            footer_left: "eleganchart · sequence family",
            footer_right: "Offline self-contained",
        },
        options,
    )
}

// ---------------------------------------------------------------------------
// Excalidraw v2 JSON Renderer
// ---------------------------------------------------------------------------

fn participant_hex<'a>(
    pal: &'a HexPalette,
    p: &SequenceParticipant,
) -> (&'a str, &'a str, &'a str) {
    let t = pal.resolve_tone_or_phase(p.tone, p.phase_color);
    (&t.fill, &t.stroke, &t.text)
}

fn finite_r4(n: f64) -> f64 {
    if n.is_finite() {
        round4(n)
    } else {
        0.0
    }
}

/// Render a `SequenceDiagram` into valid Excalidraw v2 JSON.
pub(crate) fn build_sequence_excalidraw_doc(
    diagram: &SequenceDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = layout_sequence(diagram, &resolved)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x5345_5155_454e_4345, pal.paper.clone());
    let col_count = layout.box_specs.len();

    // 1. Structural blocks + dividers + labels
    let frame_left_base = (layout.col_cx[0] - layout.box_specs[0].w / 2.0 - 16.0).max(20.0);
    let frame_right_base = (layout.col_cx[col_count - 1]
        + layout.box_specs[col_count - 1].w / 2.0
        + 16.0)
        .min(layout.svg_w - 20.0);

    for (bi, b) in layout.blocks.iter().enumerate() {
        let bx = frame_left_base + (b.depth as f64) * 12.0;
        let bw = (frame_right_base - (b.depth as f64) * 12.0 - bx).max(120.0);
        let bh = (b.y_end - b.y_start).max(36.0);
        let bg = if b.depth > 0 { &pal.paper } else { &pal.zone_fill };
        doc.rect(
            format!("seq-block-{bi}"),
            bx,
            b.y_start,
            bw,
            bh,
            &pal.zone_stroke,
            bg,
        )
        .stroke_width(if b.depth > 0 { 1.15 } else { 1.0 })
        .opacity(75);

        let header_lbl = match b.label {
            Some(ref lbl) if !lbl.is_empty() => format!("{} [{lbl}]", b.block_kind),
            _ => b.block_kind.to_string(),
        };
        let lw = text_width(&header_lbl, 10.0, true, 0.0).max(40.0) + 16.0;
        doc.text(
            format!("seq-block-lbl-{bi}"),
            bx + 8.0,
            b.y_start + 4.0,
            lw,
            16.0,
            header_lbl,
            10.0,
            3,
            "left",
            "top",
            &pal.muted,
            None,
        );

        for (di, d) in b.dividers.iter().enumerate() {
            doc.line(
                format!("seq-block-div-{bi}-{di}"),
                bx,
                d.y,
                bx + bw,
                d.y,
                &pal.zone_stroke,
                1.0,
                "dashed",
            );
            if let Some(ref lbl) = d.label {
                let txt = format!("[{lbl}]");
                let tw = text_width(&txt, 9.5, true, 0.0).max(36.0) + 12.0;
                doc.text(
                    format!("seq-block-div-lbl-{bi}-{di}"),
                    bx + 10.0,
                    d.y + 4.0,
                    tw,
                    15.0,
                    txt,
                    9.5,
                    3,
                    "left",
                    "top",
                    &pal.muted,
                    None,
                );
            }
        }
    }

    // 2. Lifelines
    let life_y1 = layout.top_box_y + layout.head_h;
    let life_h = (layout.bot_box_y - life_y1).max(1.0);
    for (i, &cx) in layout.col_cx.iter().enumerate() {
        doc.line(
            format!("seq-lifeline-{i}"),
            cx,
            life_y1,
            cx,
            life_y1 + life_h,
            &pal.zone_stroke,
            1.5,
            "dashed",
        );
    }

    // 3. Activation bars
    for (ai, act) in layout.activations.iter().enumerate() {
        let (_, stroke, _) = participant_hex(&pal, layout.box_specs[act.col_idx].participant);
        let ax = layout.col_cx[act.col_idx] - 5.0 + (act.depth as f64) * 5.0;
        let ah = (act.y_end - act.y_start).max(14.0);
        doc.rect(
            format!("seq-act-{ai}"),
            ax,
            act.y_start,
            10.0,
            ah,
            stroke,
            &pal.pill_bg,
        )
        .stroke_width(1.2);
    }

    // 4. Notes
    for (ni, note) in layout.notes.iter().enumerate() {
        let nid = format!("seq-note-{ni}");
        let ntid = format!("seq-note-txt-{ni}");
        doc.rect(
            nid.clone(),
            note.x,
            note.y,
            note.w,
            note.h,
            &pal.tone_warn.stroke,
            &pal.tone_warn.fill,
        )
        .stroke_width(1.1)
        .bind_text(ntid.clone());
        let txt = note.lines.join("\n");
        let th = (note.lines.len() as f64) * 14.0;
        let tw = (note.w - 16.0).max(24.0);
        doc.text(
            ntid,
            note.x + (note.w - tw) / 2.0,
            note.y + (note.h - th) / 2.0,
            tw,
            th,
            txt,
            10.0,
            2,
            "center",
            "middle",
            &pal.tone_warn.text,
            Some(&nid),
        );
    }

    // 5. Messages + pills
    for (mi, m) in layout.messages.iter().enumerate() {
        let stroke = m
            .tone
            .filter(|t| matches!(t, EditorialTone::Focal | EditorialTone::Link | EditorialTone::Warn | EditorialTone::Closed))
            .map_or(pal.edge.as_str(), |t| pal.tone(t).stroke.as_str());
        let stroke_w = if m.thick { 2.1 } else { 1.5 };
        let stroke_style = if m.dashed { "dashed" } else { "solid" };
        let is_destroy = m.arrow_kind == SequenceArrowKind::Destroy;

        let (pts, start_x, start_y, pill_x, pill_y) = if m.from_idx == m.to_idx {
            let cx = layout.col_cx[m.from_idx];
            let loop_w = 46.0;
            let loop_h = 30.0;
            (
                vec![
                    [0.0, 0.0],
                    [loop_w, 0.0],
                    [loop_w, loop_h],
                    [2.0, loop_h],
                ],
                cx,
                m.y,
                cx + loop_w + 10.0,
                m.y + loop_h / 2.0 - 11.0,
            )
        } else {
            let x1 = layout.col_cx[m.from_idx];
            let x2 = layout.col_cx[m.to_idx] + if m.to_idx > m.from_idx { -2.0 } else { 2.0 };
            let mid_x = (x1 + x2) / 2.0;
            (
                vec![[0.0, 0.0], [finite_r4(x2 - x1), 0.0]],
                x1,
                m.y,
                mid_x - m.pill_w / 2.0,
                m.y - 11.0,
            )
        };

        doc.arrow(format!("seq-msg-{mi}"), start_x, start_y, pts, stroke, stroke_w, stroke_style)
            .end_arrowhead(if is_destroy { None } else { Some("arrow") });

        if !m.label.is_empty() {
            let (pid, ptid) = (format!("seq-msg-pill-{mi}"), format!("seq-msg-txt-{mi}"));
            let (p_bg, p_border, p_fg) = match m.tone {
                Some(t @ (EditorialTone::Focal | EditorialTone::Warn | EditorialTone::Link | EditorialTone::Closed)) => {
                    let ht = pal.tone(t);
                    (ht.fill.as_str(), ht.stroke.as_str(), ht.text.as_str())
                }
                _ => (pal.pill_bg.as_str(), pal.pill_border.as_str(), pal.pill_text.as_str()),
            };
            doc.rect(pid.clone(), pill_x, pill_y, m.pill_w, 22.0, p_border, p_bg)
                .stroke_width(1.0)
                .bind_text(ptid.clone());
            let tw = (m.pill_w - 8.0).max(16.0);
            doc.text(ptid, pill_x + (m.pill_w - tw) / 2.0, pill_y + 4.0, tw, 14.0, m.label.clone(), 10.5, 2, "center", "middle", p_fg, Some(&pid));
        }
    }

    // 6. Top & Bottom participant headers
    for (i, spec) in layout.box_specs.iter().enumerate() {
        let (bg, stroke, fg) = participant_hex(&pal, spec.participant);
        let bx = layout.col_cx[i] - spec.w / 2.0;
        let mut lines = spec.title_lines.clone();
        if let Some(sub) = spec.sub_lines.first() {
            if !sub.is_empty() {
                lines.push(sub.clone());
            }
        }
        let body_text = lines.join("\n");
        let text_h = (lines.len() as f64) * 16.0;
        let text_w = (spec.w - 16.0).max(24.0);

        for (clone_idx, by) in [(0usize, layout.top_box_y), (1usize, layout.bot_box_y)] {
            let eid = format!("seq-part-{i}-{clone_idx}");
            let tid = format!("seq-part-txt-{i}-{clone_idx}");
            doc.rect(eid.clone(), bx, by, spec.w, layout.head_h, stroke, bg)
                .bind_text(tid.clone());
            doc.text(
                tid,
                bx + (spec.w - text_w) / 2.0,
                by + (layout.head_h - text_h) / 2.0,
                text_w,
                text_h,
                body_text.clone(),
                12.5,
                2,
                "center",
                "middle",
                fg,
                Some(&eid),
            );
        }
    }

    Ok(doc)
}

pub fn render_sequence_excalidraw(
    diagram: &SequenceDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_sequence_excalidraw_doc(diagram, options)?.to_json()
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const PAYMENT_3DS_MMD: &str =
        include_str!("../../../examples/complex/payment-3ds-sequence.mmd");
    const MICROSERVICES_SAGA_MMD: &str =
        include_str!("../../../examples/extreme/microservices-saga-sequence.mmd");
    const AUTH_SEQ_MMD: &str = include_str!("../../../examples/auth-sequence.mmd");

    fn assert_complete_svg_and_finite(svg: &str, expected_width: f64, expected_height: f64) {
        assert!(expected_width.is_finite() && expected_width >= 720.0);
        assert!(expected_height.is_finite() && expected_height >= 200.0);
        assert!(svg.contains("<svg "));
        assert!(svg.trim_end().ends_with("</svg>"));
        assert!(!svg.contains("NaN"), "SVG contained NaN");
        assert!(!svg.contains("Infinity"), "SVG contained Infinity");
        assert!(!svg.contains("inf\""), "SVG contained inf");
    }

    fn extract_attr_f64(fragment: &str, attr: &str) -> Option<f64> {
        let needle = format!("{attr}=\"");
        let start = fragment.find(&needle)? + needle.len();
        let end = fragment[start..].find('"')? + start;
        fragment[start..end].parse::<f64>().ok()
    }

    fn assert_no_clipped_pills(svg: &str, width: f64) {
        let mut count = 0usize;
        for chunk in svg.split("<rect class=\"pill-bg\"").skip(1) {
            let end = chunk.find("/>").unwrap_or(chunk.len());
            let tag = &chunk[..end];
            let x = extract_attr_f64(tag, "x").expect("pill-bg x");
            let w = extract_attr_f64(tag, "width").expect("pill-bg width");
            assert!(
                x >= 4.0 && x + w <= width - 4.0,
                "pill clipped at x={x}, w={w}, width={width}"
            );
            count += 1;
        }
        assert!(count > 0, "expected at least one message pill");
    }

    #[test]
    fn parses_auth_sequence_with_actor_phase_and_alt_else() {
        let diag = parse_mermaid_sequence(AUTH_SEQ_MMD).expect("parse auth-sequence.mmd");
        assert_eq!(diag.participants.len(), 3);
        assert_eq!(diag.participants[0].id, "client");
        assert_eq!(diag.participants[0].label, "Browser Client");
        assert_eq!(
            diag.participants[0].kind,
            Some(SequenceParticipantKind::Actor)
        );
        assert_eq!(
            diag.participants[0].phase_color,
            Some(EditorialPhaseColor::Tan)
        );
        assert_eq!(
            diag.participants[1].phase_color,
            Some(EditorialPhaseColor::Blue)
        );
        assert_eq!(diag.participants[1].sublabel.as_deref(), Some("Identity"));

        let built = render_sequence_svg(
            &diag,
            Some(&RenderOptions {
                theme: Some("light".into()),
                ..Default::default()
            }),
        )
        .expect("render auth svg");
        assert_complete_svg_and_finite(&built.svg, built.width, built.height);
        assert!(built.svg.contains("Browser Client"));
        assert!(built.svg.contains("ALT"));
        assert!(built.svg.contains("[code valid]"));
        assert!(built.svg.contains("[code expired]"));
        assert!(built.svg.contains("Verify JWT signature"));
        assert!(built.svg.contains("data-theme=\"light\""));
    }

    #[test]
    fn parses_and_renders_payment_3ds_complex_sequence() {
        let mut diag =
            parse_mermaid_sequence(PAYMENT_3DS_MMD).expect("parse payment-3ds-sequence.mmd");
        diag.id = Some("payment-3ds".into());
        assert_eq!(diag.participants.len(), 6);
        assert_eq!(
            diag.title.as_deref(),
            Some("3DS2 Card Payment & Ledger Reconciliation")
        );

        let built = render_sequence_svg(
            &diag,
            Some(&RenderOptions {
                theme: Some("light".into()),
                profile: Some(crate::profiles::ProfileSpec::Name("editorial-warm".into())),
                ..Default::default()
            }),
        )
        .expect("render payment-3ds svg");
        assert_complete_svg_and_finite(&built.svg, built.width, built.height);
        assert_no_clipped_pills(&built.svg, built.width);

        // Verify outer-to-inner Z-order across the 3 blocks (alt, loop, opt)
        let block_rects: Vec<(f64, f64, f64, f64)> = built
            .svg
            .split("<g class=\"seq-block\"><rect ")
            .skip(1)
            .map(|c| {
                let tag = &c[..c.find("/>").unwrap_or(c.len())];
                (
                    extract_attr_f64(tag, "x").unwrap(),
                    extract_attr_f64(tag, "y").unwrap(),
                    extract_attr_f64(tag, "width").unwrap(),
                    extract_attr_f64(tag, "height").unwrap(),
                )
            })
            .collect();
        assert_eq!(block_rects.len(), 3);
        for i in 0..block_rects.len() {
            for j in (i + 1)..block_rects.len() {
                let (ax, ay, aw, ah) = block_rects[i];
                let (bx, by, bw, bh) = block_rects[j];
                let outer_after_inner =
                    bx <= ax && by <= ay && bx + bw >= ax + aw && by + bh >= ay + ah;
                assert!(
                    !outer_after_inner,
                    "outer block must render before nested inner block"
                );
            }
        }

        // Condition labels sit after vertical lifelines
        let last_lifeline = built
            .svg
            .rmatch_indices("stroke=\"var(--sc-paper-border)\" stroke-width=\"1.5\" stroke-dasharray=\"5,4\"/>")
            .next()
            .map(|(idx, s)| idx + s.len())
            .expect("lifelines");
        let first_block_label = built
            .svg
            .find("<g class=\"seq-block-labels\">")
            .expect("block labels");
        assert!(first_block_label > last_lifeline);
        assert!(built.svg.contains("[Step-up frictionless or challenge]"));
        assert!(built.svg.contains("[Soft decline recovery]"));
    }

    #[test]
    fn parses_and_renders_microservices_saga_extreme_sequence() {
        let diag = parse_mermaid_sequence(MICROSERVICES_SAGA_MMD)
            .expect("parse microservices-saga-sequence.mmd");
        assert_eq!(diag.participants.len(), 8);

        let built = render_sequence_svg(&diag, None).expect("render extreme saga");
        assert_complete_svg_and_finite(&built.svg, built.width, built.height);
        assert_eq!(built.svg.matches("<g class=\"seq-block\">").count(), 5);
        assert_no_clipped_pills(&built.svg, built.width);
        assert!(built.svg.contains("CRITICAL"));
        assert!(built.svg.contains("PAR"));
        assert!(built.svg.contains("ALT"));
        assert!(built.svg.contains("LOOP"));
        assert!(built.svg.contains("OPT"));
    }

    #[test]
    fn parses_json_sequence_with_tones_activations_and_arrow_kinds() {
        let val: Value = serde_json::from_str(
            r#"{
            "kind": "sequence",
            "id": "checkout-json",
            "title": "JSON Sequence Flow",
            "autonumber": true,
            "participants": [
                { "id": "client", "label": "Client App", "kind": "actor", "phaseColor": "tan", "sublabel": "Edge" },
                { "id": "api", "label": "Order API", "tone": "link", "sublabel": "Core" },
                { "id": "worker", "label": "Worker", "tone": "warn" }
            ],
            "events": [
                { "kind": "activate", "participant": "api" },
                { "kind": "message", "from": "client", "to": "api", "label": "Create Order", "arrowKind": "sync", "tone": "link" },
                { "kind": "message", "from": "api", "to": "worker", "label": "Enqueue job", "arrowKind": "async" },
                { "kind": "blockStart", "blockKind": "break", "label": "Timeout exceeded" },
                { "kind": "message", "from": "worker", "to": "worker", "label": "Abort batch", "arrowKind": "destroy", "tone": "focal" },
                { "kind": "blockEnd" },
                { "kind": "message", "from": "api", "to": "client", "label": "202 Accepted", "dashed": true, "tone": "closed" },
                { "kind": "deactivate", "participant": "api" },
                { "kind": "note", "placement": "over", "targets": ["client", "api"], "text": "Idempotent retry key" }
            ]
        }"#,
        )
        .unwrap();

        let diag = parse_json_sequence(&val).expect("parse json sequence");
        assert!(diag.autonumber);
        assert_eq!(diag.participants.len(), 3);
        assert_eq!(diag.events.len(), 9);

        let built = render_sequence_svg(&diag, None).expect("render json svg");
        assert_complete_svg_and_finite(&built.svg, built.width, built.height);
        assert!(built.svg.contains("1. Create Order"));
        assert!(built.svg.contains("2. Enqueue job"));
        assert!(built.svg.contains("3. Abort batch"));
        assert!(built.svg.contains("4. 202 Accepted"));
        assert!(built.svg.contains("BREAK"));
        assert!(built.svg.contains("class=\"seq-activation\""));
        assert!(built.svg.contains("var(--sc-tone-focal-pill)"));
        assert!(built.svg.contains("var(--sc-tone-closed-pill)"));
        assert_no_clipped_pills(&built.svg, built.width);
    }

    #[test]
    fn renders_light_and_dark_presets_c4_slides_report() {
        let diag = parse_mermaid_sequence(PAYMENT_3DS_MMD).expect("parse payment 3ds");
        for (preset, expected_theme) in [
            ("c4", "data-theme=\"dark\""),
            ("slides", "data-theme=\"dark\""),
            ("report", "data-theme=\"light\""),
        ] {
            let built = render_sequence_svg(
                &diag,
                Some(&RenderOptions {
                    preset: Some(preset.into()),
                    ..Default::default()
                }),
            )
            .expect("render preset svg");
            assert_complete_svg_and_finite(&built.svg, built.width, built.height);
            assert!(
                built.svg.contains(expected_theme),
                "preset {preset} missing {expected_theme}"
            );
        }
    }

    #[test]
    fn renders_html_shell_and_valid_excalidraw_v2_json() {
        let diag = parse_mermaid_sequence(
            "sequenceDiagram\nautonumber\nactor u as User\nparticipant s as Server\nu->>+s: Login\ns->>s: Check hash\ns-->>-u: JWT\n",
        )
        .expect("parse inline sequence");

        let html = render_sequence_html(
            &diag,
            Some(&RenderOptions {
                theme: Some("dark".into()),
                profile: Some(crate::profiles::ProfileSpec::Name("blueprint".into())),
                ..Default::default()
            }),
        )
        .expect("render html");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("<svg "));
        assert!(html.contains("</svg>"));
        assert!(html.contains("Full message trace"));
        assert!(html.contains("--color-paper: #081426;"));
        assert!(!html.contains("NaN"));

        let ex_raw = render_sequence_excalidraw(
            &diag,
            Some(&RenderOptions {
                preset: Some("slides".into()),
                ..Default::default()
            }),
        )
        .expect("render excalidraw");
        assert!(!ex_raw.contains("NaN"));
        assert!(!ex_raw.contains("Infinity"));
        let ex: Value = serde_json::from_str(&ex_raw).expect("valid excalidraw json");
        assert_eq!(ex["type"], "excalidraw");
        assert_eq!(ex["version"], 2);
        let elems = ex["elements"].as_array().expect("elements array");
        assert!(elems.len() >= 10);
        assert!(elems.iter().any(|e| e["type"] == "arrow"));
        assert!(elems.iter().any(|e| e["type"] == "rectangle"));
        assert!(elems.iter().any(|e| e["type"] == "text"));
    }

    #[test]
    fn assigns_unique_svg_root_ids_and_scoped_defs() {
        let diag = parse_mermaid_sequence(AUTH_SEQ_MMD).expect("parse auth");
        let a = render_sequence_svg(&diag, None).expect("first render");
        let b = render_sequence_svg(&diag, None).expect("second render");
        let id_a = a.svg.split("<svg id=\"").nth(1).unwrap().split('"').next().unwrap();
        let id_b = b.svg.split("<svg id=\"").nth(1).unwrap().split('"').next().unwrap();
        assert_ne!(id_a, id_b, "each SVG render must receive a unique root id");
        let prefix_a = id_a.strip_suffix("svg").unwrap();
        assert!(a.svg.contains(&format!("id=\"{prefix_a}shadow\"")));
        assert!(a.svg.contains(&format!("id=\"{prefix_a}arrow\"")));
    }

    #[test]
    fn supports_critical_option_break_autonumber_and_activations() {
        let src = r#"
sequenceDiagram
  autonumber
  participant c as Client
  participant s as Service
  c->>+s: Start txn
  critical Acquire lock
    s-)c: Async ack
  option Lock timeout
    s--xc: Abort connection
  end
  break Fatal error
    c-xs: Terminate
  end
  s-->>-c: Done
"#;
        let diag = parse_mermaid_sequence(src).expect("parse extended syntax");
        assert!(diag.autonumber);
        let built = render_sequence_svg(&diag, None).expect("render extended syntax");
        assert_complete_svg_and_finite(&built.svg, built.width, built.height);
        assert!(built.svg.contains("CRITICAL"));
        assert!(built.svg.contains("[Acquire lock]"));
        assert!(built.svg.contains("[Lock timeout]"));
        assert!(built.svg.contains("BREAK"));
        assert!(built.svg.contains("[Fatal error]"));
        assert!(built.svg.contains("1. Start txn"));
        assert!(built.svg.contains("2. Async ack"));
        assert!(built.svg.contains("3. Abort connection"));
        assert!(built.svg.contains("4. Terminate"));
        assert!(built.svg.contains("5. Done"));
        assert!(built.svg.contains("class=\"seq-activation\""));
    }

    #[test]
    fn rejects_invalid_mermaid_and_json_inputs() {
        assert!(parse_mermaid_sequence("").is_err());
        assert!(parse_mermaid_sequence("flowchart LR\nA-->B").is_err());
        assert!(parse_mermaid_sequence("sequenceDiagram\nend").is_err());
        assert!(parse_mermaid_sequence("sequenceDiagram\nalt ok\nA->>B: hi").is_err());
        assert!(parse_mermaid_sequence("sequenceDiagram\nelse x").is_err());
        let bad_er: Value = serde_json::from_str(r#"{ "kind": "er" }"#).unwrap();
        let empty_seq: Value = serde_json::from_str(r#"{ "kind": "sequence" }"#).unwrap();
        assert!(parse_json_sequence(&bad_er).is_err());
        assert!(parse_json_sequence(&empty_seq).is_err());
    }
}
