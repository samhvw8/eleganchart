use std::borrow::Cow;

use crate::ascii::render_document_text;
use crate::charts::{
    build_heatmap_excalidraw_doc, build_radar_excalidraw_doc, build_treemap_funnel_excalidraw_doc,
    build_waterfall_excalidraw_doc, render_heatmap_html, render_heatmap_svg, render_radar_html,
    render_radar_svg, render_treemap_funnel_html, render_treemap_funnel_svg, render_waterfall_html,
    render_waterfall_svg, HeatmapDiagram, RadarDiagram, TreemapFunnelDiagram, WaterfallDiagram,
};
use crate::delta::{
    build_delta_excalidraw_doc, render_delta_html, render_delta_svg, DeltaDiagram,
};
use crate::drafftink::render_drafftink_from_doc;
use crate::drawio::render_drawio_from_doc;
use crate::editorial::types::{Direction, EditorialMetric, EditorialPage, EditorialSection};
use crate::editorial::{build_editorial_excalidraw_doc, render_editorial_html, render_editorial_svg};
use crate::er::{build_er_excalidraw_doc, render_er_html, render_er_svg, ErDiagram};
use crate::excalidraw::ExcalidrawDoc;
use crate::frontends::{
    parse_d2, parse_dot, parse_excalidraw, parse_json_input, parse_mermaid_any, parse_plantuml,
    MermaidParseOptions,
};
use crate::gantt::{build_gantt_excalidraw_doc, render_gantt_html, render_gantt_svg, GanttDiagram};
use crate::gitgraph::{
    build_gitgraph_excalidraw_doc, render_gitgraph_html, render_gitgraph_svg, GitGraphDiagram,
};
use crate::packet::{build_packet_excalidraw_doc, render_packet_html, render_packet_svg, PacketDiagram};
use crate::process::{
    build_fishbone_excalidraw_doc, build_kanban_excalidraw_doc, build_loop_excalidraw_doc,
    build_security_matrix_excalidraw_doc, build_traceability_excalidraw_doc, render_fishbone_html,
    render_fishbone_svg, render_kanban_html, render_kanban_svg, render_loop_html, render_loop_svg,
    render_security_matrix_html, render_security_matrix_svg, render_traceability_html,
    render_traceability_svg, FishboneDiagram, KanbanDiagram, LoopDiagram, SecurityMatrixDiagram,
    TraceabilityDiagram,
};
use crate::profiles::{
    resolve_render_options, LayoutDensity, PresentationTarget, ProfileSpec, RenderOptions,
    ThemeMode,
};
use crate::quadrant::{
    build_quadrant_excalidraw_doc, render_quadrant_html, render_quadrant_svg, QuadrantDiagram,
};
use crate::recommend::{
    recommend_graph_presentation_with_svgs, recommend_non_graph_presentation, render_compare_html,
    PresentationRecommendation, RecommendOptions,
};
use crate::sankey::{
    build_sankey_excalidraw_doc, render_sankey_html, render_sankey_svg, SankeyDiagram,
};
use crate::sequence::{
    build_sequence_excalidraw_doc, render_sequence_html, render_sequence_svg, SequenceDiagram,
};
use crate::swimlane::{
    build_swimlane_excalidraw_doc, render_swimlane_html, render_swimlane_svg, SwimlaneDiagram,
};
use crate::systems::{
    build_deployment_excalidraw_doc, build_event_model_excalidraw_doc, build_pert_excalidraw_doc,
    build_service_blueprint_excalidraw_doc, build_wardley_excalidraw_doc, render_deployment_html,
    render_deployment_svg, render_event_model_html, render_event_model_svg, render_pert_html,
    render_pert_svg, render_service_blueprint_html, render_service_blueprint_svg,
    render_wardley_html, render_wardley_svg, DeploymentDiagram, EventModelDiagram, PertDiagram,
    ServiceBlueprintDiagram, WardleyDiagram,
};
use crate::timeline::{
    build_layer_stack_excalidraw_doc, build_timeline_excalidraw_doc, render_layer_stack_html,
    render_layer_stack_svg, render_timeline_html, render_timeline_svg, LayerStackDiagram,
    TimelineDiagram,
};
use crate::xychart::{
    build_pie_excalidraw_doc, build_xychart_excalidraw_doc, render_pie_html, render_pie_svg,
    render_xychart_html, render_xychart_svg, PieChartDiagram, XyChartDiagram,
};

/// Supported output serialization formats across all diagram families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Svg,
    Html,
    Excalidraw,
    Drafftink,
    Drawio,
    Text,
    Ascii,
}

impl OutputFormat {
    /// Canonical lowercase name of this format.
    pub fn as_str(self) -> &'static str {
        match self {
            OutputFormat::Svg => "svg",
            OutputFormat::Html => "html",
            OutputFormat::Excalidraw => "excalidraw",
            OutputFormat::Drafftink => "drafftink",
            OutputFormat::Drawio => "drawio",
            OutputFormat::Text => "text",
            OutputFormat::Ascii => "ascii",
        }
    }
}

/// Parse an output format string (`svg`, `html`, `excalidraw`, `drafftink`, `drawio`, `text`, or `ascii`).
pub fn parse_output_format(raw: &str) -> Result<OutputFormat, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "svg" => Ok(OutputFormat::Svg),
        "html" => Ok(OutputFormat::Html),
        "excalidraw" => Ok(OutputFormat::Excalidraw),
        "drafftink" | "drafft-ink" | "drafft" => Ok(OutputFormat::Drafftink),
        "drawio" => Ok(OutputFormat::Drawio),
        "text" | "unicode" => Ok(OutputFormat::Text),
        "ascii" => Ok(OutputFormat::Ascii),
        _ => Err(format!(
            "Unsupported --format \"{raw}\". Use svg, html, excalidraw, drafftink, drawio, text, ascii, or png."
        )),
    }
}

/// Unified parsed diagram document spanning all supported families.
#[derive(Debug, Clone)]
pub enum DiagramDocument {
    Section(EditorialSection),
    Page(EditorialPage),
    Sequence(SequenceDiagram),
    Er(ErDiagram),
    Timeline(TimelineDiagram),
    Layers(LayerStackDiagram),
    Gantt(GanttDiagram),
    Sankey(SankeyDiagram),
    Quadrant(QuadrantDiagram),
    GitGraph(GitGraphDiagram),
    Delta(DeltaDiagram),
    Swimlane(SwimlaneDiagram),
    Packet(PacketDiagram),
    XyChart(XyChartDiagram),
    Pie(PieChartDiagram),
    Wardley(WardleyDiagram),
    EventModel(EventModelDiagram),
    Deployment(DeploymentDiagram),
    Pert(PertDiagram),
    ServiceBlueprint(ServiceBlueprintDiagram),
    Fishbone(FishboneDiagram),
    Traceability(TraceabilityDiagram),
    SecurityMatrix(SecurityMatrixDiagram),
    Kanban(KanbanDiagram),
    Loop(LoopDiagram),
    Waterfall(WaterfallDiagram),
    Radar(RadarDiagram),
    Heatmap(HeatmapDiagram),
    TreemapFunnel(TreemapFunnelDiagram),
}

fn looks_like_dot(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    let mut lines = lower
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with('#'));
    let Some(first) = lines.next() else {
        return false;
    };
    first.starts_with("digraph ")
        || first.starts_with("digraph{")
        || first.starts_with("strict digraph ")
        || first.starts_with("strict graph ")
        || (first.starts_with("graph ") && first.contains('{'))
}

fn looks_like_plantuml(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    lower.contains("@startuml") || lower.contains("@enduml")
}

fn looks_like_d2(trimmed: &str) -> bool {
    let lower = trimmed.to_ascii_lowercase();
    let has_mermaid_kw = [
        "flowchart",
        "graph ",
        "statediagram",
        "sequencediagram",
        "erdiagram",
        "classdiagram",
        "timeline",
        "gantt",
        "sankey",
        "quadrantchart",
        "gitgraph",
        "mindmap",
        "patternmap",
        "deltadiagram",
        "swimlane",
        "packet",
        "xychart",
        "pie",
        "wardleymap",
        "wardley",
        "eventmodel",
        "eventmodeling",
        "deployment",
        "deploymentdiagram",
        "pert",
        "schedulenetwork",
        "serviceblueprint",
        "fishbone",
        "ishikawa",
        "traceability",
        "securitymatrix",
        "rbacmatrix",
        "kanban",
        "storymap",
        "loop",
        "flywheel",
        "waterfall",
        "radarchart",
        "radar",
        "heatmap",
        "unitgrid",
        "treemap",
        "funnel",
        "pyramid",
    ]
    .iter()
    .any(|kw| {
        lower
            .lines()
            .any(|l| l.trim_start().starts_with(kw))
    });
    if has_mermaid_kw {
        return false;
    }
    lower.lines().any(|l| {
        let t = l.trim();
        t.starts_with("direction:")
            || t.starts_with("shape:")
            || (t.contains("->") && (t.contains(": ") || t.contains('{')))
            || (t.contains('{') && !t.starts_with("subgraph"))
    })
}

/// Parse source from explicit input syntax (`auto`, `mermaid`, `json`, `dot`, `d2`, `puml`, `excalidraw`).
pub fn parse_from_format(
    from: &str,
    input: &str,
    opts: MermaidParseOptions,
) -> Result<DiagramDocument, String> {
    let mut doc = match from.trim().to_ascii_lowercase().as_str() {
        "" | "auto" => return parse_auto_document(input, opts),
        "mermaid" | "mmd" => return parse_mermaid_any(input, Some(&opts)),
        "json" => parse_json_input(input)?,
        "excalidraw" => parse_excalidraw(input)?,
        "dot" | "gv" => return parse_dot(input, Some(&opts)),
        "d2" => return parse_d2(input, Some(&opts)),
        "puml" | "plantuml" => return parse_plantuml(input, Some(&opts)),
        other => {
            return Err(format!(
                "Unsupported --from \"{other}\". Use auto, mermaid, json, dot, d2, puml, or excalidraw."
            ));
        }
    };
    if let Some(dir) = opts.direction {
        doc = doc.with_direction(dir);
    }
    if let Some(title) = opts.title {
        doc = doc.with_title(title);
    }
    Ok(doc)
}

/// Parse any supported diagram syntax automatically (JSON IR, Excalidraw, PlantUML, DOT, D2, or Mermaid).
pub fn parse_auto_document(
    input: &str,
    opts: MermaidParseOptions,
) -> Result<DiagramDocument, String> {
    let trimmed = input.trim_start();
    if trimmed.starts_with('{') {
        let mut doc = parse_json_input(input)?;
        if let Some(dir) = opts.direction {
            doc = doc.with_direction(dir);
        }
        if let Some(title) = opts.title {
            doc = doc.with_title(title);
        }
        return Ok(doc);
    }
    if looks_like_plantuml(trimmed) {
        return parse_plantuml(input, Some(&opts));
    }
    if looks_like_dot(trimmed) {
        return parse_dot(input, Some(&opts));
    }
    if looks_like_d2(trimmed) {
        return parse_d2(input, Some(&opts));
    }
    parse_mermaid_any(input, Some(&opts))
}

impl DiagramDocument {
    /// Canonical family identifier for this diagram.
    pub fn family_name(&self) -> &'static str {
        match self {
            DiagramDocument::Section(_) | DiagramDocument::Page(_) => "graph",
            DiagramDocument::Sequence(_) => "sequence",
            DiagramDocument::Er(_) => "er",
            DiagramDocument::Timeline(_) => "timeline",
            DiagramDocument::Layers(_) => "layers",
            DiagramDocument::Gantt(_) => "gantt",
            DiagramDocument::Sankey(_) => "sankey",
            DiagramDocument::Quadrant(_) => "quadrant",
            DiagramDocument::GitGraph(_) => "gitgraph",
            DiagramDocument::Delta(_) => "delta",
            DiagramDocument::Swimlane(_) => "swimlane",
            DiagramDocument::Packet(_) => "packet",
            DiagramDocument::XyChart(_) => "xychart",
            DiagramDocument::Pie(_) => "pie",
            DiagramDocument::Wardley(_) => "wardley",
            DiagramDocument::EventModel(_) => "eventmodel",
            DiagramDocument::Deployment(_) => "deployment",
            DiagramDocument::Pert(_) => "pert",
            DiagramDocument::ServiceBlueprint(_) => "blueprint",
            DiagramDocument::Fishbone(_) => "fishbone",
            DiagramDocument::Traceability(_) => "traceability",
            DiagramDocument::SecurityMatrix(_) => "matrix",
            DiagramDocument::Kanban(_) => "kanban",
            DiagramDocument::Loop(_) => "loop",
            DiagramDocument::Waterfall(_) => "waterfall",
            DiagramDocument::Radar(_) => "radar",
            DiagramDocument::Heatmap(_) => "heatmap",
            DiagramDocument::TreemapFunnel(_) => "treemap",
        }
    }

    pub fn title(&self) -> &str {
        self.default_title()
    }

    fn default_title(&self) -> &str {
        match self {
            DiagramDocument::Section(s) => s.title.as_deref().unwrap_or("Editorial Diagram"),
            DiagramDocument::Page(p) => &p.title,
            DiagramDocument::Sequence(d) => d.title.as_deref().unwrap_or("Sequence Diagram"),
            DiagramDocument::Er(d) => d.title.as_deref().unwrap_or("Entity Relationship Diagram"),
            DiagramDocument::Timeline(d) => d.title.as_deref().unwrap_or("Timeline Diagram"),
            DiagramDocument::Layers(d) => d.title.as_deref().unwrap_or("Architecture Layer Stack"),
            DiagramDocument::Gantt(d) => d.title.as_deref().unwrap_or("Gantt Schedule"),
            DiagramDocument::Sankey(d) => d.title.as_deref().unwrap_or("Sankey Flow Diagram"),
            DiagramDocument::Quadrant(d) => d.title.as_deref().unwrap_or("Quadrant Matrix"),
            DiagramDocument::GitGraph(d) => d.title.as_deref().unwrap_or("Git Branch Graph"),
            DiagramDocument::Delta(d) => d.title.as_deref().unwrap_or("Architecture Delta"),
            DiagramDocument::Swimlane(d) => d.title.as_deref().unwrap_or("Swimlane Flow"),
            DiagramDocument::Packet(d) => d.title.as_deref().unwrap_or("Packet Layout"),
            DiagramDocument::XyChart(d) => d.title.as_deref().unwrap_or("XY Chart"),
            DiagramDocument::Pie(d) => d.title.as_deref().unwrap_or("Pie Chart"),
            DiagramDocument::Wardley(d) => d.title.as_deref().unwrap_or("Wardley Map"),
            DiagramDocument::EventModel(d) => d.title.as_deref().unwrap_or("Event Model"),
            DiagramDocument::Deployment(d) => d.title.as_deref().unwrap_or("Deployment Topology"),
            DiagramDocument::Pert(d) => d.title.as_deref().unwrap_or("Schedule Network (PERT)"),
            DiagramDocument::ServiceBlueprint(d) => d.title.as_deref().unwrap_or("Service Blueprint"),
            DiagramDocument::Fishbone(d) => d.title.as_deref().unwrap_or("Fishbone Diagram"),
            DiagramDocument::Traceability(d) => d.title.as_deref().unwrap_or("Requirement Traceability"),
            DiagramDocument::SecurityMatrix(d) => d.title.as_deref().unwrap_or("Security Matrix"),
            DiagramDocument::Kanban(d) => d.title.as_deref().unwrap_or("Kanban Board"),
            DiagramDocument::Loop(d) => d.title.as_deref().unwrap_or("Loop / Flywheel"),
            DiagramDocument::Waterfall(d) => d.title.as_deref().unwrap_or("Waterfall Chart"),
            DiagramDocument::Radar(d) => d.title.as_deref().unwrap_or("Radar Chart"),
            DiagramDocument::Heatmap(d) => d.title.as_deref().unwrap_or("Heatmap / Unit Grid"),
            DiagramDocument::TreemapFunnel(d) => d.title.as_deref().unwrap_or("Treemap / Funnel"),
        }
    }

    pub fn with_direction(mut self, dir: Direction) -> Self {
        match &mut self {
            DiagramDocument::Section(s) => s.direction = dir,
            DiagramDocument::Page(p) => {
                for sec in &mut p.sections {
                    sec.direction = dir;
                }
            }
            DiagramDocument::Er(d) => d.direction = Some(dir),
            DiagramDocument::GitGraph(d) => d.direction = dir,
            DiagramDocument::Delta(d) => {
                d.direction = dir;
                d.section.direction = dir;
            }
            DiagramDocument::Swimlane(d) => d.direction = dir,
            DiagramDocument::Deployment(d) => d.direction = dir,
            DiagramDocument::Pert(d) => d.direction = dir,
            _ => {}
        }
        self
    }

    pub fn with_title(mut self, title: String) -> Self {
        match &mut self {
            DiagramDocument::Section(s) => s.title = Some(title),
            DiagramDocument::Page(p) => p.title = title,
            DiagramDocument::Sequence(d) => d.title = Some(title),
            DiagramDocument::Er(d) => d.title = Some(title),
            DiagramDocument::Timeline(d) => d.title = Some(title),
            DiagramDocument::Layers(d) => d.title = Some(title),
            DiagramDocument::Gantt(d) => d.title = Some(title),
            DiagramDocument::Sankey(d) => d.title = Some(title),
            DiagramDocument::Quadrant(d) => d.title = Some(title),
            DiagramDocument::GitGraph(d) => d.title = Some(title),
            DiagramDocument::Delta(d) => {
                d.title = Some(title.clone());
                d.section.title = Some(title);
            }
            DiagramDocument::Swimlane(d) => d.title = Some(title),
            DiagramDocument::Packet(d) => d.title = Some(title),
            DiagramDocument::XyChart(d) => d.title = Some(title),
            DiagramDocument::Pie(d) => d.title = Some(title),
            DiagramDocument::Wardley(d) => d.title = Some(title),
            DiagramDocument::EventModel(d) => d.title = Some(title),
            DiagramDocument::Deployment(d) => d.title = Some(title),
            DiagramDocument::Pert(d) => d.title = Some(title),
            DiagramDocument::ServiceBlueprint(d) => d.title = Some(title),
            DiagramDocument::Fishbone(d) => d.title = Some(title),
            DiagramDocument::Traceability(d) => d.title = Some(title),
            DiagramDocument::SecurityMatrix(d) => d.title = Some(title),
            DiagramDocument::Kanban(d) => d.title = Some(title),
            DiagramDocument::Loop(d) => d.title = Some(title),
            DiagramDocument::Waterfall(d) => d.title = Some(title),
            DiagramDocument::Radar(d) => d.title = Some(title),
            DiagramDocument::Heatmap(d) => d.title = Some(title),
            DiagramDocument::TreemapFunnel(d) => d.title = Some(title),
        }
        self
    }

    fn apply_direction_cow(&self, direction: Option<Direction>) -> Cow<'_, DiagramDocument> {
        match direction {
            Some(dir) => Cow::Owned(self.clone().with_direction(dir)),
            None => Cow::Borrowed(self),
        }
    }

    fn build_excalidraw_doc(&self, opts: Option<&RenderOptions>) -> Result<ExcalidrawDoc, String> {
        match self {
            DiagramDocument::Section(section) => {
                let slug = if section.id.is_empty() { "eleganchart" } else { &section.id };
                build_editorial_excalidraw_doc(std::slice::from_ref(section), slug, opts)
            }
            DiagramDocument::Page(page) => {
                build_editorial_excalidraw_doc(&page.sections, "eleganchart", opts)
            }
            DiagramDocument::Sequence(d) => build_sequence_excalidraw_doc(d, opts),
            DiagramDocument::Er(d) => build_er_excalidraw_doc(d, opts),
            DiagramDocument::Timeline(d) => build_timeline_excalidraw_doc(d, opts),
            DiagramDocument::Layers(d) => build_layer_stack_excalidraw_doc(d, opts),
            DiagramDocument::Gantt(d) => build_gantt_excalidraw_doc(d, opts),
            DiagramDocument::Sankey(d) => build_sankey_excalidraw_doc(d, opts),
            DiagramDocument::Quadrant(d) => build_quadrant_excalidraw_doc(d, opts),
            DiagramDocument::GitGraph(d) => build_gitgraph_excalidraw_doc(d, opts),
            DiagramDocument::Delta(d) => build_delta_excalidraw_doc(d, opts),
            DiagramDocument::Swimlane(d) => build_swimlane_excalidraw_doc(d, opts),
            DiagramDocument::Packet(d) => build_packet_excalidraw_doc(d, opts),
            DiagramDocument::XyChart(d) => build_xychart_excalidraw_doc(d, opts),
            DiagramDocument::Pie(d) => build_pie_excalidraw_doc(d, opts),
            DiagramDocument::Wardley(d) => build_wardley_excalidraw_doc(d, opts, None),
            DiagramDocument::EventModel(d) => build_event_model_excalidraw_doc(d, opts, None),
            DiagramDocument::Deployment(d) => build_deployment_excalidraw_doc(d, opts, None),
            DiagramDocument::Pert(d) => build_pert_excalidraw_doc(d, opts, None),
            DiagramDocument::ServiceBlueprint(d) => build_service_blueprint_excalidraw_doc(d, opts, None),
            DiagramDocument::Fishbone(d) => build_fishbone_excalidraw_doc(d, opts),
            DiagramDocument::Traceability(d) => build_traceability_excalidraw_doc(d, opts),
            DiagramDocument::SecurityMatrix(d) => build_security_matrix_excalidraw_doc(d, opts),
            DiagramDocument::Kanban(d) => build_kanban_excalidraw_doc(d, opts),
            DiagramDocument::Loop(d) => build_loop_excalidraw_doc(d, opts),
            DiagramDocument::Waterfall(d) => build_waterfall_excalidraw_doc(d, opts),
            DiagramDocument::Radar(d) => build_radar_excalidraw_doc(d, opts),
            DiagramDocument::Heatmap(d) => build_heatmap_excalidraw_doc(d, opts),
            DiagramDocument::TreemapFunnel(d) => build_treemap_funnel_excalidraw_doc(d, opts),
        }
    }

    /// Render this document to SVG, self-contained HTML, Excalidraw v2 JSON, Drafft.ink JSON, Draw.io XML, Unicode text, or ASCII text.
    pub fn render(
        &self,
        format: OutputFormat,
        opts: Option<&RenderOptions>,
        title: Option<&str>,
    ) -> Result<String, String> {
        let doc_cow: Cow<'_, DiagramDocument> = match title.filter(|t| !t.trim().is_empty()) {
            Some(t) => Cow::Owned(self.clone().with_title(t.to_string())),
            None => Cow::Borrowed(self),
        };
        let doc = doc_cow.as_ref();
        match format {
            OutputFormat::Text => return Ok(render_document_text(doc, false)),
            OutputFormat::Ascii => return Ok(render_document_text(doc, true)),
            OutputFormat::Excalidraw => return doc.build_excalidraw_doc(opts)?.to_json(),
            OutputFormat::Drafftink => {
                // Force light-space theme palette so Drafft.ink applies its dark-mode inversion once cleanly.
                let resolved = resolve_render_options(opts)?;
                let light_opts = RenderOptions {
                    preset: None,
                    layout: if resolved.layout_explicit {
                        Some(resolved.layout.as_str().to_string())
                    } else {
                        None
                    },
                    edge_style: Some(resolved.edge_style.as_str().to_string()),
                    motion: None,
                    target: None,
                    theme: Some("light".to_string()),
                    profile: resolved.profile.map(ProfileSpec::Profile),
                    density: Some(resolved.density.as_str().to_string()),
                };
                let exc_doc = doc.build_excalidraw_doc(Some(&light_opts))?;
                return render_drafftink_from_doc(&exc_doc, Some(doc.default_title()));
            }
            OutputFormat::Drawio => {
                let exc_doc = doc.build_excalidraw_doc(opts)?;
                return render_drawio_from_doc(&exc_doc, doc.default_title());
            }
            _ => {}
        }
        let _defer_base =
            (format == OutputFormat::Svg).then(crate::editorial::theme::DeferBaseThemeGuard::enter);
        let out = match doc {
            DiagramDocument::Section(section) => match format {
                OutputFormat::Svg => {
                    let slug = if section.id.is_empty() { "eleganchart" } else { &section.id };
                    Ok(render_editorial_svg(std::slice::from_ref(section), slug, opts)?.svg)
                }
                OutputFormat::Html => {
                    let resolved = resolve_render_options(opts)?;
                    let profile_name = resolved
                        .profile
                        .as_ref()
                        .map(|p| p.name.as_str())
                        .unwrap_or("default");
                    let sub = section.subtitle.clone().unwrap_or_else(|| {
                        format!("{} nodes · {} edges", section.nodes.len(), section.edges.len())
                    });
                    let page = EditorialPage {
                        title: section
                            .title
                            .clone()
                            .unwrap_or_else(|| "Editorial Diagram".to_string()),
                        eyebrow: "ELEGANCHART".to_string(),
                        subtitle: sub,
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
                            EditorialMetric {
                                label: "Layout".to_string(),
                                value: format!("{:?} / {}", section.direction, resolved.layout.as_str()),
                                note: None,
                                focal: None,
                            },
                        ],
                        sections: vec![section.clone()],
                        cards_heading: None,
                        cards_meta: None,
                        cards: None,
                        ledger_heading: None,
                        ledger_meta: None,
                        ledger: None,
                        notes_heading: None,
                        notes: None,
                        transitions_heading: None,
                        footer_left: "Generated by eleganchart".to_string(),
                        footer_right: format!("Profile: {profile_name}"),
                    };
                    render_editorial_html(&page, opts)
                }
                _ => unreachable!(),
            },
            DiagramDocument::Page(page) => match format {
                OutputFormat::Svg => Ok(render_editorial_svg(&page.sections, "eleganchart", opts)?.svg),
                OutputFormat::Html => render_editorial_html(page, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Sequence(d) => match format {
                OutputFormat::Svg => Ok(render_sequence_svg(d, opts)?.svg),
                OutputFormat::Html => render_sequence_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Er(d) => match format {
                OutputFormat::Svg => Ok(render_er_svg(d, opts)?.svg),
                OutputFormat::Html => render_er_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Timeline(d) => match format {
                OutputFormat::Svg => Ok(render_timeline_svg(d, opts)?.svg),
                OutputFormat::Html => render_timeline_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Layers(d) => match format {
                OutputFormat::Svg => Ok(render_layer_stack_svg(d, opts)?.svg),
                OutputFormat::Html => render_layer_stack_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Gantt(d) => match format {
                OutputFormat::Svg => Ok(render_gantt_svg(d, opts)?.svg),
                OutputFormat::Html => render_gantt_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Sankey(d) => match format {
                OutputFormat::Svg => Ok(render_sankey_svg(d, opts)?.svg),
                OutputFormat::Html => render_sankey_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Quadrant(d) => match format {
                OutputFormat::Svg => Ok(render_quadrant_svg(d, opts)?.svg),
                OutputFormat::Html => render_quadrant_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::GitGraph(d) => match format {
                OutputFormat::Svg => Ok(render_gitgraph_svg(d, opts)?.svg),
                OutputFormat::Html => render_gitgraph_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Delta(d) => match format {
                OutputFormat::Svg => Ok(render_delta_svg(d, opts)?.svg),
                OutputFormat::Html => render_delta_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Swimlane(d) => match format {
                OutputFormat::Svg => Ok(render_swimlane_svg(d, opts)?.svg),
                OutputFormat::Html => render_swimlane_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Packet(d) => match format {
                OutputFormat::Svg => Ok(render_packet_svg(d, opts)?.svg),
                OutputFormat::Html => render_packet_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::XyChart(d) => match format {
                OutputFormat::Svg => Ok(render_xychart_svg(d, opts)?.svg),
                OutputFormat::Html => render_xychart_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Pie(d) => match format {
                OutputFormat::Svg => Ok(render_pie_svg(d, opts)?.svg),
                OutputFormat::Html => render_pie_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Wardley(d) => match format {
                OutputFormat::Svg => Ok(render_wardley_svg(d, opts, None)?.svg),
                OutputFormat::Html => render_wardley_html(d, opts, None),
                _ => unreachable!(),
            },
            DiagramDocument::EventModel(d) => match format {
                OutputFormat::Svg => Ok(render_event_model_svg(d, opts, None)?.svg),
                OutputFormat::Html => render_event_model_html(d, opts, None),
                _ => unreachable!(),
            },
            DiagramDocument::Deployment(d) => match format {
                OutputFormat::Svg => Ok(render_deployment_svg(d, opts, None)?.svg),
                OutputFormat::Html => render_deployment_html(d, opts, None),
                _ => unreachable!(),
            },
            DiagramDocument::Pert(d) => match format {
                OutputFormat::Svg => Ok(render_pert_svg(d, opts, None)?.svg),
                OutputFormat::Html => render_pert_html(d, opts, None),
                _ => unreachable!(),
            },
            DiagramDocument::ServiceBlueprint(d) => match format {
                OutputFormat::Svg => Ok(render_service_blueprint_svg(d, opts, None)?.svg),
                OutputFormat::Html => render_service_blueprint_html(d, opts, None),
                _ => unreachable!(),
            },
            DiagramDocument::Fishbone(d) => match format {
                OutputFormat::Svg => Ok(render_fishbone_svg(d, opts)?.svg),
                OutputFormat::Html => render_fishbone_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Traceability(d) => match format {
                OutputFormat::Svg => Ok(render_traceability_svg(d, opts)?.svg),
                OutputFormat::Html => render_traceability_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::SecurityMatrix(d) => match format {
                OutputFormat::Svg => Ok(render_security_matrix_svg(d, opts)?.svg),
                OutputFormat::Html => render_security_matrix_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Kanban(d) => match format {
                OutputFormat::Svg => Ok(render_kanban_svg(d, opts)?.svg),
                OutputFormat::Html => render_kanban_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Loop(d) => match format {
                OutputFormat::Svg => Ok(render_loop_svg(d, opts)?.svg),
                OutputFormat::Html => render_loop_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Waterfall(d) => match format {
                OutputFormat::Svg => Ok(render_waterfall_svg(d, opts)?.svg),
                OutputFormat::Html => render_waterfall_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Radar(d) => match format {
                OutputFormat::Svg => Ok(render_radar_svg(d, opts)?.svg),
                OutputFormat::Html => render_radar_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::Heatmap(d) => match format {
                OutputFormat::Svg => Ok(render_heatmap_svg(d, opts)?.svg),
                OutputFormat::Html => render_heatmap_html(d, opts),
                _ => unreachable!(),
            },
            DiagramDocument::TreemapFunnel(d) => match format {
                OutputFormat::Svg => Ok(render_treemap_funnel_svg(d, opts)?.svg),
                OutputFormat::Html => render_treemap_funnel_html(d, opts),
                _ => unreachable!(),
            },
        }?;
        drop(_defer_base);
        if format == OutputFormat::Svg {
            Ok(crate::svg_util::compact_svg(out))
        } else {
            Ok(out)
        }
    }

    /// Recommend layout/preset candidates for a target medium.
    pub fn recommend(
        &self,
        target: PresentationTarget,
        direction: Option<Direction>,
    ) -> Result<PresentationRecommendation, String> {
        let rec_opts = RecommendOptions {
            target: Some(target.as_str().to_string()),
            ..Default::default()
        };
        self.recommend_with_options(&rec_opts, direction)
    }

    /// Recommend layout/preset candidates using full recommendation overrides.
    pub fn recommend_with_options(
        &self,
        rec_opts: &RecommendOptions,
        direction: Option<Direction>,
    ) -> Result<PresentationRecommendation, String> {
        self.recommend_with_winner_svg(rec_opts, direction)
            .map(|(rec, _)| rec)
    }

    fn recommend_non_graph_with_svg(
        &self,
        rec_opts: &RecommendOptions,
    ) -> Result<(PresentationRecommendation, crate::editorial::emit_svg::BuiltSvg), String> {
        let (kind, built) = match self {
            DiagramDocument::Sequence(d) => ("sequence", render_sequence_svg(d, None)?),
            DiagramDocument::Er(d) => ("er", render_er_svg(d, None)?),
            DiagramDocument::Timeline(d) => ("timeline", render_timeline_svg(d, None)?),
            DiagramDocument::Layers(d) => ("layers", render_layer_stack_svg(d, None)?),
            DiagramDocument::Gantt(d) => ("gantt", render_gantt_svg(d, None)?),
            DiagramDocument::Sankey(d) => ("sankey", render_sankey_svg(d, None)?),
            DiagramDocument::Quadrant(d) => ("quadrant", render_quadrant_svg(d, None)?),
            DiagramDocument::GitGraph(d) => ("gitgraph", render_gitgraph_svg(d, None)?),
            DiagramDocument::Swimlane(d) => ("swimlane", render_swimlane_svg(d, None)?),
            DiagramDocument::Packet(d) => ("packet", render_packet_svg(d, None)?),
            DiagramDocument::XyChart(d) => ("xychart", render_xychart_svg(d, None)?),
            DiagramDocument::Pie(d) => ("pie", render_pie_svg(d, None)?),
            DiagramDocument::Wardley(d) => ("wardley", render_wardley_svg(d, None, None)?),
            DiagramDocument::EventModel(d) => ("eventmodel", render_event_model_svg(d, None, None)?),
            DiagramDocument::ServiceBlueprint(d) => ("blueprint", render_service_blueprint_svg(d, None, None)?),
            DiagramDocument::Fishbone(d) => ("fishbone", render_fishbone_svg(d, None)?),
            DiagramDocument::Traceability(d) => ("traceability", render_traceability_svg(d, None)?),
            DiagramDocument::SecurityMatrix(d) => ("matrix", render_security_matrix_svg(d, None)?),
            DiagramDocument::Kanban(d) => ("kanban", render_kanban_svg(d, None)?),
            DiagramDocument::Loop(d) => ("loop", render_loop_svg(d, None)?),
            DiagramDocument::Waterfall(d) => ("waterfall", render_waterfall_svg(d, None)?),
            DiagramDocument::Radar(d) => ("radar", render_radar_svg(d, None)?),
            DiagramDocument::Heatmap(d) => ("heatmap", render_heatmap_svg(d, None)?),
            DiagramDocument::TreemapFunnel(d) => ("treemap", render_treemap_funnel_svg(d, None)?),
            _ => unreachable!(),
        };
        let rec = recommend_non_graph_presentation(kind, built.width, built.height, rec_opts);
        Ok((rec, built))
    }

    /// Recommend layout/preset candidates and return the default/winning rendered SVG when already built.
    pub fn recommend_with_winner_svg(
        &self,
        rec_opts: &RecommendOptions,
        direction: Option<Direction>,
    ) -> Result<(PresentationRecommendation, Option<String>), String> {
        let doc = self.apply_direction_cow(direction);
        match doc.as_ref() {
            DiagramDocument::Section(sec) => {
                let (rec, svgs) = recommend_graph_presentation_with_svgs(sec, rec_opts)?;
                let winner = svgs
                    .into_iter()
                    .find(|(id, _)| id == &rec.recommended.id)
                    .map(|(_, svg)| svg);
                Ok((rec, winner))
            }
            DiagramDocument::Page(page) => {
                let sec = page
                    .sections
                    .first()
                    .ok_or_else(|| "EditorialPage has no sections to recommend".to_string())?;
                let (rec, svgs) = recommend_graph_presentation_with_svgs(sec, rec_opts)?;
                let winner = if page.sections.len() == 1 {
                    svgs.into_iter()
                        .find(|(id, _)| id == &rec.recommended.id)
                        .map(|(_, svg)| svg)
                } else {
                    None
                };
                Ok((rec, winner))
            }
            DiagramDocument::Delta(d) => {
                let (rec, svgs) = recommend_graph_presentation_with_svgs(&d.section, rec_opts)?;
                let winner = svgs
                    .into_iter()
                    .find(|(id, _)| id == &rec.recommended.id)
                    .map(|(_, svg)| svg);
                Ok((rec, winner))
            }
            DiagramDocument::Deployment(d) => {
                let (rec, svgs) = recommend_graph_presentation_with_svgs(&d.to_section(), rec_opts)?;
                let winner = svgs
                    .into_iter()
                    .find(|(id, _)| id == &rec.recommended.id)
                    .map(|(_, svg)| svg);
                Ok((rec, winner))
            }
            DiagramDocument::Pert(d) => {
                let (rec, svgs) = recommend_graph_presentation_with_svgs(&d.to_section(), rec_opts)?;
                let winner = svgs
                    .into_iter()
                    .find(|(id, _)| id == &rec.recommended.id)
                    .map(|(_, svg)| svg);
                Ok((rec, winner))
            }
            other => {
                let (rec, built) = other.recommend_non_graph_with_svg(rec_opts)?;
                let default_matches = rec.recommended.density == LayoutDensity::Balanced
                    && rec.recommended.theme == ThemeMode::Light
                    && rec.recommended.profile == "default";
                Ok((rec, default_matches.then_some(built.svg)))
            }
        }
    }

    /// Render an offline interactive HTML comparison page across recommended candidates.
    pub fn render_compare_html(
        &self,
        target: PresentationTarget,
        title: Option<&str>,
        direction: Option<Direction>,
    ) -> Result<String, String> {
        let rec_opts = RecommendOptions {
            target: Some(target.as_str().to_string()),
            ..Default::default()
        };
        self.render_compare_html_with_options(&rec_opts, title, direction, None)
    }

    /// Render an offline interactive HTML comparison page with custom recommendation/render options.
    pub fn render_compare_html_with_options(
        &self,
        rec_opts: &RecommendOptions,
        title: Option<&str>,
        direction: Option<Direction>,
        opts: Option<&RenderOptions>,
    ) -> Result<String, String> {
        let doc = self.apply_direction_cow(direction);
        let (rec, svgs) = match doc.as_ref() {
            DiagramDocument::Section(sec) => recommend_graph_presentation_with_svgs(sec, rec_opts)?,
            DiagramDocument::Page(page) => {
                let sec = page
                    .sections
                    .first()
                    .ok_or_else(|| "EditorialPage has no sections to compare".to_string())?;
                recommend_graph_presentation_with_svgs(sec, rec_opts)?
            }
            DiagramDocument::Delta(d) => {
                recommend_graph_presentation_with_svgs(&d.section, rec_opts)?
            }
            DiagramDocument::Deployment(d) => {
                recommend_graph_presentation_with_svgs(&d.to_section(), rec_opts)?
            }
            DiagramDocument::Pert(d) => {
                recommend_graph_presentation_with_svgs(&d.to_section(), rec_opts)?
            }
            other => {
                let (rec, built) = other.recommend_non_graph_with_svg(rec_opts)?;
                let mut cached_default = Some(built.svg);
                let mut out = Vec::with_capacity(rec.candidates.len());
                for c in &rec.candidates {
                    let is_default_render = c.density == LayoutDensity::Balanced
                        && c.theme == ThemeMode::Light
                        && c.profile == "default";
                    let svg = if is_default_render {
                        if let Some(s) = cached_default.take() {
                            s
                        } else {
                            doc.render(OutputFormat::Svg, Some(&c.to_render_options()), None)?
                        }
                    } else {
                        doc.render(OutputFormat::Svg, Some(&c.to_render_options()), None)?
                    };
                    out.push((c.id.clone(), svg));
                }
                (rec, out)
            }
        };
        let cmp_title = title
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| doc.default_title());
        render_compare_html(cmp_title, &rec, &svgs, opts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_output_format_accepts_known_variants() {
        assert_eq!(parse_output_format("svg").unwrap(), OutputFormat::Svg);
        assert_eq!(parse_output_format(" HTML ").unwrap(), OutputFormat::Html);
        assert_eq!(
            parse_output_format("Excalidraw").unwrap(),
            OutputFormat::Excalidraw
        );
        assert_eq!(parse_output_format("drawio").unwrap(), OutputFormat::Drawio);
        assert_eq!(parse_output_format("text").unwrap(), OutputFormat::Text);
        assert_eq!(parse_output_format("ascii").unwrap(), OutputFormat::Ascii);
        assert!(parse_output_format("pdf").is_err());
    }

    #[test]
    fn auto_document_renders_all_formats_and_compare_html() {
        let mmd = "flowchart LR\n  A[Client] --> B[Gateway] --> C[DB]\n";
        let doc = parse_auto_document(mmd, MermaidParseOptions::default()).unwrap();
        assert_eq!(doc.family_name(), "graph");

        let svg = doc.render(OutputFormat::Svg, None, None).unwrap();
        assert!(svg.contains("<svg "));
        let html = doc.render(OutputFormat::Html, None, Some("Custom Title")).unwrap();
        assert!(html.contains("Custom Title"));
        let exc = doc.render(OutputFormat::Excalidraw, None, None).unwrap();
        assert!(exc.contains("\"excalidraw\""));
        let drawio = doc.render(OutputFormat::Drawio, None, None).unwrap();
        assert!(drawio.contains("<mxfile"));
        let txt = doc.render(OutputFormat::Ascii, None, None).unwrap();
        assert!(txt.is_ascii() && txt.contains("Client"));

        let rec = doc.recommend(PresentationTarget::Doc, Some(Direction::TD)).unwrap();
        assert_eq!(rec.family, "graph");
        let cmp = doc
            .render_compare_html(PresentationTarget::Auto, None, None)
            .unwrap();
        assert!(cmp.contains("Eleganchart &middot; Variant Selector"));

        let json_src = r#"{ "kind": "sankey", "title": "Traffic", "links": [{ "source": "Web", "target": "API", "value": 10 }] }"#;
        let sdoc = parse_auto_document(json_src, MermaidParseOptions::default()).unwrap();
        assert_eq!(sdoc.family_name(), "sankey");
        assert!(sdoc
            .render(OutputFormat::Excalidraw, None, None)
            .unwrap()
            .contains("\"excalidraw\""));
        assert!(sdoc
            .render_compare_html(PresentationTarget::Report, None, None)
            .unwrap()
            .contains("Traffic"));
    }
}
