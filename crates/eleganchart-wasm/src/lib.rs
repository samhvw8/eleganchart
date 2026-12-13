use eleganchart_core::{
    builtin_presets, builtin_profile_names, parse_from_format, parse_json_input, parse_mermaid_any,
    parse_output_format, resolve_presentation_target, MermaidParseOptions, OutputFormat,
    PresentationTarget, RenderOptions,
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
