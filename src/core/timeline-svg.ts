import {
  type EditorialPhaseColor,
  type EditorialTone,
  FONT_MONO,
  FONT_SANS,
  PHASE_PALETTE,
  TONES,
  ceil4,
  escXml,
  renderHtmlShell,
  round4,
  svgThemeStyle,
  textWidth,
  wrapText,
} from "./editorial-svg.ts";
import { type RenderOptions, resolveRenderOptions } from "./profiles.ts";

export type TimelinePeriod = {
  period: string;
  events: string[];
};

export type TimelineSection = {
  label: string;
  phaseColor?: EditorialPhaseColor;
  items: TimelinePeriod[];
};

export type TimelineDiagram = {
  kind: "timeline";
  id?: string;
  title?: string;
  subtitle?: string;
  sections: TimelineSection[];
};

export type LayerItem = {
  label: string;
  detail?: string;
  badge?: string;
};

export type LayerSpec = {
  id: string;
  label: string;
  subtitle?: string;
  phaseColor?: EditorialPhaseColor;
  tone?: EditorialTone;
  items: LayerItem[];
};

export type LayerStackDiagram = {
  kind: "layers";
  id?: string;
  title?: string;
  subtitle?: string;
  layers: LayerSpec[];
};

const PHASE_CYCLE: EditorialPhaseColor[] = [
  "tan",
  "blue",
  "teal",
  "purple",
  "orange",
  "yellow",
  "pink",
];

export function renderTimelineSvg(
  diagram: TimelineDiagram,
  slugPrefix = "timeline",
  options?: RenderOptions,
): { svg: string; width: number; height: number } {
  const { theme, profile, density } = resolveRenderOptions(options);
  const tlWrap = density === "compact" ? 21 : density === "spacious" ? 26 : 24;
  const tlMinColW = density === "compact" ? 128 : density === "spacious" ? 176 : 152;
  const tlMarginX = density === "compact" ? 24 : density === "spacious" ? 48 : 36;
  const tlColGap = density === "compact" ? 12 : density === "spacious" ? 28 : 20;
  const tlBottomPad = density === "compact" ? 24 : density === "spacious" ? 48 : 36;
  const allPeriods: Array<{
    sectionLabel: string;
    sectionIdx: number;
    pal: (typeof PHASE_PALETTE)[EditorialPhaseColor];
    period: string;
    events: string[][];
    colW: number;
    cardHeights: number[];
    totalEventsH: number;
  }> = [];

  diagram.sections.forEach((sec, si) => {
    const color = sec.phaseColor ?? PHASE_CYCLE[si % PHASE_CYCLE.length];
    const pal = PHASE_PALETTE[color];
    for (const item of sec.items) {
      const wrappedEvents = item.events.map((ev) => wrapText(ev, tlWrap, 3));
      const periodW = textWidth(item.period, 11.5, true, 0.02) + 28;
      const maxEvW = wrappedEvents.length
        ? Math.max(...wrappedEvents.flat().map((l) => textWidth(l, 11, false, 0) + 28))
        : 0;
      const colW = ceil4(Math.max(tlMinColW, periodW, maxEvW));
      const cardHeights = wrappedEvents.map((lines) => ceil4(16 + lines.length * 15));
      const totalEventsH =
        cardHeights.reduce((s, h) => s + h, 0) + Math.max(0, cardHeights.length - 1) * 10;
      allPeriods.push({
        sectionLabel: sec.label,
        sectionIdx: si,
        pal,
        period: item.period,
        events: wrappedEvents,
        colW,
        cardHeights,
        totalEventsH,
      });
    }
  });

  if (!allPeriods.length) {
    throw new Error("Timeline diagram must define at least one period item.");
  }

  const marginX = tlMarginX;
  const colGap = tlColGap;

  // Ensure each phase section bar can accommodate its label without overflowing neighboring bands
  const secPeriods = new Map<number, typeof allPeriods>();
  for (const p of allPeriods) {
    if (!secPeriods.has(p.sectionIdx)) secPeriods.set(p.sectionIdx, []);
    secPeriods.get(p.sectionIdx)!.push(p);
  }
  for (const [secIdx, list] of secPeriods) {
    const needW = ceil4(textWidth(diagram.sections[secIdx].label.toUpperCase(), 10.5, true, 0.06) + 38);
    const haveW = list.reduce((s, p) => s + p.colW, 0) + Math.max(0, list.length - 1) * colGap;
    if (haveW < needW) {
      const extraPerCol = ceil4((needW - haveW) / list.length);
      for (const p of list) p.colW += extraPerCol;
    }
  }

  let xCursor = marginX;
  const colPositions: Array<{ x: number; cx: number }> = [];
  for (const p of allPeriods) {
    colPositions.push({ x: xCursor, cx: round4(xCursor + p.colW / 2) });
    xCursor += p.colW + colGap;
  }

  const maxEventsH = Math.max(40, ...allPeriods.map((p) => p.totalEventsH));
  const sectionBarY = 32;
  const periodY = 78;
  const spineY = 122;
  const cardsStartY = 148;
  const svgW = Math.max(760, ceil4(xCursor - colGap + marginX));
  const svgH = Math.max(240, ceil4(cardsStartY + maxEventsH + tlBottomPad));

  // Group contiguous section spans for header bands
  const bands: Array<{
    label: string;
    pal: (typeof PHASE_PALETTE)[EditorialPhaseColor];
    x1: number;
    x2: number;
  }> = [];
  for (let i = 0; i < allPeriods.length; i++) {
    const p = allPeriods[i];
    const x1 = colPositions[i].x;
    const x2 = x1 + p.colW;
    const prev = bands.at(-1);
    if (prev && allPeriods[i - 1].sectionIdx === p.sectionIdx) {
      prev.x2 = x2;
    } else {
      bands.push({ label: p.sectionLabel, pal: p.pal, x1, x2 });
    }
  }

  const rootId = `${slugPrefix}-0-svg`;
  const titleId = `${slugPrefix}-0-title`;
  const descId = `${slugPrefix}-0-desc`;
  const mPrefix = `${slugPrefix}-0-`;
  const themeAttr = theme === "light" || theme === "dark" ? ` data-theme="${theme}"` : "";

  const out: string[] = [
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<svg id="${rootId}"${themeAttr} viewBox="0 0 ${svgW} ${svgH}" width="${svgW}" height="${svgH}" style="min-width:min(100%,${svgW}px)" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="${titleId} ${descId}">`,
    `<title id="${titleId}">${escXml(diagram.title || "Timeline")}</title>`,
    `<desc id="${descId}">${escXml(diagram.subtitle || "Editorial horizontal milestone timeline.")}</desc>`,
    `<defs>`,
    `  <style>${svgThemeStyle(rootId, profile)}</style>`,
    `  <pattern id="${mPrefix}grid" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="0.85" fill="var(--sc-grid)" opacity="0.45"/></pattern>`,
    `  <filter id="${mPrefix}shadow" x="-6%" y="-8%" width="112%" height="122%"><feDropShadow dx="0" dy="1.5" stdDeviation="2.2" flood-color="#000000" flood-opacity="0.10"/></filter>`,
    `</defs>`,
    `<rect class="svg-paper" width="100%" height="100%" rx="10" fill="var(--sc-paper)" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
    `<rect width="${svgW}" height="${svgH}" fill="url(#${mPrefix}grid)"/>`,
  ];

  // Phase section bars
  for (const b of bands) {
    const bw = Math.max(80, b.x2 - b.x1);
    out.push(
      `<rect x="${b.x1}" y="${sectionBarY}" width="${bw}" height="28" rx="8" fill="${b.pal.fill}" stroke="${b.pal.stroke}" stroke-width="1.2"/>`,
      `<text x="${b.x1 + round4(bw / 2)}" y="${sectionBarY + 14}" fill="${b.pal.subText}" font-size="10.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.06em">${escXml(b.label.toUpperCase())}</text>`,
    );
  }

  // Main horizontal spine
  const spineLeft = colPositions[0].cx;
  const spineRight = colPositions[colPositions.length - 1].cx;
  out.push(
    `<line x1="${spineLeft - 16}" y1="${spineY}" x2="${spineRight + 16}" y2="${spineY}" stroke="var(--sc-edge)" stroke-width="2" stroke-linecap="round"/>`,
  );

  // Periods, markers, and event cards
  allPeriods.forEach((p, idx) => {
    const { x, cx } = colPositions[idx];
    const pw = Math.max(76, ceil4(textWidth(p.period, 11, true, 0.02) + 20));
    const px = round4(cx - pw / 2);
    out.push(`<g class="node ${p.pal.cssClass}" data-id="${escXml(`p-${idx}`)}">`);
    out.push(
      `  <line x1="${cx}" y1="${periodY + 24}" x2="${cx}" y2="${cardsStartY}" stroke="var(--sc-paper-border)" stroke-width="1.4" stroke-dasharray="3,3"/>`,
      `  <rect x="${px}" y="${periodY}" width="${pw}" height="24" rx="12" fill="${p.pal.pillFill}" stroke="${p.pal.stroke}" stroke-width="1.2"/>`,
      `  <text x="${cx}" y="${periodY + 12}" fill="${p.pal.subText}" font-size="11" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">${escXml(p.period)}</text>`,
      `  <circle cx="${cx}" cy="${spineY}" r="6" fill="var(--sc-paper)" stroke="${p.pal.stroke}" stroke-width="2.2"/>`,
      `  <circle cx="${cx}" cy="${spineY}" r="2.5" fill="${p.pal.stroke}"/>`,
    );

    let cy = cardsStartY;
    p.events.forEach((lines, ei) => {
      const ch = p.cardHeights[ei];
      out.push(
        `  <rect class="node-bg" x="${x}" y="${cy}" width="${p.colW}" height="${ch}" rx="8" fill="${p.pal.fill}" stroke="${p.pal.stroke}" stroke-width="1.2" filter="url(#${mPrefix}shadow)"/>`,
      );
      let ty = cy + 16;
      for (const line of lines) {
        out.push(
          `  <text x="${cx}" y="${ty}" fill="var(--sc-ink)" font-size="11" font-weight="500" font-family="${FONT_SANS}" text-anchor="middle">${escXml(line)}</text>`,
        );
        ty += 15;
      }
      cy += ch + 10;
    });
    out.push(`</g>`);
  });

  out.push(`</svg>`);
  return { svg: out.join("\n"), width: svgW, height: svgH };
}

export function renderTimelineHtml(diagram: TimelineDiagram, options?: RenderOptions): string {
  const { svg, width, height } = renderTimelineSvg(diagram, diagram.id || "timeline", options);
  const totalPeriods = diagram.sections.reduce((s, sec) => s + sec.items.length, 0);
  const totalEvents = diagram.sections.reduce(
    (s, sec) => s + sec.items.reduce((acc, it) => acc + it.events.length, 0),
    0,
  );
  return renderHtmlShell(
    {
      title: diagram.title || "Timeline",
      eyebrow: "ELEGANCHART · TIMELINE",
      subtitle: diagram.subtitle || `${diagram.sections.length} phases · ${totalPeriods} milestones · ${totalEvents} events`,
      metrics: [
        { label: "Phases", value: String(diagram.sections.length) },
        { label: "Milestones", value: String(totalPeriods) },
        { label: "Events", value: String(totalEvents) },
      ],
      blocks: [
        {
          title: diagram.title || "Milestone Timeline",
          meta: `${totalPeriods} milestones · ${width}×${height}`,
          svg,
        },
      ],
      tableHeading: "Full milestone schedule",
      tableHeaders: ["Phase", "Period", "Event"],
      tableRows: diagram.sections.flatMap((sec) =>
        sec.items.flatMap((it) => it.events.map((ev) => [sec.label, it.period, ev])),
      ),
      footerLeft: "eleganchart · timeline family",
      footerRight: "Offline self-contained",
    },
    options,
  );
}

export function renderLayerStackSvg(
  diagram: LayerStackDiagram,
  slugPrefix = "layers",
  options?: RenderOptions,
): { svg: string; width: number; height: number } {
  const { theme, profile, density } = resolveRenderOptions(options);
  const layers = diagram.layers;
  if (!layers.length) {
    throw new Error("Layer stack diagram must define at least one layer.");
  }

  const minLabelColW = density === "compact" ? 156 : density === "spacious" ? 212 : 184;
  const labelColW = Math.max(
    minLabelColW,
    ...layers.map((l) =>
      ceil4(Math.max(textWidth(l.label, 13, false, 0), l.subtitle ? textWidth(l.subtitle, 10, false, 0) : 0) + 34),
    ),
  );

  const maxRowTarget = density === "compact" ? 960 : density === "spacious" ? 760 : 840;
  const itemGapX = density === "compact" ? 8 : density === "spacious" ? 16 : 12;
  const itemGapY = density === "compact" ? 8 : density === "spacious" ? 16 : 12;
  const layerPadY = density === "compact" ? 20 : density === "spacious" ? 36 : 28;
  const minLayerH = density === "compact" ? 60 : density === "spacious" ? 84 : 72;

  // Compute item pill/card widths and wrap dense layers cleanly into balanced rows
  const sizedLayers = layers.map((l, li) => {
    const color = l.phaseColor ?? PHASE_CYCLE[li % PHASE_CYCLE.length];
    const pal =
      l.tone && l.tone !== "default" && l.tone !== "muted" ? TONES[l.tone] : PHASE_PALETTE[color];
    const items = l.items.map((it) => {
      const badgeW = it.badge ? Math.max(24, ceil4(textWidth(it.badge, 8, true, 0.05) + 12)) + 8 : 0;
      const lw = textWidth(it.label, 12, false, 0);
      const dw = it.detail ? textWidth(it.detail, 9.5, false, 0) : 0;
      const w = ceil4(Math.max(128, Math.max(lw + badgeW, dw) + 28));
      const h = it.detail ? 48 : 34;
      return { ...it, w, h, badgeW };
    });
    const rows: Array<{ items: typeof items; width: number; height: number }> = [];
    let curRow: typeof items = [];
    let curW = 0;
    for (const it of items) {
      const addW = (curRow.length ? itemGapX : 0) + it.w;
      if (curRow.length && curW + addW > maxRowTarget) {
        rows.push({
          items: curRow,
          width: curW,
          height: Math.max(...curRow.map((r) => r.h)),
        });
        curRow = [it];
        curW = it.w;
      } else {
        curRow.push(it);
        curW += addW;
      }
    }
    if (curRow.length) {
      rows.push({
        items: curRow,
        width: curW,
        height: Math.max(...curRow.map((r) => r.h)),
      });
    }
    const itemsBlockH = rows.reduce((s, r) => s + r.height, 0) + Math.max(0, rows.length - 1) * itemGapY;
    const maxRowW = rows.length ? Math.max(...rows.map((r) => r.width)) : 0;
    const layerH = ceil4(Math.max(minLayerH, itemsBlockH + layerPadY));
    return { layer: l, pal, rows, maxRowW, itemsBlockH, h: layerH, y: 0 };
  });

  const maxItemsW = Math.max(360, ...sizedLayers.map((s) => s.maxRowW));
  const marginX = density === "compact" ? 24 : density === "spacious" ? 48 : 36;
  const marginY = density === "compact" ? 22 : density === "spacious" ? 44 : 32;
  const layerGap = density === "compact" ? 10 : density === "spacious" ? 22 : 16;
  const layerW = ceil4(labelColW + 24 + maxItemsW + 24);
  const svgW = Math.max(760, ceil4(layerW + marginX * 2));
  let lyCursor = marginY;
  for (const sl of sizedLayers) {
    sl.y = lyCursor;
    lyCursor += sl.h + layerGap;
  }
  const svgH = Math.max(220, ceil4(lyCursor - layerGap + marginY));

  const rootId = `${slugPrefix}-0-svg`;
  const titleId = `${slugPrefix}-0-title`;
  const descId = `${slugPrefix}-0-desc`;
  const mPrefix = `${slugPrefix}-0-`;
  const themeAttr = theme === "light" || theme === "dark" ? ` data-theme="${theme}"` : "";

  const out: string[] = [
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<svg id="${rootId}"${themeAttr} viewBox="0 0 ${svgW} ${svgH}" width="${svgW}" height="${svgH}" style="min-width:min(100%,${svgW}px)" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="${titleId} ${descId}">`,
    `<title id="${titleId}">${escXml(diagram.title || "Architecture Layer Stack")}</title>`,
    `<desc id="${descId}">${escXml(diagram.subtitle || "Stacked architecture and governance layer diagram.")}</desc>`,
    `<defs>`,
    `  <style>${svgThemeStyle(rootId, profile)}</style>`,
    `  <pattern id="${mPrefix}grid" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="0.85" fill="var(--sc-grid)" opacity="0.45"/></pattern>`,
    `  <filter id="${mPrefix}shadow" x="-6%" y="-8%" width="112%" height="122%"><feDropShadow dx="0" dy="1.5" stdDeviation="2.2" flood-color="#000000" flood-opacity="0.10"/></filter>`,
  ];
  sizedLayers.forEach((sl, idx) => {
    out.push(
      `  <clipPath id="${mPrefix}lclip-${idx}"><rect x="${marginX}" y="${sl.y}" width="${layerW}" height="${sl.h}" rx="12"/></clipPath>`,
    );
  });
  out.push(
    `</defs>`,
    `<rect class="svg-paper" width="100%" height="100%" rx="10" fill="var(--sc-paper)" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
    `<rect width="${svgW}" height="${svgH}" fill="url(#${mPrefix}grid)"/>`,
  );

  sizedLayers.forEach((sl, idx) => {
    const x = marginX;
    const ly = sl.y;
    out.push(`<g class="node ${sl.pal.cssClass}" data-id="${escXml(sl.layer.id)}">`);
    out.push(
      `  <rect class="node-bg" x="${x}" y="${ly}" width="${layerW}" height="${sl.h}" rx="12" fill="${sl.pal.fill}" stroke="${sl.pal.stroke}" stroke-width="1.35" filter="url(#${mPrefix}shadow)"/>`,
      `  <rect x="${x}" y="${ly}" width="5.5" height="${sl.h}" fill="${sl.pal.accent}" clip-path="url(#${mPrefix}lclip-${idx})"/>`,
      `  <line x1="${x + labelColW}" y1="${ly + 12}" x2="${x + labelColW}" y2="${ly + sl.h - 12}" stroke="${sl.pal.stroke}" stroke-opacity="0.35" stroke-width="1"/>`,
    );

    const hasSub = Boolean(sl.layer.subtitle);
    const titleY = ly + (hasSub ? round4(sl.h / 2) - 9 : round4(sl.h / 2));
    out.push(
      `  <text x="${x + 18}" y="${titleY}" fill="var(--sc-ink)" font-size="13" font-weight="700" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(sl.layer.label)}</text>`,
    );
    if (sl.layer.subtitle) {
      out.push(
        `  <text x="${x + 18}" y="${titleY + 17}" fill="${sl.pal.subText}" font-size="10" font-weight="600" font-family="${FONT_MONO}" dominant-baseline="central">${escXml(sl.layer.subtitle)}</text>`,
      );
    }

    let ry = ly + round4((sl.h - sl.itemsBlockH) / 2);
    for (const row of sl.rows) {
      let ix = x + labelColW + 20;
      for (const it of row.items) {
        const iy = ry + round4((row.height - it.h) / 2);
        out.push(
          `  <rect x="${ix}" y="${iy}" width="${it.w}" height="${it.h}" rx="8" fill="var(--sc-pill-bg)" stroke="${sl.pal.stroke}" stroke-opacity="0.55" stroke-width="1"/>`,
        );
        let tx = ix + 12;
        const topY = it.detail ? iy + 15 : iy + round4(it.h / 2);
        if (it.badge) {
          const bw = Math.max(24, ceil4(textWidth(it.badge, 8, true, 0.05) + 12));
          out.push(
            `  <rect x="${tx}" y="${topY - 7}" width="${bw}" height="14" rx="4" fill="${sl.pal.pillFill}" stroke="${sl.pal.tagStroke}" stroke-width="0.8"/>`,
            `  <text x="${tx + round4(bw / 2)}" y="${topY}" fill="${sl.pal.subText}" font-size="7.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">${escXml(it.badge)}</text>`,
          );
          tx += bw + 7;
        }
        out.push(
          `  <text x="${tx}" y="${topY}" fill="var(--sc-ink)" font-size="12" font-weight="600" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(it.label)}</text>`,
        );
        if (it.detail) {
          out.push(
            `  <text x="${ix + 12}" y="${iy + 34}" fill="var(--sc-muted)" font-size="9.5" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(it.detail)}</text>`,
          );
        }
        ix += it.w + itemGapX;
      }
      ry += row.height + itemGapY;
    }
    out.push(`</g>`);
  });

  out.push(`</svg>`);
  return { svg: out.join("\n"), width: svgW, height: svgH };
}

export function renderLayerStackHtml(diagram: LayerStackDiagram, options?: RenderOptions): string {
  const { svg, width, height } = renderLayerStackSvg(diagram, diagram.id || "layers", options);
  const totalItems = diagram.layers.reduce((s, l) => s + l.items.length, 0);
  return renderHtmlShell(
    {
      title: diagram.title || "Architecture Layer Stack",
      eyebrow: "ELEGANCHART · LAYER STACK",
      subtitle: diagram.subtitle || `${diagram.layers.length} layers · ${totalItems} components`,
      metrics: [
        { label: "Layers", value: String(diagram.layers.length) },
        { label: "Components", value: String(totalItems) },
      ],
      blocks: [
        {
          title: diagram.title || "Stack",
          meta: `${diagram.layers.length} layers · ${width}×${height}`,
          svg,
        },
      ],
      tableHeading: "Full layer inventory",
      tableHeaders: ["Layer", "Component", "Details"],
      tableRows: diagram.layers.flatMap((l) =>
        l.items.map((it) => [l.label, it.badge ? `[${it.badge}] ${it.label}` : it.label, it.detail || "—"]),
      ),
      footerLeft: "eleganchart · layer stack family",
      footerRight: "Offline self-contained",
    },
    options,
  );
}
