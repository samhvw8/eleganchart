pub mod editorial;
pub mod frontends;
pub mod profiles;

pub use editorial::emit_svg::BuiltSvg;
pub use editorial::geometry::analyze_section_topology;
pub use editorial::html_shell::render_html_shell;
pub use editorial::{render_editorial_excalidraw, render_editorial_html, render_editorial_svg};
pub use editorial::types::{
    Direction, EditorialCard, EditorialEdge, EditorialLedgerEntry, EditorialLegendItem,
    EditorialMetric, EditorialNode, EditorialNodeShape, EditorialPage, EditorialPhaseColor,
    EditorialSection, EditorialTone, HtmlDiagramBlock, HtmlShellPage, SectionTopology,
};
pub use frontends::{
    infer_section_legend, parse_json_input, parse_mermaid, parse_mermaid_any,
    MermaidParseOptions, ParsedJsonInput, ParsedMermaidDiagram,
};
pub use profiles::{
    builtin_preset, builtin_presets, builtin_profile, builtin_profile_names, edge_style_guides,
    layout_guides, motion_guides, parse_theme_profile_json, resolve_edge_style,
    resolve_layout_density, resolve_layout_mode, resolve_layout_option, resolve_motion_mode,
    resolve_presentation_target, resolve_render_options, DiagramPreset, EdgeStyle, LayoutDensity,
    LayoutMode, LayoutOption, MotionMode, PresentationTarget, ProfileSpec, RenderOptions,
    ResolvedRenderOptions, ThemeMode, ThemeProfile, ThemeTokens,
};
