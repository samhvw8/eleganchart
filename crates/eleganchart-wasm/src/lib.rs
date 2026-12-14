use std::collections::BTreeMap;

use eleganchart_core::{
    builtin_presets, builtin_profile_names, parse_auto_document, parse_from_format,
    parse_json_input, parse_mermaid_any, parse_output_format, render_resilient,
    render_resilient_with_doc, resolve_presentation_target, DiagramDocument, Diagnostic,
    MermaidParseOptions, OutputFormat, PresentationTarget, RenderOptions, ResilientRenderResult,
};
use wasm_bindgen::prelude::*;

fn parse_options(options_json: &str) -> Result<Option<RenderOptions>, JsValue> {
    let trimmed = options_json.trim();
    if trimmed.is_empty() || trimmed == "null" || trimmed == "{}" {
        return Ok(None);
    }
    serde_json::from_str::<RenderOptions>(trimmed)
        .map(Some)
        .map_err(|e| JsValue::from_str(&format!("Invalid render options JSON: {e}")))
}

fn parse_target(target: &str) -> Result<PresentationTarget, JsValue> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Ok(PresentationTarget::Auto);
    }
    resolve_presentation_target(Some(trimmed)).map_err(|e| JsValue::from_str(&e))
}

fn js_err(err: String) -> JsValue {
    JsValue::from_str(&err)
}

#[wasm_bindgen]
pub fn render_mermaid_svg(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_mermaid_any(input, None)
        .map_err(js_err)?
        .render(OutputFormat::Svg, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_mermaid_html(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_mermaid_any(input, None)
        .map_err(js_err)?
        .render(OutputFormat::Html, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_json_svg(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_json_input(input)
        .map_err(js_err)?
        .render(OutputFormat::Svg, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_json_html(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_json_input(input)
        .map_err(js_err)?
        .render(OutputFormat::Html, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_mermaid_excalidraw(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_mermaid_any(input, None)
        .map_err(js_err)?
        .render(OutputFormat::Excalidraw, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_json_excalidraw(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_json_input(input)
        .map_err(js_err)?
        .render(OutputFormat::Excalidraw, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_mermaid_drafftink(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_mermaid_any(input, None)
        .map_err(js_err)?
        .render(OutputFormat::Drafftink, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_json_drafftink(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    parse_json_input(input)
        .map_err(js_err)?
        .render(OutputFormat::Drafftink, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn recommend_mermaid_json(input: &str, target: &str) -> Result<String, JsValue> {
    let t = parse_target(target)?;
    let rec = parse_mermaid_any(input, None)
        .map_err(js_err)?
        .recommend(t, None)
        .map_err(js_err)?;
    serde_json::to_string_pretty(&rec).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn recommend_json_json(input: &str, target: &str) -> Result<String, JsValue> {
    let t = parse_target(target)?;
    let rec = parse_json_input(input)
        .map_err(js_err)?
        .recommend(t, None)
        .map_err(js_err)?;
    serde_json::to_string_pretty(&rec).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn render_compare_mermaid_html(input: &str, target: &str) -> Result<String, JsValue> {
    let t = parse_target(target)?;
    parse_mermaid_any(input, None)
        .map_err(js_err)?
        .render_compare_html(t, None, None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_compare_json_html(input: &str, target: &str) -> Result<String, JsValue> {
    let t = parse_target(target)?;
    parse_json_input(input)
        .map_err(js_err)?
        .render_compare_html(t, None, None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_auto_svg(input: &str) -> Result<String, JsValue> {
    parse_auto_document(input, MermaidParseOptions::default())
        .map_err(js_err)?
        .render(OutputFormat::Svg, None, None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn render_diagram(
    input: &str,
    from: &str,
    format: &str,
    options_json: &str,
) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    let out_fmt = parse_output_format(format).map_err(js_err)?;
    parse_from_format(from, input, MermaidParseOptions::default())
        .map_err(js_err)?
        .render(out_fmt, opts.as_ref(), None)
        .map_err(js_err)
}

#[wasm_bindgen]
pub fn list_presets_json() -> String {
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

struct SessionRenderPayload {
    ok: bool,
    recovered: bool,
    cached: bool,
    family: Option<String>,
    title: Option<String>,
    output: Option<String>,
    diagnostics: Vec<Diagnostic>,
}

fn serialize_session_payload(payload: &SessionRenderPayload) -> Result<String, serde_json::Error> {
    serde_json::to_string(&serde_json::json!({
        "ok": payload.ok,
        "recovered": payload.recovered,
        "cached": payload.cached,
        "family": payload.family,
        "title": payload.title,
        "output": payload.output,
        "diagnostics": payload.diagnostics,
    }))
}

fn error_resilient_json(msg: String) -> String {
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
}

fn error_session_json(msg: String) -> String {
    serialize_session_payload(&SessionRenderPayload {
        ok: false,
        recovered: false,
        cached: false,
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
    .unwrap_or_else(|_| "{\"ok\":false,\"recovered\":false,\"cached\":false,\"diagnostics\":[]}".to_string())
}

#[wasm_bindgen]
pub fn render_resilient_json(
    input: &str,
    from: &str,
    format: &str,
    options_json: &str,
) -> String {
    let opts = match parse_options(options_json) {
        Ok(o) => o,
        Err(e) => return error_resilient_json(e.as_string().unwrap_or_else(|| "Invalid options JSON".to_string())),
    };
    let out_fmt = match parse_output_format(format) {
        Ok(f) => f,
        Err(e) => return error_resilient_json(e),
    };
    let res = render_resilient(input, from, out_fmt, opts.as_ref(), MermaidParseOptions::default());
    serde_json::to_string(&res).unwrap_or_else(|e| error_resilient_json(e.to_string()))
}

#[wasm_bindgen]
#[derive(Default)]
pub struct IncrementalSession {
    last_input: Option<String>,
    last_from: Option<String>,
    last_options_json: Option<String>,
    last_doc: Option<DiagramDocument>,
    last_family: Option<String>,
    last_title: Option<String>,
    last_diagnostics: Vec<Diagnostic>,
    last_ok: bool,
    last_recovered: bool,
    cached_outputs: BTreeMap<String, String>,
}

#[wasm_bindgen]
impl IncrementalSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn render_json(
        &mut self,
        input: &str,
        from: &str,
        format: &str,
        options_json: &str,
    ) -> String {
        let opts = match parse_options(options_json) {
            Ok(o) => o,
            Err(e) => return error_session_json(e.as_string().unwrap_or_else(|| "Invalid options JSON".to_string())),
        };
        let out_fmt = match parse_output_format(format) {
            Ok(f) => f,
            Err(e) => return error_session_json(e),
        };
        let fmt_key = out_fmt.as_str().to_string();
        let norm_from = from.trim();
        let norm_opts = options_json.trim();

        let same_key = self.last_input.as_deref() == Some(input)
            && self.last_from.as_deref() == Some(norm_from)
            && self.last_options_json.as_deref() == Some(norm_opts);

        if same_key {
            if let Some(cached_out) = self.cached_outputs.get(&fmt_key) {
                return serialize_session_payload(&SessionRenderPayload {
                    ok: self.last_ok,
                    recovered: self.last_recovered,
                    cached: true,
                    family: self.last_family.clone(),
                    title: self.last_title.clone(),
                    output: Some(cached_out.clone()),
                    diagnostics: self.last_diagnostics.clone(),
                })
                .unwrap_or_else(|e| error_session_json(e.to_string()));
            }
            if let Some(doc) = &self.last_doc {
                match doc.render(out_fmt, opts.as_ref(), None) {
                    Ok(output) => {
                        self.cached_outputs.insert(fmt_key, output.clone());
                        return serialize_session_payload(&SessionRenderPayload {
                            ok: self.last_ok,
                            recovered: self.last_recovered,
                            cached: true,
                            family: self.last_family.clone(),
                            title: self.last_title.clone(),
                            output: Some(output),
                            diagnostics: self.last_diagnostics.clone(),
                        })
                        .unwrap_or_else(|e| error_session_json(e.to_string()));
                    }
                    Err(err) => {
                        return error_session_json(err);
                    }
                }
            } else {
                return serialize_session_payload(&SessionRenderPayload {
                    ok: false,
                    recovered: false,
                    cached: true,
                    family: self.last_family.clone(),
                    title: self.last_title.clone(),
                    output: None,
                    diagnostics: self.last_diagnostics.clone(),
                })
                .unwrap_or_else(|e| error_session_json(e.to_string()));
            }
        }

        let (res, doc_opt) = render_resilient_with_doc(
            input,
            from,
            out_fmt,
            opts.as_ref(),
            MermaidParseOptions::default(),
        );
        self.last_input = Some(input.to_string());
        self.last_from = Some(norm_from.to_string());
        self.last_options_json = Some(norm_opts.to_string());
        self.last_doc = doc_opt;
        self.last_family = res.family.clone();
        self.last_title = res.title.clone();
        self.last_diagnostics = res.diagnostics.clone();
        self.last_ok = res.ok;
        self.last_recovered = res.recovered;
        self.cached_outputs.clear();
        if let Some(out) = &res.output {
            self.cached_outputs.insert(fmt_key, out.clone());
        }

        serialize_session_payload(&SessionRenderPayload {
            ok: res.ok,
            recovered: res.recovered,
            cached: false,
            family: res.family,
            title: res.title,
            output: res.output,
            diagnostics: res.diagnostics,
        })
        .unwrap_or_else(|e| error_session_json(e.to_string()))
    }
}
