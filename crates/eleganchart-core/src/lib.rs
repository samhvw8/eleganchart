pub mod ascii;
pub mod charts;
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
pub mod process;
pub mod profiles;
pub mod quadrant;
pub mod recommend;
pub mod resilient;
pub mod sankey;
pub mod sequence;
mod svg_util;
pub mod swimlane;
pub mod systems;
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
pub use charts::{
    build_heatmap_excalidraw_doc, build_radar_excalidraw_doc, build_treemap_funnel_excalidraw_doc,
    build_waterfall_excalidraw_doc, parse_json_heatmap, parse_json_radar,
    parse_json_treemap_funnel, parse_json_waterfall, parse_mermaid_funnel, parse_mermaid_heatmap,
    parse_mermaid_radar, parse_mermaid_treemap, parse_mermaid_unitgrid, parse_mermaid_waterfall,
    render_heatmap_excalidraw, render_heatmap_html, render_heatmap_svg, render_radar_excalidraw,
    render_radar_html, render_radar_svg, render_treemap_funnel_excalidraw,
    render_treemap_funnel_html, render_treemap_funnel_svg, render_waterfall_excalidraw,
    render_waterfall_html, render_waterfall_svg, ChartItem, HeatmapDiagram, HeatmapMode,
    HeatmapRow, RadarDiagram, RadarSeries, TreemapFunnelDiagram, TreemapFunnelKind, UnitGridItem,
    WaterfallDiagram, WaterfallStep, WaterfallStepKind,
};
pub use process::{
    build_fishbone_excalidraw_doc, build_kanban_excalidraw_doc, build_loop_excalidraw_doc,
    build_security_matrix_excalidraw_doc, build_traceability_excalidraw_doc, parse_json_fishbone,
    parse_json_kanban, parse_json_loop, parse_json_security_matrix, parse_json_traceability,
    parse_mermaid_fishbone, parse_mermaid_kanban, parse_mermaid_loop,
    parse_mermaid_security_matrix, parse_mermaid_traceability, render_fishbone_excalidraw,
    render_fishbone_html, render_fishbone_svg, render_kanban_excalidraw, render_kanban_html,
    render_kanban_svg, render_loop_excalidraw, render_loop_html, render_loop_svg,
    render_security_matrix_excalidraw, render_security_matrix_html, render_security_matrix_svg,
    render_traceability_excalidraw, render_traceability_html, render_traceability_svg,
    FishboneCategory, FishboneCause, FishboneDiagram, KanbanCard, KanbanColumn, KanbanDiagram,
    LoopDiagram, LoopEdge, LoopHub, LoopStep, MatrixPermission, SecurityMatrixDiagram,
    SecurityMatrixRow, TraceabilityColumn, TraceabilityDiagram, TraceabilityEdge,
    TraceabilityItem,
};
pub use profiles::{
    builtin_preset, builtin_presets, builtin_profile, builtin_profile_names,
    parse_theme_profile_json, resolve_edge_style, resolve_layout_density, resolve_layout_mode,
    resolve_layout_option, resolve_motion_mode, resolve_presentation_target,
    resolve_render_options, DiagramPreset, EdgeStyle, LayoutDensity, LayoutMode, LayoutOption,
    MotionMode, PresentationTarget, ProfileSpec, RenderOptions, ResolvedRenderOptions, ThemeMode,
    ThemeProfile, ThemeTokens, SERIES_PALETTE_DARK, SERIES_PALETTE_LIGHT,
};
pub use systems::{
    build_deployment_excalidraw_doc, build_event_model_excalidraw_doc, build_pert_excalidraw_doc,
    build_service_blueprint_excalidraw_doc, build_wardley_excalidraw_doc, parse_json_deployment,
    parse_json_event_model, parse_json_pert, parse_json_service_blueprint, parse_json_wardley,
    parse_mermaid_deployment, parse_mermaid_event_model, parse_mermaid_pert,
    parse_mermaid_service_blueprint, parse_mermaid_wardley, render_deployment_excalidraw,
    render_deployment_html, render_deployment_svg, render_event_model_excalidraw,
    render_event_model_html, render_event_model_svg, render_pert_excalidraw, render_pert_html,
    render_pert_svg, render_service_blueprint_excalidraw, render_service_blueprint_html,
    render_service_blueprint_svg, render_wardley_excalidraw, render_wardley_html,
    render_wardley_svg, BlueprintLayer, DeploymentDiagram, DeploymentEdge, DeploymentNode,
    EventModelDiagram, EventModelEdge, EventModelLaneKind, EventModelNode, PertDiagram, PertEdge,
    PertTask, ServiceBlueprintDiagram, ServiceBlueprintEdge, ServiceBlueprintNode, WardleyDiagram,
    WardleyEdge, WardleyNode, WardleyStage,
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
