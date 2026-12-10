export {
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
  resolveEdgeStyle,
  resolveLayoutDensity,
  resolveLayoutMode,
  resolveRenderOptions,
  resolveThemeProfile,
  type DiagramPreset,
  type EdgeStyle,
  type LayoutDensity,
  type LayoutMode,
  type RenderOptions,
  type ThemeMode,
  type ThemeProfile,
  type ThemeTokens,
} from "./core/profiles.ts";

export { parseJsonInput, inferSectionLegend, type ParsedJsonInput } from "./frontends/json.ts";
export {
  parseMermaid,
  parseMermaidAny,
  type MermaidParseOptions,
  type ParsedMermaidDiagram,
} from "./frontends/mermaid.ts";
