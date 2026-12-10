import { resolveRenderOptions, type RenderOptions } from "./profiles.ts";
import { buildSectionSvg } from "./editorial/flow-layout.ts";
import { FONT_SANS, escXml } from "./editorial/geometry.ts";
import { renderHtmlShell } from "./editorial/html-shell.ts";
import type { EditorialPage, EditorialSection } from "./editorial/types.ts";

export type {
  EdgeStyle,
  LayoutMode,
  RenderOptions,
  ThemeMode,
  ThemeProfile,
  ThemeTokens,
} from "./profiles.ts";

export type {
  EditorialCard,
  EditorialEdge,
  EditorialLedgerEntry,
  EditorialLegendItem,
  EditorialMetric,
  EditorialNode,
  EditorialNodeShape,
  EditorialPage,
  EditorialPhaseColor,
  EditorialSection,
  EditorialTone,
  HtmlDiagramBlock,
  HtmlShellPage,
  SectionTopology,
} from "./editorial/types.ts";

export { TONES, PHASE_PALETTE, svgThemeStyle } from "./editorial/theme.ts";
export {
  FONT_MONO,
  FONT_SANS,
  analyzeSectionTopology,
  ceil4,
  escXml,
  formatEdgePath,
  orthoPath,
  rectsOverlap,
  round4,
  segIntersectsRect,
  textWidth,
  wrapText,
} from "./editorial/geometry.ts";
export { renderHtmlShell } from "./editorial/html-shell.ts";

/**
 * Render one or more sections as a standalone XML SVG document.
 * Stacks multiple regions vertically with a shared outer frame when >1 section is present.
 */
export function renderEditorialSvg(
  sections: EditorialSection[],
  slugPrefix = "statechart",
  options?: RenderOptions,
): { svg: string; width: number; height: number } {
  const { theme, profile: resolvedProfile, density, layout, edgeStyle } = resolveRenderOptions(options);
  const resolvedOpts = { theme, profile: resolvedProfile, density, layout, edgeStyle };
  const built = sections.map((sec, idx) => ({
    sec,
    ...buildSectionSvg(sec, idx, slugPrefix, resolvedOpts),
  }));

  if (built.length === 1) {
    return {
      svg: `<?xml version="1.0" encoding="UTF-8"?>\n${built[0].svg}`,
      width: built[0].width,
      height: built[0].height,
    };
  }

  const maxW = Math.max(760, ...built.map((b) => b.width));
  const gap = 24;
  const headerH = 28;
  let y = 0;
  const parts: string[] = [];
  for (const b of built) {
    if (b.sec.title) {
      parts.push(
        `<text x="4" y="${y + 18}" fill="#0f172a" font-size="13" font-weight="600" font-family="${FONT_SANS}">${escXml(b.sec.title)}</text>`,
      );
      y += headerH;
    }
    parts.push(`<g transform="translate(0,${y})">${b.svg}</g>`);
    y += b.height + gap;
  }
  const totalH = Math.max(120, y - gap);
  const svg = [
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<svg viewBox="0 0 ${maxW} ${totalH}" width="${maxW}" height="${totalH}" xmlns="http://www.w3.org/2000/svg">`,
    ...parts,
    `</svg>`,
  ].join("\n");
  return { svg, width: maxW, height: totalH };
}

export function renderEditorialHtml(page: EditorialPage, options?: RenderOptions): string {
  const { theme: themeMode, profile: resolvedProfile, density, layout, edgeStyle } = resolveRenderOptions(options);
  const resolvedOpts = { theme: themeMode, profile: resolvedProfile, density, layout, edgeStyle };
  const slug =
    page.title
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/(^-|-$)/g, "") || "statechart";
  const blocks = page.sections.map((section, i) => {
    const { svg, width, height } = buildSectionSvg(section, i, slug, resolvedOpts);
    return {
      title: section.title || page.title,
      meta: section.subtitle || `${section.nodes.length} nodes · ${section.edges.length} edges · ${width}×${height}`,
      svg,
    };
  });
  const tableRows = page.sections.flatMap((sec) => {
    const nameOf = new Map(sec.nodes.map((n) => [n.id, n.label]));
    return sec.edges.map((e) => [
      sec.title || sec.id,
      nameOf.get(e.from) ?? e.from,
      e.label || "→",
      nameOf.get(e.to) ?? e.to,
    ]);
  });
  return renderHtmlShell(
    {
      title: page.title,
      eyebrow: page.eyebrow,
      subtitle: page.subtitle,
      metrics: page.metrics,
      blocks,
      cardsHeading: page.cardsHeading,
      cardsMeta: page.cardsMeta,
      cards: page.cards,
      ledgerHeading: page.ledgerHeading,
      ledgerMeta: page.ledgerMeta,
      ledger: page.ledger,
      notesHeading: page.notesHeading,
      notes: page.notes,
      tableHeading: page.transitionsHeading || "Full edge labels & node index",
      tableHeaders: ["Section", "From", "Edge / Relation", "To"],
      tableRows,
      footerLeft: page.footerLeft,
      footerRight: page.footerRight,
    },
    options,
  );
}
