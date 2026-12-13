use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::editorial::emit_svg::BuiltSvg;
use crate::editorial::geometry::{
    ceil4, esc_xml, fmt_num, rects_overlap, round4, text_width, FONT_MONO, FONT_SANS,
};
use crate::editorial::html_shell::{html_metric, render_single_diagram_html, SingleDiagramHtml};
use crate::editorial::theme::{phase_palette, svg_theme_style};
use crate::editorial::types::{Direction, EditorialPhaseColor, PaletteEntry, Rect};
use crate::excalidraw::{resolve_hex_palette, ExcalidrawDoc};
use crate::parse_util::{non_empty, split_quoted_delims, strip_inline_comment_esc, strip_quotes};
use crate::profiles::{resolve_render_options, LayoutDensity, RenderOptions};
use crate::svg_util::{next_svg_seq, push_dot_grid_pattern, push_svg_preamble, SvgHeaderSpec};

const BRANCH_PALETTE: [EditorialPhaseColor; 7] = [
    EditorialPhaseColor::Blue,
    EditorialPhaseColor::Teal,
    EditorialPhaseColor::Purple,
    EditorialPhaseColor::Orange,
    EditorialPhaseColor::Pink,
    EditorialPhaseColor::Tan,
    EditorialPhaseColor::Yellow,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GitCommitType {
    #[default]
    #[serde(alias = "NORMAL", alias = "Normal")]
    Normal,
    #[serde(alias = "REVERSE", alias = "Reverse")]
    Reverse,
    #[serde(alias = "HIGHLIGHT", alias = "Highlight")]
    Highlight,
}

impl GitCommitType {
    pub fn as_str(self) -> &'static str {
        match self {
            GitCommitType::Normal => "normal",
            GitCommitType::Reverse => "reverse",
            GitCommitType::Highlight => "highlight",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitBranch {
    pub name: String,
    pub lane: usize,
    pub phase_color: EditorialPhaseColor,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommit {
    pub seq: usize,
    pub id: String,
    pub branch: String,
    pub commit_type: GitCommitType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default)]
    pub parents: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cherry_picked_from: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitGraphDiagram {
    pub kind: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub direction: Direction,
    pub main_branch: String,
    pub branches: Vec<GitBranch>,
    pub commits: Vec<GitCommit>,
}

fn parse_direction_str(raw: &str) -> Option<Direction> {
    let trimmed = raw.trim().trim_end_matches(':');
    if trimmed.eq_ignore_ascii_case("BT") {
        Some(Direction::TD)
    } else {
        crate::parse_util::parse_direction(trimmed)
    }
}

fn tokenize_args(s: &str) -> Result<Vec<String>, String> {
    let mut tokens = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '"' || ch == '\'' {
            let q = ch;
            chars.next();
            let mut val = String::new();
            let mut closed = false;
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(esc) = chars.next() {
                        val.push(esc);
                        continue;
                    }
                }
                if c == q {
                    closed = true;
                    break;
                }
                val.push(c);
            }
            if !closed {
                return Err("Unterminated quoted string in gitGraph statement.".to_string());
            }
            tokens.push(format!("\"{val}\""));
            continue;
        }
        if ch == ':' {
            chars.next();
            tokens.push(":".to_string());
            continue;
        }
        let mut tok = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() || c == ':' || c == '"' || c == '\'' {
                break;
            }
            tok.push(c);
            chars.next();
        }
        if !tok.is_empty() {
            tokens.push(tok);
        }
    }
    Ok(tokens)
}

fn parse_kv_attrs(rest: &str, line_no: usize) -> Result<Vec<(String, String)>, String> {
    let toks = tokenize_args(rest).map_err(|e| format!("Line {line_no}: {e}"))?;
    let mut attrs = Vec::new();
    let mut i = 0usize;
    while i < toks.len() {
        let key = toks[i].trim().to_ascii_lowercase();
        if i + 1 >= toks.len() || toks[i + 1] != ":" {
            return Err(format!(
                "Line {line_no}: expected \"key: value\" near \"{}\".",
                toks[i]
            ));
        }
        if i + 2 >= toks.len() {
            return Err(format!(
                "Line {line_no}: missing value after \"{key}:\"."
            ));
        }
        let val = strip_quotes(&toks[i + 2]);
        attrs.push((key, val));
        i += 3;
    }
    Ok(attrs)
}

fn parse_commit_type(raw: &str, line_no: usize) -> Result<GitCommitType, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "normal" => Ok(GitCommitType::Normal),
        "reverse" => Ok(GitCommitType::Reverse),
        "highlight" => Ok(GitCommitType::Highlight),
        other => Err(format!(
            "Line {line_no}: unknown commit type \"{other}\" (expected NORMAL, REVERSE, or HIGHLIGHT)."
        )),
    }
}

fn parse_frontmatter(lines: &[String], title: &mut Option<String>, main_branch: &mut String) {
    for raw in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = strip_quotes(v);
            if val.is_empty() {
                continue;
            }
            if key.eq_ignore_ascii_case("title") && title.is_none() {
                *title = Some(val);
            } else if key.eq_ignore_ascii_case("mainBranchName")
                || key.eq_ignore_ascii_case("main_branch")
            {
                *main_branch = val;
            }
        }
    }
}

fn parse_directive(
    rest: &str,
    title: &mut Option<String>,
    subtitle: &mut Option<String>,
    direction: &mut Option<Direction>,
) {
    if let Some((k, v)) = rest.split_once(':') {
        let key = k.trim().to_ascii_lowercase();
        let val = strip_quotes(v);
        if val.is_empty() {
            return;
        }
        match key.as_str() {
            "title" => *title = Some(val),
            "subtitle" => *subtitle = Some(val),
            "direction" => {
                if let Some(d) = parse_direction_str(&val) {
                    *direction = Some(d);
                }
            }
            _ => {}
        }
    }
}

struct BranchState {
    name: String,
    order: Option<i64>,
    creation_idx: usize,
    head: Option<String>,
}

fn unique_commit_id(base: &str, used_ids: &BTreeSet<String>) -> String {
    if !used_ids.contains(base) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{base}-{n}");
        if !used_ids.contains(&cand) {
            return cand;
        }
        n += 1;
    }
}

fn next_auto_commit_id(seq: usize, used_ids: &BTreeSet<String>) -> String {
    let mut k = seq + 1;
    loop {
        let cand = format!("c{k}");
        if !used_ids.contains(&cand) {
            return cand;
        }
        k += 1;
    }
}

pub fn parse_mermaid_gitgraph(input: &str) -> Result<GitGraphDiagram, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();

    let mut title: Option<String> = None;
    let mut subtitle: Option<String> = None;
    let mut directive_dir: Option<Direction> = None;
    let mut main_branch = "main".to_string();
    let mut frontmatter_lines: Vec<String> = Vec::new();
    let mut header_idx: Option<usize> = None;

    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" && frontmatter_lines.is_empty() && title.is_none() && subtitle.is_none() {
            i += 1;
            let mut closed = false;
            while i < lines.len() {
                if lines[i].trim() == "---" {
                    closed = true;
                    i += 1;
                    break;
                }
                frontmatter_lines.push(lines[i].to_string());
                i += 1;
            }
            if !closed {
                return Err("Unclosed YAML frontmatter \"---\" block.".to_string());
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            parse_directive(
                rest.trim(),
                &mut title,
                &mut subtitle,
                &mut directive_dir,
            );
            i += 1;
            continue;
        }
        header_idx = Some(i);
        break;
    }

    parse_frontmatter(&frontmatter_lines, &mut title, &mut main_branch);

    let Some(h_idx) = header_idx else {
        return Err("Mermaid gitGraph input is empty (expected \"gitGraph\").".to_string());
    };

    let header_line = strip_inline_comment_esc(lines[h_idx]).trim();
    let header_clean = header_line.trim_end_matches(':').trim();
    let mut header_parts = header_clean.split_whitespace();
    let kw = header_parts.next().unwrap_or("");
    let kw_clean = kw.trim_end_matches(':');
    if !kw_clean.eq_ignore_ascii_case("gitgraph") {
        return Err(format!(
            "Line {}: expected \"gitGraph\" header, found \"{}\".",
            h_idx + 1,
            header_line
        ));
    }

    let mut header_dir = Direction::LR;
    if let Some(dir_tok) = header_parts.next() {
        if let Some(d) = parse_direction_str(dir_tok) {
            header_dir = d;
        } else {
            return Err(format!(
                "Line {}: unknown gitGraph direction \"{dir_tok}\" (expected LR, TB, TD, or BT).",
                h_idx + 1
            ));
        }
    }
    if let Some(extra) = header_parts.next() {
        return Err(format!(
            "Line {}: unexpected token \"{extra}\" in gitGraph header.",
            h_idx + 1
        ));
    }

    let direction = directive_dir.unwrap_or(header_dir);

    let mut branches: BTreeMap<String, BranchState> = BTreeMap::new();
    branches.insert(
        main_branch.clone(),
        BranchState {
            name: main_branch.clone(),
            order: Some(0),
            creation_idx: 0,
            head: None,
        },
    );
    let mut current_branch = main_branch.clone();
    let mut commits: Vec<GitCommit> = Vec::new();
    let mut commit_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut used_ids: BTreeSet<String> = BTreeSet::new();
    let mut next_creation_idx = 1usize;

    for (raw_idx, raw_line) in lines.iter().enumerate().skip(h_idx + 1) {
        let line_no = raw_idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("%%") {
            parse_directive(
                rest.trim(),
                &mut title,
                &mut subtitle,
                &mut directive_dir,
            );
            continue;
        }
        let uncommented = strip_inline_comment_esc(trimmed).trim();
        if uncommented.is_empty() {
            continue;
        }

        for stmt in split_quoted_delims(uncommented, &[';']) {
            let mut parts = stmt.splitn(2, char::is_whitespace);
            let cmd = parts.next().unwrap_or("").trim();
            let rest = parts.next().unwrap_or("").trim();

            match cmd.to_ascii_lowercase().as_str() {
                "commit" => {
                    let attrs = parse_kv_attrs(rest, line_no)?;
                    let mut explicit_id: Option<String> = None;
                    let mut tag: Option<String> = None;
                    let mut commit_type = GitCommitType::Normal;
                    for (k, v) in attrs {
                        match k.as_str() {
                            "id" => {
                                if v.is_empty() {
                                    return Err(format!("Line {line_no}: commit id cannot be empty."));
                                }
                                explicit_id = Some(v);
                            }
                            "tag" => {
                                if !v.is_empty() {
                                    tag = Some(v);
                                }
                            }
                            "type" => {
                                commit_type = parse_commit_type(&v, line_no)?;
                            }
                            other => {
                                return Err(format!(
                                    "Line {line_no}: unknown commit attribute \"{other}\"."
                                ));
                            }
                        }
                    }

                    let seq = commits.len();
                    let id = match explicit_id {
                        Some(eid) => {
                            if used_ids.contains(&eid) {
                                return Err(format!(
                                    "Line {line_no}: duplicate commit id \"{eid}\"."
                                ));
                            }
                            eid
                        }
                        None => next_auto_commit_id(seq, &used_ids),
                    };

                    let cur_head = branches
                        .get(&current_branch)
                        .and_then(|b| b.head.clone());
                    let parents = cur_head.into_iter().collect();

                    used_ids.insert(id.clone());
                    commit_map.insert(id.clone(), seq);
                    commits.push(GitCommit {
                        seq,
                        id: id.clone(),
                        branch: current_branch.clone(),
                        commit_type,
                        tag,
                        parents,
                        cherry_picked_from: None,
                    });
                    if let Some(b) = branches.get_mut(&current_branch) {
                        b.head = Some(id);
                    }
                }
                "branch" => {
                    let toks = tokenize_args(rest).map_err(|e| format!("Line {line_no}: {e}"))?;
                    if toks.is_empty() {
                        return Err(format!("Line {line_no}: \"branch\" requires a branch name."));
                    }
                    let branch_name = strip_quotes(&toks[0]);
                    if branch_name.is_empty() {
                        return Err(format!("Line {line_no}: branch name cannot be empty."));
                    }
                    if branches.contains_key(&branch_name) {
                        return Err(format!(
                            "Line {line_no}: branch \"{branch_name}\" already exists."
                        ));
                    }
                    let mut order: Option<i64> = None;
                    let mut ti = 1usize;
                    while ti < toks.len() {
                        let key = toks[ti].to_ascii_lowercase();
                        if key != "order" || ti + 2 >= toks.len() || toks[ti + 1] != ":" {
                            return Err(format!(
                                "Line {line_no}: invalid branch attribute near \"{}\".",
                                toks[ti]
                            ));
                        }
                        let raw_ord = strip_quotes(&toks[ti + 2]);
                        let parsed = raw_ord.parse::<i64>().map_err(|_| {
                            format!("Line {line_no}: invalid branch order \"{raw_ord}\".")
                        })?;
                        order = Some(parsed);
                        ti += 3;
                    }

                    let base_head = branches
                        .get(&current_branch)
                        .and_then(|b| b.head.clone());
                    branches.insert(
                        branch_name.clone(),
                        BranchState {
                            name: branch_name.clone(),
                            order,
                            creation_idx: next_creation_idx,
                            head: base_head,
                        },
                    );
                    next_creation_idx += 1;
                    current_branch = branch_name;
                }
                "checkout" | "switch" => {
                    let toks = tokenize_args(rest).map_err(|e| format!("Line {line_no}: {e}"))?;
                    if toks.len() != 1 {
                        return Err(format!(
                            "Line {line_no}: \"{cmd}\" expects exactly one branch name."
                        ));
                    }
                    let target = strip_quotes(&toks[0]);
                    if !branches.contains_key(&target) {
                        return Err(format!(
                            "Line {line_no}: cannot {cmd} unknown branch \"{target}\"."
                        ));
                    }
                    current_branch = target;
                }
                "merge" => {
                    let toks = tokenize_args(rest).map_err(|e| format!("Line {line_no}: {e}"))?;
                    if toks.is_empty() {
                        return Err(format!("Line {line_no}: \"merge\" requires a branch name."));
                    }
                    let source_branch = strip_quotes(&toks[0]);
                    if source_branch == current_branch {
                        return Err(format!(
                            "Line {line_no}: cannot merge branch \"{source_branch}\" into itself."
                        ));
                    }
                    let Some(src_state) = branches.get(&source_branch) else {
                        return Err(format!(
                            "Line {line_no}: cannot merge unknown branch \"{source_branch}\"."
                        ));
                    };
                    let Some(src_head) = src_state.head.clone() else {
                        return Err(format!(
                            "Line {line_no}: branch \"{source_branch}\" has no commits to merge."
                        ));
                    };

                    let mut explicit_id: Option<String> = None;
                    let mut tag: Option<String> = None;
                    let mut commit_type = GitCommitType::Normal;
                    let mut ti = 1usize;
                    while ti < toks.len() {
                        let key = toks[ti].to_ascii_lowercase();
                        if ti + 2 >= toks.len() || toks[ti + 1] != ":" {
                            return Err(format!(
                                "Line {line_no}: expected \"key: value\" in merge near \"{}\".",
                                toks[ti]
                            ));
                        }
                        let val = strip_quotes(&toks[ti + 2]);
                        match key.as_str() {
                            "id" => {
                                if val.is_empty() {
                                    return Err(format!(
                                        "Line {line_no}: merge commit id cannot be empty."
                                    ));
                                }
                                explicit_id = Some(val);
                            }
                            "tag" => {
                                if !val.is_empty() {
                                    tag = Some(val);
                                }
                            }
                            "type" => {
                                commit_type = parse_commit_type(&val, line_no)?;
                            }
                            other => {
                                return Err(format!(
                                    "Line {line_no}: unknown merge attribute \"{other}\"."
                                ));
                            }
                        }
                        ti += 3;
                    }

                    let seq = commits.len();
                    let id = match explicit_id {
                        Some(eid) => {
                            if used_ids.contains(&eid) {
                                return Err(format!(
                                    "Line {line_no}: duplicate commit id \"{eid}\"."
                                ));
                            }
                            eid
                        }
                        None => next_auto_commit_id(seq, &used_ids),
                    };

                    let cur_head = branches
                        .get(&current_branch)
                        .and_then(|b| b.head.clone());
                    let mut parents = Vec::new();
                    if let Some(ch) = cur_head {
                        parents.push(ch);
                    }
                    if !parents.contains(&src_head) {
                        parents.push(src_head);
                    }

                    used_ids.insert(id.clone());
                    commit_map.insert(id.clone(), seq);
                    commits.push(GitCommit {
                        seq,
                        id: id.clone(),
                        branch: current_branch.clone(),
                        commit_type,
                        tag,
                        parents,
                        cherry_picked_from: None,
                    });
                    if let Some(b) = branches.get_mut(&current_branch) {
                        b.head = Some(id);
                    }
                }
                "cherry-pick" => {
                    let attrs = parse_kv_attrs(rest, line_no)?;
                    let mut source_id: Option<String> = None;
                    let mut parent_id: Option<String> = None;
                    let mut tag: Option<String> = None;
                    let mut commit_type = GitCommitType::Normal;
                    for (k, v) in attrs {
                        match k.as_str() {
                            "id" => source_id = Some(v),
                            "parent" => parent_id = Some(v),
                            "tag" => {
                                if !v.is_empty() {
                                    tag = Some(v);
                                }
                            }
                            "type" => {
                                commit_type = parse_commit_type(&v, line_no)?;
                            }
                            other => {
                                return Err(format!(
                                    "Line {line_no}: unknown cherry-pick attribute \"{other}\"."
                                ));
                            }
                        }
                    }
                    let Some(target_id) = source_id else {
                        return Err(format!(
                            "Line {line_no}: \"cherry-pick\" requires \"id: \\\"...\\\"\".",
                        ));
                    };
                    let Some(&target_idx) = commit_map.get(&target_id) else {
                        return Err(format!(
                            "Line {line_no}: cherry-pick target commit \"{target_id}\" not found."
                        ));
                    };
                    let target_commit = &commits[target_idx];
                    if target_commit.branch == current_branch {
                        return Err(format!(
                            "Line {line_no}: cannot cherry-pick commit \"{target_id}\" onto its own branch \"{current_branch}\"."
                        ));
                    }
                    if let Some(ref pid) = parent_id {
                        if !target_commit.parents.contains(pid) {
                            return Err(format!(
                                "Line {line_no}: parent \"{pid}\" is not a parent of \"{target_id}\"."
                            ));
                        }
                    }

                    let seq = commits.len();
                    let new_id = unique_commit_id(&format!("{target_id}-cp"), &used_ids);
                    let cur_head = branches
                        .get(&current_branch)
                        .and_then(|b| b.head.clone());
                    let parents = cur_head.into_iter().collect();

                    used_ids.insert(new_id.clone());
                    commit_map.insert(new_id.clone(), seq);
                    commits.push(GitCommit {
                        seq,
                        id: new_id.clone(),
                        branch: current_branch.clone(),
                        commit_type,
                        tag,
                        parents,
                        cherry_picked_from: Some(target_id),
                    });
                    if let Some(b) = branches.get_mut(&current_branch) {
                        b.head = Some(new_id);
                    }
                }
                other => {
                    return Err(format!(
                        "Line {line_no}: unknown gitGraph command \"{other}\"."
                    ));
                }
            }
        }
    }

    let mut ordered: Vec<BranchState> = branches.into_values().collect();
    ordered.sort_by_key(|b| {
        let ord_key = b.order.unwrap_or(1_000_000 + b.creation_idx as i64);
        (ord_key, b.creation_idx)
    });

    let finalized_branches: Vec<GitBranch> = ordered
        .into_iter()
        .enumerate()
        .map(|(lane, b)| GitBranch {
            name: b.name,
            lane,
            phase_color: BRANCH_PALETTE[lane % BRANCH_PALETTE.len()],
        })
        .collect();

    if subtitle.is_none() {
        subtitle = Some(format!(
            "{} branches · {} commits · gitGraph",
            finalized_branches.len(),
            commits.len()
        ));
    }

    Ok(GitGraphDiagram {
        kind: "gitgraph".to_string(),
        id: "gitgraph".to_string(),
        title,
        subtitle,
        direction,
        main_branch,
        branches: finalized_branches,
        commits,
    })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawGitBranch {
    Name(String),
    Obj {
        name: String,
        #[serde(default)]
        lane: Option<usize>,
        #[serde(default, alias = "phase_color", rename = "phaseColor")]
        phase_color: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawGitCommit {
    id: String,
    #[serde(default)]
    seq: Option<usize>,
    #[serde(default)]
    branch: Option<String>,
    #[serde(default, alias = "commit_type", alias = "type")]
    commit_type: Option<String>,
    #[serde(default)]
    tag: Option<String>,
    #[serde(default)]
    parents: Option<Vec<String>>,
    #[serde(default, alias = "cherry_picked_from")]
    cherry_picked_from: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawGitGraphDiagram {
    kind: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    subtitle: Option<String>,
    #[serde(default)]
    direction: Option<String>,
    #[serde(default, alias = "main_branch")]
    main_branch: Option<String>,
    #[serde(default)]
    branches: Vec<RawGitBranch>,
    commits: Vec<RawGitCommit>,
}

pub fn parse_json_gitgraph(val: &Value) -> Result<GitGraphDiagram, String> {
    let raw = RawGitGraphDiagram::deserialize(val)
        .map_err(|e| format!("Invalid gitgraph JSON: {e}"))?;
    if !raw.kind.eq_ignore_ascii_case("gitgraph") {
        return Err(format!("Expected \"kind\": \"gitgraph\", got \"{}\".", raw.kind));
    }
    let id = non_empty(raw.id).unwrap_or_else(|| "gitgraph".to_string());
    let title = non_empty(raw.title);
    let mut subtitle = non_empty(raw.subtitle);
    let direction = raw
        .direction
        .as_deref()
        .map(|d| parse_direction_str(d).ok_or_else(|| format!("Invalid gitgraph direction \"{d}\".")))
        .transpose()?
        .unwrap_or(Direction::LR);
    let main_branch = non_empty(raw.main_branch).unwrap_or_else(|| "main".to_string());

    let mut branches = Vec::new();
    let mut branch_names = BTreeSet::new();
    for (idx, item) in raw.branches.into_iter().enumerate() {
        match item {
            RawGitBranch::Name(name) => {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return Err(format!("branches[{idx}] name cannot be empty."));
                }
                if branch_names.insert(trimmed.to_string()) {
                    let lane = branches.len();
                    branches.push(GitBranch {
                        name: trimmed.to_string(),
                        lane,
                        phase_color: BRANCH_PALETTE[lane % BRANCH_PALETTE.len()],
                    });
                }
            }
            RawGitBranch::Obj { name, lane, phase_color } => {
                let clean = name.trim();
                if clean.is_empty() {
                    return Err(format!("branches[{idx}] missing non-empty \"name\"."));
                }
                if !branch_names.insert(clean.to_string()) {
                    return Err(format!("Duplicate branch \"{clean}\" in \"branches\"."));
                }
                let lane = lane.unwrap_or(branches.len());
                let phase_color = phase_color
                    .as_deref()
                    .map(|s| {
                        EditorialPhaseColor::parse(s)
                            .ok_or_else(|| format!("Unknown phaseColor \"{s}\"."))
                    })
                    .transpose()?
                    .unwrap_or(BRANCH_PALETTE[lane % BRANCH_PALETTE.len()]);
                branches.push(GitBranch { name: clean.to_string(), lane, phase_color });
            }
        }
    }
    branches.sort_by_key(|b| b.lane);
    for (idx, b) in branches.iter_mut().enumerate() {
        b.lane = idx;
    }

    let mut commits = Vec::with_capacity(raw.commits.len());
    let mut seen_ids = BTreeSet::new();
    let mut branch_heads: BTreeMap<String, String> = BTreeMap::new();
    for (idx, c) in raw.commits.into_iter().enumerate() {
        let cid = non_empty(Some(c.id))
            .ok_or_else(|| format!("commits[{idx}] missing non-empty \"id\"."))?;
        if !seen_ids.insert(cid.clone()) {
            return Err(format!("Duplicate commit id \"{cid}\" in \"commits\"."));
        }
        let branch = non_empty(c.branch).unwrap_or_else(|| main_branch.clone());
        if !branch_names.contains(&branch) {
            if branch_names.is_empty() && branch != main_branch {
                branch_names.insert(main_branch.clone());
                branches.push(GitBranch {
                    name: main_branch.clone(),
                    lane: 0,
                    phase_color: BRANCH_PALETTE[0],
                });
            }
            branch_names.insert(branch.clone());
            let lane = branches.len();
            branches.push(GitBranch {
                name: branch.clone(),
                lane,
                phase_color: BRANCH_PALETTE[lane % BRANCH_PALETTE.len()],
            });
        }
        let commit_type = c
            .commit_type
            .as_deref()
            .map(|r| parse_commit_type(r, idx + 1))
            .transpose()?
            .unwrap_or(GitCommitType::Normal);
        let parents = match c.parents {
            Some(ps) => ps
                .into_iter()
                .enumerate()
                .map(|(pi, p)| {
                    non_empty(Some(p))
                        .ok_or_else(|| format!("commits[{idx}].parents[{pi}] must be a string."))
                })
                .collect::<Result<Vec<_>, _>>()?,
            None => branch_heads.get(&branch).cloned().into_iter().collect(),
        };
        branch_heads.insert(branch.clone(), cid.clone());
        commits.push(GitCommit {
            seq: c.seq.unwrap_or(idx),
            id: cid,
            branch,
            commit_type,
            tag: non_empty(c.tag),
            parents,
            cherry_picked_from: non_empty(c.cherry_picked_from),
        });
    }

    commits.sort_by_key(|c| c.seq);
    if branches.is_empty() {
        branches.push(GitBranch {
            name: main_branch.clone(),
            lane: 0,
            phase_color: BRANCH_PALETTE[0],
        });
    }
    if subtitle.is_none() {
        subtitle = Some(format!(
            "{} branches · {} commits · gitGraph",
            branches.len(),
            commits.len()
        ));
    }

    Ok(GitGraphDiagram {
        kind: "gitgraph".to_string(),
        id,
        title,
        subtitle,
        direction,
        main_branch,
        branches,
        commits,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TagTone {
    Release,
    PreRelease,
    Hotfix,
    Branch,
}

fn classify_tag(tag: &str, commit_type: GitCommitType) -> TagTone {
    let lower = tag.to_ascii_lowercase();
    if commit_type == GitCommitType::Reverse
        || lower.contains("hotfix")
        || lower.contains("fix")
        || lower.contains("revert")
        || lower.contains("rollback")
        || lower.contains("urgent")
    {
        return TagTone::Hotfix;
    }
    if lower.contains("-rc")
        || lower.contains("alpha")
        || lower.contains("beta")
        || lower.contains("preview")
        || lower.contains("canary")
    {
        return TagTone::PreRelease;
    }
    let bytes = lower.as_bytes();
    if (bytes.starts_with(b"v") && bytes.get(1).is_some_and(u8::is_ascii_digit))
        || bytes.first().is_some_and(u8::is_ascii_digit)
        || lower.contains("release")
    {
        return TagTone::Release;
    }
    TagTone::Branch
}

struct PlacedCommit {
    id: String,
    branch: String,
    phase: EditorialPhaseColor,
    commit_type: GitCommitType,
    is_merge: bool,
    cx: f64,
    cy: f64,
    id_rect: Rect,
    tag: Option<String>,
    tag_rect: Option<Rect>,
    tag_tone: TagTone,
}

struct PlacedBranch {
    name: String,
    phase: EditorialPhaseColor,
    badge_rect: Rect,
    rail_coord: f64,
    rail_start: f64,
    rail_end: f64,
    spine_range: Option<(f64, f64)>,
}

struct PlacedEdge {
    from_id: String,
    to_id: String,
    kind: GitEdgeKind,
    phase: EditorialPhaseColor,
    pts: Vec<(f64, f64)>,
    svg_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GitEdgeKind {
    Spine,
    BranchOff,
    Merge,
    CherryPick,
}

struct GitGraphLayout {
    width: f64,
    height: f64,
    content_bottom: f64,
    title_pos: Option<(f64, f64, String)>,
    subtitle_pos: Option<(f64, f64, String)>,
    branches: Vec<PlacedBranch>,
    commits: Vec<PlacedCommit>,
    edges: Vec<PlacedEdge>,
    legend_y: f64,
}

fn find_free_rect(
    candidates: &[Rect],
    occupied: &[Rect],
    node_rects: &[Rect],
    pad: f64,
) -> Rect {
    for &cand in candidates {
        let hits_pill = occupied.iter().any(|o| rects_overlap(cand, *o, pad));
        let hits_node = node_rects.iter().any(|n| rects_overlap(cand, *n, 4.0));
        if !hits_pill && !hits_node {
            return cand;
        }
    }
    candidates[0]
}

fn layout_gitgraph(diagram: &GitGraphDiagram, density: LayoutDensity) -> GitGraphLayout {
    let mut branch_by_name: BTreeMap<&str, &GitBranch> = BTreeMap::new();
    for b in &diagram.branches {
        branch_by_name.insert(b.name.as_str(), b);
    }

    let mut ordered_branches: Vec<&GitBranch> = diagram.branches.iter().collect();
    ordered_branches.sort_by_key(|b| b.lane);

    let mut ordered_commits: Vec<&GitCommit> = diagram.commits.iter().collect();
    ordered_commits.sort_by_key(|c| c.seq);

    let margin_x = 24.0;
    let margin_top = 20.0;
    let mut cur_y = margin_top;

    let title_pos = diagram.title.as_deref().filter(|s| !s.is_empty()).map(|t| {
        let y = cur_y + 18.0;
        cur_y += 24.0;
        (margin_x, y, t.to_string())
    });
    let subtitle_pos = diagram.subtitle.as_deref().filter(|s| !s.is_empty()).map(|s| {
        let y = cur_y + 13.0;
        cur_y += 18.0;
        (margin_x, y, s.to_string())
    });
    let content_top = if title_pos.is_some() || subtitle_pos.is_some() {
        cur_y + 14.0
    } else {
        margin_top + 4.0
    };

    let pill_h = 20.0;
    let id_widths: Vec<f64> = ordered_commits
        .iter()
        .map(|c| ceil4((text_width(&c.id, 10.0, true, 0.02) + 14.0).max(34.0)))
        .collect();
    let tag_widths: Vec<Option<f64>> = ordered_commits
        .iter()
        .map(|c| {
            c.tag
                .as_deref()
                .map(|t| ceil4((text_width(t, 10.0, false, 0.01) + 20.0).max(40.0)))
        })
        .collect();
    let badge_widths: Vec<f64> = ordered_branches
        .iter()
        .map(|b| ceil4((text_width(&b.name, 11.0, true, 0.01) + 30.0).max(84.0)))
        .collect();

    let (base_col_step, base_lane_step) = match density {
        LayoutDensity::Compact => (82.0, 88.0),
        LayoutDensity::Balanced => (98.0, 98.0),
        LayoutDensity::Spacious => (118.0, 112.0),
    };

    let mut placed_branches: Vec<PlacedBranch> = Vec::with_capacity(ordered_branches.len());
    let mut placed_commits: Vec<PlacedCommit> = Vec::with_capacity(ordered_commits.len());

    if diagram.direction == Direction::LR {
        let max_badge_w = badge_widths.iter().copied().fold(84.0_f64, f64::max);
        let rail_start_x = margin_x + max_badge_w + 22.0;

        let mut lane_ys: BTreeMap<usize, f64> = BTreeMap::new();
        let lane_start_y = content_top + 42.0;
        for b in &ordered_branches {
            let ly = lane_start_y + (b.lane as f64) * base_lane_step;
            lane_ys.insert(b.lane, ly);
        }

        let mut commit_xs: Vec<f64> = Vec::with_capacity(ordered_commits.len());
        let first_half = ordered_commits
            .first()
            .map(|_| {
                id_widths[0]
                    .max(tag_widths[0].unwrap_or(0.0))
                    * 0.5
            })
            .unwrap_or(20.0);
        let start_commit_x = rail_start_x + 28.0 + first_half.max(18.0);

        for (i, c) in ordered_commits.iter().enumerate() {
            let c_lane = branch_by_name.get(c.branch.as_str()).map_or(0, |b| b.lane);
            let mut x = if i == 0 {
                start_commit_x
            } else {
                commit_xs[i - 1] + base_col_step
            };
            let w_id_i = id_widths[i];
            let w_tag_i = tag_widths[i];
            for (j, prev) in ordered_commits[..i].iter().enumerate() {
                let p_lane = branch_by_name.get(prev.branch.as_str()).map_or(0, |b| b.lane);
                if p_lane == c_lane {
                    let min_id_sep = 0.5 * id_widths[j] + 0.5 * w_id_i + 14.0;
                    let min_tag_sep = match (tag_widths[j], w_tag_i) {
                        (Some(wtj), Some(wti)) => 0.5 * wtj + 0.5 * wti + 14.0,
                        _ => 0.0,
                    };
                    let min_sep = min_id_sep.max(min_tag_sep);
                    if x < commit_xs[j] + min_sep {
                        x = commit_xs[j] + min_sep;
                    }
                }
            }
            commit_xs.push(ceil4(x));
        }

        let max_pill_right = ordered_commits
            .iter()
            .enumerate()
            .map(|(i, _)| {
                let hw = id_widths[i].max(tag_widths[i].unwrap_or(0.0)) * 0.5;
                commit_xs[i] + hw
            })
            .fold(rail_start_x + 180.0, f64::max);
        let rail_end_x = ceil4(max_pill_right + 28.0);

        let node_rects: Vec<Rect> = ordered_commits
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let lane = branch_by_name.get(c.branch.as_str()).map_or(0, |b| b.lane);
                let cy = *lane_ys.get(&lane).unwrap_or(&lane_start_y);
                Rect {
                    x: commit_xs[i] - 13.0,
                    y: cy - 13.0,
                    w: 26.0,
                    h: 26.0,
                }
            })
            .collect();

        let mut occupied_pills: Vec<Rect> = Vec::new();

        for (bi, b) in ordered_branches.iter().enumerate() {
            let ly = *lane_ys.get(&b.lane).unwrap_or(&lane_start_y);
            let bw = badge_widths[bi];
            let badge_rect = Rect {
                x: margin_x,
                y: ly - 13.0,
                w: bw,
                h: 26.0,
            };
            occupied_pills.push(badge_rect);
            placed_branches.push(PlacedBranch {
                name: b.name.clone(),
                phase: b.phase_color,
                badge_rect,
                rail_coord: ly,
                rail_start: rail_start_x,
                rail_end: rail_end_x,
                spine_range: None,
            });
        }

        for (i, c) in ordered_commits.iter().enumerate() {
            let b = branch_by_name.get(c.branch.as_str());
            let lane = b.map_or(0, |br| br.lane);
            let phase = b.map_or(EditorialPhaseColor::Blue, |br| br.phase_color);
            let cx = commit_xs[i];
            let cy = *lane_ys.get(&lane).unwrap_or(&lane_start_y);

            let id_w = id_widths[i];
            let id_candidates = [
                Rect {
                    x: cx - id_w * 0.5,
                    y: cy + 16.0,
                    w: id_w,
                    h: pill_h,
                },
                Rect {
                    x: cx - id_w * 0.5,
                    y: cy + 40.0,
                    w: id_w,
                    h: pill_h,
                },
                Rect {
                    x: cx - id_w * 0.5,
                    y: cy - 16.0 - pill_h,
                    w: id_w,
                    h: pill_h,
                },
            ];
            let id_rect = find_free_rect(&id_candidates, &occupied_pills, &node_rects, 6.0);
            occupied_pills.push(id_rect);

            let (tag_rect, tag_tone) = if let (Some(ref tag_str), Some(tw)) = (&c.tag, tag_widths[i]) {
                let tag_candidates = [
                    Rect {
                        x: cx - tw * 0.5,
                        y: cy - 16.0 - pill_h,
                        w: tw,
                        h: pill_h,
                    },
                    Rect {
                        x: cx - tw * 0.5,
                        y: cy - 40.0 - pill_h,
                        w: tw,
                        h: pill_h,
                    },
                    Rect {
                        x: cx - tw * 0.5,
                        y: id_rect.y + id_rect.h + 6.0,
                        w: tw,
                        h: pill_h,
                    },
                ];
                let tr = find_free_rect(&tag_candidates, &occupied_pills, &node_rects, 6.0);
                occupied_pills.push(tr);
                (Some(tr), classify_tag(tag_str, c.commit_type))
            } else {
                (None, TagTone::Branch)
            };

            placed_commits.push(PlacedCommit {
                id: c.id.clone(),
                branch: c.branch.clone(),
                phase,
                commit_type: c.commit_type,
                is_merge: c.parents.len() >= 2,
                cx,
                cy,
                id_rect,
                tag: c.tag.clone(),
                tag_rect,
                tag_tone,
            });
        }

        // Compute branch spine ranges (first commit on branch .. last commit on branch)
        for pb in &mut placed_branches {
            let mut min_x = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            for pc in &placed_commits {
                if pc.branch == pb.name {
                    min_x = min_x.min(pc.cx);
                    max_x = max_x.max(pc.cx);
                }
            }
            if min_x.is_finite() && max_x.is_finite() {
                pb.spine_range = Some((min_x, max_x));
            }
        }

        let max_pill_y = occupied_pills
            .iter()
            .map(|r| r.y + r.h)
            .fold(lane_start_y + 36.0, f64::max);
        let max_lane_y = lane_ys.values().copied().fold(lane_start_y, f64::max) + 40.0;
        let content_bottom = ceil4(max_pill_y.max(max_lane_y) + 18.0);
        let legend_y = content_bottom + 14.0;
        let total_h = legend_y + 32.0;
        let total_w = ceil4((rail_end_x + 24.0).max(520.0));

        let edges = build_edges(&ordered_commits, &placed_commits, &placed_branches, Direction::LR);

        return GitGraphLayout {
            width: total_w,
            height: total_h,
            content_bottom,
            title_pos,
            subtitle_pos,
            branches: placed_branches,
            commits: placed_commits,
            edges,
            legend_y,
        };
    }

    // Direction::TD (Vertical swimlanes)
    let mut lane_max_pill_w: BTreeMap<usize, f64> = BTreeMap::new();
    for (i, c) in ordered_commits.iter().enumerate() {
        let lane = branch_by_name.get(c.branch.as_str()).map_or(0, |b| b.lane);
        let w = id_widths[i].max(tag_widths[i].unwrap_or(0.0));
        let entry = lane_max_pill_w.entry(lane).or_insert(0.0);
        if w > *entry {
            *entry = w;
        }
    }

    let mut lane_xs: BTreeMap<usize, f64> = BTreeMap::new();
    let mut cursor_x = margin_x;
    for (bi, b) in ordered_branches.iter().enumerate() {
        let bw = badge_widths[bi];
        let right_pill = lane_max_pill_w.get(&b.lane).copied().unwrap_or(44.0);
        let left_extent = (bw * 0.5).max(20.0);
        let right_extent = (bw * 0.5).max(16.0 + right_pill);
        let lx = ceil4(cursor_x + left_extent);
        lane_xs.insert(b.lane, lx);
        cursor_x = lx + right_extent + 26.0;
    }

    let badge_y = content_top;
    let rail_start_y = badge_y + 38.0;
    let base_row_step = match density {
        LayoutDensity::Compact => 62.0,
        LayoutDensity::Balanced => 72.0,
        LayoutDensity::Spacious => 84.0,
    };

    let mut commit_ys: Vec<f64> = Vec::with_capacity(ordered_commits.len());
    let start_commit_y = rail_start_y + 24.0;
    for (i, c) in ordered_commits.iter().enumerate() {
        let c_lane = branch_by_name.get(c.branch.as_str()).map_or(0, |b| b.lane);
        let mut y = if i == 0 {
            start_commit_y
        } else {
            commit_ys[i - 1] + base_row_step
        };
        for (j, prev) in ordered_commits[..i].iter().enumerate() {
            let p_lane = branch_by_name.get(prev.branch.as_str()).map_or(0, |b| b.lane);
            if p_lane == c_lane {
                let prev_h = if tag_widths[j].is_some() { 46.0 } else { 26.0 };
                let curr_h = if tag_widths[i].is_some() { 46.0 } else { 26.0 };
                let min_sep = (prev_h + curr_h) * 0.5 + 12.0;
                if y < commit_ys[j] + min_sep {
                    y = commit_ys[j] + min_sep;
                }
            }
        }
        commit_ys.push(ceil4(y));
    }

    let last_commit_y = commit_ys.last().copied().unwrap_or(start_commit_y);
    let rail_end_y = ceil4(last_commit_y + 38.0);

    let node_rects: Vec<Rect> = ordered_commits
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let lane = branch_by_name.get(c.branch.as_str()).map_or(0, |b| b.lane);
            let cx = *lane_xs.get(&lane).unwrap_or(&(margin_x + 60.0));
            Rect {
                x: cx - 13.0,
                y: commit_ys[i] - 13.0,
                w: 26.0,
                h: 26.0,
            }
        })
        .collect();

    let mut occupied_pills: Vec<Rect> = Vec::new();
    for (bi, b) in ordered_branches.iter().enumerate() {
        let lx = *lane_xs.get(&b.lane).unwrap_or(&(margin_x + 60.0));
        let bw = badge_widths[bi];
        let badge_rect = Rect {
            x: lx - bw * 0.5,
            y: badge_y,
            w: bw,
            h: 26.0,
        };
        occupied_pills.push(badge_rect);
        placed_branches.push(PlacedBranch {
            name: b.name.clone(),
            phase: b.phase_color,
            badge_rect,
            rail_coord: lx,
            rail_start: rail_start_y,
            rail_end: rail_end_y,
            spine_range: None,
        });
    }

    for (i, c) in ordered_commits.iter().enumerate() {
        let b = branch_by_name.get(c.branch.as_str());
        let lane = b.map_or(0, |br| br.lane);
        let phase = b.map_or(EditorialPhaseColor::Blue, |br| br.phase_color);
        let cx = *lane_xs.get(&lane).unwrap_or(&(margin_x + 60.0));
        let cy = commit_ys[i];

        let id_w = id_widths[i];
        let has_tag = tag_widths[i].is_some();
        let id_candidates = if has_tag {
            [
                Rect {
                    x: cx + 16.0,
                    y: cy + 2.0,
                    w: id_w,
                    h: pill_h,
                },
                Rect {
                    x: cx + 16.0,
                    y: cy + 24.0,
                    w: id_w,
                    h: pill_h,
                },
                Rect {
                    x: cx + 16.0,
                    y: cy - 10.0,
                    w: id_w,
                    h: pill_h,
                },
            ]
        } else {
            [
                Rect {
                    x: cx + 16.0,
                    y: cy - pill_h * 0.5,
                    w: id_w,
                    h: pill_h,
                },
                Rect {
                    x: cx + 16.0,
                    y: cy + 14.0,
                    w: id_w,
                    h: pill_h,
                },
                Rect {
                    x: cx + 16.0,
                    y: cy - pill_h - 8.0,
                    w: id_w,
                    h: pill_h,
                },
            ]
        };
        let id_rect = find_free_rect(&id_candidates, &occupied_pills, &node_rects, 4.0);
        occupied_pills.push(id_rect);

        let (tag_rect, tag_tone) = if let (Some(ref tag_str), Some(tw)) = (&c.tag, tag_widths[i]) {
            let tag_candidates = [
                Rect {
                    x: cx + 16.0,
                    y: cy - 22.0,
                    w: tw,
                    h: pill_h,
                },
                Rect {
                    x: cx + 16.0,
                    y: cy - 44.0,
                    w: tw,
                    h: pill_h,
                },
                Rect {
                    x: cx + 16.0,
                    y: id_rect.y + id_rect.h + 4.0,
                    w: tw,
                    h: pill_h,
                },
            ];
            let tr = find_free_rect(&tag_candidates, &occupied_pills, &node_rects, 4.0);
            occupied_pills.push(tr);
            (Some(tr), classify_tag(tag_str, c.commit_type))
        } else {
            (None, TagTone::Branch)
        };

        placed_commits.push(PlacedCommit {
            id: c.id.clone(),
            branch: c.branch.clone(),
            phase,
            commit_type: c.commit_type,
            is_merge: c.parents.len() >= 2,
            cx,
            cy,
            id_rect,
            tag: c.tag.clone(),
            tag_rect,
            tag_tone,
        });
    }

    for pb in &mut placed_branches {
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for pc in &placed_commits {
            if pc.branch == pb.name {
                min_y = min_y.min(pc.cy);
                max_y = max_y.max(pc.cy);
            }
        }
        if min_y.is_finite() && max_y.is_finite() {
            pb.spine_range = Some((min_y, max_y));
        }
    }

    let content_bottom = ceil4(rail_end_y + 12.0);
    let legend_y = content_bottom + 14.0;
    let total_h = legend_y + 32.0;
    let total_w = ceil4((cursor_x + 12.0).max(520.0));
    let edges = build_edges(&ordered_commits, &placed_commits, &placed_branches, Direction::TD);

    GitGraphLayout {
        width: total_w,
        height: total_h,
        content_bottom,
        title_pos,
        subtitle_pos,
        branches: placed_branches,
        commits: placed_commits,
        edges,
        legend_y,
    }
}

fn build_edges(
    ordered_commits: &[&GitCommit],
    placed_commits: &[PlacedCommit],
    placed_branches: &[PlacedBranch],
    dir: Direction,
) -> Vec<PlacedEdge> {
    let mut by_id: BTreeMap<&str, &PlacedCommit> = BTreeMap::new();
    for pc in placed_commits {
        by_id.insert(pc.id.as_str(), pc);
    }
    let mut branch_phase: BTreeMap<&str, EditorialPhaseColor> = BTreeMap::new();
    for pb in placed_branches {
        branch_phase.insert(pb.name.as_str(), pb.phase);
    }

    let mut edges = Vec::new();
    for c in ordered_commits {
        let Some(&dst) = by_id.get(c.id.as_str()) else {
            continue;
        };

        for (pi, pid) in c.parents.iter().enumerate() {
            let Some(&src) = by_id.get(pid.as_str()) else {
                continue;
            };
            let is_merge = pi > 0;
            let (kind, phase) = if is_merge {
                (GitEdgeKind::Merge, src.phase)
            } else if src.branch == dst.branch {
                (GitEdgeKind::Spine, dst.phase)
            } else {
                (GitEdgeKind::BranchOff, dst.phase)
            };

            let pt = |p: f64, s: f64| if dir == Direction::LR { (p, s) } else { (s, p) };
            let ((sp, ss), (dp, ds)) = (pt(src.cx, src.cy), pt(dst.cx, dst.cy));
            let (max_span, thresh) = if dir == Direction::LR { (56.0, 96.0) } else { (48.0, 88.0) };
            let (pts, svg_path) = match kind {
                GitEdgeKind::Spine => (
                    vec![(src.cx, src.cy), (dst.cx, dst.cy)],
                    format!("M {} {} L {} {}", fmt_num(src.cx), fmt_num(src.cy), fmt_num(dst.cx), fmt_num(dst.cy)),
                ),
                GitEdgeKind::BranchOff | GitEdgeKind::Merge => {
                    let delta = (dp - sp).max(20.0);
                    let span = (delta * 0.55).min(max_span);
                    let (ctrl1, ctrl2, pts) = if kind == GitEdgeKind::BranchOff {
                        let mid = sp + span * 0.5;
                        (pt(mid, ss), pt(mid, ds), vec![(src.cx, src.cy), pt(mid, ss), pt(mid, ds), (dst.cx, dst.cy)])
                    } else {
                        let (leave, mid) = (dp - span, dp - span * 0.5);
                        (pt(mid, ss), pt(mid, ds), vec![(src.cx, src.cy), pt(leave, ss), pt(mid, ds), (dst.cx, dst.cy)])
                    };
                    let d = if delta <= thresh {
                        let (c1, c2) = (pt(sp + delta * 0.5, ss), pt(dp - delta * 0.5, ds));
                        format!(
                            "M {} {} C {} {}, {} {}, {} {}",
                            fmt_num(src.cx), fmt_num(src.cy), fmt_num(c1.0), fmt_num(c1.1),
                            fmt_num(c2.0), fmt_num(c2.1), fmt_num(dst.cx), fmt_num(dst.cy),
                        )
                    } else if kind == GitEdgeKind::BranchOff {
                        let land = pt(sp + span, ds);
                        format!(
                            "M {} {} C {} {}, {} {}, {} {} L {} {}",
                            fmt_num(src.cx), fmt_num(src.cy), fmt_num(ctrl1.0), fmt_num(ctrl1.1),
                            fmt_num(ctrl2.0), fmt_num(ctrl2.1), fmt_num(land.0), fmt_num(land.1),
                            fmt_num(dst.cx), fmt_num(dst.cy),
                        )
                    } else {
                        let leave = pt(dp - span, ss);
                        format!(
                            "M {} {} L {} {} C {} {}, {} {}, {} {}",
                            fmt_num(src.cx), fmt_num(src.cy), fmt_num(leave.0), fmt_num(leave.1),
                            fmt_num(ctrl1.0), fmt_num(ctrl1.1), fmt_num(ctrl2.0), fmt_num(ctrl2.1),
                            fmt_num(dst.cx), fmt_num(dst.cy),
                        )
                    };
                    (pts, d)
                }
                GitEdgeKind::CherryPick => unreachable!(),
            };

            edges.push(PlacedEdge {
                from_id: src.id.clone(),
                to_id: dst.id.clone(),
                kind,
                phase,
                pts,
                svg_path,
            });
        }

        if let Some(ref cp_id) = c.cherry_picked_from {
            if let Some(&src) = by_id.get(cp_id.as_str()) {
                let pt = |p: f64, s: f64| if dir == Direction::LR { (p, s) } else { (s, p) };
                let ((sp, ss), (dp, ds)) = (pt(src.cx, src.cy), pt(dst.cx, dst.cy));
                let bow = if (ds - ss).abs() < 1.0 { -36.0 } else if ds < ss { -22.0 } else { 22.0 };
                let ((c1x, c1y), (c2x, c2y)) = (
                    pt(sp + (dp - sp) * 0.35, ss + bow),
                    pt(dp - (dp - sp) * 0.35, ds + bow),
                );
                let d = format!(
                    "M {} {} C {} {}, {} {}, {} {}",
                    fmt_num(src.cx), fmt_num(src.cy), fmt_num(c1x), fmt_num(c1y),
                    fmt_num(c2x), fmt_num(c2y), fmt_num(dst.cx), fmt_num(dst.cy)
                );
                edges.push(PlacedEdge {
                    from_id: src.id.clone(),
                    to_id: dst.id.clone(),
                    kind: GitEdgeKind::CherryPick,
                    phase: src.phase,
                    pts: vec![(src.cx, src.cy), (c1x, c1y), (c2x, c2y), (dst.cx, dst.cy)],
                    svg_path: d,
                });
            }
        }
    }
    edges
}

fn tag_palette(tone: TagTone, branch_pal: PaletteEntry) -> (&'static str, &'static str, &'static str) {
    match tone {
        TagTone::Release => (
            "var(--sc-tone-closed-pill)",
            "var(--sc-tone-closed-stroke)",
            "var(--sc-tone-closed-text)",
        ),
        TagTone::PreRelease => (
            "var(--sc-tone-link-pill)",
            "var(--sc-tone-link-stroke)",
            "var(--sc-tone-link-text)",
        ),
        TagTone::Hotfix => (
            "var(--sc-tone-warn-pill)",
            "var(--sc-tone-warn-stroke)",
            "var(--sc-tone-warn-text)",
        ),
        TagTone::Branch => (
            branch_pal.pill_fill,
            branch_pal.stroke,
            branch_pal.sub_text,
        ),
    }
}

pub fn render_gitgraph_svg(
    diagram: &GitGraphDiagram,
    options: Option<&RenderOptions>,
) -> Result<BuiltSvg, String> {
    let resolved = resolve_render_options(options)?;
    let seq = next_svg_seq();
    let root_id = format!("gitgraph-{seq}-svg");
    let title_id = format!("gitgraph-{seq}-title");
    let desc_id = format!("gitgraph-{seq}-desc");
    let pfx = format!("gitgraph-{seq}-");

    let layout = layout_gitgraph(diagram, resolved.density);
    let svg_w = layout.width;
    let svg_h = layout.height;

    let base_css = svg_theme_style(&root_id, resolved.profile.as_ref());
    let full_css = format!(
        "{base_css}\n#{root_id} .node {{ cursor: pointer; transition: opacity 0.18s ease; }}\n\
         #{root_id} .edge {{ cursor: pointer; transition: opacity 0.18s ease; }}\n\
         #{root_id} .gg-branch-pill {{ filter: url(#{pfx}shadow); }}"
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
            width: svg_w,
            height: svg_h,
            extra_style: None,
            title: diagram.title.as_deref().unwrap_or("GitGraph diagram"),
            desc: diagram
                .subtitle
                .as_deref()
                .unwrap_or("Editorial GitGraph release history generated from verified IR."),
            css: &full_css,
        },
    );
    push_dot_grid_pattern(&mut out, &pfx, "0.45");
    out.push(format!(
        "  <filter id=\"{pfx}shadow\" x=\"-6%\" y=\"-8%\" width=\"112%\" height=\"124%\"><feDropShadow dx=\"0\" dy=\"1.5\" stdDeviation=\"2\" flood-color=\"#000000\" flood-opacity=\"0.09\"/></filter>"
    ));
    for pc in BRANCH_PALETTE {
        let slug = pc.as_str();
        let pal = phase_palette(pc);
        out.push(format!(
            "  <marker id=\"{pfx}arrow-{slug}\" markerWidth=\"8\" markerHeight=\"6\" refX=\"11.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"{}\"/></marker>",
            pal.stroke
        ));
    }
    out.push(format!(
        "  <marker id=\"{pfx}arrow-cp\" markerWidth=\"8\" markerHeight=\"6\" refX=\"11.5\" refY=\"3\" orient=\"auto\"><polygon points=\"0 0.5, 7.5 3, 0 5.5, 1.8 3\" fill=\"var(--sc-tone-warn-stroke)\"/></marker>"
    ));
    out.push("</defs>".to_string());

    // Paper & subtle dot grid
    out.push("<rect class=\"svg-paper\" width=\"100%\" height=\"100%\" rx=\"10\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>".to_string());
    out.push(format!(
        "<rect width=\"{}\" height=\"{}\" fill=\"url(#{pfx}grid)\"/>",
        fmt_num(svg_w),
        fmt_num(layout.content_bottom)
    ));

    // Title & subtitle
    if let Some((tx, ty, ref title)) = layout.title_pos {
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"15\" font-weight=\"700\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(tx),
            fmt_num(ty),
            esc_xml(title)
        ));
    }
    if let Some((sx, sy, ref subtitle)) = layout.subtitle_pos {
        out.push(format!(
            "<text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"11\" font-weight=\"500\" font-family=\"{FONT_SANS}\">{}</text>",
            fmt_num(sx),
            fmt_num(sy),
            esc_xml(subtitle)
        ));
    }

    // Swimlane bands & guide rails
    for pb in &layout.branches {
        let pal = phase_palette(pb.phase);
        let len = (pb.rail_end - pb.rail_start).max(40.0);
        let (rx, ry, rw, rh, lx1, ly1, lx2, ly2, op) = if diagram.direction == Direction::LR {
            (pb.rail_start, pb.rail_coord - 36.0, len, 72.0, pb.rail_start, pb.rail_coord, pb.rail_end, pb.rail_coord, "0.38")
        } else {
            (pb.rail_coord - 28.0, pb.rail_start, 56.0, len, pb.rail_coord, pb.rail_start, pb.rail_coord, pb.rail_end, "0.35")
        };
        out.push(format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"8\" fill=\"{}\" opacity=\"{op}\"/>\n<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1.4\" stroke-dasharray=\"4 4\" opacity=\"0.32\"/>",
            fmt_num(rx), fmt_num(ry), fmt_num(rw), fmt_num(rh), pal.fill,
            fmt_num(lx1), fmt_num(ly1), fmt_num(lx2), fmt_num(ly2), pal.stroke,
        ));
    }

    // Edges (spines, branch-offs, merges, cherry-picks)
    for e in &layout.edges {
        let pal = phase_palette(e.phase);
        let slug = e.phase.as_str();
        let (cls, stroke, sw, extra): (&str, &str, &str, String) = match e.kind {
            GitEdgeKind::Spine => ("edge-spine", pal.stroke, "2.8", String::new()),
            GitEdgeKind::BranchOff => ("edge-branch", pal.stroke, "2.4", String::new()),
            GitEdgeKind::Merge => ("edge-merge", pal.stroke, "2.2", format!(" marker-end=\"url(#{pfx}arrow-{slug})\"")),
            GitEdgeKind::CherryPick => ("edge-cherry-pick", "var(--sc-tone-warn-stroke)", "2", format!(" stroke-dasharray=\"5 4\" marker-end=\"url(#{pfx}arrow-cp)\"")),
        };
        out.push(format!(
            "<g class=\"edge {cls}\" data-from=\"{}\" data-to=\"{}\"><path class=\"edge-stroke\" d=\"{}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{sw}\" stroke-linecap=\"round\"{extra}/></g>",
            esc_xml(&e.from_id), esc_xml(&e.to_id), e.svg_path,
        ));
    }

    // Branch badge pills
    for pb in &layout.branches {
        let pal = phase_palette(pb.phase);
        let r = pb.badge_rect;
        let dot_x = r.x + 12.0;
        let dot_y = r.y + r.h * 0.5;
        let text_x = r.x + 21.0;
        let text_y = r.y + r.h * 0.5 + 3.8;
        out.push(format!(
            "<g class=\"gg-branch-pill\" data-branch=\"{}\">\n  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"7\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\"/>\n  <circle cx=\"{}\" cy=\"{}\" r=\"3.5\" fill=\"{}\"/>\n  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-ink)\" font-size=\"11\" font-weight=\"600\" font-family=\"{FONT_MONO}\">{}</text>\n</g>",
            esc_xml(&pb.name),
            fmt_num(r.x),
            fmt_num(r.y),
            fmt_num(r.w),
            fmt_num(r.h),
            pal.pill_fill,
            pal.stroke,
            fmt_num(dot_x),
            fmt_num(dot_y),
            pal.stroke,
            fmt_num(text_x),
            fmt_num(text_y),
            esc_xml(&pb.name),
        ));
    }

    // Commit nodes + ID pills + tag pills
    for pc in &layout.commits {
        let pal = phase_palette(pc.phase);
        let cx_s = fmt_num(pc.cx);
        let cy_s = fmt_num(pc.cy);

        out.push(format!(
            "<g class=\"node\" data-id=\"{}\" data-branch=\"{}\">",
            esc_xml(&pc.id),
            esc_xml(&pc.branch)
        ));

        // Connector ticks from commit node to ID pill and tag pill
        let id_anchor_x = pc.id_rect.x + pc.id_rect.w * 0.5;
        let id_anchor_y = if pc.id_rect.y > pc.cy {
            pc.id_rect.y
        } else if pc.id_rect.y + pc.id_rect.h < pc.cy {
            pc.id_rect.y + pc.id_rect.h
        } else {
            pc.id_rect.y + pc.id_rect.h * 0.5
        };
        if diagram.direction == Direction::LR {
            out.push(format!(
                "  <line x1=\"{cx_s}\" y1=\"{cy_s}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(id_anchor_x),
                fmt_num(id_anchor_y)
            ));
        } else {
            out.push(format!(
                "  <line x1=\"{cx_s}\" y1=\"{cy_s}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
                fmt_num(pc.id_rect.x),
                fmt_num(pc.id_rect.y + pc.id_rect.h * 0.5)
            ));
        }

        if let Some(tr) = pc.tag_rect {
            if diagram.direction == Direction::LR {
                let tx = tr.x + tr.w * 0.5;
                let ty = if tr.y + tr.h < pc.cy {
                    tr.y + tr.h
                } else {
                    tr.y
                };
                out.push(format!(
                    "  <line x1=\"{cx_s}\" y1=\"{cy_s}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"2 2\"/>",
                    fmt_num(tx),
                    fmt_num(ty),
                    pal.tag_stroke
                ));
            } else {
                out.push(format!(
                    "  <line x1=\"{cx_s}\" y1=\"{cy_s}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"2 2\"/>",
                    fmt_num(tr.x),
                    fmt_num(tr.y + tr.h * 0.5),
                    pal.tag_stroke
                ));
            }
        }

        // Node shape
        match pc.commit_type {
            GitCommitType::Normal => {
                if pc.is_merge {
                    out.push(format!(
                        "  <circle cx=\"{cx_s}\" cy=\"{cy_s}\" r=\"11.5\" fill=\"var(--sc-paper)\" stroke=\"{}\" stroke-width=\"1.6\"/>",
                        pal.stroke
                    ));
                }
                out.push(format!(
                    "  <circle cx=\"{cx_s}\" cy=\"{cy_s}\" r=\"8.5\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"2\"/>",
                    pal.stroke
                ));
                out.push(format!(
                    "  <circle cx=\"{cx_s}\" cy=\"{cy_s}\" r=\"3.2\" fill=\"var(--sc-paper)\"/>"
                ));
            }
            GitCommitType::Highlight => {
                out.push(format!(
                    "  <polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.4\" opacity=\"0.7\"/>",
                    fmt_num(pc.cx),
                    fmt_num(pc.cy - 13.5),
                    fmt_num(pc.cx + 13.5),
                    fmt_num(pc.cy),
                    fmt_num(pc.cx),
                    fmt_num(pc.cy + 13.5),
                    fmt_num(pc.cx - 13.5),
                    fmt_num(pc.cy),
                    pal.fill,
                    pal.stroke,
                ));
                out.push(format!(
                    "  <polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"{}\" stroke=\"var(--sc-paper)\" stroke-width=\"1.8\"/>",
                    fmt_num(pc.cx),
                    fmt_num(pc.cy - 9.5),
                    fmt_num(pc.cx + 9.5),
                    fmt_num(pc.cy),
                    fmt_num(pc.cx),
                    fmt_num(pc.cy + 9.5),
                    fmt_num(pc.cx - 9.5),
                    fmt_num(pc.cy),
                    pal.stroke,
                ));
                out.push(format!(
                    "  <circle cx=\"{cx_s}\" cy=\"{cy_s}\" r=\"2.8\" fill=\"var(--sc-paper)\"/>"
                ));
            }
            GitCommitType::Reverse => {
                out.push(format!(
                    "  <circle cx=\"{cx_s}\" cy=\"{cy_s}\" r=\"9.5\" fill=\"var(--sc-paper)\" stroke=\"{}\" stroke-width=\"2.4\"/>",
                    pal.stroke
                ));
                out.push(format!(
                    "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-focal-stroke)\" stroke-width=\"2.2\" stroke-linecap=\"round\"/>",
                    fmt_num(pc.cx - 4.0),
                    fmt_num(pc.cy - 4.0),
                    fmt_num(pc.cx + 4.0),
                    fmt_num(pc.cy + 4.0),
                ));
                out.push(format!(
                    "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-focal-stroke)\" stroke-width=\"2.2\" stroke-linecap=\"round\"/>",
                    fmt_num(pc.cx + 4.0),
                    fmt_num(pc.cy - 4.0),
                    fmt_num(pc.cx - 4.0),
                    fmt_num(pc.cy + 4.0),
                ));
            }
        }

        // Commit ID pill
        let ir = pc.id_rect;
        out.push(format!(
            "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"var(--sc-pill-bg)\" stroke=\"var(--sc-pill-border)\" stroke-width=\"1\"/>",
            fmt_num(ir.x),
            fmt_num(ir.y),
            fmt_num(ir.w),
            fmt_num(ir.h),
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"var(--sc-pill-text)\" font-size=\"10\" font-weight=\"500\" font-family=\"{FONT_MONO}\">{}</text>",
            fmt_num(ir.x + ir.w * 0.5),
            fmt_num(ir.y + 13.5),
            esc_xml(&pc.id)
        ));

        // Optional tag pill
        if let (Some(ref tag_text), Some(tr)) = (&pc.tag, pc.tag_rect) {
            let (t_fill, t_stroke, t_text) = tag_palette(pc.tag_tone, pal);
            out.push(format!(
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" fill=\"{t_fill}\" stroke=\"{t_stroke}\" stroke-width=\"1.2\" filter=\"url(#{pfx}shadow)\"/>",
                fmt_num(tr.x),
                fmt_num(tr.y),
                fmt_num(tr.w),
                fmt_num(tr.h),
            ));
            out.push(format!(
                "  <circle cx=\"{}\" cy=\"{}\" r=\"2.5\" fill=\"{t_stroke}\"/>",
                fmt_num(tr.x + 8.0),
                fmt_num(tr.y + tr.h * 0.5),
            ));
            out.push(format!(
                "  <text x=\"{}\" y=\"{}\" fill=\"{t_text}\" font-size=\"10\" font-weight=\"600\" font-family=\"{FONT_SANS}\">{}</text>",
                fmt_num(tr.x + 14.0),
                fmt_num(tr.y + 13.5),
                esc_xml(tag_text)
            ));
        }

        out.push("</g>".to_string());
    }

    // Legend bar
    let has_highlight = layout
        .commits
        .iter()
        .any(|c| c.commit_type == GitCommitType::Highlight);
    let has_reverse = layout
        .commits
        .iter()
        .any(|c| c.commit_type == GitCommitType::Reverse);
    let has_merge = layout.commits.iter().any(|c| c.is_merge);
    let has_cherry = layout
        .edges
        .iter()
        .any(|e| e.kind == GitEdgeKind::CherryPick);

    let margin_x = 24.0;
    let mut lx = margin_x;
    let ly = layout.legend_y + 6.0;
    out.push("<g class=\"gg-legend\">".to_string());
    out.push(format!(
        "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-paper-border)\" stroke-width=\"1\"/>",
        fmt_num(margin_x),
        fmt_num(layout.content_bottom),
        fmt_num(svg_w - margin_x),
        fmt_num(layout.content_bottom),
    ));

    // Normal commit key
    out.push(format!(
        "  <circle cx=\"{}\" cy=\"{}\" r=\"5\" fill=\"var(--sc-phase-blue-stroke)\" stroke=\"var(--sc-paper)\" stroke-width=\"1.2\"/>",
        fmt_num(lx + 6.0),
        fmt_num(ly)
    ));
    out.push(format!(
        "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_SANS}\">Commit</text>",
        fmt_num(lx + 15.0),
        fmt_num(ly + 3.5)
    ));
    lx += 68.0;

    if has_highlight {
        out.push(format!(
            "  <polygon points=\"{},{} {},{} {},{} {},{}\" fill=\"var(--sc-phase-blue-stroke)\"/>",
            fmt_num(lx + 6.0),
            fmt_num(ly - 5.5),
            fmt_num(lx + 11.5),
            fmt_num(ly),
            fmt_num(lx + 6.0),
            fmt_num(ly + 5.5),
            fmt_num(lx + 0.5),
            fmt_num(ly),
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_SANS}\">Highlight</text>",
            fmt_num(lx + 16.0),
            fmt_num(ly + 3.5)
        ));
        lx += 74.0;
    }

    if has_reverse {
        out.push(format!(
            "  <circle cx=\"{}\" cy=\"{}\" r=\"5.5\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-phase-blue-stroke)\" stroke-width=\"1.5\"/>",
            fmt_num(lx + 6.0),
            fmt_num(ly)
        ));
        out.push(format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-focal-stroke)\" stroke-width=\"1.6\"/>",
            fmt_num(lx + 3.5),
            fmt_num(ly - 2.5),
            fmt_num(lx + 8.5),
            fmt_num(ly + 2.5),
        ));
        out.push(format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-focal-stroke)\" stroke-width=\"1.6\"/>",
            fmt_num(lx + 8.5),
            fmt_num(ly - 2.5),
            fmt_num(lx + 3.5),
            fmt_num(ly + 2.5),
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_SANS}\">Reverse</text>",
            fmt_num(lx + 16.0),
            fmt_num(ly + 3.5)
        ));
        lx += 68.0;
    }

    if has_merge {
        out.push(format!(
            "  <circle cx=\"{}\" cy=\"{}\" r=\"6.2\" fill=\"var(--sc-paper)\" stroke=\"var(--sc-phase-blue-stroke)\" stroke-width=\"1.2\"/>",
            fmt_num(lx + 6.0),
            fmt_num(ly)
        ));
        out.push(format!(
            "  <circle cx=\"{}\" cy=\"{}\" r=\"4\" fill=\"var(--sc-phase-blue-stroke)\"/>",
            fmt_num(lx + 6.0),
            fmt_num(ly)
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_SANS}\">Merge</text>",
            fmt_num(lx + 16.0),
            fmt_num(ly + 3.5)
        ));
        lx += 60.0;
    }

    if has_cherry {
        out.push(format!(
            "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"var(--sc-tone-warn-stroke)\" stroke-width=\"1.8\" stroke-dasharray=\"4 3\"/>",
            fmt_num(lx),
            fmt_num(ly),
            fmt_num(lx + 18.0),
            fmt_num(ly),
        ));
        out.push(format!(
            "  <text x=\"{}\" y=\"{}\" fill=\"var(--sc-muted)\" font-size=\"10\" font-family=\"{FONT_SANS}\">Cherry-pick</text>",
            fmt_num(lx + 23.0),
            fmt_num(ly + 3.5)
        ));
    }

    out.push("</g>".to_string());
    out.push("</svg>".to_string());

    Ok(BuiltSvg {
        svg: format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{}", out.join("\n")),
        width: svg_w,
        height: svg_h,
    })
}

pub fn render_gitgraph_html(
    diagram: &GitGraphDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    let built = render_gitgraph_svg(diagram, options)?;
    let title = diagram
        .title
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("GitGraph History");
    let subtitle = diagram
        .subtitle
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            format!(
                "{} branches · {} commits",
                diagram.branches.len(),
                diagram.commits.len()
            )
        });
    let merges = diagram.commits.iter().filter(|c| c.parents.len() >= 2).count();
    let tags = diagram.commits.iter().filter(|c| c.tag.is_some()).count();
    let cherry_picks = diagram
        .commits
        .iter()
        .filter(|c| c.cherry_picked_from.is_some())
        .count();
    let rows: Vec<Vec<String>> = diagram
        .commits
        .iter()
        .map(|c| {
            let parents = if c.parents.is_empty() { "—".to_string() } else { c.parents.join(", ") };
            vec![
                c.seq.to_string(),
                c.branch.clone(),
                c.id.clone(),
                c.commit_type.as_str().to_string(),
                c.tag.clone().unwrap_or_else(|| "—".to_string()),
                parents,
            ]
        })
        .collect();
    render_single_diagram_html(
        SingleDiagramHtml {
            title,
            eyebrow: "Eleganchart · GitGraph",
            subtitle: &subtitle,
            block_title: None,
            block_meta: &format!(
                "{} branches · {} commits · {}×{}",
                diagram.branches.len(),
                diagram.commits.len(),
                fmt_num(built.width),
                fmt_num(built.height)
            ),
            svg: &built.svg,
            metrics: vec![
                html_metric("Branches", diagram.branches.len(), Some(format!("Main: {}", diagram.main_branch)), false),
                html_metric("Commits", diagram.commits.len(), Some(format!("{merges} merge · {cherry_picks} cherry-pick")), false),
                html_metric("Releases / Tags", tags, Some("Tagged milestones".to_string()), tags > 0),
            ],
            table_heading: "Commit History",
            table_headers: &["Seq", "Branch", "Commit ID", "Type", "Tag", "Parents"],
            table_rows: (!rows.is_empty()).then_some(rows),
            footer_left: "Generated by eleganchart-core",
            footer_right: &format!("Direction: {:?}", diagram.direction),
        },
        options,
    )
}

pub(crate) fn build_gitgraph_excalidraw_doc(
    diagram: &GitGraphDiagram,
    options: Option<&RenderOptions>,
) -> Result<ExcalidrawDoc, String> {
    let resolved = resolve_render_options(options)?;
    let pal = resolve_hex_palette(resolved.theme, resolved.profile.as_ref());
    let layout = layout_gitgraph(diagram, resolved.density);
    let mut doc = ExcalidrawDoc::new(0x4749_5447_5241_5048, pal.paper.clone());

    if let Some((tx, ty, ref title)) = layout.title_pos {
        let tw = text_width(title, 15.0, false, 0.0) + 12.0;
        doc.text(
            "gg-title",
            tx,
            ty - 16.0,
            tw,
            20.0,
            title.clone(),
            15.0,
            2,
            "left",
            "top",
            &pal.ink,
            None,
        );
    }
    if let Some((sx, sy, ref subtitle)) = layout.subtitle_pos {
        let sw = text_width(subtitle, 11.0, false, 0.0) + 12.0;
        doc.text(
            "gg-subtitle",
            sx,
            sy - 12.0,
            sw,
            15.0,
            subtitle.clone(),
            11.0,
            2,
            "left",
            "top",
            &pal.muted,
            None,
        );
    }

    // Swimlane guide rails & branch badges
    for (bi, pb) in layout.branches.iter().enumerate() {
        let ph = pal.phase(pb.phase);

        let (rx, ry, rw, rh) = if diagram.direction == Direction::LR {
            (pb.rail_start, pb.rail_coord, pb.rail_end - pb.rail_start, 0.0)
        } else {
            (pb.rail_coord, pb.rail_start, 0.0, pb.rail_end - pb.rail_start)
        };
        doc.line(format!("gg-rail-{bi}"), rx, ry, rx + rw, ry + rh, &ph.stroke, 1.5, "dashed")
            .opacity(35);

        let r = pb.badge_rect;
        let (bid, btid) = (format!("gg-branch-{bi}"), format!("gg-branch-txt-{bi}"));
        doc.rect(bid.clone(), r.x, r.y, r.w, r.h, &ph.stroke, &ph.fill)
            .stroke_width(1.5)
            .bind_text(btid.clone());
        doc.text(btid, r.x + 6.0, r.y + 5.0, (r.w - 12.0).max(16.0), 15.0, pb.name.clone(), 11.0, 3, "center", "middle", &pal.ink, Some(&bid));
    }

    // Edges
    for (ei, e) in layout.edges.iter().enumerate() {
        let ph = pal.phase(e.phase);
        let is_cp = e.kind == GitEdgeKind::CherryPick;
        let stroke = if is_cp { pal.tone_warn.stroke.as_str() } else { ph.stroke.as_str() };
        let style = if is_cp { "dashed" } else { "solid" };
        let origin = e.pts.first().copied().unwrap_or((0.0, 0.0));
        let rel_pts: Vec<[f64; 2]> = e.pts.iter().map(|(px, py)| [round4(px - origin.0), round4(py - origin.1)]).collect();
        if matches!(e.kind, GitEdgeKind::Merge | GitEdgeKind::CherryPick) {
            doc.arrow(format!("gg-edge-{ei}"), origin.0, origin.1, rel_pts, stroke, 2.0, style).elbowed(false);
        } else {
            doc.polyline(format!("gg-edge-{ei}"), origin.0, origin.1, rel_pts, stroke, 2.0, style).roundness(Some(2));
        }
    }

    // Commits + ID pills + tag pills
    for (ci, pc) in layout.commits.iter().enumerate() {
        let ph = pal.phase(pc.phase);
        match pc.commit_type {
            GitCommitType::Normal => {
                doc.ellipse(format!("gg-node-{ci}"), pc.cx - 9.0, pc.cy - 9.0, 18.0, 18.0, &pal.paper, &ph.stroke)
                    .stroke_width(2.0).roundness(None);
            }
            GitCommitType::Highlight => {
                doc.diamond(format!("gg-node-{ci}"), pc.cx - 11.0, pc.cy - 11.0, 22.0, 22.0, &pal.paper, &ph.stroke)
                    .stroke_width(2.0).roundness(None);
            }
            GitCommitType::Reverse => {
                doc.ellipse(format!("gg-node-{ci}"), pc.cx - 9.5, pc.cy - 9.5, 19.0, 19.0, &ph.stroke, &pal.paper)
                    .stroke_width(2.2).roundness(None);
                for (xi, (dx1, dy1, dx2, dy2)) in [(-4.0, -4.0, 4.0, 4.0), (4.0, -4.0, -4.0, 4.0)].into_iter().enumerate() {
                    doc.line(format!("gg-node-x-{ci}-{xi}"), pc.cx + dx1, pc.cy + dy1, pc.cx + dx2, pc.cy + dy2, &pal.tone_focal.stroke, 2.0, "solid");
                }
            }
        }

        let ir = pc.id_rect;
        let (pid, ptid) = (format!("gg-id-{ci}"), format!("gg-id-txt-{ci}"));
        doc.rect(pid.clone(), ir.x, ir.y, ir.w, ir.h, &pal.pill_border, &pal.pill_bg)
            .stroke_width(1.0).bind_text(ptid.clone());
        doc.text(ptid, ir.x + 4.0, ir.y + 3.5, (ir.w - 8.0).max(12.0), 13.0, pc.id.clone(), 10.0, 3, "center", "middle", &pal.pill_text, Some(&pid));

        if let (Some(ref tag_text), Some(tr)) = (&pc.tag, pc.tag_rect) {
            let (tf, ts, tt) = match pc.tag_tone {
                TagTone::Release => (pal.tone_closed.fill.as_str(), pal.tone_closed.stroke.as_str(), pal.tone_closed.text.as_str()),
                TagTone::PreRelease => (pal.tone_link.fill.as_str(), pal.tone_link.stroke.as_str(), pal.tone_link.text.as_str()),
                TagTone::Hotfix => (pal.tone_warn.fill.as_str(), pal.tone_warn.stroke.as_str(), pal.tone_warn.text.as_str()),
                TagTone::Branch => (ph.fill.as_str(), ph.stroke.as_str(), ph.sub_text.as_str()),
            };
            let (tid, ttid) = (format!("gg-tag-{ci}"), format!("gg-tag-txt-{ci}"));
            doc.rect(tid.clone(), tr.x, tr.y, tr.w, tr.h, ts, tf).stroke_width(1.2).bind_text(ttid.clone());
            doc.text(ttid, tr.x + 4.0, tr.y + 3.5, (tr.w - 8.0).max(12.0), 13.0, tag_text.clone(), 10.0, 2, "center", "middle", tt, Some(&tid));
        }
    }

    Ok(doc)
}

pub fn render_gitgraph_excalidraw(
    diagram: &GitGraphDiagram,
    options: Option<&RenderOptions>,
) -> Result<String, String> {
    build_gitgraph_excalidraw_doc(diagram, options)?.to_json()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE_FIXTURE: &str = include_str!("../../../examples/complex/release-gitgraph.mmd");

    fn opts_with_preset(preset: &str) -> RenderOptions {
        RenderOptions {
            preset: Some(preset.to_string()),
            ..Default::default()
        }
    }

    fn assert_valid_svg(svg: &BuiltSvg) {
        assert!(svg.width.is_finite() && svg.width > 100.0);
        assert!(svg.height.is_finite() && svg.height > 100.0);
        assert!(svg.svg.contains("<svg "));
        assert!(svg.svg.ends_with("</svg>"));
        assert!(!svg.svg.contains("NaN"), "SVG must not contain NaN");
        assert!(
            !svg.svg.contains("Infinity"),
            "SVG must not contain Infinity"
        );
    }

    #[test]
    fn parses_complex_release_fixture_with_exact_parents_and_cherry_pick() {
        let diag = parse_mermaid_gitgraph(RELEASE_FIXTURE).expect("fixture should parse");
        assert_eq!(diag.kind, "gitgraph");
        assert_eq!(diag.direction, Direction::LR);
        assert_eq!(
            diag.title.as_deref(),
            Some("Eleganchart v0.2.0 Release & Hotfix Flow")
        );
        assert_eq!(diag.branches.len(), 5);
        let branch_names: Vec<&str> = diag.branches.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            branch_names,
            vec![
                "main",
                "develop",
                "feat/rust-core",
                "feat/wasm-api",
                "hotfix/pipe-drain"
            ]
        );
        assert_eq!(diag.commits.len(), 13);

        let by_id: BTreeMap<&str, &GitCommit> =
            diag.commits.iter().map(|c| (c.id.as_str(), c)).collect();
        assert_eq!(by_id["init"].tag.as_deref(), Some("v0.1.0"));
        assert!(by_id["init"].parents.is_empty());

        // Branch-off origins
        assert_eq!(by_id["prep-ir"].parents, vec!["init"]);
        assert_eq!(by_id["ir-schema"].parents, vec!["prep-ir"]);
        assert_eq!(by_id["wasm-api"].parents, vec!["prep-ir"]);
        assert_eq!(by_id["fix-drain"].parents, vec!["init"]);
        assert_eq!(by_id["fix-drain"].commit_type, GitCommitType::Highlight);
        assert_eq!(by_id["fix-drain"].tag.as_deref(), Some("hotfix"));

        // Merges
        assert_eq!(by_id["rel-0.1.1"].parents, vec!["init", "fix-drain"]);
        assert_eq!(by_id["rel-0.1.1"].tag.as_deref(), Some("v0.1.1"));
        assert_eq!(by_id["merge-core"].parents, vec!["prep-ir", "bezier-rails"]);
        assert_eq!(by_id["revert-css"].commit_type, GitCommitType::Reverse);

        // Cherry-pick
        let cp = by_id["fix-drain-cp"];
        assert_eq!(cp.branch, "develop");
        assert_eq!(cp.parents, vec!["revert-css"]);
        assert_eq!(cp.cherry_picked_from.as_deref(), Some("fix-drain"));

        // Final RC and release merges
        assert_eq!(by_id["rc-freeze"].parents, vec!["fix-drain-cp", "wasm-clean"]);
        assert_eq!(by_id["rc-freeze"].tag.as_deref(), Some("v0.2.0-rc1"));
        assert_eq!(by_id["rel-0.2.0"].parents, vec!["rel-0.1.1", "rc-freeze"]);
        assert_eq!(by_id["rel-0.2.0"].tag.as_deref(), Some("v0.2.0"));
    }

    #[test]
    fn parses_json_gitgraph_full_and_minimal() {
        let json_val: Value = serde_json::from_str(
            r#"{
            "kind": "gitgraph",
            "title": "JSON Release Train",
            "direction": "TD",
            "mainBranch": "main",
            "branches": [
                { "name": "main", "lane": 0, "phaseColor": "blue" },
                { "name": "release/v2", "lane": 1, "phaseColor": "teal" }
            ],
            "commits": [
                { "id": "c1", "branch": "main", "tag": "v2.0.0-alpha" },
                { "id": "c2", "branch": "release/v2", "parents": ["c1"], "commitType": "HIGHLIGHT" },
                { "id": "c3", "branch": "main", "parents": ["c1", "c2"], "tag": "v2.0.0", "commitType": "normal" },
                { "id": "c4", "branch": "release/v2", "parents": ["c2"], "cherryPickedFrom": "c1", "commitType": "reverse" }
            ]
        }"#,
        )
        .unwrap();
        let diag = parse_json_gitgraph(&json_val).expect("json should parse");
        assert_eq!(diag.direction, Direction::TD);
        assert_eq!(diag.branches.len(), 2);
        assert_eq!(diag.commits.len(), 4);
        assert_eq!(diag.commits[1].commit_type, GitCommitType::Highlight);
        assert_eq!(diag.commits[3].commit_type, GitCommitType::Reverse);
        assert_eq!(diag.commits[3].cherry_picked_from.as_deref(), Some("c1"));

        let svg = render_gitgraph_svg(&diag, None).expect("TD SVG should render");
        assert_valid_svg(&svg);
        assert!(svg.svg.contains("release/v2"));
        assert!(svg.svg.contains("v2.0.0"));
    }

    #[test]
    fn layout_pills_tags_and_nodes_never_overlap() {
        let diag = parse_mermaid_gitgraph(RELEASE_FIXTURE).expect("fixture should parse");
        for dir in [Direction::LR, Direction::TD] {
            let mut d = diag.clone();
            d.direction = dir;
            let layout = layout_gitgraph(&d, LayoutDensity::Compact);

            let mut all_pills: Vec<Rect> = Vec::new();
            for b in &layout.branches {
                all_pills.push(b.badge_rect);
            }
            for c in &layout.commits {
                all_pills.push(c.id_rect);
                if let Some(tr) = c.tag_rect {
                    all_pills.push(tr);
                }
            }

            for i in 0..all_pills.len() {
                for j in (i + 1)..all_pills.len() {
                    assert!(
                        !rects_overlap(all_pills[i], all_pills[j], 0.5),
                        "Dir {:?}: pill {i} {:?} overlapped pill {j} {:?}",
                        dir,
                        all_pills[i],
                        all_pills[j]
                    );
                }
                for c in &layout.commits {
                    let node_rect = Rect {
                        x: c.cx - 10.0,
                        y: c.cy - 10.0,
                        w: 20.0,
                        h: 20.0,
                    };
                    assert!(
                        !rects_overlap(all_pills[i], node_rect, 0.5),
                        "Dir {:?}: pill {i} {:?} overlapped node {} {:?}",
                        dir,
                        all_pills[i],
                        c.id,
                        node_rect
                    );
                }
            }
        }
    }

    #[test]
    fn renders_light_and_dark_presets_cleanly() {
        let diag = parse_mermaid_gitgraph(RELEASE_FIXTURE).expect("fixture should parse");
        for preset in ["c4", "circuit", "neon", "report"] {
            let opts = opts_with_preset(preset);
            let svg = render_gitgraph_svg(&diag, Some(&opts))
                .unwrap_or_else(|e| panic!("preset {preset} failed: {e}"));
            assert_valid_svg(&svg);
            assert!(svg.svg.contains("v0.1.0"));
            assert!(svg.svg.contains("v0.2.0-rc1"));
            assert!(svg.svg.contains("v0.2.0"));
            assert!(svg.svg.contains("hotfix/pipe-drain"));
            if matches!(preset, "circuit" | "neon") {
                assert!(svg.svg.contains("data-theme=\"dark\""));
            } else {
                assert!(svg.svg.contains("data-theme=\"light\""));
            }
        }
    }

    #[test]
    fn scoped_svg_ids_increment_uniquely() {
        let diag = parse_mermaid_gitgraph("gitGraph\n  commit id: \"a\"\n  commit id: \"b\"")
            .expect("simple graph should parse");
        let s1 = render_gitgraph_svg(&diag, None).unwrap();
        let s2 = render_gitgraph_svg(&diag, None).unwrap();
        let id1 = s1
            .svg
            .split("id=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap();
        let id2 = s2
            .svg
            .split("id=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap();
        assert_ne!(id1, id2);
    }

    #[test]
    fn renders_html_shell_with_table_and_metrics() {
        let diag = parse_mermaid_gitgraph(RELEASE_FIXTURE).expect("fixture should parse");
        let html = render_gitgraph_html(&diag, Some(&opts_with_preset("report")))
            .expect("html should render");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("Eleganchart v0.2.0 Release &amp; Hotfix Flow"));
        assert!(html.contains("Commit History"));
        assert!(html.contains("<svg "));
        assert!(html.contains("</svg>"));
        assert!(!html.contains("NaN"));
        assert!(!html.contains("Infinity"));
    }

    #[test]
    fn renders_valid_excalidraw_v2_without_css_vars() {
        let diag = parse_mermaid_gitgraph(RELEASE_FIXTURE).expect("fixture should parse");
        for preset in ["c4", "circuit", "neon", "report"] {
            let raw = render_gitgraph_excalidraw(&diag, Some(&opts_with_preset(preset)))
                .expect("excalidraw should render");
            assert!(
                !raw.contains("var(--"),
                "Excalidraw preset {preset} leaked CSS var"
            );
            assert!(!raw.contains("NaN"));
            assert!(!raw.contains("Infinity"));
            let parsed: Value = serde_json::from_str(&raw).expect("valid JSON");
            assert_eq!(parsed["type"], "excalidraw");
            assert_eq!(parsed["version"], 2);
            let elements = parsed["elements"].as_array().expect("elements array");
            assert!(!elements.is_empty());
            assert!(elements.iter().any(|e| e["type"] == "ellipse"));
            assert!(elements.iter().any(|e| e["type"] == "diamond"));
            assert!(elements.iter().any(|e| e["type"] == "arrow"));
        }
    }

    #[test]
    fn handles_frontmatter_bt_tb_semicolons_and_errors() {
        let src = r#"---
title: Trunk Flow
config:
  gitGraph:
    mainBranchName: trunk
---
gitGraph TB:
  commit id: "t1"; branch feat/ui; commit id: "u1" type: HIGHLIGHT tag: "v1.0"
  checkout trunk; merge feat/ui id: "m1"
"#;
        let diag = parse_mermaid_gitgraph(src).expect("frontmatter + semicolons should parse");
        assert_eq!(diag.direction, Direction::TD);
        assert_eq!(diag.main_branch, "trunk");
        assert_eq!(diag.title.as_deref(), Some("Trunk Flow"));
        assert_eq!(diag.commits.len(), 3);
        assert_eq!(diag.commits[2].parents, vec!["t1", "u1"]);

        assert!(parse_mermaid_gitgraph("flowchart LR\n A-->B").is_err());
        assert!(parse_mermaid_gitgraph("gitGraph\n checkout missing").is_err());
        assert!(parse_mermaid_gitgraph("gitGraph\n cherry-pick id: \"missing\"").is_err());
    }

    #[test]
    fn handles_empty_gitgraph_and_long_label_stress_without_overlap() {
        let empty = parse_mermaid_gitgraph("gitGraph").expect("empty gitGraph should parse");
        assert!(empty.commits.is_empty());
        assert_valid_svg(&render_gitgraph_svg(&empty, None).unwrap());
        let empty_html = render_gitgraph_html(&empty, None).unwrap();
        assert!(empty_html.contains("<!doctype html>"));
        let empty_excal = render_gitgraph_excalidraw(&empty, None).unwrap();
        assert!(!empty_excal.contains("var(--"));

        let stress_src = r#"
gitGraph LR:
  commit id: "very-long-initial-commit-hash" tag: "v1.0.0-release-candidate.1"
  commit id: "another-extra-long-commit-id" tag: "v1.0.0-release-candidate.2"
  branch feature/very-long-branch-name
  commit id: "feature-implementation-step-one" tag: "hotfix-security-patch"
  switch main
  merge feature/very-long-branch-name id: "merge-feature-branch-v1" tag: "v1.0.0"
  switch feature/very-long-branch-name
  cherry-pick id: "merge-feature-branch-v1" parent: "another-extra-long-commit-id" tag: "backport"
"#;
        let diag = parse_mermaid_gitgraph(stress_src).expect("stress graph should parse");
        for dir in [Direction::LR, Direction::TD] {
            let mut d = diag.clone();
            d.direction = dir;
            let layout = layout_gitgraph(&d, LayoutDensity::Compact);
            let mut pills: Vec<Rect> = layout.branches.iter().map(|b| b.badge_rect).collect();
            for c in &layout.commits {
                pills.push(c.id_rect);
                if let Some(tr) = c.tag_rect {
                    pills.push(tr);
                }
            }
            for i in 0..pills.len() {
                for j in (i + 1)..pills.len() {
                    assert!(
                        !rects_overlap(pills[i], pills[j], 0.5),
                        "Stress {:?}: pill {i} {:?} overlapped pill {j} {:?}",
                        dir,
                        pills[i],
                        pills[j]
                    );
                }
            }
        }
    }

    #[test]
    fn roundtrips_json_and_renders_print_monochrome_preset() {
        let diag = parse_mermaid_gitgraph(RELEASE_FIXTURE).expect("fixture should parse");
        let val = serde_json::to_value(&diag).expect("serialize");
        let reparsed = parse_json_gitgraph(&val).expect("reparse json");
        assert_eq!(diag, reparsed);

        let print_svg = render_gitgraph_svg(&reparsed, Some(&opts_with_preset("print"))).unwrap();
        assert_valid_svg(&print_svg);
        let print_excal =
            render_gitgraph_excalidraw(&reparsed, Some(&opts_with_preset("print"))).unwrap();
        assert!(!print_excal.contains("var(--"));
        assert!(!print_excal.contains("NaN"));
    }
}
