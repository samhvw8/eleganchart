use eleganchart_core::{
    builtin_presets, builtin_profile_names, parse_from_format, parse_output_format,
    render_resilient, resolve_presentation_target, Diagnostic, MermaidParseOptions, OutputFormat,
    PresentationTarget, RenderOptions, ResilientRenderResult,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn parse_options(options_json: &str) -> Result<Option<RenderOptions>, String> {
    let trimmed = options_json.trim();
    if trimmed.is_empty() || trimmed == "null" || trimmed == "{}" {
        return Ok(None);
    }
    serde_json::from_str::<RenderOptions>(trimmed)
        .map(Some)
        .map_err(|e| format!("Invalid render options JSON: {e}"))
}

fn parse_target(target: &str) -> Result<PresentationTarget, String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Ok(PresentationTarget::Auto);
    }
    resolve_presentation_target(Some(trimmed))
}

fn parse_format(format: &str) -> Result<OutputFormat, String> {
    if format.trim().is_empty() {
        return Ok(OutputFormat::Svg);
    }
    parse_output_format(format)
}

#[pyfunction]
#[pyo3(signature = (input, from_fmt="auto", format="svg", options_json="{}"))]
fn render_diagram(
    input: &str,
    from_fmt: &str,
    format: &str,
    options_json: &str,
) -> PyResult<String> {
    let opts = parse_options(options_json).map_err(PyValueError::new_err)?;
    let out_fmt = parse_format(format).map_err(PyValueError::new_err)?;
    let doc = parse_from_format(from_fmt, input, MermaidParseOptions::default())
        .map_err(PyValueError::new_err)?;
    doc.render(out_fmt, opts.as_ref(), None)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
#[pyo3(signature = (input, from_fmt="auto", format="svg", options_json="{}"))]
fn render_resilient_json(
    input: &str,
    from_fmt: &str,
    format: &str,
    options_json: &str,
) -> String {
    let make_err = |msg: String| {
        serde_json::to_string(&ResilientRenderResult {
            ok: false,
            recovered: false,
            family: None,
            title: None,
            output: None,
            diagnostics: vec![Diagnostic {
                line: None,
                column: None,
                severity: "error".to_string(),
                message: msg,
                snippet: None,
            }],
        })
        .unwrap_or_else(|_| "{\"ok\":false,\"recovered\":false,\"diagnostics\":[]}".to_string())
    };
    let opts = match parse_options(options_json) {
        Ok(o) => o,
        Err(e) => return make_err(e),
    };
    let out_fmt = match parse_format(format) {
        Ok(f) => f,
        Err(e) => return make_err(e),
    };
    let res = render_resilient(
        input,
        from_fmt,
        out_fmt,
        opts.as_ref(),
        MermaidParseOptions::default(),
    );
    serde_json::to_string(&res).unwrap_or_else(|e| make_err(e.to_string()))
}

#[pyfunction]
#[pyo3(signature = (input, from_fmt="auto", target="auto"))]
fn recommend_json(input: &str, from_fmt: &str, target: &str) -> PyResult<String> {
    let t = parse_target(target).map_err(PyValueError::new_err)?;
    let doc = parse_from_format(from_fmt, input, MermaidParseOptions::default())
        .map_err(PyValueError::new_err)?;
    let rec = doc.recommend(t, None).map_err(PyValueError::new_err)?;
    serde_json::to_string(&rec).map_err(|e| PyValueError::new_err(e.to_string()))
}

#[pyfunction]
#[pyo3(signature = (input, from_fmt="auto", target="auto"))]
fn compare_html(input: &str, from_fmt: &str, target: &str) -> PyResult<String> {
    let t = parse_target(target).map_err(PyValueError::new_err)?;
    let doc = parse_from_format(from_fmt, input, MermaidParseOptions::default())
        .map_err(PyValueError::new_err)?;
    doc.render_compare_html(t, None, None)
        .map_err(PyValueError::new_err)
}

#[pyfunction]
fn list_presets_json() -> String {
    serde_json::json!({
        "presets": builtin_presets(),
        "profiles": builtin_profile_names(),
        "densities": ["compact", "balanced", "spacious"],
        "layouts": ["auto", "flow", "bands", "columns", "atlas", "organic"],
        "edgeStyles": ["rounded", "sharp", "curved"],
        "motions": ["off", "hover", "flow"],
        "targets": ["auto", "report", "slides", "doc", "print", "wide", "dark"],
    })
    .to_string()
}

#[pymodule]
fn _eleganchart(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(render_diagram, m)?)?;
    m.add_function(wrap_pyfunction!(render_resilient_json, m)?)?;
    m.add_function(wrap_pyfunction!(recommend_json, m)?)?;
    m.add_function(wrap_pyfunction!(compare_html, m)?)?;
    m.add_function(wrap_pyfunction!(list_presets_json, m)?)?;
    Ok(())
}
