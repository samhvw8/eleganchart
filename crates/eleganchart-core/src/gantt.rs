use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{ceil4, esc_xml, fmt_num, round4, text_width, FONT_MONO, FONT_SANS};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style, tone_palette};
use crate::editorial::types::{EditorialPhaseColor, EditorialTone, PaletteEntry};
use crate::excalidraw::{
    resolve_hex_palette, ExcalidrawBoundRef, ExcalidrawDoc, HexPalette,
};
use crate::parse_util::{non_empty, slugify};
use crate::profiles::{
    resolve_render_options, EdgeStyle, LayoutDensity, RenderOptions,
};
use crate::svg_util::{next_svg_seq, push_dot_grid_pattern, push_svg_preamble, SvgHeaderSpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GanttStatus {
    #[default]
    Normal,
    Done,
    Active,
    Crit,
    Milestone,
}

impl GanttStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            GanttStatus::Normal => "normal",
            GanttStatus::Done => "done",
            GanttStatus::Active => "active",
            GanttStatus::Crit => "crit",
            GanttStatus::Milestone => "milestone",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GanttStatus::Normal => "Scheduled",
            GanttStatus::Done => "Done",
            GanttStatus::Active => "Active",
            GanttStatus::Crit => "Critical",
            GanttStatus::Milestone => "Milestone",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GanttTask {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default)]
    pub status: GanttStatus,
    #[serde(default)]
    pub start_day: f64,
    #[serde(default)]
    pub duration_days: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<EditorialTone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GanttSection {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase_color: Option<EditorialPhaseColor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GanttDiagram {
    pub kind: String,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    #[serde(default)]
    pub sections: Vec<GanttSection>,
    #[serde(default)]
    pub tasks: Vec<GanttTask>,
}

const PHASE_CYCLE: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Pink,
    EditorialPhaseColor::Yellow,
];

fn parse_status(s: &str) -> Option<GanttStatus> {
    match s.trim().to_ascii_lowercase().as_str() {
        "normal" | "scheduled" => Some(GanttStatus::Normal),
        "done" | "complete" | "completed" => Some(GanttStatus::Done),
        "active" | "in_progress" | "in-progress" => Some(GanttStatus::Active),
        "crit" | "critical" => Some(GanttStatus::Crit),
        "milestone" => Some(GanttStatus::Milestone),
        _ => None,
    }
}

// Howard Hinnant's civil calendar <-> days since 1970-01-01 (pure integer arithmetic, wasm32-safe).
fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = m as i64 + if m > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (mp + if mp < 10 { 3 } else { -9 }) as u32;
    let y = y + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

fn parse_iso_date_days(raw: &str) -> Option<i64> {
    let s = raw.trim();
    let bytes = s.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let y: i64 = s[0..4].parse().ok()?;
    let m: u32 = s[5..7].parse().ok()?;
    let d: u32 = s[8..10].parse().ok()?;
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

fn month_short(m: u32) -> &'static str {
    match m {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        12 => "Dec",
        _ => "???",
    }
}

fn format_short_date(days: i64) -> String {
    let (_y, m, d) = civil_from_days(days);
    format!("{} {:02}", month_short(m), d)
}

fn parse_duration_days(raw: &str) -> Option<f64> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let (num_part, factor) = if let Some(n) = s.strip_suffix('d') {
        (n, 1.0)
    } else if let Some(n) = s.strip_suffix('w') {
        (n, 7.0)
    } else if let Some(n) = s.strip_suffix('m') {
        (n, 30.0)
    } else if let Some(n) = s.strip_suffix('y') {
        (n, 365.0)
    } else if let Some(n) = s.strip_suffix('h') {
        (n, 1.0 / 24.0)
    } else {
        (s.as_str(), 1.0)
    };
    let val: f64 = num_part.trim().parse().ok()?;
    if val.is_finite() && val >= 0.0 {
        Some(val * factor)
    } else {
        None
    }
}

fn format_duration_label(days: f64) -> String {
    if !days.is_finite() || days <= 0.0 {
        return "0d".to_string();
    }
    let rounded = (days * 10.0).round() / 10.0;
    if (rounded - rounded.round()).abs() < 1e-6 {
        let whole = rounded.round() as i64;
        if whole >= 14 && whole % 7 == 0 {
            return format!("{}w", whole / 7);
        }
        format!("{whole}d")
    } else {
        format!("{rounded:.1}d")
    }
}

fn resolve_gantt_schedule(tasks: &mut [GanttTask], preserve_explicit_starts: bool) -> Result<(), String> {
    if tasks.is_empty() {
        return Ok(());
    }

    let mut id_to_idx: BTreeMap<String, usize> = BTreeMap::new();
    for (i, t) in tasks.iter().enumerate() {
        if id_to_idx.contains_key(&t.id) {
            return Err(format!("Duplicate Gantt task id \"{}\".", t.id));
        }
        id_to_idx.insert(t.id.clone(), i);
    }

    for t in tasks.iter() {
        for dep in &t.after {
            if !id_to_idx.contains_key(dep) {
                return Err(format!(
                    "Gantt task \"{}\" references unknown dependency \"{}\".",
                    t.id, dep
                ));
            }
            if dep == &t.id {
                return Err(format!("Gantt task \"{}\" cannot depend on itself.", t.id));
            }
        }
    }

    let min_epoch = tasks
        .iter()
        .filter_map(|t| t.raw_start.as_deref().and_then(parse_iso_date_days))
        .min();

    let mut resolved: Vec<Option<f64>> = vec![None; tasks.len()];
    if preserve_explicit_starts {
        for (i, t) in tasks.iter().enumerate() {
            let has_explicit_numeric = t.raw_start.is_none() && t.after.is_empty();
            if has_explicit_numeric || (t.start_day.is_finite() && t.start_day > 0.0) {
                resolved[i] = Some(t.start_day);
            }
        }
    }

    let max_passes = tasks.len() + 2;
    for _pass in 0..max_passes {
        let mut progress = false;
        for i in 0..tasks.len() {
            if resolved[i].is_some() {
                continue;
            }
            let t = &tasks[i];
            if !t.after.iter().all(|d| resolved[id_to_idx[d]].is_some()) {
                continue;
            }
            let dep_start = if t.after.is_empty() {
                None
            } else {
                let mut m = f64::NEG_INFINITY;
                for d in &t.after {
                    let di = id_to_idx[d];
                    let end = resolved[di].unwrap() + tasks[di].duration_days.max(0.0);
                    if end > m {
                        m = end;
                    }
                }
                Some(m)
            };
            let iso_start = match (t.raw_start.as_deref().and_then(parse_iso_date_days), min_epoch) {
                (Some(day), Some(origin)) => Some((day - origin) as f64),
                _ => None,
            };

            let computed = match (dep_start, iso_start) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => {
                    if i == 0 {
                        Some(0.0)
                    } else if let Some(prev_s) = resolved[i - 1] {
                        Some(prev_s + tasks[i - 1].duration_days.max(0.0))
                    } else {
                        None
                    }
                }
            };

            if let Some(s) = computed {
                resolved[i] = Some(if s.is_finite() { s } else { 0.0 });
                progress = true;
            }
        }
        if resolved.iter().all(Option::is_some) {
            break;
        }
        if !progress {
            break;
        }
    }

    if let Some((bad_idx, _)) = resolved.iter().enumerate().find(|(_, r)| r.is_none()) {
        return Err(format!(
            "Cyclic or unresolvable dependency involving Gantt task \"{}\".",
            tasks[bad_idx].id
        ));
    }

    let min_start = resolved
        .iter()
        .flatten()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let shift = if min_start.is_finite() && min_start < 0.0 {
        -min_start
    } else {
        0.0
    };

    for (i, t) in tasks.iter_mut().enumerate() {
        t.start_day = resolved[i].unwrap_or(0.0) + shift;
        if !t.duration_days.is_finite() || t.duration_days < 0.0 {
            t.duration_days = 0.0;
        }
        if t.status == GanttStatus::Milestone {
            t.duration_days = 0.0;
        }
    }
    Ok(())
}

pub fn parse_mermaid_gantt(input: &str) -> Result<GanttDiagram, String> {
    let mut title: Option<String> = None;
    let mut subtitle: Option<String> = None;
    let mut date_format: Option<String> = None;
    let mut phase_map: BTreeMap<String, EditorialPhaseColor> = BTreeMap::new();
    let mut header_seen = false;
    let mut sections: Vec<GanttSection> = Vec::new();
    let mut section_colors: BTreeMap<String, EditorialPhaseColor> = BTreeMap::new();
    let mut current_section: Option<String> = None;
    let mut tasks: Vec<GanttTask> = Vec::new();
    let mut next_phase_idx = 0usize;

    for (line_idx, raw_line) in input.lines().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(comment) = trimmed.strip_prefix("%%") {
            let c = comment.trim();
            if let Some(rest) = c.strip_prefix("title:") {
                let val = rest.trim();
                if !val.is_empty() {
                    title = Some(val.to_string());
                }
            } else if let Some(rest) = c.strip_prefix("subtitle:") {
                let val = rest.trim();
                if !val.is_empty() {
                    subtitle = Some(val.to_string());
                }
            } else if let Some(rest) = c.strip_prefix("phase:") {
                for entry in rest.split(',') {
                    if let Some((sec, col)) = entry.split_once('=') {
                        if let Some(pc) = EditorialPhaseColor::parse(col) {
                            phase_map.insert(sec.trim().to_string(), pc);
                        }
                    }
                }
            }
            continue;
        }

        if !header_seen {
            if trimmed.eq_ignore_ascii_case("gantt") {
                header_seen = true;
                continue;
            }
            return Err(format!(
                "Expected \"gantt\" header on line {}, found \"{}\".",
                line_idx + 1,
                trimmed
            ));
        }

        let lower = trimmed.to_ascii_lowercase();
        if lower == "title" || lower.starts_with("title ") || lower.starts_with("title\t") {
            let val = trimmed[5..].trim();
            if !val.is_empty() {
                title = Some(val.to_string());
            }
            continue;
        }
        if lower.starts_with("subtitle ") || lower.starts_with("subtitle\t") {
            let val = trimmed[8..].trim();
            if !val.is_empty() {
                subtitle = Some(val.to_string());
            }
            continue;
        }
        if lower.starts_with("dateformat ") || lower.starts_with("dateformat\t") {
            let val = trimmed[10..].trim();
            if !val.is_empty() {
                date_format = Some(val.to_string());
            }
            continue;
        }
        if lower.starts_with("axisformat ")
            || lower.starts_with("axisformat\t")
            || lower.starts_with("excludes ")
            || lower.starts_with("excludes\t")
            || lower.starts_with("todaymarker ")
            || lower.starts_with("tickinterval ")
            || lower.starts_with("weekday ")
            || lower.starts_with("click ")
        {
            continue;
        }
        if lower.starts_with("section ") || lower.starts_with("section\t") {
            let sec_name = trimmed[7..].trim();
            if sec_name.is_empty() {
                return Err(format!("Empty section name on line {}.", line_idx + 1));
            }
            let pc = section_colors.get(sec_name).copied().unwrap_or_else(|| {
                let assigned = phase_map
                    .get(sec_name)
                    .copied()
                    .unwrap_or_else(|| PHASE_CYCLE[next_phase_idx % PHASE_CYCLE.len()]);
                next_phase_idx += 1;
                section_colors.insert(sec_name.to_string(), assigned);
                sections.push(GanttSection {
                    name: sec_name.to_string(),
                    phase_color: Some(assigned),
                });
                assigned
            });
            let _ = pc;
            current_section = Some(sec_name.to_string());
            continue;
        }

        let Some((raw_label, raw_meta)) = trimmed.split_once(':') else {
            return Err(format!(
                "Invalid Gantt task syntax on line {} (missing ':'): \"{}\".",
                line_idx + 1,
                trimmed
            ));
        };
        let label = raw_label.trim();
        if label.is_empty() {
            return Err(format!("Empty task label on line {}.", line_idx + 1));
        }

        let mut is_done = false;
        let mut is_active = false;
        let mut is_crit = false;
        let mut is_milestone = false;
        let mut task_id: Option<String> = None;
        let mut raw_start: Option<String> = None;
        let mut explicit_end: Option<String> = None;
        let mut duration_days: Option<f64> = None;
        let mut after: Vec<String> = Vec::new();

        for part in raw_meta.split(',') {
            let tok = part.trim();
            if tok.is_empty() {
                continue;
            }
            let tok_lower = tok.to_ascii_lowercase();
            if tok_lower == "done" {
                is_done = true;
            } else if tok_lower == "active" {
                is_active = true;
            } else if tok_lower == "crit" {
                is_crit = true;
            } else if tok_lower == "milestone" {
                is_milestone = true;
            } else if tok_lower.starts_with("after ") || tok_lower.starts_with("after\t") {
                let deps = tok[5..].split_whitespace();
                for d in deps {
                    let clean = d.trim();
                    if !clean.is_empty() {
                        after.push(clean.to_string());
                    }
                }
            } else if parse_iso_date_days(tok).is_some() {
                if raw_start.is_none() {
                    raw_start = Some(tok.to_string());
                } else {
                    explicit_end = Some(tok.to_string());
                }
            } else if let Some(dur) = parse_duration_days(tok) {
                duration_days = Some(dur);
            } else if task_id.is_none() {
                task_id = Some(tok.to_string());
            } else {
                return Err(format!(
                    "Unrecognized Gantt metadata token \"{}\" on line {}.",
                    tok,
                    line_idx + 1
                ));
            }
        }

        let status = if is_milestone {
            GanttStatus::Milestone
        } else if is_crit {
            GanttStatus::Crit
        } else if is_active {
            GanttStatus::Active
        } else if is_done {
            GanttStatus::Done
        } else {
            GanttStatus::Normal
        };

        let computed_duration = if status == GanttStatus::Milestone {
            0.0
        } else if let (Some(s_str), Some(e_str)) = (raw_start.as_deref(), explicit_end.as_deref()) {
            let sd = parse_iso_date_days(s_str).unwrap_or(0);
            let ed = parse_iso_date_days(e_str).unwrap_or(sd);
            ((ed - sd).max(0)) as f64
        } else {
            duration_days.unwrap_or(1.0)
        };

        let id = task_id.unwrap_or_else(|| format!("task_{}", tasks.len() + 1));
        let sec_phase = current_section
            .as_ref()
            .and_then(|s| section_colors.get(s).copied());

        let tone = if is_milestone && is_crit {
            Some(EditorialTone::Focal)
        } else {
            None
        };

        tasks.push(GanttTask {
            id,
            label: label.to_string(),
            section: current_section.clone(),
            status,
            start_day: 0.0,
            duration_days: computed_duration,
            after,
            raw_start,
            tone,
            phase_color: sec_phase,
        });
    }

    if !header_seen {
        return Err("Empty Gantt input: missing \"gantt\" header.".to_string());
    }

    resolve_gantt_schedule(&mut tasks, false)?;

    let diagram_id = title
        .as_deref()
        .map(|s| slugify(s, "gantt"))
        .unwrap_or_else(|| "gantt".to_string());

    Ok(GanttDiagram {
        kind: "gantt".to_string(),
        id: diagram_id,
        title,
        subtitle,
        date_format,
        sections,
        tasks,
    })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawGanttSection {
    Name(String),
    Obj {
        #[serde(default, alias = "title")]
        name: Option<String>,
        #[serde(default, alias = "phase_color", rename = "phaseColor")]
        phase_color: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawAfter {
    Many(Vec<String>),
    One(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawGanttTask {
    #[serde(default)]
    id: Option<String>,
    #[serde(default, alias = "name")]
    label: Option<String>,
    #[serde(default)]
    section: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default, alias = "start_day")]
    start_day: Option<f64>,
    #[serde(default, alias = "duration_days")]
    duration_days: Option<f64>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    after: Option<RawAfter>,
    #[serde(default, alias = "raw_start", alias = "start")]
    raw_start: Option<String>,
    #[serde(default)]
    tone: Option<String>,
    #[serde(default, alias = "phase_color")]
    phase_color: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawGanttDiagram {
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    subtitle: Option<String>,
    #[serde(default, alias = "date_format")]
    date_format: Option<String>,
    #[serde(default)]
    sections: Vec<RawGanttSection>,
    tasks: Vec<RawGanttTask>,
}

pub fn parse_json_gantt(val: &Value) -> Result<GanttDiagram, String> {
    let raw = RawGanttDiagram::deserialize(val)
        .map_err(|e| format!("Invalid Gantt JSON: {e}"))?;
    if let Some(kind) = raw.kind.as_deref() {
        if !kind.eq_ignore_ascii_case("gantt") {
            return Err(format!(
                "Expected JSON diagram with \"kind\": \"gantt\", found \"{kind}\"."
            ));
        }
    }
    let title = non_empty(raw.title);
    let subtitle = non_empty(raw.subtitle);
    let date_format = non_empty(raw.date_format);
    let id = non_empty(raw.id)
        .or_else(|| title.as_deref().map(|s| slugify(s, "gantt")))
        .unwrap_or_else(|| "gantt".to_string());

    let mut sections: Vec<GanttSection> = Vec::new();
    let mut section_colors: BTreeMap<String, EditorialPhaseColor> = BTreeMap::new();
    let mut next_phase_idx = 0usize;
    let mut ensure_section = |name: &str, explicit: Option<EditorialPhaseColor>| {
        if let Some(&pc) = section_colors.get(name) {
            return pc;
        }
        let pc = explicit.unwrap_or_else(|| {
            let p = PHASE_CYCLE[next_phase_idx % PHASE_CYCLE.len()];
            next_phase_idx += 1;
            p
        });
        section_colors.insert(name.to_string(), pc);
        sections.push(GanttSection { name: name.to_string(), phase_color: Some(pc) });
        pc
    };

    for (i, item) in raw.sections.into_iter().enumerate() {
        match item {
            RawGanttSection::Name(name) => {
                if let Some(clean) = non_empty(Some(name)) {
                    ensure_section(&clean, None);
                }
            }
            RawGanttSection::Obj { name, phase_color } => {
                let clean = non_empty(name)
                    .ok_or_else(|| format!("Gantt JSON sections[{i}] must have a \"name\"."))?;
                let pc = phase_color.as_deref().and_then(EditorialPhaseColor::parse);
                ensure_section(&clean, pc);
            }
        }
    }

    let mut tasks = Vec::with_capacity(raw.tasks.len());
    for (i, t) in raw.tasks.into_iter().enumerate() {
        let label = non_empty(t.label)
            .ok_or_else(|| format!("Gantt JSON tasks[{i}] must have a \"label\"."))?;
        let tid = non_empty(t.id).unwrap_or_else(|| format!("task_{}", i + 1));
        let mut section_pc = None;
        let section = non_empty(t.section).map(|s| {
            section_pc = Some(ensure_section(&s, None));
            s
        });
        let status = t.status.as_deref().and_then(parse_status).unwrap_or(GanttStatus::Normal);
        let raw_start = non_empty(t.raw_start);
        let start_day = t.start_day.filter(|v| v.is_finite()).unwrap_or(0.0);
        let duration_days = t
            .duration_days
            .filter(|v| v.is_finite() && *v >= 0.0)
            .or_else(|| t.duration.as_deref().and_then(parse_duration_days))
            .unwrap_or_else(|| if status == GanttStatus::Milestone { 0.0 } else { 1.0 });
        let after = match t.after {
            Some(RawAfter::Many(arr)) => arr.into_iter().filter_map(|s| non_empty(Some(s))).collect(),
            Some(RawAfter::One(s)) => s
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter_map(|p| non_empty(Some(p.to_string())))
                .collect(),
            None => Vec::new(),
        };
        let tone = t.tone.as_deref().and_then(EditorialTone::parse);
        let phase_color = t
            .phase_color
            .as_deref()
            .and_then(EditorialPhaseColor::parse)
            .or(section_pc);
        tasks.push(GanttTask {
            id: tid,
            label,
            section,
            status,
            start_day,
            duration_days,
            after,
            raw_start,
            tone,
            phase_color,
        });
    }

    resolve_gantt_schedule(&mut tasks, true)?;
    Ok(GanttDiagram {
        kind: "gantt".to_string(),
        id,
        title,
        subtitle,
        date_format,
        sections,
        tasks,
    })
}

fn find_origin_epoch_day(diagram: &GanttDiagram) -> Option<i64> {
    let mut best: Option<i64> = None;
    for t in &diagram.tasks {
        if let Some(day) = t.raw_start.as_deref().and_then(parse_iso_date_days) {
            let origin = day - t.start_day.round() as i64;
            best = Some(match best {
                Some(b) => b.min(origin),
                None => origin,
            });
        }
    }
    best
}

fn task_palette(task: &GanttTask, section_phase: Option<EditorialPhaseColor>) -> PaletteEntry {
    match task.status {
        GanttStatus::Done => tone_palette(EditorialTone::Closed),
        GanttStatus::Active => tone_palette(EditorialTone::Link),
        GanttStatus::Crit => tone_palette(EditorialTone::Focal),
        GanttStatus::Milestone => {
            if task.tone == Some(EditorialTone::Focal) {
                tone_palette(EditorialTone::Focal)
            } else {
                tone_palette(EditorialTone::Warn)
            }
        }
        GanttStatus::Normal => {
            if let Some(tone) = task.tone {
                tone_palette(tone)
            } else if let Some(pc) = task.phase_color.or(section_phase) {
                phase_palette(pc)
            } else {
                tone_palette(EditorialTone::Default)
            }
        }
    }
}

struct PlacedSection {
    name: String,
    phase_color: Option<EditorialPhaseColor>,
    y: f64,
    h: f64,
    task_count: usize,
}

struct PlacedTask {
    task_idx: usize,
    row_y: f64,
    row_h: f64,
    row_cy: f64,
    bar_x: f64,
    bar_y: f64,
    bar_w: f64,
    bar_h: f64,
    is_milestone: bool,
    palette: PaletteEntry,
    dur_label: String,
    pill_inside: bool,
    pill_w: f64,
}

struct TickMark {
    day_offset: f64,
    x: f64,
    top_label: String,
    bottom_label: String,
}

struct GanttLayout {
    svg_w: f64,
    svg_h: f64,
    margin_x: f64,
    chart_x: f64,
    chart_y: f64,
    chart_w: f64,
    chart_bottom: f64,
    label_col_w: f64,
    timeline_x: f64,
    timeline_w: f64,
    timeline_header_h: f64,
    grid_top: f64,
    header_title: String,
    header_subtitle: String,
    range_pill: String,
    placed_sections: Vec<PlacedSection>,
    placed_tasks: Vec<PlacedTask>,
    ticks: Vec<TickMark>,
    legend_items: Vec<(GanttStatus, PaletteEntry, bool)>,
    legend_y: f64,
}

fn truncate_text_to_width(text: &str, max_w: f64, font_size: f64) -> String {
    if text_width(text, font_size, false, 0.0) <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        out.push(ch);
        let candidate = format!("{out}…");
        if text_width(&candidate, font_size, false, 0.0) > max_w {
            out.pop();
            break;
        }
    }
    if out.is_empty() {
        "…".to_string()
    } else {
        format!("{out}…")
    }
}

fn compute_gantt_layout(
    diagram: &GanttDiagram,
    density: LayoutDensity,
) -> GanttLayout {
    let margin_x = 24.0;
    let margin_top = 22.0;
    let margin_bottom = 22.0;
    let header_title = diagram
        .title
        .clone()
        .unwrap_or_else(|| "Gantt Schedule".to_string());

    let mut sec_order: Vec<(Option<String>, Option<EditorialPhaseColor>)> = Vec::new();
    let mut sec_phase_lookup: BTreeMap<String, EditorialPhaseColor> = BTreeMap::new();
    for (idx, s) in diagram.sections.iter().enumerate() {
        let pc = s.phase_color.unwrap_or(PHASE_CYCLE[idx % PHASE_CYCLE.len()]);
        sec_phase_lookup.insert(s.name.clone(), pc);
        sec_order.push((Some(s.name.clone()), Some(pc)));
    }

    let mut has_unsectioned = false;
    for t in &diagram.tasks {
        match &t.section {
            Some(name) => {
                if !sec_phase_lookup.contains_key(name) {
                    let pc = t
                        .phase_color
                        .unwrap_or(PHASE_CYCLE[sec_order.len() % PHASE_CYCLE.len()]);
                    sec_phase_lookup.insert(name.clone(), pc);
                    sec_order.push((Some(name.clone()), Some(pc)));
                }
            }
            None => has_unsectioned = true,
        }
    }
    if has_unsectioned {
        sec_order.insert(0, (None, None));
    }

    let mut grouped_indices: Vec<(Option<String>, Option<EditorialPhaseColor>, Vec<usize>)> =
        Vec::new();
    for (sec_name, pc) in sec_order {
        let idxs: Vec<usize> = diagram
            .tasks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.section == sec_name)
            .map(|(i, _)| i)
            .collect();
        if !idxs.is_empty() {
            grouped_indices.push((sec_name, pc, idxs));
        }
    }

    let origin_epoch = find_origin_epoch_day(diagram);
    let min_day = diagram
        .tasks
        .iter()
        .map(|t| t.start_day)
        .fold(f64::INFINITY, f64::min);
    let min_day = if min_day.is_finite() { min_day.min(0.0) } else { 0.0 };
    let max_end = diagram
        .tasks
        .iter()
        .map(|t| t.start_day + t.duration_days.max(0.0))
        .fold(0.0_f64, f64::max);
    let span_days = (max_end - min_day).max(1.0);

    let range_pill = if let Some(origin) = origin_epoch {
        let start_d = origin + min_day.round() as i64;
        let end_d = origin + max_end.round() as i64;
        format!(
            "{} – {} · {}",
            format_short_date(start_d),
            format_short_date(end_d),
            format_duration_label(span_days)
        )
    } else {
        format!(
            "Day {} – Day {} · {}",
            min_day.round() as i64,
            max_end.round() as i64,
            format_duration_label(span_days)
        )
    };

    let section_count = grouped_indices.iter().filter(|(n, _, _)| n.is_some()).count();
    let crit_count = diagram
        .tasks
        .iter()
        .filter(|t| t.status == GanttStatus::Crit)
        .count();
    let header_subtitle = diagram.subtitle.clone().unwrap_or_else(|| {
        if section_count > 0 {
            format!(
                "{} sections · {} tasks · {} critical",
                section_count,
                diagram.tasks.len(),
                crit_count
            )
        } else {
            format!("{} tasks · {} critical", diagram.tasks.len(), crit_count)
        }
    });

    let (row_h, bar_h, sec_h, base_tl_w) = match density {
        LayoutDensity::Compact => (34.0, 20.0, 28.0, 680.0),
        LayoutDensity::Balanced => (40.0, 22.0, 32.0, 760.0),
        LayoutDensity::Spacious => (46.0, 24.0, 36.0, 860.0),
    };

    let max_task_lbl = diagram
        .tasks
        .iter()
        .map(|t| text_width(&t.label, 12.0, false, 0.0))
        .fold(140.0_f64, f64::max);
    let max_sec_lbl = grouped_indices
        .iter()
        .filter_map(|(n, _, _)| n.as_deref())
        .map(|n| text_width(&n.to_uppercase(), 10.0, true, 0.08) + 74.0)
        .fold(140.0_f64, f64::max);
    let label_col_w = ceil4(max_task_lbl.max(max_sec_lbl).plus_pad(44.0).clamp(220.0, 340.0));

    let px_per_day = (base_tl_w / span_days).clamp(7.0, 42.0);
    let raw_tl_w = (span_days * px_per_day).max(520.0);

    // Extra right padding for rightmost milestone/duration pill labels
    let mut extra_right_px = 48.0_f64;
    for t in &diagram.tasks {
        let end_x = (t.start_day + t.duration_days.max(0.0) - min_day) * px_per_day;
        let is_ms = t.status == GanttStatus::Milestone || t.duration_days <= 0.0;
        let lbl_w = if is_ms {
            text_width(&t.label, 10.5, false, 0.0) + 56.0
        } else {
            let bw = (t.duration_days * px_per_day).max(12.0);
            let dur = format_duration_label(t.duration_days);
            let pw = text_width(&dur, 9.5, true, 0.02) + 14.0;
            if bw >= pw + 12.0 {
                12.0
            } else {
                pw + 18.0
            }
        };
        let overflow = (end_x + lbl_w) - raw_tl_w;
        if overflow > extra_right_px {
            extra_right_px = overflow;
        }
    }
    let timeline_w = ceil4(raw_tl_w + extra_right_px.min(220.0));

    let chart_x = margin_x;
    let timeline_x = chart_x + label_col_w;
    let chart_w = label_col_w + timeline_w;
    let svg_w = chart_w + margin_x;

    // Header band layout
    let title_y = margin_top + 18.0;
    let subtitle_y = title_y + 20.0;
    let legend_y = subtitle_y + 18.0;
    let chart_y = legend_y + 32.0;
    let timeline_header_h = 42.0;
    let grid_top = chart_y + timeline_header_h;

    let mut cur_y = grid_top;
    let mut placed_sections = Vec::new();
    let mut placed_tasks = Vec::with_capacity(diagram.tasks.len());

    for (sec_opt, pc, idxs) in &grouped_indices {
        if let Some(sec_name) = sec_opt {
            placed_sections.push(PlacedSection {
                name: sec_name.clone(),
                phase_color: *pc,
                y: cur_y,
                h: sec_h,
                task_count: idxs.len(),
            });
            cur_y += sec_h;
        }
        for &ti in idxs {
            let t = &diagram.tasks[ti];
            let is_ms = t.status == GanttStatus::Milestone || t.duration_days <= 0.0;
            let bar_x = round4(timeline_x + (t.start_day - min_day) * px_per_day);
            let bar_w = if is_ms {
                0.0
            } else {
                round4((t.duration_days * px_per_day).max(12.0))
            };
            let row_cy = cur_y + row_h / 2.0;
            let bar_y = round4(row_cy - bar_h / 2.0);
            let dur_label = format_duration_label(t.duration_days);
            let pill_w = ceil4(text_width(&dur_label, 9.5, true, 0.02) + 14.0).max(28.0);
            let pill_inside = !is_ms && bar_w >= pill_w + 14.0;
            let palette = task_palette(t, *pc);

            placed_tasks.push(PlacedTask {
                task_idx: ti,
                row_y: cur_y,
                row_h,
                row_cy,
                bar_x,
                bar_y,
                bar_w,
                bar_h,
                is_milestone: is_ms,
                palette,
                dur_label,
                pill_inside,
                pill_w,
            });
            cur_y += row_h;
        }
    }

    let chart_bottom = if placed_tasks.is_empty() {
        grid_top + 64.0
    } else {
        cur_y
    };
    let svg_h = chart_bottom + margin_bottom;

    // Adaptive timeline ticks
    let tick_candidates = [1_i64, 2, 5, 7, 14, 30, 60, 90];
    let tick_step = tick_candidates
        .iter()
        .copied()
        .find(|&step| (step as f64) * px_per_day >= 58.0)
        .unwrap_or(90);

    let max_tick_day = (span_days + (extra_right_px / px_per_day) * 0.6).floor() as i64;
    let mut ticks = Vec::new();
    let mut d = 0_i64;
    let mut week_num = 1_i64;
    while d <= max_tick_day {
        let tx = round4(timeline_x + (d as f64) * px_per_day);
        if tx <= timeline_x + timeline_w - 6.0 {
            let (top_label, bottom_label) = if let Some(origin) = origin_epoch {
                let cal = origin + min_day.round() as i64 + d;
                let (yr, mo, _) = civil_from_days(cal);
                let top = if tick_step == 7 {
                    format!("W{week_num}")
                } else if tick_step >= 30 {
                    format!("{yr}")
                } else {
                    month_short(mo).to_string()
                };
                (top, format_short_date(cal))
            } else {
                let top = if tick_step == 7 {
                    format!("W{week_num}")
                } else {
                    "DAY".to_string()
                };
                (top, format!("D{}", min_day.round() as i64 + d))
            };
            ticks.push(TickMark {
                day_offset: d as f64,
                x: tx,
                top_label,
                bottom_label,
            });
        }
        d += tick_step;
        week_num += (tick_step / 7).max(1);
    }

    // Legend items: always show core semantic statuses used (plus Done/Active/Crit/Milestone)
    let has_normal = diagram.tasks.iter().any(|t| t.status == GanttStatus::Normal);
    let mut legend_items = vec![
        (GanttStatus::Done, tone_palette(EditorialTone::Closed), false),
        (GanttStatus::Active, tone_palette(EditorialTone::Link), false),
        (GanttStatus::Crit, tone_palette(EditorialTone::Focal), false),
        (GanttStatus::Milestone, tone_palette(EditorialTone::Warn), true),
    ];
    if has_normal {
        legend_items.push((GanttStatus::Normal, tone_palette(EditorialTone::Default), false));
    }

    GanttLayout {
        svg_w,
        svg_h,
        margin_x,
        chart_x,
        chart_y,
        chart_w,
        chart_bottom,
        label_col_w,
        timeline_x,
        timeline_w,
        timeline_header_h,
        grid_top,
        header_title,
        header_subtitle,
        range_pill,
        placed_sections,
        placed_tasks,
        ticks,
        legend_items,
        legend_y,
    }
}

trait PlusPad {
    fn plus_pad(self, p: f64) -> f64;
}

impl PlusPad for f64 {
    fn plus_pad(self, p: f64) -> f64 {
        self + p
    }
}

fn dependency_path(
    src_x: f64,
    src_y: f64,
    dst_x: f64,
    dst_y: f64,
    gutter_y: f64,
    style: EdgeStyle,
) -> String {
    let lead = 10.0;
    let pts: Vec<(f64, f64)> = if dst_x >= src_x + 14.0 {
        let mid_x = round4(src_x + ((dst_x - src_x) * 0.45).clamp(8.0, 22.0));
        vec![(src_x, src_y), (mid_x, src_y), (mid_x, dst_y), (dst_x, dst_y)]
    } else {
        let out_x = round4(src_x + lead);
        let in_x = round4(dst_x - lead);
        vec![
            (src_x, src_y),
            (out_x, src_y),
            (out_x, gutter_y),
            (in_x, gutter_y),
            (in_x, dst_y),
            (dst_x, dst_y),
        ]
    };

    match style {
        EdgeStyle::Sharp => {
            let mut s = format!("M{},{}", fmt_num(pts[0].0), fmt_num(pts[0].1));
            for &(x, y) in &pts[1..] {
                s.push_str(&format!(" L{},{}", fmt_num(x), fmt_num(y)));
            }
            s
        }
        EdgeStyle::Curved if pts.len() == 4 => {
            let dx = (dst_x - src_x).abs();
            let c = (dx * 0.45).clamp(12.0, 32.0);
            format!(
                "M{},{} C{},{} {},{} {},{}",
                fmt_num(src_x),
                fmt_num(src_y),
                fmt_num(src_x + c),
                fmt_num(src_y),
                fmt_num(dst_x - c),
                fmt_num(dst_y),
                fmt_num(dst_x),
                fmt_num(dst_y),
            )
        }
        EdgeStyle::Rounded | EdgeStyle::Curved => {
            let r_max = 5.0_f64;
            let mut d = format!("M{},{}", fmt_num(pts[0].0), fmt_num(pts[0].1));
            for i in 1..(pts.len() - 1) {
                let (px, py) = pts[i - 1];
                let (cx, cy) = pts[i];
                let (nx, ny) = pts[i + 1];
                let dx1 = cx - px;
                let dy1 = cy - py;
                let dx2 = nx - cx;
                let dy2 = ny - cy;
                let l1 = (dx1 * dx1 + dy1 * dy1).sqrt();
                let l2 = (dx2 * dx2 + dy2 * dy2).sqrt();
                if l1 < 1e-6 || l2 < 1e-6 {
                    continue;
                }
                let r = r_max.min(l1 * 0.45).min(l2 * 0.45);
                let ax = cx - (dx1 / l1) * r;
                let ay = cy - (dy1 / l1) * r;
                let bx = cx + (dx2 / l2) * r;
                let by = cy + (dy2 / l2) * r;
                d.push_str(&format!(
                    " L{},{} Q{},{} {},{}",
                    fmt_num(ax),
                    fmt_num(ay),
                    fmt_num(cx),
                    fmt_num(cy),
                    fmt_num(bx),
                    fmt_num(by)
                ));
            }
            let last = pts[pts.len() - 1];
            d.push_str(&format!(" L{},{}", fmt_num(last.0), fmt_num(last.1)));
            d
        }
    }
}

pub fn render_gantt_svg(
    diagram: &GanttDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let layout = compute_gantt_layout(diagram, resolved.density);

    let seq = next_svg_seq();
    let slug = slugify(&diagram.id, "gantt");
    let root_id = format!("{slug}-gantt-{seq}-svg");
    let title_id = format!("{slug}-gantt-{seq}-title");
    let desc_id = format!("{slug}-gantt-{seq}-desc");
    let m_prefix = format!("gantt-{seq}-");

    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let full_css = format!(
        "{base_css}\n#{root_id} .gantt-bar {{ transition: filter 0.16s ease, opacity 0.16s ease; }}\n\
         #{root_id} .node:hover .gantt-bar {{ filter: drop-shadow(0 3px 8px var(--sc-shadow)); }}\n\
         #{root_id} .is-dim {{ opacity: 0.25; }}"
    );
    let mut out: Vec<String> = Vec::new();
    push_svg_preamble(
        &mut out,
        &SvgHeaderSpec {
            xml_decl: false,
            root_id: &root_id,
            title_id: &title_id,
            desc_id: &desc_id,
            theme: resolved.theme,
            width: layout.svg_w,
            height: layout.svg_h,
            extra_style: None,
            title: &layout.header_title,
            desc: &layout.header_subtitle,
            css: &full_css,
        },
    );
    push_dot_grid_pattern(&mut out, &m_prefix, "0.42");
    out.push(format!(
        "  <marker id=\"{m_prefix}arrow\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-arrow)\"/></marker>"
    ));
    out.push(format!(
        "  <marker id=\"{m_prefix}arrow-focal\" markerWidth=\"8\" markerHeight=\"6\" refX=\"6.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-tone-focal-stroke)\"/></marker>"
    ));
    for (name, stop_top, stop_bot) in [
        ("done", "var(--sc-tone-closed-fill)", "var(--sc-tone-closed-pill)"),
        ("active", "var(--sc-tone-link-fill)", "var(--sc-tone-link-pill)"),
        ("crit", "var(--sc-tone-focal-fill)", "var(--sc-tone-focal-pill)"),
        ("warn", "var(--sc-tone-warn-fill)", "var(--sc-tone-warn-pill)"),
    ] {
        out.push(format!(
            "  <linearGradient id=\"{m_prefix}grad-{name}\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\"><stop offset=\"0%\" stop-color=\"{stop_top}\"/><stop offset=\"100%\" stop-color=\"{stop_bot}\" stop-opacity=\"0.78\"/></linearGradient>"
        ));
    }
    for (pi, pt) in layout.placed_tasks.iter().enumerate() {
        if !pt.is_milestone {
            out.push(format!(
                "  <clipPath id=\"{m_prefix}bar-clip-{pi}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\"/></clipPath>",
                fmt_num(pt.bar_x),
                fmt_num(pt.bar_y),
                fmt_num(pt.bar_w),
                fmt_num(pt.bar_h),
            ));
        }
    }
    out.push("</defs>".to_string());

    // Paper & subtle dot matrix
    out.push("<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>".to_string());
    out.push(format!(
        "<rect width=\"{}\" height=\"{}\" rx=\"10\" fill=\"url(#{m_prefix}grid)\"/>",
        fmt_num(layout.svg_w),
        fmt_num(layout.svg_h),
    ));

    // Header band: Title + Subtitle + Date Range Summary Pill + Semantic Legend
    let title_y = 40.0;
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"18\" font-weight=\"700\" font-family=\"{FONT_SANS}\">{}</text>",
        fmt_num(layout.margin_x),
        fmt_num(title_y),
        esc_xml(&layout.header_title),
    ));
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\">{}</text>",
        fmt_num(layout.margin_x),
        fmt_num(title_y + 20.0),
        esc_xml(&layout.header_subtitle),
    ));

    let range_w = ceil4(text_width(&layout.range_pill, 10.0, true, 0.03) + 22.0).max(110.0);
    let range_x = round4(layout.svg_w - layout.margin_x - range_w);
    let range_y = title_y - 14.0;
    out.push(format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"24\" rx=\"12\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
        fmt_num(range_x),
        fmt_num(range_y),
        fmt_num(range_w),
    ));
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
        fmt_num(range_x + range_w / 2.0),
        fmt_num(range_y + 12.0),
        esc_xml(&layout.range_pill),
    ));

    // Semantic Legend strip
    let mut lx = layout.margin_x;
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"9\" font-weight=\"600\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.12em\" dominant-baseline=\"central\">LEGEND</text>",
        fmt_num(lx),
        fmt_num(layout.legend_y + 7.0),
    ));
    lx += 62.0;
    for (status, pal, is_diamond) in &layout.legend_items {
        if *is_diamond {
            let cx = lx + 7.0;
            let cy = layout.legend_y + 7.0;
            out.push(format!(
                "<polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\"/>",
                fmt_num(cx),
                fmt_num(cy - 6.0),
                fmt_num(cx + 6.0),
                fmt_num(cy),
                fmt_num(cx),
                fmt_num(cy + 6.0),
                fmt_num(cx - 6.0),
                fmt_num(cy),
                pal.fill,
                pal.stroke,
            ));
            lx += 20.0;
        } else {
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"18\" height=\"12\" rx=\"4\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.3\"/>",
                fmt_num(lx),
                fmt_num(layout.legend_y + 1.0),
                pal.fill,
                pal.stroke,
            ));
            lx += 24.0;
        }
        let lbl = status.label();
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-pill-text)\" font-size=\"10.5\" font-weight=\"500\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(lx),
            fmt_num(layout.legend_y + 7.0),
            esc_xml(lbl),
        ));
        lx += text_width(lbl, 10.5, false, 0.0) + 18.0;
    }

    // Outer chart frame
    let chart_h = layout.chart_bottom - layout.chart_y;
    out.push(format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"var(--sc-paper)\" fill-opacity=\"0.78\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
        fmt_num(layout.chart_x),
        fmt_num(layout.chart_y),
        fmt_num(layout.chart_w),
        fmt_num(chart_h),
    ));

    // Timeline header bar
    out.push(format!(
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"var(--sc-zone-fill)\"/>",
        fmt_num(layout.chart_x),
        fmt_num(layout.chart_y),
        fmt_num(layout.chart_w),
        fmt_num(layout.timeline_header_h),
    ));
    out.push(format!(
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
        fmt_num(layout.chart_x),
        fmt_num(layout.grid_top),
        fmt_num(layout.chart_x + layout.chart_w),
        fmt_num(layout.grid_top),
    ));
    out.push(format!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.12em\" dominant-baseline=\"central\">TASK / WORKSTREAM</text>",
        fmt_num(layout.chart_x + 14.0),
        fmt_num(layout.chart_y + layout.timeline_header_h / 2.0),
    ));

    // Alternating row bands & section headers
    for (ri, pt) in layout.placed_tasks.iter().enumerate() {
        if ri % 2 == 1 {
            out.push(format!(
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"var(--sc-zone-fill)\" opacity=\"0.42\"/>",
                fmt_num(layout.chart_x + 1.0),
                fmt_num(pt.row_y),
                fmt_num(layout.chart_w - 2.0),
                fmt_num(pt.row_h),
            ));
        }
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"0.65\" opacity=\"0.65\"/>",
            fmt_num(layout.chart_x),
            fmt_num(pt.row_y + pt.row_h),
            fmt_num(layout.chart_x + layout.chart_w),
            fmt_num(pt.row_y + pt.row_h),
        ));
    }

    for sec in &layout.placed_sections {
        let pal = sec
            .phase_color
            .map(phase_palette)
            .unwrap_or_else(|| tone_palette(EditorialTone::Default));
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\" opacity=\"0.55\"/>",
            fmt_num(layout.chart_x + 1.0),
            fmt_num(sec.y),
            fmt_num(layout.chart_w - 2.0),
            fmt_num(sec.h),
            pal.fill,
        ));
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"3.5\" height=\"{}\" fill=\"{}\"/>",
            fmt_num(layout.chart_x + 1.0),
            fmt_num(sec.y),
            fmt_num(sec.h),
            pal.accent,
        ));
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"0.85\"/>",
            fmt_num(layout.chart_x),
            fmt_num(sec.y + sec.h),
            fmt_num(layout.chart_x + layout.chart_w),
            fmt_num(sec.y + sec.h),
        ));
        let max_sec_w = layout.label_col_w - 78.0;
        let sec_title = truncate_text_to_width(&sec.name.to_uppercase(), max_sec_w, 9.5);
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.08em\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.chart_x + 14.0),
            fmt_num(sec.y + sec.h / 2.0),
            pal.sub_text,
            esc_xml(&sec_title),
        ));
        let count_lbl = format!("{}", sec.task_count);
        let cw = 22.0;
        let cx = layout.timeline_x - cw - 10.0;
        let cy = sec.y + (sec.h - 16.0) / 2.0;
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"8\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.8\"/>",
            fmt_num(cx),
            fmt_num(cy),
            fmt_num(cw),
            pal.pill_fill,
            pal.tag_stroke,
        ));
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"9\" font-weight=\"700\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            fmt_num(cx + cw / 2.0),
            fmt_num(cy + 8.0),
            pal.sub_text,
            count_lbl,
        ));
    }

    // Column divider
    out.push(format!(
        "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
        fmt_num(layout.timeline_x),
        fmt_num(layout.chart_y),
        fmt_num(layout.timeline_x),
        fmt_num(layout.chart_bottom),
    ));

    // Adaptive timeline ticks + vertical dashed gridlines
    for tick in &layout.ticks {
        let is_zero = tick.day_offset.abs() < 1e-6;
        if !is_zero {
            out.push(format!(
                "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-grid)\" stroke-width=\"1\" stroke-dasharray=\"3,3\" opacity=\"0.75\"/>",
                fmt_num(tick.x),
                fmt_num(layout.grid_top),
                fmt_num(tick.x),
                fmt_num(layout.chart_bottom),
            ));
        }
        out.push(format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
            fmt_num(tick.x),
            fmt_num(layout.chart_y + 6.0),
            fmt_num(tick.x),
            fmt_num(layout.grid_top),
        ));
        let label_x = tick.x + 6.0;
        if label_x + 42.0 <= layout.timeline_x + layout.timeline_w {
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-soft)\" font-size=\"8.5\" font-weight=\"700\" font-family=\"{FONT_MONO}\" letter-spacing=\"0.06em\">{}</text>",
                fmt_num(label_x),
                fmt_num(layout.chart_y + 17.0),
                esc_xml(&tick.top_label),
            ));
            out.push(format!(
                "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"10.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\">{}</text>",
                fmt_num(label_x),
                fmt_num(layout.chart_y + 32.0),
                esc_xml(&tick.bottom_label),
            ));
        }
    }

    if diagram.tasks.is_empty() {
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"12\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\">No scheduled tasks</text>",
            fmt_num(layout.timeline_x + layout.timeline_w / 2.0),
            fmt_num(layout.grid_top + 34.0),
        ));
    }

    // Dependency connectors (drawn beneath task bars)
    let mut pt_by_id: BTreeMap<&str, &PlacedTask> = BTreeMap::new();
    for pt in &layout.placed_tasks {
        pt_by_id.insert(diagram.tasks[pt.task_idx].id.as_str(), pt);
    }

    for pt in &layout.placed_tasks {
        let task = &diagram.tasks[pt.task_idx];
        let dst_x = if pt.is_milestone {
            pt.bar_x - 10.0
        } else {
            pt.bar_x - 2.0
        };
        let dst_y = pt.row_cy;

        for dep_id in &task.after {
            let Some(src_pt) = pt_by_id.get(dep_id.as_str()) else {
                continue;
            };
            let src_task = &diagram.tasks[src_pt.task_idx];
            let src_x = if src_pt.is_milestone {
                src_pt.bar_x + 9.0
            } else {
                src_pt.bar_x + src_pt.bar_w
            };
            let src_y = src_pt.row_cy;
            let gutter_y = if src_y < dst_y {
                pt.row_y + 3.0
            } else {
                pt.row_y + pt.row_h - 3.0
            };
            let path_d = dependency_path(
                src_x,
                src_y,
                dst_x,
                dst_y,
                gutter_y,
                resolved.edge_style,
            );
            let is_crit_edge =
                task.status == GanttStatus::Crit || src_task.status == GanttStatus::Crit;
            let stroke = if is_crit_edge {
                "var(--sc-tone-focal-stroke)"
            } else {
                "var(--sc-edge)"
            };
            let marker = if is_crit_edge {
                format!("{m_prefix}arrow-focal")
            } else {
                format!("{m_prefix}arrow")
            };
            let sw = if is_crit_edge { "1.5" } else { "1.25" };
            out.push(format!(
                "<g class=\"edge\" data-from=\"{}\" data-to=\"{}\"><path class=\"edge-stroke\" d=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" marker-end=\"url(#{})\"/></g>",
                esc_xml(dep_id),
                esc_xml(&task.id),
                path_d,
                stroke,
                sw,
                marker,
            ));
        }
    }

    // Task rows: left labels + bars/milestones + duration pills
    for (pi, pt) in layout.placed_tasks.iter().enumerate() {
        let task = &diagram.tasks[pt.task_idx];
        let pal = pt.palette;
        let max_lbl_w = layout.label_col_w - 38.0;
        let short_lbl = truncate_text_to_width(&task.label, max_lbl_w, 12.0);

        out.push(format!(
            "<g class=\"node\" data-id=\"{}\" data-status=\"{}\">",
            esc_xml(&task.id),
            task.status.as_str(),
        ));

        // Left column status dot & label
        out.push(format!(
            "  <circle cx=\"{}\" cy=\"{}\" r=\"3.5\" fill=\"{}\"/>",
            fmt_num(layout.chart_x + 16.0),
            fmt_num(pt.row_cy),
            pal.stroke,
        ));
        let lbl_weight = if task.status == GanttStatus::Crit || pt.is_milestone {
            "600"
        } else {
            "500"
        };
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"12\" font-weight=\"{}\" font-family=\"{FONT_SANS}\" dominant-baseline=\"central\">{}</text>",
            fmt_num(layout.chart_x + 28.0),
            fmt_num(pt.row_cy),
            lbl_weight,
            esc_xml(&short_lbl),
        ));

        let fill_grad = if pal.css_class == "tone-focal" {
            format!("url(#{m_prefix}grad-crit)")
        } else {
            format!("url(#{m_prefix}grad-warn)")
        };
        if pt.is_milestone {
            let mx = pt.bar_x;
            let my = pt.row_cy;
            let r = 8.5;
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"12\" fill=\"{}\" opacity=\"0.35\"/>",
                fmt_num(mx),
                fmt_num(my),
                pal.pill_fill,
            ));
            out.push(format!(
                "  <polygon class=\"gantt-bar\" points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                fmt_num(mx),
                fmt_num(my - r),
                fmt_num(mx + r),
                fmt_num(my),
                fmt_num(mx),
                fmt_num(my + r),
                fmt_num(mx - r),
                fmt_num(my),
                fill_grad,
                pal.stroke,
            ));
            let ms_text = format!("◆ {}", task.label);
            let ms_w = ceil4(text_width(&ms_text, 10.0, false, 0.0) + 16.0);
            let px = mx + 14.0;
            let py = my - 10.0;
            out.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"20\" rx=\"10\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
                fmt_num(px),
                fmt_num(py),
                fmt_num(ms_w),
                pal.pill_fill,
                pal.tag_stroke,
            ));
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"{}\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_SANS}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(px + ms_w / 2.0),
                fmt_num(my),
                pal.text,
                esc_xml(&ms_text),
            ));
        } else {
            let fill_ref = match task.status {
                GanttStatus::Done => format!("url(#{m_prefix}grad-done)"),
                GanttStatus::Active => format!("url(#{m_prefix}grad-active)"),
                GanttStatus::Crit => format!("url(#{m_prefix}grad-crit)"),
                GanttStatus::Milestone => format!("url(#{m_prefix}grad-warn)"),
                GanttStatus::Normal => pal.fill.to_string(),
            };
            let sw = if task.status == GanttStatus::Crit {
                "1.6"
            } else {
                "1.3"
            };
            out.push(format!(
                "  <rect class=\"gantt-bar\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"/>",
                fmt_num(pt.bar_x),
                fmt_num(pt.bar_y),
                fmt_num(pt.bar_w),
                fmt_num(pt.bar_h),
                fill_ref,
                pal.stroke,
                sw,
            ));
            // Clipped left accent stripe inside rounded bar
            out.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"4\" height=\"{}\" fill=\"{}\" clip-path=\"url(#{m_prefix}bar-clip-{pi})\"/>",
                fmt_num(pt.bar_x),
                fmt_num(pt.bar_y),
                fmt_num(pt.bar_h),
                pal.accent,
            ));

            // Duration pill inside or beside bar (never clipped)
            let (px, pfill, pstroke, psw, ptxt) = if pt.pill_inside {
                (pt.bar_x + pt.bar_w - pt.pill_w - 5.0, pal.pill_fill, pal.tag_stroke, "0.8", pal.text)
            } else {
                (pt.bar_x + pt.bar_w + 7.0, "var(--sc-pill-bg)", "var(--sc-pill-border)", "0.9", "var(--sc-pill-text)")
            };
            out.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"16\" rx=\"8\" fill=\"{pfill}\" stroke=\"{pstroke}\" stroke-width=\"{psw}\"/>\n  <text x=\"{}\" y=\"{}\" fill=\"{ptxt}\" font-size=\"9.5\" font-weight=\"600\" font-family=\"{FONT_MONO}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                fmt_num(px), fmt_num(pt.row_cy - 8.0), fmt_num(pt.pill_w),
                fmt_num(px + pt.pill_w / 2.0), fmt_num(pt.row_cy), esc_xml(&pt.dur_label),
            ));
        }

        out.push("</g>".to_string());
    }

    out.push("</svg>".to_string());
    Ok(BuiltSvg {
        svg: out.join("\n"),
        width: layout.svg_w,
        height: layout.svg_h,
    })
}

pub fn render_gantt_html(
    diagram: &GanttDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_gantt_svg(diagram, options)?;
    let title = diagram.title.as_deref().unwrap_or("Gantt Schedule");
    let origin_epoch = find_origin_epoch_day(diagram);
    let min_day = diagram
        .tasks
        .iter()
        .map(|t| t.start_day)
        .fold(f64::INFINITY, f64::min);
    let min_day = if min_day.is_finite() { min_day.min(0.0) } else { 0.0 };
    let max_end = diagram
        .tasks
        .iter()
        .map(|t| t.start_day + t.duration_days.max(0.0))
        .fold(0.0_f64, f64::max);
    let span_days = (max_end - min_day).max(0.0);
    let done_count = diagram.tasks.iter().filter(|t| t.status == GanttStatus::Done).count();
    let crit_count = diagram.tasks.iter().filter(|t| t.status == GanttStatus::Crit).count();
    let milestone_count = diagram
        .tasks
        .iter()
        .filter(|t| t.status == GanttStatus::Milestone || t.duration_days <= 0.0)
        .count();
    let sec_count: BTreeSet<&str> = diagram.tasks.iter().filter_map(|t| t.section.as_deref()).collect();
    let span_note = origin_epoch
        .map(|o| {
            format!(
                "{} – {}",
                format_short_date(o + min_day.round() as i64),
                format_short_date(o + max_end.round() as i64)
            )
        })
        .unwrap_or_else(|| "Relative schedule".to_string());
    let subtitle = diagram.subtitle.clone().unwrap_or_else(|| {
        format!(
            "{} tasks across {} workstreams ({})",
            diagram.tasks.len(),
            sec_count.len().max(1),
            span_note
        )
    });
    let table_rows = diagram
        .tasks
        .iter()
        .map(|t| {
            let start_str = origin_epoch
                .map(|o| format_short_date(o + t.start_day.round() as i64))
                .unwrap_or_else(|| format!("Day {}", t.start_day.round() as i64));
            let deps = if t.after.is_empty() { "—".to_string() } else { t.after.join(", ") };
            vec![
                t.label.clone(),
                t.section.clone().unwrap_or_else(|| "General".to_string()),
                t.id.clone(),
                t.status.label().to_string(),
                start_str,
                format_duration_label(t.duration_days),
                deps,
            ]
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "GANTT SCHEDULE",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} tasks · {}×{}",
                diagram.tasks.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics: vec![
                html_metric("Tasks", diagram.tasks.len(), Some(format!("{} sections", sec_count.len())), false),
                html_metric("Timeline Span", format_duration_label(span_days), Some(span_note), false),
                html_metric("Critical", crit_count, Some("Critical path items".to_string()), crit_count > 0),
                html_metric("Done / Milestones", format!("{done_count} / {milestone_count}"), Some("Completed & gates".to_string()), false),
            ],
            table_heading: "Schedule Breakdown",
            table_headers: &["Task", "Section", "ID", "Status", "Start", "Duration", "Dependencies"],
            table_rows: Some(table_rows),
            footer_left: "Generated by eleganchart",
            footer_right: "Self-contained Gantt schedule",
        },
        options,
    )
}

fn excal_task_colors<'a>(
    pal: &'a HexPalette,
    task: &GanttTask,
    sec_pc: Option<EditorialPhaseColor>,
) -> (&'a str, &'a str, &'a str) {
    let ht = match task.status {
        GanttStatus::Done => &pal.tone_closed,
        GanttStatus::Active => &pal.tone_link,
        GanttStatus::Crit => &pal.tone_focal,
        GanttStatus::Milestone => {
            if task.tone == Some(EditorialTone::Focal) {
                &pal.tone_focal
            } else {
                &pal.tone_warn
            }
        }
        GanttStatus::Normal => match task.phase_color.or(sec_pc) {
            Some(pc) => pal.phase(pc),
            None => &pal.tone_default,
        },
    };
    (&ht.fill, &ht.stroke, &ht.text)
}

struct PendingDepArrow {
    id: String,
    src_x: f64,
    src_y: f64,
    pts: Vec<[f64; 2]>,
    stroke: String,
    start_id: String,
    end_id: String,
}

pub(crate) fn build_gantt_excalidraw_doc(
    diagram: &GanttDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let layout = compute_gantt_layout(diagram, resolved.density);
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let mut doc = ExcalidrawDoc::new(0x4741_4e54_5432_3032, pal.paper.clone());

    // Header title & subtitle
    doc.text(
        "gantt-title",
        layout.margin_x,
        22.0,
        layout.chart_w * 0.65,
        24.0,
        layout.header_title.clone(),
        18.0,
        2,
        "left",
        "top",
        &pal.ink,
        None,
    );
    doc.text(
        "gantt-subtitle",
        layout.margin_x,
        48.0,
        layout.chart_w * 0.7,
        16.0,
        format!("{} · {}", layout.header_subtitle, layout.range_pill),
        11.0,
        2,
        "left",
        "top",
        &pal.muted,
        None,
    );

    // Chart outer container
    doc.rect(
        "gantt-frame",
        layout.chart_x,
        layout.chart_y,
        layout.chart_w,
        layout.chart_bottom - layout.chart_y,
        &pal.paper_border,
        &pal.paper,
    )
    .stroke_width(1.0);

    // Header strip
    doc.rect(
        "gantt-head",
        layout.chart_x,
        layout.chart_y,
        layout.chart_w,
        layout.timeline_header_h,
        &pal.paper_border,
        &pal.zone_fill,
    )
    .stroke_width(1.0)
    .roundness(None);

    // Section bands
    for (si, sec) in layout.placed_sections.iter().enumerate() {
        let (fill, stroke, text_c) = sec
            .phase_color
            .map(|pc| pal.phase(pc))
            .map(|h| (h.fill.as_str(), h.stroke.as_str(), h.text.as_str()))
            .unwrap_or((&pal.zone_fill, &pal.paper_border, &pal.muted));
        doc.rect(
            format!("gantt-sec-{si}"),
            layout.chart_x,
            sec.y,
            layout.chart_w,
            sec.h,
            stroke,
            fill,
        )
        .stroke_width(1.0)
        .opacity(60)
        .roundness(None);
        doc.text(
            format!("gantt-sec-lbl-{si}"),
            layout.chart_x + 12.0,
            sec.y + (sec.h - 14.0) / 2.0,
            layout.label_col_w - 24.0,
            14.0,
            sec.name.to_uppercase(),
            10.0,
            3,
            "left",
            "middle",
            text_c,
            None,
        );
    }

    // Tick gridlines & header labels
    for (ti, tick) in layout.ticks.iter().enumerate() {
        doc.line(
            format!("gantt-tick-{ti}"),
            tick.x,
            layout.grid_top,
            tick.x,
            layout.chart_bottom,
            &pal.grid,
            1.0,
            "dashed",
        )
        .opacity(80);
        doc.text(
            format!("gantt-tick-lbl-{ti}"),
            tick.x + 4.0,
            layout.chart_y + 10.0,
            52.0,
            24.0,
            format!("{}\n{}", tick.top_label, tick.bottom_label),
            9.5,
            3,
            "left",
            "top",
            &pal.muted,
            None,
        );
    }

    let mut sec_phase_map: BTreeMap<&str, EditorialPhaseColor> = BTreeMap::new();
    for s in &layout.placed_sections {
        if let Some(pc) = s.phase_color {
            sec_phase_map.insert(s.name.as_str(), pc);
        }
    }

    let mut bar_id_by_task: BTreeMap<&str, String> = BTreeMap::new();
    let mut pt_by_id: BTreeMap<&str, &PlacedTask> = BTreeMap::new();
    for (pi, pt) in layout.placed_tasks.iter().enumerate() {
        let tid = diagram.tasks[pt.task_idx].id.as_str();
        bar_id_by_task.insert(tid, format!("gantt-bar-{pi}"));
        pt_by_id.insert(tid, pt);
    }

    let mut bound_by_task: BTreeMap<&str, Vec<ExcalidrawBoundRef>> = BTreeMap::new();
    let mut pending_arrows: Vec<PendingDepArrow> = Vec::new();
    for (pi, pt) in layout.placed_tasks.iter().enumerate() {
        let task = &diagram.tasks[pt.task_idx];
        let dst_x = if pt.is_milestone {
            pt.bar_x - 9.0
        } else {
            pt.bar_x
        };
        let dst_y = pt.row_cy;
        for (di, dep_id) in task.after.iter().enumerate() {
            let Some(src_pt) = pt_by_id.get(dep_id.as_str()) else {
                continue;
            };
            let src_task = &diagram.tasks[src_pt.task_idx];
            let src_x = if src_pt.is_milestone {
                src_pt.bar_x + 9.0
            } else {
                src_pt.bar_x + src_pt.bar_w
            };
            let src_y = src_pt.row_cy;
            let aid = format!("gantt-dep-{pi}-{di}");
            bound_by_task
                .entry(dep_id.as_str())
                .or_default()
                .push(ExcalidrawBoundRef {
                    id: aid.clone(),
                    kind: "arrow".to_string(),
                });
            bound_by_task
                .entry(task.id.as_str())
                .or_default()
                .push(ExcalidrawBoundRef {
                    id: aid.clone(),
                    kind: "arrow".to_string(),
                });

            let rel_pts = if dst_x >= src_x + 12.0 {
                let mx = round4((dst_x - src_x) * 0.45);
                vec![
                    [0.0, 0.0],
                    [mx, 0.0],
                    [mx, round4(dst_y - src_y)],
                    [round4(dst_x - src_x), round4(dst_y - src_y)],
                ]
            } else {
                let gy = if src_y < dst_y {
                    pt.row_y + 3.0 - src_y
                } else {
                    pt.row_y + pt.row_h - 3.0 - src_y
                };
                vec![
                    [0.0, 0.0],
                    [10.0, 0.0],
                    [10.0, round4(gy)],
                    [round4(dst_x - 10.0 - src_x), round4(gy)],
                    [round4(dst_x - 10.0 - src_x), round4(dst_y - src_y)],
                    [round4(dst_x - src_x), round4(dst_y - src_y)],
                ]
            };

            let stroke = if task.status == GanttStatus::Crit || src_task.status == GanttStatus::Crit
            {
                pal.tone_focal.stroke.clone()
            } else {
                pal.edge.clone()
            };
            pending_arrows.push(PendingDepArrow {
                id: aid,
                src_x,
                src_y,
                pts: rel_pts,
                stroke,
                start_id: bar_id_by_task[dep_id.as_str()].clone(),
                end_id: bar_id_by_task[task.id.as_str()].clone(),
            });
        }
    }

    // Task labels + bars/milestones
    for (pi, pt) in layout.placed_tasks.iter().enumerate() {
        let task = &diagram.tasks[pt.task_idx];
        let sec_pc = task
            .section
            .as_deref()
            .and_then(|s| sec_phase_map.get(s).copied());
        let (fill, stroke, text_c) = excal_task_colors(&pal, task, sec_pc);

        doc.text(
            format!("gantt-lbl-{pi}"),
            layout.chart_x + 14.0,
            pt.row_cy - 8.0,
            layout.label_col_w - 24.0,
            16.0,
            task.label.clone(),
            12.0,
            2,
            "left",
            "middle",
            &pal.ink,
            None,
        );

        let bar_id = format!("gantt-bar-{pi}");
        let bar_txt_id = format!("gantt-bar-txt-{pi}");
        let mut bound = bound_by_task.remove(task.id.as_str()).unwrap_or_default();

        if pt.is_milestone {
            let ms_size = 18.0;
            doc.diamond(
                bar_id.clone(),
                pt.bar_x - ms_size / 2.0,
                pt.row_cy - ms_size / 2.0,
                ms_size,
                ms_size,
                stroke,
                fill,
            )
            .roundness(None)
            .bound(bound);
            doc.text(
                bar_txt_id,
                pt.bar_x + 14.0,
                pt.row_cy - 7.0,
                120.0,
                14.0,
                task.label.clone(),
                10.0,
                2,
                "left",
                "middle",
                text_c,
                None,
            );
        } else {
            bound.push(ExcalidrawBoundRef {
                id: bar_txt_id.clone(),
                kind: "text".to_string(),
            });
            doc.rect(
                bar_id.clone(),
                pt.bar_x,
                pt.bar_y,
                pt.bar_w,
                pt.bar_h,
                stroke,
                fill,
            )
            .bound(bound);
            let (tx, tw, align, color, cont) = if pt.pill_inside {
                (pt.bar_x + 4.0, (pt.bar_w - 8.0).max(16.0), "center", text_c, Some(bar_id.as_str()))
            } else {
                (pt.bar_x + pt.bar_w + 6.0, pt.pill_w, "left", pal.pill_text.as_str(), None)
            };
            doc.text(bar_txt_id, tx, pt.row_cy - 7.0, tw, 14.0, pt.dur_label.clone(), 10.0, 3, align, "middle", color, cont);
        }
    }

    for arr in pending_arrows {
        doc.arrow(
            arr.id,
            arr.src_x,
            arr.src_y,
            arr.pts,
            &arr.stroke,
            1.4,
            "solid",
        )
        .start_binding(Some(arr.start_id), 2.0)
        .end_binding(Some(arr.end_id), 2.0);
    }

    Ok(doc)
}

pub fn render_gantt_excalidraw(
    diagram: &GanttDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_gantt_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE_GANTT_MMD: &str = include_str!("../../../examples/complex/release-gantt.mmd");

    fn assert_svg_valid(svg: &str) {
        assert!(svg.starts_with("<svg "), "SVG must start with <svg");
        assert!(svg.ends_with("</svg>"), "SVG must end with </svg>");
        assert!(!svg.contains("NaN"), "SVG must not contain NaN");
        assert!(!svg.contains("Infinity"), "SVG must not contain Infinity");
    }

    #[test]
    fn parses_complex_release_gantt_fixture() {
        let diag = parse_mermaid_gantt(RELEASE_GANTT_MMD).expect("fixture should parse");
        assert_eq!(diag.kind, "gantt");
        assert_eq!(diag.sections.len(), 4);
        assert_eq!(diag.tasks.len(), 15);
        assert_eq!(diag.date_format.as_deref(), Some("YYYY-MM-DD"));

        let by_id: BTreeMap<&str, &GanttTask> =
            diag.tasks.iter().map(|t| (t.id.as_str(), t)).collect();
        assert_eq!(by_id["ir_norm"].status, GanttStatus::Done);
        assert_eq!(by_id["ir_norm"].start_day, 0.0);
        assert_eq!(by_id["ir_norm"].duration_days, 7.0);

        assert_eq!(by_id["router"].start_day, 7.0);
        assert_eq!(by_id["gantt_core"].start_day, 15.0);
        assert_eq!(by_id["gantt_core"].duration_days, 14.0);
        assert_eq!(by_id["wasm_hard"].status, GanttStatus::Crit);
        assert_eq!(by_id["wasm_hard"].start_day, 29.0);

        // Multi-dependency resolution: m_rc depends on m_formal (30) and bench_perf (42)
        assert_eq!(by_id["m_rc"].status, GanttStatus::Milestone);
        assert_eq!(by_id["m_rc"].duration_days, 0.0);
        assert_eq!(by_id["m_rc"].start_day, 42.0);
        assert_eq!(by_id["m_ga"].start_day, 49.0);
    }

    #[test]
    fn parses_json_gantt_and_resolves_after_chains() {
        let val: Value = serde_json::from_str(
            r#"{
            "kind": "gantt",
            "title": "JSON Release Plan",
            "dateFormat": "YYYY-MM-DD",
            "sections": [
                { "name": "Build", "phaseColor": "blue" },
                { "name": "Verify", "phaseColor": "teal" }
            ],
            "tasks": [
                {
                    "id": "spec",
                    "label": "Write TLA+ Spec",
                    "section": "Build",
                    "status": "done",
                    "rawStart": "2026-04-01",
                    "duration": "4d"
                },
                {
                    "id": "impl",
                    "label": "Core Implementation",
                    "section": "Build",
                    "status": "active",
                    "after": ["spec"],
                    "durationDays": 6
                },
                {
                    "id": "audit",
                    "label": "Formal Proof Sign-off",
                    "section": "Verify",
                    "status": "milestone",
                    "after": ["impl"],
                    "duration": "0d"
                }
            ]
        }"#,
        )
        .unwrap();

        let diag = parse_json_gantt(&val).expect("JSON gantt should parse");
        assert_eq!(diag.kind, "gantt");
        assert_eq!(diag.title.as_deref(), Some("JSON Release Plan"));
        assert_eq!(diag.sections.len(), 2);
        assert_eq!(diag.tasks.len(), 3);
        assert_eq!(diag.tasks[0].start_day, 0.0);
        assert_eq!(diag.tasks[1].start_day, 4.0);
        assert_eq!(diag.tasks[1].duration_days, 6.0);
        assert_eq!(diag.tasks[2].start_day, 10.0);
        assert_eq!(diag.tasks[2].status, GanttStatus::Milestone);
    }

    #[test]
    fn no_overlapping_task_bars_on_same_row() {
        let diag = parse_mermaid_gantt(RELEASE_GANTT_MMD).expect("fixture should parse");
        let layout = compute_gantt_layout(&diag, LayoutDensity::Balanced);
        assert_eq!(layout.placed_tasks.len(), diag.tasks.len());

        for i in 0..layout.placed_tasks.len() {
            let a = &layout.placed_tasks[i];
            assert!(a.row_y.is_finite() && a.bar_x.is_finite() && a.bar_w.is_finite());
            for j in (i + 1)..layout.placed_tasks.len() {
                let b = &layout.placed_tasks[j];
                let a_top = a.row_y;
                let a_bot = a.row_y + a.row_h;
                let b_top = b.row_y;
                let b_bot = b.row_y + b.row_h;
                assert!(
                    a_bot <= b_top || b_bot <= a_top,
                    "Tasks {} and {} share overlapping vertical row bands",
                    diag.tasks[a.task_idx].id,
                    diag.tasks[b.task_idx].id
                );
            }
        }
    }

    #[test]
    fn renders_light_and_dark_presets_cleanly() {
        let diag = parse_mermaid_gantt(RELEASE_GANTT_MMD).expect("fixture should parse");
        for (preset_name, expected_theme_attr) in [
            ("executive", "data-theme=\"light\""),
            ("c4", "data-theme=\"light\""),
            ("slides", "data-theme=\"dark\""),
            ("neon", "data-theme=\"dark\""),
        ] {
            let opts = RenderOptions {
                preset: Some(preset_name.to_string()),
                ..Default::default()
            };
            let built = render_gantt_svg(&diag, Some(&opts))
                .unwrap_or_else(|e| panic!("preset {preset_name} failed: {e}"));
            assert_svg_valid(&built.svg);
            assert!(
                built.svg.contains(expected_theme_attr),
                "preset {preset_name} missing {expected_theme_attr}"
            );
            assert!(built.svg.contains("LEGEND"));
            assert!(built.svg.contains("Rust Engine v2.0"));
            assert!(built.width > 500.0 && built.height > 300.0);
        }
    }

    #[test]
    fn scoped_ids_are_unique_across_renders() {
        let diag = parse_mermaid_gantt(RELEASE_GANTT_MMD).expect("fixture should parse");
        let a = render_gantt_svg(&diag, None).unwrap();
        let b = render_gantt_svg(&diag, None).unwrap();
        let id_a = a
            .svg
            .split("id=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap();
        let id_b = b
            .svg
            .split("id=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap();
        assert_ne!(id_a, id_b, "Root SVG IDs must be uniquely scoped");
    }

    #[test]
    fn renders_html_shell_for_gantt() {
        let diag = parse_mermaid_gantt(RELEASE_GANTT_MMD).expect("fixture should parse");
        let opts = RenderOptions {
            preset: Some("executive".to_string()),
            ..Default::default()
        };
        let html = render_gantt_html(&diag, Some(&opts)).expect("HTML render should succeed");
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("<svg "));
        assert!(html.contains("</svg>"));
        assert!(html.contains("GANTT SCHEDULE"));
        assert!(html.contains("Schedule Breakdown"));
        assert!(!html.contains("NaN"));
        assert!(!html.contains("Infinity"));
    }

    #[test]
    fn renders_valid_excalidraw_v2_without_css_vars() {
        let diag = parse_mermaid_gantt(RELEASE_GANTT_MMD).expect("fixture should parse");
        for preset in ["executive", "slides", "c4", "neon"] {
            let opts = RenderOptions {
                preset: Some(preset.to_string()),
                ..Default::default()
            };
            let raw = render_gantt_excalidraw(&diag, Some(&opts))
                .unwrap_or_else(|e| panic!("excalidraw {preset} failed: {e}"));
            assert!(
                !raw.contains("var(--"),
                "Excalidraw {preset} must resolve all CSS vars to hex"
            );
            assert!(!raw.contains("NaN"));
            assert!(!raw.contains("Infinity"));
            let parsed: Value = serde_json::from_str(&raw).expect("valid JSON");
            assert_eq!(parsed["type"], "excalidraw");
            assert_eq!(parsed["version"], 2);
            let elems = parsed["elements"].as_array().expect("elements array");
            assert!(elems.len() > 20, "expected rich element list");
            assert!(elems.iter().any(|e| e["type"] == "diamond"));
            assert!(elems.iter().any(|e| e["type"] == "arrow"));
        }
    }

    #[test]
    fn rejects_cyclic_and_unknown_dependencies() {
        let cycle = "gantt\n  A : a, after b, 2d\n  B : b, after a, 2d\n";
        assert!(parse_mermaid_gantt(cycle).is_err());

        let missing = "gantt\n  A : a, after nope, 2d\n";
        assert!(parse_mermaid_gantt(missing).is_err());
    }

    #[test]
    fn sequential_fallback_and_end_date_work() {
        let src = "\
gantt
  title Sequential & End Date
  dateFormat YYYY-MM-DD
  Phase A : a, 2026-05-01, 2026-05-06
  Phase B : b, 3d
  Phase C : milestone, m1, after b, 0d
";
        let diag = parse_mermaid_gantt(src).expect("should parse");
        assert_eq!(diag.tasks[0].start_day, 0.0);
        assert_eq!(diag.tasks[0].duration_days, 5.0);
        assert_eq!(diag.tasks[1].start_day, 5.0);
        assert_eq!(diag.tasks[1].duration_days, 3.0);
        assert_eq!(diag.tasks[2].start_day, 8.0);
        assert_eq!(diag.tasks[2].status, GanttStatus::Milestone);
    }

    #[test]
    fn edge_styles_empty_diagram_and_serde_roundtrip() {
        let diag = parse_mermaid_gantt(RELEASE_GANTT_MMD).expect("fixture should parse");
        let serialized = serde_json::to_value(&diag).expect("serialize");
        let reparsed = parse_json_gantt(&serialized).expect("reparse JSON");
        assert_eq!(diag, reparsed);

        for style in ["rounded", "sharp", "curved"] {
            let opts = RenderOptions {
                edge_style: Some(style.to_string()),
                density: Some("compact".to_string()),
                ..Default::default()
            };
            let built = render_gantt_svg(&diag, Some(&opts)).expect("render edge style");
            assert_svg_valid(&built.svg);
        }

        let empty = parse_mermaid_gantt("gantt\n  title Empty Schedule\n").unwrap();
        let empty_svg = render_gantt_svg(&empty, None).unwrap();
        assert_svg_valid(&empty_svg.svg);
        assert!(empty_svg.svg.contains("No scheduled tasks"));
    }
}
