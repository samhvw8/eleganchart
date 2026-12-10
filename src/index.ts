export {
  analyzeSectionTopology,
  escXml,
  renderEditorialSvg,
  renderEditorialHtml,
  type EditorialCard,
  type EditorialEdge,
  type EditorialLedgerEntry,
  type EditorialLegendItem,
  type EditorialMetric,
  type EditorialNode,
  type EditorialNodeShape,
  type EditorialPage,
  type EditorialPhaseColor,
  type EditorialSection,
  type EditorialTone,
  type SectionTopology,
} from "./core/editorial-svg.ts";

export {
  renderSequenceSvg,
  renderSequenceHtml,
  type SequenceDiagram,
  type SequenceEvent,
  type SequenceParticipant,
} from "./core/sequence-svg.ts";

export {
  renderErSvg,
  renderErHtml,
  type ErDiagram,
  type ErEntity,
  type ErField,
  type ErRelation,
} from "./core/er-svg.ts";

export {
  renderTimelineSvg,
  renderTimelineHtml,
  renderLayerStackSvg,
  renderLayerStackHtml,
  type TimelineDiagram,
  type TimelinePeriod,
  type TimelineSection,
  type LayerStackDiagram,
  type LayerSpec,
  type LayerItem,
} from "./core/timeline-svg.ts";

export {
  BUILTIN_PRESETS,
  BUILTIN_PROFILES,
  EDGE_STYLE_GUIDES,
  LAYOUT_GUIDES,
  parseThemeProfileJson,
  resolveEdgeStyle,
  resolveLayoutDensity,
  resolveLayoutMode,
  resolveLayoutOption,
  resolvePresentationTarget,
  type DiagramPreset,
  type EdgeStyle,
  type LayoutDensity,
  type LayoutMode,
  type LayoutOption,
  type PresentationTarget,
  type RenderOptions,
  type ThemeMode,
  type ThemeProfile,
  type ThemeTokens,
} from "./core/profiles.ts";

export {
  resolveNodeRenderOptions as resolveRenderOptions,
  resolveThemeProfile,
} from "./node/profile-loader.ts";

export {
  recommendGraphPresentation,
  recommendNonGraphPresentation,
  renderCompareHtml,
  type PresentationCandidate,
  type PresentationRecommendation,
} from "./core/recommend.ts";

export { parseJsonInput, inferSectionLegend, type ParsedJsonInput } from "./frontends/json.ts";
export {
  parseMermaid,
  parseMermaidAny,
  type MermaidParseOptions,
  type ParsedMermaidDiagram,
} from "./frontends/mermaid.ts";
