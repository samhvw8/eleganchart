use eleganchart_core::{
    builtin_presets, builtin_profile_names, edge_style_guides, layout_guides, motion_guides,
    parse_json_input, parse_mermaid_any, render_editorial_excalidraw, render_editorial_html,
    render_editorial_svg, EditorialMetric, EditorialPage, ParsedJsonInput, ParsedMermaidDiagram,
    RenderOptions,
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

#[wasm_bindgen]
pub fn render_mermaid_svg(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    let ParsedMermaidDiagram::Graph(section) =
        parse_mermaid_any(input, None).map_err(|e| JsValue::from_str(&e))?;
    let built = render_editorial_svg(&[section.clone()], &section.id, opts.as_ref())
        .map_err(|e| JsValue::from_str(&e))?;
    Ok(built.svg)
}

#[wasm_bindgen]
pub fn render_mermaid_html(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    let ParsedMermaidDiagram::Graph(section) =
        parse_mermaid_any(input, None).map_err(|e| JsValue::from_str(&e))?;
    let page = EditorialPage {
        title: section
            .title
            .clone()
            .unwrap_or_else(|| "Editorial Diagram".to_string()),
        eyebrow: "ELEGANCHART · MERMAID".to_string(),
        subtitle: section.subtitle.clone().unwrap_or_default(),
        metrics: vec![
            EditorialMetric {
                label: "Nodes".to_string(),
                value: section.nodes.len().to_string(),
                note: None,
                focal: None,
            },
            EditorialMetric {
                label: "Edges".to_string(),
                value: section.edges.len().to_string(),
                note: None,
                focal: None,
            },
        ],
        sections: vec![section],
        cards_heading: None,
        cards_meta: None,
        cards: None,
        ledger_heading: None,
        ledger_meta: None,
        ledger: None,
        notes_heading: None,
        notes: None,
        transitions_heading: None,
        footer_left: "Source: wasm".to_string(),
        footer_right: "Offline self-contained".to_string(),
    };
    render_editorial_html(&page, opts.as_ref()).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn render_json_svg(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    let built = match parse_json_input(input).map_err(|e| JsValue::from_str(&e))? {
        ParsedJsonInput::Section(section) => {
            render_editorial_svg(&[section.clone()], &section.id, opts.as_ref())
        }
        ParsedJsonInput::Page(page) => {
            render_editorial_svg(&page.sections, "eleganchart", opts.as_ref())
        }
    }
    .map_err(|e| JsValue::from_str(&e))?;
    Ok(built.svg)
}

#[wasm_bindgen]
pub fn render_mermaid_excalidraw(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    let ParsedMermaidDiagram::Graph(section) =
        parse_mermaid_any(input, None).map_err(|e| JsValue::from_str(&e))?;
    render_editorial_excalidraw(&[section.clone()], &section.id, opts.as_ref())
        .map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn render_json_excalidraw(input: &str, options_json: &str) -> Result<String, JsValue> {
    let opts = parse_options(options_json)?;
    match parse_json_input(input).map_err(|e| JsValue::from_str(&e))? {
        ParsedJsonInput::Section(section) => {
            render_editorial_excalidraw(&[section.clone()], &section.id, opts.as_ref())
        }
        ParsedJsonInput::Page(page) => {
            render_editorial_excalidraw(&page.sections, "eleganchart", opts.as_ref())
        }
    }
    .map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
pub fn list_presets_json() -> String {
    let presets = builtin_presets();
    let presets_json: Vec<serde_json::Value> = presets
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "name": p.name,
                "description": p.description,
                "bestFor": p.best_for,
                "profile": p.profile,
                "theme": p.theme,
                "density": p.density,
                "layout": p.layout.map(|l| l.as_str()).unwrap_or("flow"),
                "edgeStyle": p.edge_style.map(|e| e.as_str()).unwrap_or("rounded"),
                "motion": p.motion.map(|m| m.as_str()).unwrap_or("off"),
            })
        })
        .collect();
    serde_json::json!({
        "presets": presets_json,
        "profiles": builtin_profile_names(),
        "densities": ["compact", "balanced", "spacious"],
        "layouts": ["auto", "flow", "bands", "columns", "atlas", "organic"],
        "layoutGuides": layout_guides(),
        "edgeStyles": ["rounded", "sharp", "curved"],
        "edgeStyleGuides": edge_style_guides(),
        "motions": ["off", "hover", "flow"],
        "motionGuides": motion_guides(),
        "targets": ["auto", "report", "slides", "doc", "print", "wide", "dark"],
    })
    .to_string()
}
