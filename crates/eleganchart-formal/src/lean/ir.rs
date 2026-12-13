use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT_VERSION: i64 = 1;
pub const SUPPORTED_LEAN: &str = "v4.34.1";
pub const STANDARD_AXIOMS: &[&str] = &["propext", "Classical.choice", "Quot.sound"];
pub const COMPILER_AXIOMS: &[&str] = &[
    "Lean.ofReduceBool",
    "Lean.ofReduceNat",
    "Lean.trustCompiler",
];

pub const LEMMA_NODES: usize = 60;
pub const PROOF_BLOCKS: usize = 40;
pub const BLOCK_LINES: usize = 8;
pub const BLOCK_HYPS: usize = 3;
pub const LINE_WIDTH: usize = 64;

pub type GoalId = i64;
pub type StepId = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub line: i64,
    pub column: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Span {
    pub line: i64,
    pub column: i64,
    pub end_line: i64,
    pub end_column: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeclKind {
    Theorem,
    Axiom,
    Def,
    Opaque,
    Inductive,
    Constructor,
    Recursor,
    Quot,
}

impl DeclKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DeclKind::Theorem => "theorem",
            DeclKind::Axiom => "axiom",
            DeclKind::Def => "def",
            DeclKind::Opaque => "opaque",
            DeclKind::Inductive => "inductive",
            DeclKind::Constructor => "constructor",
            DeclKind::Recursor => "recursor",
            DeclKind::Quot => "quot",
        }
    }

    pub fn from_str_checked(s: &str) -> Option<Self> {
        match s {
            "theorem" => Some(DeclKind::Theorem),
            "axiom" => Some(DeclKind::Axiom),
            "def" => Some(DeclKind::Def),
            "opaque" => Some(DeclKind::Opaque),
            "inductive" => Some(DeclKind::Inductive),
            "constructor" => Some(DeclKind::Constructor),
            "recursor" => Some(DeclKind::Recursor),
            "quot" => Some(DeclKind::Quot),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SorryUse {
    pub synthetic: bool,
    pub at: Option<Place>,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Decl {
    pub name: String,
    pub user_name: String,
    pub kind: DeclKind,
    pub visible: bool,
    pub is_user_def: bool,
    pub module: String,
    pub line: Option<i64>,
    pub doc: Option<String>,
    pub statement: String,
    pub group: Vec<String>,
    pub uses: Vec<String>,
    pub sorries: Vec<SorryUse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outside {
    pub name: String,
    pub kind: DeclKind,
    pub home: String,
    pub axioms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hyp {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalFinal {
    Assigned,
    Open,
    Gone,
}

impl GoalFinal {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalFinal::Assigned => "assigned",
            GoalFinal::Open => "open",
            GoalFinal::Gone => "gone",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalClosedBy {
    Proof,
    Sorry,
    Error,
}

impl GoalClosedBy {
    pub fn as_str(self) -> &'static str {
        match self {
            GoalClosedBy::Proof => "proof",
            GoalClosedBy::Sorry => "sorry",
            GoalClosedBy::Error => "error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: GoalId,
    pub tag: Option<String>,
    pub hyps: Vec<usize>,
    pub target: String,
    #[serde(rename = "final")]
    pub final_state: GoalFinal,
    pub closed_by: Option<GoalClosedBy>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub id: StepId,
    pub kind: String,
    pub text: String,
    pub span: Span,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub step: StepId,
    pub before: Vec<GoalId>,
    pub after: Vec<GoalId>,
    pub assigned: Vec<GoalId>,
    pub declared: Vec<GoalId>,
    pub reach: Vec<(GoalId, Vec<GoalId>)>,
    pub children: Vec<Event>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RootWhere {
    Body,
    Term,
    Termination,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Root {
    pub goal: GoalId,
    #[serde(rename = "where")]
    pub location: RootWhere,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Script {
    pub body_text: String,
    pub roots: Vec<Root>,
    pub goals: Vec<Goal>,
    pub hyps: Vec<Hyp>,
    pub steps: Vec<Step>,
    pub events: Vec<Event>,
    pub partial: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageSeverity {
    Error,
    Warning,
}

impl MessageSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            MessageSeverity::Error => "error",
            MessageSeverity::Warning => "warning",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub severity: MessageSeverity,
    pub at: Place,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub format: i64,
    pub lean: String,
    pub file: String,
    pub module: String,
    pub package: Option<String>,
    pub target: String,
    pub target_span: Span,
    pub axioms: Vec<String>,
    pub decls: Vec<Decl>,
    pub outside: Vec<Outside>,
    pub script: Option<Script>,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    Proof,
    Definition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LemmaSorry {
    pub owner: String,
    pub synthetic: bool,
    pub at: Option<Place>,
}

#[derive(Debug, Clone)]
pub struct LemmaEdge {
    pub name: String,
    pub through: Through,
}

#[derive(Debug, Clone)]
pub struct Lemma {
    pub decl: Decl,
    pub to: Vec<LemmaEdge>,
    pub library: Vec<String>,
    pub axioms: Vec<String>,
    pub sorries: Vec<LemmaSorry>,
}

#[derive(Debug, Clone)]
pub struct LemmaGraph {
    pub target: String,
    pub lemmas: BTreeMap<String, Lemma>,
    pub reduced_edges: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DoubtKind {
    Sorry,
    Error,
    Axiom,
    Native,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doubt {
    Sorry { owner: String, at: Option<Place> },
    Error { owner: String, at: Option<Place> },
    Axiom { name: String },
    Native { name: String },
}

impl Doubt {
    pub fn kind(&self) -> DoubtKind {
        match self {
            Doubt::Sorry { .. } => DoubtKind::Sorry,
            Doubt::Error { .. } => DoubtKind::Error,
            Doubt::Axiom { .. } => DoubtKind::Axiom,
            Doubt::Native { .. } => DoubtKind::Native,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DoubtPath {
    pub doubt: Doubt,
    pub path: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Trust {
    pub own: BTreeMap<String, Vec<Doubt>>,
    pub below: BTreeMap<String, Vec<Doubt>>,
    pub paths: Vec<DoubtPath>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustStatus {
    Clean,
    Sorry,
    Error,
    Axiom,
    Native,
    RestsOn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchStatus {
    Clean,
    Sorry,
    Error,
    Open,
    RestsOn,
}

impl BranchStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            BranchStatus::Clean => "clean",
            BranchStatus::Sorry => "sorry",
            BranchStatus::Error => "error",
            BranchStatus::Open => "open",
            BranchStatus::RestsOn => "restsOn",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BudgetedLemmas {
    pub graph: LemmaGraph,
    pub kept: BTreeSet<String>,
    pub hidden: BTreeMap<String, usize>,
    pub total: usize,
    pub cut: usize,
}

#[derive(Debug, Clone)]
pub struct Close {
    pub step: StepId,
    pub opens: Vec<GoalId>,
}

#[derive(Debug, Clone)]
pub struct ProofTree {
    pub roots: Vec<Root>,
    pub closes: BTreeMap<GoalId, Close>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mark {
    Sorry,
    Error,
    Open,
    RestsOn,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub entry: GoalId,
    pub steps: Vec<StepId>,
    pub inlined: BTreeMap<StepId, Vec<String>>,
    pub error_label: Option<String>,
    pub last: GoalId,
    pub into: Vec<Block>,
    pub marks: BTreeSet<Mark>,
    pub rests_on_kinds: BTreeSet<DoubtKind>,
}

#[derive(Debug, Clone)]
pub struct RootBlock {
    pub root: Root,
    pub block: Block,
}

#[derive(Debug, Clone)]
pub struct FoldedEntry {
    pub entry: GoalId,
    pub last: GoalId,
    pub tag: Option<String>,
    pub steps: Vec<StepId>,
    pub inlined: BTreeMap<StepId, Vec<String>>,
    pub error_label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HiddenSummary {
    pub steps: usize,
    pub cases: usize,
}

#[derive(Debug, Clone)]
pub struct Drawn {
    pub entry: GoalId,
    pub steps: Vec<StepId>,
    pub inlined: BTreeMap<StepId, Vec<String>>,
    pub error_label: Option<String>,
    pub last: GoalId,
    pub into: Vec<Drawn>,
    pub marks: BTreeSet<Mark>,
    pub rests_on_kinds: BTreeSet<DoubtKind>,
    pub times: usize,
    pub tags: Vec<String>,
    pub different_goals: bool,
    pub folded_entries: Vec<FoldedEntry>,
    pub hidden: Option<HiddenSummary>,
}

#[derive(Debug, Clone)]
pub struct RootDrawn {
    pub root: Root,
    pub block: Drawn,
}

#[derive(Debug, Clone)]
pub struct BudgetedBlocks {
    pub roots: Vec<RootDrawn>,
    pub total_blocks: usize,
    pub shown_blocks: usize,
    pub hidden_blocks: usize,
}

#[derive(Debug, Clone)]
pub struct Verdict {
    pub clean: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowShape {
    Box,
    Round,
    Hexagon,
    Stub,
}

#[derive(Debug, Clone)]
pub struct FlowNode {
    pub id: String,
    pub lines: Vec<String>,
    pub shape: FlowShape,
    pub classes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct FlowEdge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub dotted: bool,
    pub thick: bool,
}

#[derive(Debug, Clone)]
pub struct FlowGroup {
    pub title: String,
    pub nodes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct FlowLegendItem {
    pub text: String,
    pub cls: String,
}

#[derive(Debug, Clone)]
pub struct Flow {
    pub title: Option<String>,
    pub nodes: Vec<FlowNode>,
    pub edges: Vec<FlowEdge>,
    pub groups: Vec<FlowGroup>,
    pub legend: Vec<FlowLegendItem>,
}

#[derive(Debug, Clone)]
pub struct CompileOutput {
    pub report: String,
    pub files: BTreeMap<String, String>,
    pub exit: i32,
}

#[derive(Debug, Clone)]
pub struct LemmaViewInfo {
    pub name: String,
    pub user_name: String,
    pub short_name: String,
    pub kind: DeclKind,
    pub module: String,
    pub line: Option<i64>,
    pub doc: Option<String>,
    pub statement: String,
    pub is_target: bool,
    pub status: TrustStatus,
    pub axioms: Vec<String>,
    pub library: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum LemmaViewAnswer {
    Hide,
    Show {
        label: String,
        group: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct BranchViewInfo {
    pub id: String,
    pub goal: String,
    pub new_hyps: Vec<Hyp>,
    pub tactics: Vec<String>,
    pub lemmas: Vec<String>,
    pub status: BranchStatus,
    pub case_tag: Option<String>,
    pub raw_case_tag: Option<String>,
    pub depth: usize,
    pub is_root: bool,
    pub is_leaf: bool,
    pub times: usize,
}

#[derive(Debug, Clone)]
pub struct BranchViewAnswer {
    pub label: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CaseLabelInfo {
    pub id: String,
    pub raw_tag: String,
    pub parent_tag: Option<String>,
    pub goal: String,
    pub status: BranchStatus,
    pub is_leaf: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LeanViewTitle {
    pub lemmas: Option<String>,
    pub proof: Option<String>,
}

pub trait LeanView {
    fn title(&self) -> Option<&LeanViewTitle> {
        None
    }
    fn lemma(&self, _info: &LemmaViewInfo) -> Option<LemmaViewAnswer> {
        None
    }
    fn group(&self, _info: &LemmaViewInfo) -> Option<Option<String>> {
        None
    }
    fn branch(&self, _info: &BranchViewInfo) -> Option<BranchViewAnswer> {
        None
    }
    fn case_label(&self, _tag: &str, _info: &CaseLabelInfo) -> Option<String> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct LemmaViewApplied {
    pub graph: LemmaGraph,
    pub labels: BTreeMap<String, String>,
    pub groups: BTreeMap<String, Option<String>>,
    pub hidden_count: usize,
}

pub fn is_standard_axiom(name: &str) -> bool {
    STANDARD_AXIOMS.contains(&name)
}

pub fn is_native_axiom(name: &str) -> bool {
    COMPILER_AXIOMS.contains(&name) || is_synthetic_native_ax(name)
}

pub fn is_synthetic_native_ax(name: &str) -> bool {
    // Matches /(?:^|\.)_native\.[^.]+\.ax(?:_\d+)?$/
    let rest = if let Some(after) = name.strip_prefix("_native.") {
        after
    } else if let Some(pos) = name.find("._native.") {
        &name[pos + "._native.".len()..]
    } else {
        return false;
    };
    let Some((mid, tail)) = rest.split_once('.') else {
        return false;
    };
    if mid.is_empty() || mid.contains('.') {
        return false;
    }
    if tail == "ax" {
        return true;
    }
    if let Some(digits) = tail.strip_prefix("ax_") {
        return !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

pub fn sort_unique<I>(items: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let set: BTreeSet<String> = items.into_iter().collect();
    set.into_iter().collect()
}

pub fn edge_key(from: &str, to: &str) -> String {
    format!("{from}\0{to}")
}

pub fn short_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

pub fn normalize_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_ws = false;
    for ch in text.trim().chars() {
        if ch.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(ch);
            in_ws = false;
        }
    }
    out
}

pub fn first_sentence(doc: &str) -> String {
    let clean = normalize_whitespace(doc);
    let chars: Vec<(usize, char)> = clean.char_indices().collect();
    for (idx, &(byte_pos, ch)) in chars.iter().enumerate() {
        if (ch == '.' || ch == '!' || ch == '?') && idx > 0 {
            let next_byte = byte_pos + ch.len_utf8();
            if next_byte == clean.len()
                || clean[next_byte..].starts_with(char::is_whitespace)
            {
                return clean[..next_byte].to_string();
            }
        }
    }
    clean
}

pub fn clip_line(text: &str, width: usize) -> String {
    let clean = normalize_whitespace(text);
    let points: Vec<char> = clean.chars().collect();
    if points.len() <= width {
        return clean;
    }
    let max_content = width.saturating_sub(1).max(1);
    let strip_trailing_punct = |s: String| -> String {
        let mut t = s;
        loop {
            let trimmed = t.trim_end();
            if trimmed.len() != t.len() {
                t = trimmed.to_string();
                continue;
            }
            if let Some(last) = t.chars().last() {
                if matches!(last, ',' | ':' | ';' | '(' | '[' | '-') {
                    t.pop();
                    continue;
                }
            }
            break;
        }
        t
    };

    if points.get(max_content) == Some(&' ') {
        let head: String = points[..max_content].iter().collect();
        return format!("{}…", strip_trailing_punct(head));
    }
    let slice = &points[..max_content.min(points.len())];
    if let Some(last_space) = slice.iter().rposition(|&c| c == ' ') {
        if last_space > 0 {
            let head: String = slice[..last_space].iter().collect();
            return format!("{}…", strip_trailing_punct(head));
        }
    }
    let head: String = slice.iter().collect();
    format!("{head}…")
}

pub fn summarize_doc(doc: &str, width: usize) -> String {
    let first = first_sentence(doc).replace('`', "");
    let clean = normalize_whitespace(&first);
    if clean.chars().count() <= width {
        return clean;
    }
    if let Some(colon_at) = clean.find(": ") {
        let prefix = clean[..colon_at].trim_end();
        let prefix_len = prefix.chars().count();
        if prefix_len >= 12 && prefix_len <= width {
            return prefix.to_string();
        }
    }
    clip_line(&clean, width)
}

pub fn strip_case_prefix(raw_tag: &str, ancestor_tags: &[String]) -> String {
    let mut best = raw_tag;
    let mut longest: isize = -1;
    for anc in ancestor_tags {
        if anc.is_empty() {
            continue;
        }
        let prefix = format!("{anc}.");
        if raw_tag.starts_with(&prefix) && (prefix.len() as isize) > longest {
            longest = prefix.len() as isize;
            best = &raw_tag[prefix.len()..];
        }
    }
    best.to_string()
}

pub fn human_case_tag(tag: &str) -> String {
    tag.split('.')
        .map(|segment| match segment {
            "mp" => "Forward",
            "mpr" => "Reverse",
            "inl" => "Left case",
            "inr" => "Right case",
            "zero" => "Base case",
            "succ" => "Inductive step",
            "nil" => "Empty list",
            "cons" => "Non-empty list",
            "true" => "When true",
            "false" => "When false",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

pub fn place_leq(a: Place, b: Place) -> bool {
    a.line < b.line || (a.line == b.line && a.column <= b.column)
}

pub fn span_contains_place(span: Span, at: Place) -> bool {
    place_leq(
        Place {
            line: span.line,
            column: span.column,
        },
        at,
    ) && place_leq(
        at,
        Place {
            line: span.end_line,
            column: span.end_column,
        },
    )
}

pub fn span_contains_span(outer: Span, inner: Span) -> bool {
    place_leq(
        Place {
            line: outer.line,
            column: outer.column,
        },
        Place {
            line: inner.line,
            column: inner.column,
        },
    ) && place_leq(
        Place {
            line: inner.end_line,
            column: inner.end_column,
        },
        Place {
            line: outer.end_line,
            column: outer.end_column,
        },
    )
}

pub fn span_strictly_inside(outer: Span, inner: Span) -> bool {
    span_contains_span(outer, inner)
        && (outer.line != inner.line
            || outer.column != inner.column
            || outer.end_line != inner.end_line
            || outer.end_column != inner.end_column)
}

pub fn span_size(span: Span) -> i64 {
    (span.end_line - span.line) * 10000 + (span.end_column - span.column)
}

pub trait MarkedSubtree {
    fn marks(&self) -> &BTreeSet<Mark>;
    fn children(&self) -> &[Self]
    where
        Self: Sized;
}

impl MarkedSubtree for Block {
    fn marks(&self) -> &BTreeSet<Mark> {
        &self.marks
    }
    fn children(&self) -> &[Self] {
        &self.into
    }
}

impl MarkedSubtree for Drawn {
    fn marks(&self) -> &BTreeSet<Mark> {
        &self.marks
    }
    fn children(&self) -> &[Self] {
        &self.into
    }
}

pub fn has_subtree_mark<T: MarkedSubtree>(block: &T) -> bool {
    if !block.marks().is_empty() {
        return true;
    }
    block.children().iter().any(has_subtree_mark)
}

pub fn trust_status_of(own: &[Doubt], below: &[Doubt]) -> TrustStatus {
    if own.iter().any(|d| d.kind() == DoubtKind::Error) {
        return TrustStatus::Error;
    }
    if own.iter().any(|d| d.kind() == DoubtKind::Sorry) {
        return TrustStatus::Sorry;
    }
    if own.iter().any(|d| d.kind() == DoubtKind::Native) {
        return TrustStatus::Native;
    }
    if own.iter().any(|d| d.kind() == DoubtKind::Axiom) {
        return TrustStatus::Axiom;
    }
    if !below.is_empty() {
        return TrustStatus::RestsOn;
    }
    TrustStatus::Clean
}

pub fn branch_status_of(marks: &BTreeSet<Mark>) -> BranchStatus {
    if marks.contains(&Mark::Error) {
        return BranchStatus::Error;
    }
    if marks.contains(&Mark::Sorry) {
        return BranchStatus::Sorry;
    }
    if marks.contains(&Mark::Open) {
        return BranchStatus::Open;
    }
    if marks.contains(&Mark::RestsOn) {
        return BranchStatus::RestsOn;
    }
    BranchStatus::Clean
}

pub fn doubt_key(d: &Doubt) -> String {
    match d {
        Doubt::Sorry { owner, at } => {
            let loc = at
                .map(|p| format!("{}:{}", p.line, p.column))
                .unwrap_or_default();
            format!("sorry\0{owner}\0{loc}")
        }
        Doubt::Error { owner, at } => {
            let loc = at
                .map(|p| format!("{}:{}", p.line, p.column))
                .unwrap_or_default();
            format!("error\0{owner}\0{loc}")
        }
        Doubt::Axiom { name } => format!("axiom\0{name}"),
        Doubt::Native { name } => format!("native\0{name}"),
    }
}

pub fn format_doubt(d: &Doubt) -> String {
    match d {
        Doubt::Sorry { owner, at } => match at {
            Some(p) => format!("unproven gap (sorry) in {owner} ({}:{})", p.line, p.column),
            None => format!("unproven gap (sorry) in {owner}"),
        },
        Doubt::Error { owner, at } => match at {
            Some(p) => format!("failing step in {owner} ({}:{})", p.line, p.column),
            None => format!("failing step in {owner}"),
        },
        Doubt::Native { name } => format!("unchecked native code ({name})"),
        Doubt::Axiom { name } => format!("custom axiom {name}"),
    }
}

pub(crate) fn is_type_binder(h: &Hyp) -> bool {
    h.ty == "Type"
        || h.ty.starts_with("Type ")
        || h.ty == "Sort"
        || h.ty.starts_with("Sort ")
}

pub(crate) fn hyp_sig(h: &Hyp) -> String {
    match &h.value {
        Some(v) => format!("{} := {v}", h.ty),
        None => h.ty.clone(),
    }
}

pub(crate) fn added_hyps<'a>(
    entry_goal: &Goal,
    parent_goal: Option<&Goal>,
    hyps: &'a [Hyp],
) -> Vec<&'a Hyp> {
    let Some(pg) = parent_goal else {
        return Vec::new();
    };
    let mut prev: BTreeMap<&str, String> = BTreeMap::new();
    for &hid in &pg.hyps {
        if let Some(h) = hyps.get(hid) {
            prev.insert(h.name.as_str(), hyp_sig(h));
        }
    }
    let mut out = Vec::new();
    for &hid in &entry_goal.hyps {
        if let Some(h) = hyps.get(hid) {
            if is_type_binder(h) {
                continue;
            }
            let sig = hyp_sig(h);
            if prev.get(h.name.as_str()) != Some(&sig) {
                out.push(h);
            }
        }
    }
    out
}
