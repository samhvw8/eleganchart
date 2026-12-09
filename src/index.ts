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
  type EditorialPage,
  type EditorialPhaseColor,
  type EditorialSection,
  type EditorialTone,
} from "./core/editorial-svg.ts";

export {
  BUILTIN_PROFILES,
  resolveThemeProfile,
  type RenderOptions,
  type ThemeMode,
  type ThemeProfile,
  type ThemeTokens,
} from "./core/profiles.ts";

export { parseJsonInput, inferSectionLegend, type ParsedJsonInput } from "./frontends/json.ts";
export { parseMermaid, type MermaidParseOptions } from "./frontends/mermaid.ts";
