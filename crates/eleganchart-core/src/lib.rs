pub mod ascii;
pub mod delta;
pub mod document;
pub mod drafftink;
pub mod drawio;
pub mod editorial;
pub mod er;
pub mod excalidraw;
pub mod frontends;
pub mod gantt;
pub mod gitgraph;
pub mod packet;
mod parse_util;
pub mod profiles;
pub mod quadrant;
pub mod recommend;
pub mod resilient;
pub mod sankey;
pub mod sequence;
mod svg_util;
pub mod swimlane;
pub mod timeline;
pub mod xychart;

pub use ascii::render_document_text;
pub use parse_util::slugify as slugify_id;
pub use delta::{
    parse_json_delta, parse_mermaid_delta, render_delta_excalidraw, render_delta_html,
    render_delta_svg, DeltaDiagram, DeltaStatus,
};
pub use document::{
    parse_auto_document, parse_from_format, parse_output_format, DiagramDocument, OutputFormat,
};
pub use drafftink::render_drafftink_from_excalidraw_json;
pub use drawio::render_drawio_from_excalidraw_json;
pub use editorial::emit_svg::BuiltSvg;
pub use editorial::geometry::analyze_section_topology;
pub use editorial::html_shell::render_html_shell;
pub use editorial::types::{
    Direction, EditorialCard, EditorialEdge, EditorialLedgerEntry, EditorialLegendItem,
    EditorialMetric, EditorialNode, EditorialNodeShape, EditorialPage, EditorialPhaseColor,
    EditorialSection, EditorialTone, HtmlDiagramBlock, HtmlShellPage, SectionTopology,
};
pub use editorial::{render_editorial_excalidraw, render_editorial_html, render_editorial_svg};
pub use er::{
    parse_json_er, parse_mermaid_class, parse_mermaid_er, render_er_excalidraw, render_er_html,
    render_er_svg, ErCardinality, ErDiagram, ErEntity, ErField, ErKind, ErRelation, ErRelationKind,
};
pub use frontends::{
    infer_section_legend, parse_d2, parse_dot, parse_excalidraw, parse_json_input, parse_mermaid,
    parse_mermaid_any, parse_plantuml, MermaidParseOptions,
};
pub use gantt::{
    parse_json_gantt, parse_mermaid_gantt, render_gantt_excalidraw, render_gantt_html,
    render_gantt_svg, GanttDiagram, GanttSection, GanttStatus, GanttTask,
};
pub use gitgraph::{
    parse_json_gitgraph, parse_mermaid_gitgraph, render_gitgraph_excalidraw, render_gitgraph_html,
    render_gitgraph_svg, GitBranch, GitCommit, GitCommitType, GitGraphDiagram,
};
pub use packet::{
    parse_json_packet, parse_mermaid_packet, render_packet_excalidraw, render_packet_html,
    render_packet_svg, PacketDiagram, PacketField,
};
pub use profiles::{
    builtin_preset, builtin_presets, builtin_profile, builtin_profile_names,
    parse_theme_profile_json, resolve_edge_style, resolve_layout_density, resolve_layout_mode,
    resolve_layout_option, resolve_motion_mode, resolve_presentation_target,
    resolve_render_options, DiagramPreset, EdgeStyle, LayoutDensity, LayoutMode, LayoutOption,
    MotionMode, PresentationTarget, ProfileSpec, RenderOptions, ResolvedRenderOptions, ThemeMode,
    ThemeProfile, ThemeTokens,
};
pub use quadrant::{
    parse_json_quadrant, parse_mermaid_quadrant, render_quadrant_excalidraw, render_quadrant_html,
    render_quadrant_svg, QuadrantDiagram, QuadrantLabels, QuadrantPoint,
};
pub use recommend::{
    recommend_graph_presentation, recommend_graph_presentation_with_svgs,
    recommend_non_graph_presentation, render_compare_html, render_recommended_svgs, scope_svg_ids,
    PresentationRecommendation, RecommendOptions, RecommendationTopology, RecommendedVariant,
    VariantMetrics,
};
pub use resilient::{
    render_resilient, render_resilient_with_doc, Diagnostic, ResilientRenderResult,
};
pub use sankey::{
    parse_json_sankey, parse_mermaid_sankey, render_sankey_excalidraw, render_sankey_html,
    render_sankey_svg, SankeyDiagram, SankeyLink, SankeyNode,
};
pub use sequence::{
    parse_json_sequence, parse_mermaid_sequence, render_sequence_excalidraw, render_sequence_html,
    render_sequence_svg, SequenceArrowKind, SequenceBlock, SequenceBlockKind, SequenceDiagram,
    SequenceEvent, SequenceMessage, SequenceNote, SequenceNotePlacement, SequenceParticipant,
    SequenceParticipantKind,
};
pub use swimlane::{
    parse_json_swimlane, parse_mermaid_swimlane, render_swimlane_excalidraw, render_swimlane_html,
    render_swimlane_svg, Swimlane, SwimlaneDiagram, SwimlaneEdge, SwimlaneNode, SwimlaneNodeShape,
};
pub use timeline::{
    parse_json_layers, parse_json_timeline, parse_mermaid_timeline, render_layer_stack_excalidraw,
    render_layer_stack_html, render_layer_stack_svg, render_timeline_excalidraw,
    render_timeline_html, render_timeline_svg, LayerBand, LayerItem, LayerStackDiagram,
    TimelineDiagram, TimelineEvent, TimelinePeriod, TimelineSection,
};
pub use xychart::{
    parse_json_pie, parse_json_xychart, parse_mermaid_pie, parse_mermaid_xychart,
    render_pie_excalidraw, render_pie_html, render_pie_svg, render_xychart_excalidraw,
    render_xychart_html, render_xychart_svg, PieChartDiagram, PieSlice, XyChartDiagram, XySeries,
    XySeriesKind,
};
