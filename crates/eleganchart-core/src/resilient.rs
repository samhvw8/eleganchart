use serde::Serialize;

use crate::document::{parse_from_format, DiagramDocument, OutputFormat};
use crate::frontends::MermaidParseOptions;
use crate::profiles::RenderOptions;

/// Structured diagnostic message emitted by resilient diagram parsing and rendering.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub severity: String,
    pub message: String,
    pub snippet: Option<String>,
}

/// Result returned by [`render_resilient`] and WASM/Python/JS bindings.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResilientRenderResult {
    pub ok: bool,
    pub recovered: bool,
    pub family: Option<String>,
    pub title: Option<String>,
    pub output: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
}

fn parse_number_after<'a>(haystack: &'a str, needle: &str) -> Option<usize> {
    let lower = haystack.to_ascii_lowercase();
    let idx = lower.find(needle)?;
    let rest = haystack[idx + needle.len()..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<usize>().ok()
    }
}

fn extract_line_col(err: &str) -> (Option<usize>, Option<usize>) {
    let line = parse_number_after(err, "at line ")
        .or_else(|| parse_number_after(err, "line "))
        .filter(|&n| n > 0);
    let col = parse_number_after(err, "column ")
        .or_else(|| parse_number_after(err, "col "))
        .filter(|&n| n > 0);
    (line, col)
}

fn line_snippet(input: &str, line_1based: Option<usize>) -> Option<String> {
    let idx = line_1based?.checked_sub(1)?;
    let raw = input.lines().nth(idx)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else if trimmed.chars().count() > 120 {
        Some(trimmed.chars().take(120).collect())
    } else {
        Some(trimmed.to_string())
    }
}

fn make_diag(input: &str, severity: &str, line: Option<usize>, column: Option<usize>, message: String) -> Diagnostic {
    let snippet = line_snippet(input, line);
    Diagnostic {
        line,
        column,
        severity: severity.to_string(),
        message,
        snippet,
    }
}

fn strip_trailing_json_commas(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut chars = input.char_indices().peekable();
    let mut in_string = false;
    let mut escaped = false;
    let mut changed = false;

    while let Some((i, ch)) = chars.next() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            continue;
        }
        if ch == ',' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && (bytes[j] == b'}' || bytes[j] == b']') {
                changed = true;
                continue;
            }
        }
        out.push(ch);
    }
    if changed {
        Some(out)
    } else {
        None
    }
}

fn is_header_line(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("flowchart")
        || lower.starts_with("graph ")
        || lower.starts_with("statediagram")
        || lower.starts_with("sequencediagram")
        || lower.starts_with("erdiagram")
        || lower.starts_with("classdiagram")
        || lower.starts_with("timeline")
        || lower.starts_with("gantt")
        || lower.starts_with("sankey")
        || lower.starts_with("quadrantchart")
        || lower.starts_with("gitgraph")
        || lower.starts_with("packet")
        || lower.starts_with("xychart")
        || lower.starts_with("pie")
        || lower.starts_with("mindmap")
        || lower.starts_with("swimlane")
        || lower.starts_with("delta")
        || lower.starts_with("@startuml")
        || lower.starts_with("digraph")
        || lower.starts_with("direction:")
}

fn has_unbalanced_delimiters(line: &str) -> bool {
    let mut paren: isize = 0;
    let mut bracket: isize = 0;
    let mut brace: isize = 0;
    let mut quotes: usize = 0;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == '"' {
            quotes += 1;
            continue;
        }
        if quotes % 2 == 1 {
            continue;
        }
        match ch {
            '(' => paren += 1,
            ')' => paren -= 1,
            '[' => bracket += 1,
            ']' => bracket -= 1,
            '{' => brace += 1,
            '}' => brace -= 1,
            _ => {}
        }
    }
    quotes % 2 == 1 || paren > 0 || bracket > 0 || brace > 0
}

fn looks_incomplete_line(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || t.starts_with("%%") || t.starts_with("//") || t.starts_with('#') {
        return false;
    }
    if t.ends_with("-->")
        || t.ends_with("->")
        || t.ends_with("---")
        || t.ends_with("==>")
        || t.ends_with("-.->")
        || t.ends_with("-.")
        || t.ends_with("--")
        || t.ends_with(':')
        || t.ends_with(',')
        || t.ends_with('|')
        || t.ends_with('(')
        || t.ends_with('[')
        || t.ends_with('{')
    {
        return true;
    }
    has_unbalanced_delimiters(t)
}

fn join_filtered(lines: &[&str], removed: &[bool]) -> String {
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if removed[i] {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

fn first_active_header_idx(lines: &[&str]) -> Option<usize> {
    lines.iter().position(|l| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with("%%") && !t.starts_with("//") && is_header_line(t)
    })
}

/// Parse and render any supported diagram, recovering partial results when lines are incomplete
/// and returning structured diagnostics on unrecoverable parse or render errors.
pub fn render_resilient_with_doc(
    input: &str,
    from: &str,
    format: OutputFormat,
    options: Option<&RenderOptions>,
    parse_opts: MermaidParseOptions,
) -> (ResilientRenderResult, Option<DiagramDocument>) {
    if input.trim().is_empty() {
        return (
            ResilientRenderResult {
                ok: false,
                recovered: false,
                family: None,
                title: None,
                output: None,
                diagnostics: vec![Diagnostic {
                    line: Some(1),
                    column: Some(1),
                    severity: "error".to_string(),
                    message: "Input is empty.".to_string(),
                    snippet: None,
                }],
            },
            None,
        );
    }

    match parse_from_format(from, input, parse_opts.clone()) {
        Ok(doc) => {
            let family = Some(doc.family_name().to_string());
            let title = Some(doc.title().to_string());
            match doc.render(format, options, None) {
                Ok(output) => (
                    ResilientRenderResult {
                        ok: true,
                        recovered: false,
                        family,
                        title,
                        output: Some(output),
                        diagnostics: Vec::new(),
                    },
                    Some(doc),
                ),
                Err(err) => (
                    ResilientRenderResult {
                        ok: false,
                        recovered: false,
                        family,
                        title,
                        output: None,
                        diagnostics: vec![make_diag(input, "error", None, None, err)],
                    },
                    None,
                ),
            }
        }
        Err(orig_err) => {
            let (err_line, err_col) = extract_line_col(&orig_err);
            let trimmed = input.trim_start();
            let from_lower = from.trim().to_ascii_lowercase();
            let is_json = trimmed.starts_with('{')
                || trimmed.starts_with('[')
                || from_lower == "json"
                || from_lower == "excalidraw";

            if is_json {
                if let Some(cleaned) = strip_trailing_json_commas(input) {
                    if let Ok(doc) = parse_from_format(from, &cleaned, parse_opts) {
                        if let Ok(output) = doc.render(format, options, None) {
                            let diag = make_diag(
                                input,
                                "warning",
                                err_line,
                                err_col,
                                format!("Recovered by stripping trailing JSON comma ({orig_err})"),
                            );
                            return (
                                ResilientRenderResult {
                                    ok: false,
                                    recovered: true,
                                    family: Some(doc.family_name().to_string()),
                                    title: Some(doc.title().to_string()),
                                    output: Some(output),
                                    diagnostics: vec![diag],
                                },
                                Some(doc),
                            );
                        }
                    }
                }
                return (
                    ResilientRenderResult {
                        ok: false,
                        recovered: false,
                        family: None,
                        title: None,
                        output: None,
                        diagnostics: vec![make_diag(input, "error", err_line, err_col, orig_err)],
                    },
                    None,
                );
            }

            // Line-oriented recovery for Mermaid, PlantUML, D2, DOT, and auto-detected text syntaxes.
            let lines: Vec<&str> = input.lines().collect();
            let active_lines = lines.iter().filter(|l| !l.trim().is_empty()).count();
            if active_lines >= 2 {
                let header_idx = first_active_header_idx(&lines);
                let mut removed = vec![false; lines.len()];
                let mut skipped: Vec<(usize, String)> = Vec::new();
                let mut current_err = orig_err.clone();

                for _step in 0..8 {
                    let (cur_line, _) = extract_line_col(&current_err);
                    let mut candidate_idx: Option<usize> = None;

                    if let Some(ln) = cur_line {
                        let idx = ln.saturating_sub(1);
                        if idx < lines.len() && !removed[idx] && Some(idx) != header_idx && !lines[idx].trim().is_empty() {
                            candidate_idx = Some(idx);
                        }
                    }

                    if candidate_idx.is_none() {
                        candidate_idx = (0..lines.len())
                            .rev()
                            .find(|&i| !removed[i] && Some(i) != header_idx && looks_incomplete_line(lines[i]));
                    }

                    if let Some(idx) = candidate_idx {
                        removed[idx] = true;
                        skipped.push((idx + 1, lines[idx].trim().to_string()));
                        let subset = join_filtered(&lines, &removed);
                        if subset.trim().is_empty() {
                            break;
                        }
                        match parse_from_format(from, &subset, parse_opts.clone()) {
                            Ok(doc) => {
                                if let Ok(output) = doc.render(format, options, None) {
                                    skipped.sort_by_key(|(ln, _)| *ln);
                                    let diagnostics = skipped
                                        .into_iter()
                                        .map(|(ln, snip)| Diagnostic {
                                            line: Some(ln),
                                            column: None,
                                            severity: "warning".to_string(),
                                            message: format!("Skipped incomplete or invalid line during recovery ({orig_err})"),
                                            snippet: if snip.is_empty() { None } else { Some(snip) },
                                        })
                                        .collect();
                                    return (
                                        ResilientRenderResult {
                                            ok: false,
                                            recovered: true,
                                            family: Some(doc.family_name().to_string()),
                                            title: Some(doc.title().to_string()),
                                            output: Some(output),
                                            diagnostics,
                                        },
                                        Some(doc),
                                    );
                                }
                                break;
                            }
                            Err(next_err) => {
                                current_err = next_err;
                                continue;
                            }
                        }
                    }

                    // Single-line probe from the bottom when syntax errors omit line numbers.
                    let mut probed: Option<(usize, DiagramDocument, String)> = None;
                    let mut attempts = 0usize;
                    for i in (0..lines.len()).rev() {
                        if removed[i] || Some(i) == header_idx || lines[i].trim().is_empty() {
                            continue;
                        }
                        attempts += 1;
                        if attempts > 16 {
                            break;
                        }
                        removed[i] = true;
                        let subset = join_filtered(&lines, &removed);
                        if !subset.trim().is_empty() {
                            if let Ok(doc) = parse_from_format(from, &subset, parse_opts.clone()) {
                                if let Ok(output) = doc.render(format, options, None) {
                                    probed = Some((i, doc, output));
                                    break;
                                }
                            }
                        }
                        removed[i] = false;
                    }
                    if let Some((idx, doc, output)) = probed {
                        skipped.push((idx + 1, lines[idx].trim().to_string()));
                        skipped.sort_by_key(|(ln, _)| *ln);
                        let diagnostics = skipped
                            .into_iter()
                            .map(|(ln, snip)| Diagnostic {
                                line: Some(ln),
                                column: None,
                                severity: "warning".to_string(),
                                message: format!("Skipped invalid line during recovery ({orig_err})"),
                                snippet: if snip.is_empty() { None } else { Some(snip) },
                            })
                            .collect();
                        return (
                            ResilientRenderResult {
                                ok: false,
                                recovered: true,
                                family: Some(doc.family_name().to_string()),
                                title: Some(doc.title().to_string()),
                                output: Some(output),
                                diagnostics,
                            },
                            Some(doc),
                        );
                    }
                    break;
                }
            }

            (
                ResilientRenderResult {
                    ok: false,
                    recovered: false,
                    family: None,
                    title: None,
                    output: None,
                    diagnostics: vec![make_diag(input, "error", err_line, err_col, orig_err)],
                },
                None,
            )
        }
    }
}

/// Convenience wrapper around [`render_resilient_with_doc`] returning only the serializable result.
pub fn render_resilient(
    input: &str,
    from: &str,
    format: OutputFormat,
    options: Option<&RenderOptions>,
    parse_opts: MermaidParseOptions,
) -> ResilientRenderResult {
    render_resilient_with_doc(input, from, format, options, parse_opts).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_mermaid_returns_ok_without_diagnostics() {
        let res = render_resilient(
            "flowchart LR\n  A[Client] --> B[API]\n",
            "auto",
            OutputFormat::Svg,
            None,
            MermaidParseOptions::default(),
        );
        assert!(res.ok);
        assert!(!res.recovered);
        assert_eq!(res.family.as_deref(), Some("graph"));
        assert!(res.diagnostics.is_empty());
        let svg = res.output.expect("svg output");
        assert!(svg.contains("<svg") && svg.contains("Client"));
    }

    #[test]
    fn mid_typing_truncated_mermaid_recovers_partial_svg_with_line_diagnostic() {
        let src = "flowchart LR\n  A[Edge] --> B[Gateway]\n  B -->";
        let res = render_resilient(
            src,
            "mermaid",
            OutputFormat::Svg,
            None,
            MermaidParseOptions::default(),
        );
        assert!(!res.ok);
        assert!(res.recovered, "expected partial recovery: {:?}", res.diagnostics);
        assert!(res.output.as_deref().unwrap_or("").contains("<svg"));
        assert_eq!(res.diagnostics.len(), 1);
        assert_eq!(res.diagnostics[0].line, Some(3));
        assert_eq!(res.diagnostics[0].snippet.as_deref(), Some("B -->"));
    }

    #[test]
    fn trailing_comma_json_recovers_and_malformed_json_reports_line_col() {
        let recoverable = r#"{
  "title": "Test",
  "nodes": [{"id": "a", "label": "Alpha"}, {"id": "b", "label": "Beta"},],
  "edges": [{"from": "a", "to": "b", "label": "call"},],
}"#;
        let rec = render_resilient(
            recoverable,
            "json",
            OutputFormat::Svg,
            None,
            MermaidParseOptions::default(),
        );
        assert!(!rec.ok);
        assert!(rec.recovered);
        assert!(rec.output.as_deref().unwrap_or("").contains("Alpha"));
        assert_eq!(rec.diagnostics[0].severity, "warning");

        let broken = "{\n  \"title\": \"Bad\",\n  \"nodes\": [1, 2,\n";
        let fail = render_resilient(
            broken,
            "json",
            OutputFormat::Svg,
            None,
            MermaidParseOptions::default(),
        );
        assert!(!fail.ok);
        assert!(!fail.recovered);
        assert!(fail.output.is_none());
        assert_eq!(fail.diagnostics.len(), 1);
        assert!(fail.diagnostics[0].line.is_some());
    }

    #[test]
    fn empty_and_arbitrary_prefix_slices_never_panic() {
        let empty = render_resilient("   \n\t ", "auto", OutputFormat::Svg, None, MermaidParseOptions::default());
        assert!(!empty.ok);
        assert!(!empty.recovered);
        assert_eq!(empty.diagnostics[0].line, Some(1));

        let saga = include_str!("../../../examples/complex/order-saga-state.mmd");
        let lines: Vec<&str> = saga.lines().collect();
        let step = (lines.len() / 20).max(1);
        for i in 0..20 {
            let take = ((i + 1) * step).min(lines.len());
            let slice = lines[..take].join("\n");
            let r = render_resilient(&slice, "auto", OutputFormat::Svg, None, MermaidParseOptions::default());
            assert!(r.ok || !r.diagnostics.is_empty());
        }
    }
}
