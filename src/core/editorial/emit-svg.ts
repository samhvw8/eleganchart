import type { EdgeStyle, LayoutDensity, LayoutMode, ThemeProfile } from "../profiles.ts";
import {
  FONT_MONO,
  FONT_SANS,
  ceil4,
  escXml,
  formatEdgePath,
  rectsOverlap,
  round4,
  segIntersectsRect,
  segmentsOf,
  textWidth,
  wrapText,
} from "./geometry.ts";
import { TONES, resolveLegendPalette, resolveNodePalette, svgThemeStyle } from "./theme.ts";
import type {
  ClassEdge,
  EdgeRoute,
  EditorialLegendItem,
  EditorialSection,
  LayoutNode,
  Rect,
  Seg,
} from "./types.ts";

export function finalizeAndEmitSectionSvg(params: {
  section: EditorialSection;
  sectionIndex: number;
  slugPrefix: string;
  options?: {
    theme?: "auto" | "light" | "dark";
    profile?: ThemeProfile;
    density?: LayoutDensity;
    layout?: LayoutMode;
    edgeStyle?: EdgeStyle;
  };
  dir: "LR" | "TD";
  busAxis: "x" | "y";
  density: LayoutDensity;
  edgeStyle: EdgeStyle;
  allNodes: LayoutNode[];
  zoneFrames: { title: string; fullPath: string; depth: number; rect: Rect }[];
  maxZoneDepth: number;
  routes: EdgeRoute[];
  portCoord: Map<string, { x: number; y: number }>;
  marginX: number;
  marginTop: number;
}): { svg: string; width: number; height: number } {
  const {
    section,
    sectionIndex,
    slugPrefix,
    options,
    dir,
    busAxis,
    density,
    edgeStyle,
    allNodes,
    zoneFrames,
    maxZoneDepth,
    routes,
    portCoord,
    marginX,
    marginTop,
  } = params;
  const startCount = allNodes.filter((n) => n.start).length;
  const allPlacedSegs = routes.flatMap((r) => r.segments);
  const boxMinX = Math.min(...allNodes.map((n) => n.x), ...zoneFrames.map((z) => z.rect.x));
  const boxMinY = Math.min(...allNodes.map((n) => n.y), ...zoneFrames.map((z) => z.rect.y));
  const boxMaxX = Math.max(...allNodes.map((n) => n.x + n.w), ...zoneFrames.map((z) => z.rect.x + z.rect.w));
  const boxMaxY = Math.max(...allNodes.map((n) => n.y + n.h), ...zoneFrames.map((z) => z.rect.y + z.rect.h));

  // Place collision-free edge label pills BEFORE finalizing bounds so no edge label ever clips
  const placedMasks: Rect[] = [];
  const allNodeRects: Rect[] = allNodes.map((n) => ({ x: n.x, y: n.y, w: n.w, h: n.h }));
  const zoneHeaderLines = (title: string, rectW = 200, reservePx = 36): string[] => {
    const upper = title.toUpperCase();
    const maxCols = Math.max(14, Math.floor((rectW - reservePx) / 6.2));
    return upper.length > maxCols ? wrapText(upper, maxCols, 2) : [upper];
  };
  const buildZoneHeaderMeta = (z: { title: string; depth: number; rect: Rect }) => {
    const stageMatch = z.title.match(/^(STAGE\s+\d+)(?:\s*·\s*(.+))?$/i);
    const chipX = z.rect.x + 10;
    const chipY = z.rect.y + 6;
    if (stageMatch) {
      const badge = stageMatch[1].toUpperCase();
      const restRaw = stageMatch[2]?.trim() ?? "";
      const badgeW = ceil4(textWidth(badge, 8.5, true, 0.08) + 12);
      const restLines = restRaw ? zoneHeaderLines(restRaw, z.rect.w, badgeW + 40) : [];
      const fontSize = restLines.length > 1 ? 8 : 8.5;
      const maxRestW = restLines.length
        ? Math.max(...restLines.map((l) => textWidth(l, fontSize, true, 0.09)))
        : 0;
      const chipW = Math.min(z.rect.w - 20, ceil4(badgeW + (restLines.length ? 10 + maxRestW + 10 : 6)));
      const chipH = restLines.length > 1 ? 26 : 20;
      return { kind: "stage" as const, badge, badgeW, restLines, chipX, chipY, chipW, chipH };
    }
    const reserve = maxZoneDepth >= 2 ? 62 : 36;
    const lines = zoneHeaderLines(z.title, z.rect.w, reserve);
    const fontSize = lines.length > 1 ? 8 : 9;
    const maxLW = Math.max(...lines.map((l) => textWidth(l, fontSize, true, 0.1)));
    const chipW = Math.min(z.rect.w - 20, ceil4(maxLW + (maxZoneDepth >= 2 ? 42 : 20)));
    const chipH = lines.length > 1 ? 26 : 20;
    return { kind: "zone" as const, lines, chipX, chipY, chipW, chipH };
  };
  const zoneHeaderRects: Rect[] = zoneFrames.map((z) => {
    const meta = buildZoneHeaderMeta(z);
    return {
      x: meta.chipX - 2,
      y: meta.chipY - 2,
      w: meta.chipW + 4,
      h: meta.chipH + 4,
    };
  });

  const isInsideZone = (r: Rect) =>
    zoneFrames.some(
      (z) =>
        r.x >= z.rect.x &&
        r.y >= z.rect.y &&
        r.x + r.w <= z.rect.x + z.rect.w &&
        r.y + r.h <= z.rect.y + z.rect.h,
    );

  // Sort routes so longest/bus labels lock down prime real estate first, then adjacent
  const labelOrder = [...routes].sort((a, b) => {
    const prio = (k: EdgeKind) =>
      k === "self" ? 0 : k === "bus" ? 1 : k === "sameRankAdjacent" ? 2 : 3;
    return prio(a.ce.kind) - prio(b.ce.kind) || b.ce.pillW - a.ce.pillW;
  });

  for (const r of labelOrder) {
    if (!r.shortLabel) continue;
    const mw = r.ce.pillW;
    const mh = r.ce.pillH;

    // Score segments: bus edges strongly prefer their outer highway segment;
    // other edges prefer longest horizontal segment that fits, else longest vertical segment.
    const sortedSegs = r.segments
      .map((seg, segIdx) => {
        const isHoriz = seg.y1 === seg.y2;
        const len = Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1);
        const isBusHighway =
          r.ce.kind === "bus" &&
          r.ce.busAxisCoord !== undefined &&
          (busAxis === "y"
            ? seg.y1 === seg.y2 && Math.abs(seg.y1 - r.ce.busAxisCoord) < 1
            : seg.x1 === seg.x2 && Math.abs(seg.x1 - r.ce.busAxisCoord) < 1);
        const isSelfTop = r.ce.kind === "self" && segIdx === 1;
        const fitsHoriz = isHoriz && len >= mw + 16;
        const score =
          (isBusHighway || isSelfTop ? 10000 : 0) +
          (fitsHoriz ? 2000 : isHoriz ? 400 : 800) +
          len;
        return { seg, segIdx, len, isHoriz, score };
      })
      .sort((a, b) => b.score - a.score);

    const fracs = [0.5, 0.44, 0.56, 0.36, 0.64, 0.28, 0.72, 0.2, 0.8];
    const strictCands: { rect: Rect; nearPenalty: number }[] = [];
    const relaxedCands: { rect: Rect; edgeHits: number; nearPenalty: number }[] = [];

    for (const item of sortedSegs) {
      if (item.len < 24) continue;
      const { seg, isHoriz, segIdx } = item;
      const isLastSeg = segIdx === r.segments.length - 1;
      const isSelfBar = r.ce.kind === "self" && segIdx === 1;
      const xShifts = isSelfBar ? [0, -12, 12, -24, 24, -36, 36, -48, 48, -60, 60] : [0];

      for (const rawT of fracs) {
        const t = isLastSeg && rawT > 0.72 ? 0.72 : rawT;
        for (const shift of xShifts) {
          const cx = round4(seg.x1 + (seg.x2 - seg.x1) * t + shift);
          const cy = round4(seg.y1 + (seg.y2 - seg.y1) * t);

          // Place pill centered directly ON the segment line
          const cand: Rect = {
            x: round4(cx - mw / 2),
            y: round4(cy - mh / 2),
            w: mw,
            h: mh,
          };

          if (allNodeRects.some((nr) => rectsOverlap(cand, nr, 10))) continue;
          if (zoneHeaderRects.some((zh) => rectsOverlap(cand, zh, 3))) continue;
          if (placedMasks.some((pm) => rectsOverlap(cand, pm, 6))) continue;

          const nearPenalty = allNodeRects.some((nr) => rectsOverlap(cand, nr, 14)) ? 1 : 0;
          let otherEdgeHits = 0;
          for (const other of routes) {
            if (other === r) continue;
            if (other.segments.some((os) => segIntersectsRect(os, cand, 3))) {
              otherEdgeHits++;
            }
          }
          if (otherEdgeHits === 0 && (!isHoriz || item.len >= mw + 8 || r.ce.kind === "self")) {
            strictCands.push({ rect: cand, nearPenalty });
          } else {
            relaxedCands.push({ rect: cand, edgeHits: otherEdgeHits, nearPenalty });
          }
        }
      }
    }

    let chosen: Rect | undefined;
    let chosenTick: { x1: number; y1: number; x2: number; y2: number } | undefined;
    if (strictCands.length) {
      strictCands.sort((a, b) => a.nearPenalty - b.nearPenalty);
      chosen = strictCands[0].rect;
    }
    // Search perpendicular offsets off the segment midpoint if on-line positions hit another edge
    if (!chosen) {
      for (const item of sortedSegs) {
        if (item.len < 24) continue;
        const { seg, isHoriz } = item;
        const perps = isHoriz
          ? [-14, 14, -20, 20]
          : [-round4(mw / 2 + 8), round4(mw / 2 + 8), -14, 14, -22, 22];
        for (const t of [0.5, 0.4, 0.6, 0.3, 0.7]) {
          const bx = seg.x1 + (seg.x2 - seg.x1) * t;
          const by = seg.y1 + (seg.y2 - seg.y1) * t;
          for (const perp of perps) {
            const cx = round4(isHoriz ? bx : bx + perp);
            const cy = round4(isHoriz ? by + perp : by);
            const cand: Rect = { x: round4(cx - mw / 2), y: round4(cy - mh / 2), w: mw, h: mh };
            if (allNodeRects.some((nr) => rectsOverlap(cand, nr, 8))) continue;
            if (zoneHeaderRects.some((zh) => rectsOverlap(cand, zh, 3))) continue;
            if (placedMasks.some((pm) => rectsOverlap(cand, pm, 5))) continue;
            const hitsOther = routes.some(
              (other) => other !== r && other.segments.some((os) => segIntersectsRect(os, cand, 3)),
            );
            if (hitsOther) continue;
            let tick: { x1: number; y1: number; x2: number; y2: number } | undefined;
            if (!isHoriz && Math.abs(cx - bx) > mw / 2 + 1) {
              const nearX = cx > bx ? cand.x : cand.x + cand.w;
              const tickSeg: Seg = { x1: round4(bx), y1: round4(cy), x2: round4(nearX), y2: round4(cy) };
              const tickBlocked = routes.some(
                (other) =>
                  other !== r &&
                  other.segments.some((os) =>
                    segIntersectsRect(os, {
                      x: Math.min(tickSeg.x1, tickSeg.x2) - 1,
                      y: tickSeg.y1 - 2,
                      w: Math.abs(tickSeg.x2 - tickSeg.x1) + 2,
                      h: 4,
                    }, 1),
                  ),
              );
              if (tickBlocked) continue;
              tick = tickSeg;
            }
            chosen = cand;
            chosenTick = tick;
            break;
          }
          if (chosen) break;
        }
        if (chosen) break;
      }
    }
    if (!chosen && relaxedCands.length) {
      relaxedCands.sort((a, b) => a.edgeHits - b.edgeHits || a.nearPenalty - b.nearPenalty);
      chosen = relaxedCands[0].rect;
    }

    // Guaranteed fallback: search outward around the longest segment midpoint so a label is NEVER dropped
    if (!chosen && sortedSegs.length) {
      const anchorSeg = sortedSegs[0].seg;
      const ax = round4((anchorSeg.x1 + anchorSeg.x2) / 2);
      const ay = round4((anchorSeg.y1 + anchorSeg.y2) / 2);
      const offsets = [0, -14, 14, -26, 26, -38, 38, -52, 52];
      outer: for (const dy of offsets) {
        for (const dx of [0, -24, 24, -48, 48]) {
          const cand: Rect = {
            x: round4(ax + dx - mw / 2),
            y: round4(ay + dy - mh / 2),
            w: mw,
            h: mh,
          };
          if (
            !allNodeRects.some((nr) => rectsOverlap(cand, nr, 4)) &&
            !zoneHeaderRects.some((zh) => rectsOverlap(cand, zh, 2)) &&
            !placedMasks.some((pm) => rectsOverlap(cand, pm, 4))
          ) {
            chosen = cand;
            break outer;
          }
        }
      }
      if (!chosen) {
        chosen = { x: round4(ax - mw / 2), y: round4(ay - mh / 2), w: mw, h: mh };
      }
    }

    if (chosen) {
      placedMasks.push(chosen);
      const inZone = isInsideZone(chosen);
      r.labelBox = {
        ...chosen,
        tx: round4(chosen.x + chosen.w / 2),
        ty: chosen.y + 14.5,
        bg: inZone ? "var(--sc-pill-zone-bg)" : "var(--sc-pill-bg)",
        insideZone: inZone,
        tick: chosenTick,
      };
    }
  }

  // Compute true diagram bounds including nodes, zones, routes, start dots, and label pills
  const allXs = [
    boxMinX,
    boxMaxX,
    ...allPlacedSegs.flatMap((s) => [s.x1, s.x2]),
    ...placedMasks.flatMap((m) => [m.x, m.x + m.w]),
  ];
  const allYs = [
    boxMinY,
    boxMaxY,
    ...allPlacedSegs.flatMap((s) => [s.y1, s.y2]),
    ...placedMasks.flatMap((m) => [m.y, m.y + m.h]),
  ];

  const startPadLeft = dir === "LR" && startCount ? 34 : 0;
  const startPadTop = dir === "TD" && startCount ? 30 : 0;

  const minAllX = Math.min(...allXs) - startPadLeft;
  const minAllY = Math.min(...allYs) - startPadTop;
  const maxAllX = Math.max(...allXs);
  const maxAllY = Math.max(...allYs);

  const shiftX = ceil4(marginX - minAllX);
  const shiftY = ceil4(marginTop - minAllY);

  for (const n of allNodes) {
    n.x += shiftX;
    n.y += shiftY;
    n.cx += shiftX;
    n.cy += shiftY;
  }
  for (const z of zoneFrames) {
    z.rect.x += shiftX;
    z.rect.y += shiftY;
  }
  for (const r of routes) {
    r.pts = r.pts.map((p) => ({ x: p.x + shiftX, y: p.y + shiftY }));
    r.segments = segmentsOf(r.pts);
    const radius = r.ce.kind === "bus" ? 8 + Math.min(8, (r.ce.busTrack ?? 0) * 4) : r.ce.kind === "self" ? 12 : 10;
    r.pathD = formatEdgePath(r.pts, edgeStyle, radius);
    if (r.labelBox) {
      r.labelBox.x += shiftX;
      r.labelBox.y += shiftY;
      r.labelBox.tx += shiftX;
      r.labelBox.ty += shiftY;
      if (r.labelBox.tick) {
        r.labelBox.tick.x1 += shiftX;
        r.labelBox.tick.y1 += shiftY;
        r.labelBox.tick.x2 += shiftX;
        r.labelBox.tick.y2 += shiftY;
      }
    }
  }

  const contentRight = ceil4(maxAllX + shiftX + marginX);
  const contentBottom = ceil4(maxAllY + shiftY + (density === "compact" ? 20 : density === "spacious" ? 36 : 28));
  const svgW = Math.max(density === "compact" ? 560 : 760, contentRight);

  // Wrap legend items across rows if needed so NO legend item is ever dropped
  const legendPadX = 28;
  const legendStartX = 96;
  const legendMaxX = svgW - legendPadX;
  const legendRows: { item: EditorialLegendItem; x: number; row: number; w: number }[] = [];
  let lx = legendStartX;
  let lrow = 0;
  for (const item of section.legend) {
    const lw = ceil4(textWidth(item.label, 10.5, false, 0));
    const itemW = 28 + lw + 22;
    if (lx > legendStartX && lx + itemW > legendMaxX) {
      lx = legendStartX;
      lrow++;
    }
    legendRows.push({ item, x: lx, row: lrow, w: itemW });
    lx += itemW;
  }
  const legendRowCount = section.legend.length ? lrow + 1 : 0;
  const legendHeight = legendRowCount ? 22 + legendRowCount * 26 + 12 : 20;
  const svgH = contentBottom + legendHeight;

  // Render SVG
  const rootId = `${slugPrefix}-${sectionIndex}-svg`;
  const titleId = `${slugPrefix}-${sectionIndex}-title`;
  const descId = `${slugPrefix}-${sectionIndex}-desc`;
  const mPrefix = `${slugPrefix}-${sectionIndex}-`;

  const themeAttr =
    options?.theme === "light" || options?.theme === "dark" ? ` data-theme="${options.theme}"` : "";
  const out: string[] = [];
  out.push(
    `<svg id="${rootId}"${themeAttr} viewBox="0 0 ${svgW} ${svgH}" width="${svgW}" height="${svgH}" style="min-width:min(100%,${svgW}px)" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="${titleId} ${descId}">`,
  );
  out.push(`<title id="${titleId}">${escXml(section.title || "Statechart diagram")}</title>`);
  out.push(
    `<desc id="${descId}">${escXml(section.subtitle || "Orthogonal editorial diagram generated directly from the verified IR.")}</desc>`,
  );
  out.push(`<defs>`);
  out.push(`  <style>${svgThemeStyle(rootId, options?.profile)}</style>`);
  out.push(
    `  <pattern id="${mPrefix}grid" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="0.85" fill="var(--sc-grid)" opacity="0.45"/></pattern>`,
  );
  out.push(
    `  <filter id="${mPrefix}shadow" x="-6%" y="-8%" width="112%" height="122%"><feDropShadow dx="0" dy="1.5" stdDeviation="2.2" flood-color="#000000" flood-opacity="0.10"/></filter>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-arrow)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-back" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-arrow-back)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-focal" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-focal-stroke)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-link" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-link-stroke)"/></marker>`,
  );
  out.push(
    `  <marker id="${mPrefix}arrow-warn" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-tone-warn-stroke)"/></marker>`,
  );
  for (let bi = 0; bi < 6; bi++) {
    out.push(
      `  <marker id="${mPrefix}arrow-bus-${bi}" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-bus-${bi})"/></marker>`,
    );
  }
  for (let ni = 0; ni < allNodes.length; ni++) {
    const n = allNodes[ni];
    out.push(
      `  <clipPath id="${mPrefix}clip-${ni}"><rect x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="10"/></clipPath>`,
    );
  }
  out.push(`</defs>`);

  // Paper background + subtle dot grid
  out.push(
    `<rect class="svg-paper" width="100%" height="100%" rx="10" fill="var(--sc-paper)" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
  );
  out.push(`<rect width="${svgW}" height="${contentBottom}" fill="url(#${mPrefix}grid)"/>`);

  // Zone frames (outermost containers first, nested C4 sub-boundaries inside)
  for (const z of zoneFrames) {
    const zDash = z.depth === 0 ? "6,4" : z.depth === 1 ? "4,3" : "2,2";
    const zSw = z.depth === 0 ? "1.25" : "1.05";
    out.push(
      `<g class="zone-frame" data-depth="${z.depth}"><rect x="${z.rect.x}" y="${z.rect.y}" width="${z.rect.w}" height="${z.rect.h}" rx="12" fill="var(--sc-zone-fill)" stroke="var(--sc-zone-stroke)" stroke-width="${zSw}" stroke-dasharray="${zDash}"/></g>`,
    );
  }

  // Start dots
  for (const n of allNodes) {
    if (!n.start) continue;
    const pt = portCoord.get(`start:${n.id}`);
    if (dir === "LR") {
      const sy = pt ? pt.y + shiftY : n.cy;
      const tx = pt ? pt.x + shiftX : n.x;
      const sx = n.x - 28;
      out.push(
        `<line x1="${sx + 6}" y1="${sy}" x2="${tx - 1}" y2="${sy}" stroke="var(--sc-arrow)" stroke-width="1.5" marker-end="url(#${mPrefix}arrow)"/>`,
      );
      out.push(`<circle cx="${sx}" cy="${sy}" r="8.5" fill="var(--sc-start-ring)"/>`);
      out.push(`<circle cx="${sx}" cy="${sy}" r="5" fill="var(--sc-start)"/>`);
    } else {
      const sx = pt ? pt.x + shiftX : n.cx;
      const ty = pt ? pt.y + shiftY : n.y;
      const sy = n.y - 24;
      out.push(
        `<line x1="${sx}" y1="${sy + 6}" x2="${sx}" y2="${ty - 1}" stroke="var(--sc-arrow)" stroke-width="1.5" marker-end="url(#${mPrefix}arrow)"/>`,
      );
      out.push(`<circle cx="${sx}" cy="${sy}" r="8.5" fill="var(--sc-start-ring)"/>`);
      out.push(`<circle cx="${sx}" cy="${sy}" r="5" fill="var(--sc-start)"/>`);
    }
  }

  // Connectors with crossing halos, origin anchors, and mid-highway chevrons on long edges
  const distPointToSeg = (px: number, py: number, s: Seg): number => {
    const dx = s.x2 - s.x1;
    const dy = s.y2 - s.y1;
    const len2 = dx * dx + dy * dy;
    if (len2 === 0) return Math.hypot(px - s.x1, py - s.y1);
    const t = Math.max(0, Math.min(1, ((px - s.x1) * dx + (py - s.y1) * dy) / len2));
    return Math.hypot(px - (s.x1 + t * dx), py - (s.y1 + t * dy));
  };
  const edgeDrawPrio = (r: EdgeRoute) => {
    const tone = r.edge.tone ?? "muted";
    if (tone === "link" || tone === "focal" || tone === "warn" || r.edge.thick) return 2;
    if (r.ce.busColorIdx !== undefined) return 1;
    return 0;
  };
  const drawRoutes = [...routes].sort((a, b) => edgeDrawPrio(a) - edgeDrawPrio(b) || a.ce.idx - b.ce.idx);
  for (const r of drawRoutes) {
    const tone = r.edge.tone ?? "muted";
    const isBackEdge = r.ce.v.rank < r.ce.u.rank && tone === "muted";
    const useBusHue = r.ce.busColorIdx !== undefined && tone === "muted";
    const stroke =
      tone === "focal"
        ? "var(--sc-tone-focal-stroke)"
        : tone === "link"
          ? "var(--sc-tone-link-stroke)"
          : tone === "warn"
            ? "var(--sc-tone-warn-stroke)"
            : useBusHue
              ? `var(--sc-bus-${r.ce.busColorIdx})`
              : isBackEdge
                ? "var(--sc-edge-back)"
                : "var(--sc-edge)";
    const marker =
      tone === "focal"
        ? `${mPrefix}arrow-focal`
        : tone === "link"
          ? `${mPrefix}arrow-link`
          : tone === "warn"
            ? `${mPrefix}arrow-warn`
            : useBusHue
              ? `${mPrefix}arrow-bus-${r.ce.busColorIdx}`
              : isBackEdge
                ? `${mPrefix}arrow-back`
                : `${mPrefix}arrow`;
    const sw = r.edge.thick
      ? "2.2"
      : r.ce.isLongEdge
        ? isBackEdge || r.edge.dashed
          ? "1.55"
          : "1.75"
        : tone === "focal"
          ? "1.7"
          : isBackEdge
            ? "1.35"
            : "1.5";
    const dash = r.edge.dotted
      ? ` stroke-dasharray="3,3"`
      : r.edge.dashed
        ? r.ce.isLongEdge
          ? ` stroke-dasharray="7,4"`
          : ` stroke-dasharray="6,4"`
        : isBackEdge
          ? r.ce.isLongEdge
            ? ` stroke-dasharray="7,4"`
            : ` stroke-dasharray="5,3.5"`
          : "";
    const rulesAttr = r.edge.rules?.length ? ` data-rules="${escXml(r.edge.rules.join(","))}"` : "";
    const edgeBadgesAttr = r.badgeList.length ? ` data-badges="${escXml(r.badgeList.join(","))}"` : "";
    const tip = r.edge.label ? `<title>${escXml(r.edge.label)}</title>` : "";
    const haloW = (Number(sw) + (r.ce.isLongEdge ? 5.5 : 4.5)).toFixed(1);
    const backCls = isBackEdge ? " edge-back" : "";
    const longCls = r.ce.isLongEdge ? " edge-long" : "";

    let originSvg = "";
    let chevronSvg = "";
    if (r.ce.isLongEdge && r.pts.length) {
      const p0 = r.pts[0];
      originSvg = `<circle class="edge-origin" cx="${p0.x}" cy="${p0.y}" r="3.2" fill="${stroke}" stroke="var(--sc-paper)" stroke-width="1.3"/>`;
      for (const seg of r.segments) {
        const len = Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1);
        if (len < 750) continue;
        const ux = (seg.x2 - seg.x1) / len;
        const uy = (seg.y2 - seg.y1) / len;
        const nx = -uy;
        const ny = ux;
        for (const t of [0.22, 0.78]) {
          const px = round4(seg.x1 + ux * len * t);
          const py = round4(seg.y1 + uy * len * t);
          if (
            r.labelBox &&
            px >= r.labelBox.x - 24 &&
            px <= r.labelBox.x + r.labelBox.w + 24 &&
            py >= r.labelBox.y - 24 &&
            py <= r.labelBox.y + r.labelBox.h + 24
          ) {
            continue;
          }
          const nearOther = routes.some(
            (other) => other !== r && other.segments.some((os) => distPointToSeg(px, py, os) < 14),
          );
          if (nearOther) continue;
          const tipPt = `${round4(px + ux * 3)},${round4(py + uy * 3)}`;
          const w1 = `${round4(px - ux * 2.5 + nx * 3.5)},${round4(py - uy * 2.5 + ny * 3.5)}`;
          const w2 = `${round4(px - ux * 2.5 - nx * 3.5)},${round4(py - uy * 2.5 - ny * 3.5)}`;
          chevronSvg += `<polyline class="edge-mid-chevron" points="${w1} ${tipPt} ${w2}" fill="none" stroke="${stroke}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>`;
        }
      }
    }

    out.push(
      `<g class="edge ${TONES[tone].cssClass}${backCls}${longCls}" data-from="${escXml(r.edge.from)}" data-to="${escXml(r.edge.to)}"${rulesAttr}${edgeBadgesAttr}>${tip}<path d="${r.pathD}" fill="none" stroke="var(--sc-paper)" stroke-width="${haloW}" stroke-linecap="round"/><path d="${r.pathD}" class="edge-stroke" fill="none" stroke="${stroke}" stroke-width="${sw}" stroke-linecap="round"${dash} marker-end="url(#${marker})"/>${originSvg}${chevronSvg}</g>`,
    );
  }

  // Opaque stage & zone header chips rendered above edge strokes so wires never slice through header labels
  for (const z of zoneFrames) {
    const meta = buildZoneHeaderMeta(z);
    const parts: string[] = [
      `<g class="zone-header" data-depth="${z.depth}">`,
      `<rect x="${meta.chipX}" y="${meta.chipY}" width="${meta.chipW}" height="${meta.chipH}" rx="6" fill="var(--sc-paper)" stroke="var(--sc-zone-stroke)" stroke-width="0.85"/>`,
    ];
    if (meta.kind === "stage") {
      parts.push(
        `<rect x="${meta.chipX + 3}" y="${meta.chipY + 3}" width="${meta.badgeW}" height="${meta.chipH - 6}" rx="4" fill="var(--sc-pill-zone-bg)"/>`,
        `<text x="${meta.chipX + 3 + round4(meta.badgeW / 2)}" y="${meta.chipY + round4(meta.chipH / 2)}" fill="var(--sc-ink)" font-size="8.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.06em">${escXml(meta.badge)}</text>`,
      );
      const restX = meta.chipX + meta.badgeW + 10;
      if (meta.restLines.length === 1) {
        parts.push(
          `<text x="${restX}" y="${meta.chipY + round4(meta.chipH / 2)}" fill="var(--sc-muted)" font-size="8.5" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.09em">${escXml(meta.restLines[0])}</text>`,
        );
      } else if (meta.restLines.length > 1) {
        parts.push(
          `<text x="${restX}" y="${meta.chipY + 8}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.restLines[0])}</text>`,
          `<text x="${restX}" y="${meta.chipY + 18}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.restLines[1])}</text>`,
        );
      }
    } else {
      if (maxZoneDepth >= 2) {
        parts.push(
          `<rect x="${meta.chipX + 4}" y="${meta.chipY + 3}" width="22" height="14" rx="4" fill="var(--sc-pill-bg)" stroke="var(--sc-zone-stroke)" stroke-width="0.9"/>`,
          `<text x="${meta.chipX + 15}" y="${meta.chipY + 10}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">L${z.depth + 1}</text>`,
        );
      }
      const titleX = meta.chipX + (maxZoneDepth >= 2 ? 32 : 9);
      if (meta.lines.length > 1) {
        parts.push(
          `<text x="${titleX}" y="${meta.chipY + 8}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.lines[0])}</text>`,
          `<text x="${titleX}" y="${meta.chipY + 18}" fill="var(--sc-muted)" font-size="8" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.08em">${escXml(meta.lines[1])}</text>`,
        );
      } else {
        parts.push(
          `<text x="${titleX}" y="${meta.chipY + round4(meta.chipH / 2)}" fill="var(--sc-muted)" font-size="9" font-weight="700" font-family="${FONT_MONO}" dominant-baseline="central" letter-spacing="0.09em">${escXml(meta.lines[0])}</text>`,
        );
      }
    }
    parts.push(`</g>`);
    out.push(parts.join(""));
  }

  // Edge label pills (with inline crimson rule chips or vector flow chevrons on long edges)
  for (const r of routes) {
    if (!r.shortLabel || !r.labelBox) continue;
    const lb = r.labelBox;
    const tone = r.edge.tone ?? "muted";
    const isBackEdge = r.ce.v.rank < r.ce.u.rank && tone === "muted";
    const useBusHue = r.ce.isLongEdge && r.ce.busColorIdx !== undefined && tone === "muted";
    const pillStroke =
      tone === "focal"
        ? "var(--sc-tone-focal-tag)"
        : tone === "link"
          ? "var(--sc-tone-link-tag)"
          : tone === "warn"
            ? "var(--sc-tone-warn-tag)"
            : useBusHue
              ? `var(--sc-bus-${r.ce.busColorIdx})`
              : "var(--sc-pill-border)";
    const pillSw = useBusHue ? "1.2" : "1";
    const pillDash = (r.edge.dashed || isBackEdge) && tone === "muted" && !useBusHue ? ` stroke-dasharray="3.5,2.5"` : "";
    const textFill =
      tone === "focal"
        ? "var(--sc-tone-focal-text)"
        : tone === "link"
          ? "var(--sc-tone-link-text)"
          : tone === "warn"
            ? "var(--sc-tone-warn-text)"
            : "var(--sc-pill-text)";
    const fontWeight = tone === "link" || tone === "focal" ? "600" : "500";
    const labelRulesAttr = r.edge.rules?.length ? ` data-rules="${escXml(r.edge.rules.join(","))}"` : "";
    const labelBadgesAttr = r.badgeList.length ? ` data-badges="${escXml(r.badgeList.join(","))}"` : "";
    const tickSvg = lb.tick
      ? `<line x1="${lb.tick.x1}" y1="${lb.tick.y1}" x2="${lb.tick.x2}" y2="${lb.tick.y2}" stroke="${pillStroke}" stroke-width="1" opacity="0.65"${pillDash}/>`
      : "";
    const parts: string[] = [
      `<g class="edge-label" data-from="${escXml(r.edge.from)}" data-to="${escXml(r.edge.to)}"${labelRulesAttr}${labelBadgesAttr}>`,
      `<rect class="pill-bg" x="${lb.x}" y="${lb.y}" width="${lb.w}" height="${lb.h}" rx="${lb.h > 24 ? 9 : 11}" fill="${lb.bg}" stroke="${pillStroke}" stroke-width="${pillSw}"${pillDash}/>`,
      tickSvg,
    ];
    if (r.badgeList.length) {
      let cx = lb.x + 8;
      for (const b of r.badgeList) {
        const bw = Math.max(20, ceil4(textWidth(b, 7.5, true, 0.06) + 9));
        const by = lb.y + 4;
        parts.push(
          `<rect class="edge-badge-bg" x="${cx}" y="${by}" width="${bw}" height="14" rx="4" fill="var(--sc-badge-fill)" stroke="var(--sc-badge-stroke)" stroke-width="0.9"/>`,
        );
        parts.push(
          `<text class="edge-badge-text" x="${cx + round4(bw / 2)}" y="${by + 7}" fill="var(--sc-badge-text)" font-size="7.5" font-weight="600" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.04em">${escXml(b)}</text>`,
        );
        cx += bw + 3;
      }
      if (r.labelText) {
        const textX = cx + 3;
        parts.push(
          `<text class="edge-label-text" x="${textX}" y="${lb.y + 11}" fill="${textFill}" font-size="10.5" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="start" dominant-baseline="central">${escXml(r.labelText)}</text>`,
        );
      }
    } else if (r.pillLines && r.pillLines.length > 1) {
      parts.push(
        `<text class="edge-label-text" x="${lb.tx}" y="${lb.y + 9.5}" fill="${textFill}" font-size="10" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.pillLines[0])}</text>`,
        `<text class="edge-label-text" x="${lb.tx}" y="${lb.y + 20.5}" fill="${textFill}" font-size="10" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.pillLines[1])}</text>`,
      );
    } else if (r.ce.isLongEdge) {
      const pillDir =
        r.ce.longDir ??
        (dir === "LR"
          ? r.ce.v.rank >= r.ce.u.rank
            ? "right"
            : "left"
          : r.ce.v.rank >= r.ce.u.rank
            ? "down"
            : "up");
      const chevronOnRight = pillDir === "right" || pillDir === "down";
      const textX = lb.tx + (chevronOnRight ? -5 : 5);
      const cx = chevronOnRight ? lb.x + lb.w - 10 : lb.x + 10;
      const cy = lb.y + 11;
      const dirPts =
        pillDir === "right"
          ? `${cx - 2},${cy - 3} ${cx + 2},${cy} ${cx - 2},${cy + 3}`
          : pillDir === "left"
            ? `${cx + 2},${cy - 3} ${cx - 2},${cy} ${cx + 2},${cy + 3}`
            : pillDir === "down"
              ? `${cx - 3},${cy - 2} ${cx},${cy + 2} ${cx + 3},${cy - 2}`
              : `${cx - 3},${cy + 2} ${cx},${cy - 2} ${cx + 3},${cy + 2}`;
      const dirColor =
        tone === "focal"
          ? "var(--sc-tone-focal-stroke)"
          : tone === "link"
            ? "var(--sc-tone-link-stroke)"
            : tone === "warn"
              ? "var(--sc-tone-warn-stroke)"
              : useBusHue
                ? `var(--sc-bus-${r.ce.busColorIdx})`
                : "var(--sc-muted)";
      parts.push(
        `<text class="edge-label-text" x="${textX}" y="${cy}" fill="${textFill}" font-size="10.5" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.labelText ?? r.shortLabel)}</text>`,
        `<polyline class="pill-dir" points="${dirPts}" fill="none" stroke="${dirColor}" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"/>`,
      );
    } else {
      parts.push(
        `<text class="edge-label-text" x="${lb.tx}" y="${lb.y + 11}" fill="${textFill}" font-size="10.5" font-weight="${fontWeight}" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(r.labelText ?? r.shortLabel)}</text>`,
      );
    }
    parts.push(`</g>`);
    out.push(parts.join(""));
  }

  // Nodes
  for (let ni = 0; ni < allNodes.length; ni++) {
    const n = allNodes[ni];
    const tone = n.tone ?? "default";
    const p = resolveNodePalette(n);
    const shape = n.shape ?? "box";
    const dash = n.dotted ? ` stroke-dasharray="3,3"` : n.dashed || shape === "external" ? ` stroke-dasharray="5,3.5"` : "";
    const sw = tone === "focal" || tone === "warn" || tone === "link" ? "1.8" : "1.2";
    const rulesAttr = n.rules?.length ? ` data-rules="${escXml(n.rules.join(","))}"` : "";
    const badgesAttr = n.badges?.length ? ` data-badges="${escXml(n.badges.join(","))}"` : "";
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const boxAttrs = `data-x="${n.x}" data-y="${n.y}" data-w="${n.w}" data-h="${n.h}"`;

    out.push(
      `<g class="node ${p.cssClass}" data-id="${escXml(n.id)}" data-shape="${escXml(shape)}"${rulesAttr}${badgesAttr}>`,
    );
    if (n.detail || n.label) {
      out.push(`  <title>${escXml(n.detail ? `${n.label} — ${n.detail}` : n.label)}</title>`);
    }

    if (shape === "database") {
      const ry = 8.5;
      const topY = n.y + ry;
      const botY = n.y + n.h - ry;
      const dBody = `M ${n.x} ${topY} A ${round4(n.w / 2)} ${ry} 0 0 1 ${n.x + n.w} ${topY} L ${n.x + n.w} ${botY} A ${round4(n.w / 2)} ${ry} 0 0 1 ${n.x} ${botY} Z`;
      out.push(
        `  <path class="node-bg" ${boxAttrs} d="${dBody}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}"${dash} filter="url(#${mPrefix}shadow)"/>`,
        `  <path d="M ${n.x} ${topY} A ${round4(n.w / 2)} ${ry} 0 0 0 ${n.x + n.w} ${topY}" fill="none" stroke="${p.stroke}" stroke-width="${sw}" stroke-opacity="0.72"/>`,
      );
    } else if (shape === "queue") {
      const rx = 8;
      const leftX = n.x + rx;
      const rightX = n.x + n.w - rx;
      const dQueue = `M ${leftX} ${n.y} L ${rightX} ${n.y} A ${rx} ${round4(n.h / 2)} 0 0 1 ${rightX} ${n.y + n.h} L ${leftX} ${n.y + n.h} A ${rx} ${round4(n.h / 2)} 0 0 1 ${leftX} ${n.y} Z`;
      out.push(
        `  <path class="node-bg" ${boxAttrs} d="${dQueue}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}"${dash} filter="url(#${mPrefix}shadow)"/>`,
        `  <ellipse cx="${rightX}" cy="${n.cy}" rx="${rx}" ry="${round4(n.h / 2)}" fill="${p.pillFill}" stroke="${p.stroke}" stroke-width="${sw}" stroke-opacity="0.82"/>`,
      );
    } else if (shape === "diamond") {
      const pts = `${n.cx},${n.y} ${n.x + n.w},${n.cy} ${n.cx},${n.y + n.h} ${n.x},${n.cy}`;
      out.push(
        `  <polygon class="node-bg" ${boxAttrs} points="${pts}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}" stroke-linejoin="round"${dash} filter="url(#${mPrefix}shadow)"/>`,
      );
    } else if (shape === "hexagon") {
      const cut = 14;
      const pts = `${n.x + cut},${n.y} ${n.x + n.w - cut},${n.y} ${n.x + n.w},${n.cy} ${n.x + n.w - cut},${n.y + n.h} ${n.x + cut},${n.y + n.h} ${n.x},${n.cy}`;
      out.push(
        `  <polygon class="node-bg" ${boxAttrs} points="${pts}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}" stroke-linejoin="round"${dash} filter="url(#${mPrefix}shadow)"/>`,
      );
    } else {
      const rx = shape === "circle" ? round4(Math.min(34, n.h / 2)) : 10;
      out.push(
        `  <rect class="node-bg" x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="${rx}" fill="${p.fill}" stroke="${p.stroke}" stroke-width="${sw}"${dash} filter="url(#${mPrefix}shadow)"/>`,
      );
      if (shape === "subroutine") {
        out.push(
          `  <line x1="${n.x + 11}" y1="${n.y + 4}" x2="${n.x + 11}" y2="${n.y + n.h - 4}" stroke="${p.stroke}" stroke-width="1.15" stroke-opacity="0.72"/>`,
          `  <line x1="${n.x + n.w - 11}" y1="${n.y + 4}" x2="${n.x + n.w - 11}" y2="${n.y + n.h - 4}" stroke="${p.stroke}" stroke-width="1.15" stroke-opacity="0.72"/>`,
        );
      } else if (shape === "box" || shape === "person") {
        out.push(
          `  <rect x="${n.x}" y="${n.y}" width="4.5" height="${n.h}" fill="${p.accent}" clip-path="url(#${mPrefix}clip-${ni})"/>`,
        );
      } else if (shape === "external" && !n.end) {
        out.push(
          `  <text x="${n.x + n.w - 12}" y="${n.y + 14}" fill="${p.subText}" font-size="10.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">↗</text>`,
        );
      }
    }

    let tagStartX = n.x + (shape === "hexagon" || shape === "subroutine" || shape === "circle" ? 18 : 11);
    if (shape === "person") {
      const px = n.x + 17;
      const py = n.y + 11;
      out.push(
        `  <circle cx="${px}" cy="${py}" r="3.4" fill="none" stroke="${p.stroke}" stroke-width="1.25"/>`,
        `  <path d="M ${px - 5.5} ${py + 8.5} Q ${px} ${py + 3.5} ${px + 5.5} ${py + 8.5}" fill="none" stroke="${p.stroke}" stroke-width="1.25" stroke-linecap="round"/>`,
      );
      tagStartX = n.x + 28;
    }

    if (n.tag && shape !== "diamond") {
      const tw = ceil4(textWidth(n.tag, 7.5, true, 0.08) + 12);
      out.push(
        `  <rect x="${tagStartX}" y="${n.y + 7}" width="${tw}" height="14" rx="4" fill="var(--sc-tag-bg)" stroke="${p.tagStroke}" stroke-width="0.9"/>`,
      );
      out.push(
        `  <text x="${tagStartX + round4(tw / 2)}" y="${n.y + 14}" fill="${p.text}" font-size="7.5" font-weight="600" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central" letter-spacing="0.08em">${escXml(n.tag)}</text>`,
      );
    }

    if (n.badges?.length) {
      let rxCursor =
        n.x +
        n.w -
        (shape === "hexagon" || shape === "queue" || shape === "subroutine" ? 18 : shape === "diamond" ? 26 : 9) -
        (n.end ? 22 : 0);
      const badgeY = shape === "database" ? n.y + 17 : shape === "diamond" ? n.y + 16 : n.y + 7;
      for (let bi = n.badges.length - 1; bi >= 0; bi--) {
        const badge = n.badges[bi];
        const isRuleBadge = /^R\d+$/i.test(badge);
        const bw = Math.max(22, ceil4(textWidth(badge, 7.5, true, 0.06) + 10));
        const bx = shape === "diamond" ? round4(n.cx - bw / 2) : rxCursor - bw;
        const bStroke = isRuleBadge ? "var(--sc-badge-stroke)" : p.tagStroke;
        const bFill = isRuleBadge ? "var(--sc-badge-fill)" : "var(--sc-badge-neutral-fill)";
        const bText = isRuleBadge ? "var(--sc-badge-text)" : p.text;
        out.push(
          `  <rect x="${bx}" y="${badgeY}" width="${bw}" height="14" rx="4" fill="${bFill}" stroke="${bStroke}" stroke-width="0.9"/>`,
        );
        out.push(
          `  <text x="${bx + round4(bw / 2)}" y="${badgeY + 7}" fill="${bText}" font-size="7.5" font-family="${FONT_MONO}" font-weight="600" text-anchor="middle" dominant-baseline="central" letter-spacing="0.06em">${escXml(badge)}</text>`,
        );
        rxCursor = bx - 4;
      }
    }

    if (n.end) {
      const ex = n.x + n.w - (shape === "queue" || shape === "circle" ? 18 : 15);
      const ey = shape === "database" ? n.y + 22 : n.y + 14;
      out.push(
        `  <circle cx="${ex}" cy="${ey}" r="6.5" fill="none" stroke="${p.stroke}" stroke-width="1.2"/>`,
      );
      out.push(`  <circle cx="${ex}" cy="${ey}" r="3.5" fill="${p.stroke}"/>`);
    }

    const topPad = shape === "database" ? 18 : shape === "person" ? 26 : n.tag || n.badges?.length ? 28 : 10;
    const bodyTop = n.y + topPad;
    const totalTextH =
      n.titleLines.length * 17 +
      (n.subLines.length ? n.subLines.length * 14 + (isHealthyPhase ? 8 : 3) : 0);
    const availH = n.y + n.h - bodyTop - (shape === "database" ? 12 : 6);
    let ty = bodyTop + Math.max(11, Math.round((availH - totalTextH) / 2) + 12);
    const textCenterX = shape === "queue" ? n.cx - 4 : shape === "box" || shape === "person" ? n.cx + 2 : n.cx;

    for (const line of n.titleLines) {
      out.push(
        `  <text x="${textCenterX}" y="${ty}" fill="var(--sc-ink)" font-size="13" font-weight="600" font-family="${FONT_SANS}" text-anchor="middle">${escXml(line)}</text>`,
      );
      ty += 17;
    }
    if (n.subLines.length) {
      if (isHealthyPhase && n.subLines.length === 1) {
        const sline = n.subLines[0];
        const pw = Math.max(44, ceil4(textWidth(sline, 9.5, false, 0.02) + 18));
        const px = round4(textCenterX - pw / 2);
        const py = ty - 9;
        out.push(
          `  <rect class="phase-pill" x="${px}" y="${py}" width="${pw}" height="17" rx="8.5" fill="${p.pillFill}"/>`,
        );
        out.push(
          `  <text x="${textCenterX}" y="${py + 8.5}" fill="${p.subText}" font-size="9.5" font-weight="600" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(sline)}</text>`,
        );
      } else {
        ty += 2;
        for (const sline of n.subLines) {
          out.push(
            `  <text x="${textCenterX}" y="${ty}" fill="${p.subText}" font-size="10" font-weight="500" font-family="${FONT_SANS}" text-anchor="middle">${escXml(sline)}</text>`,
          );
          ty += 14;
        }
      }
    }
    out.push(`</g>`);
  }

  // Bottom footer legend strip (wrapping cleanly, never dropping items)
  if (legendRows.length) {
    const ly = contentBottom;
    out.push(
      `<line x1="20" y1="${ly}" x2="${svgW - 20}" y2="${ly}" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
    );
    out.push(
      `<text x="28" y="${ly + 24}" fill="var(--sc-soft)" font-size="9" font-weight="600" font-family="${FONT_MONO}" letter-spacing="0.14em" dominant-baseline="central">LEGEND</text>`,
    );
    for (const entry of legendRows) {
      const { item, x, row } = entry;
      const ry = ly + 17 + row * 26;
      const p = resolveLegendPalette(item);
      if (item.kind === "start") {
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="7" fill="var(--sc-start-ring)"/>`);
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="4" fill="var(--sc-start)"/>`);
        out.push(
          `<text x="${x + 26}" y="${ry + 7}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      } else if (item.kind === "end") {
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="6.5" fill="none" stroke="var(--sc-ink)" stroke-width="1.2"/>`);
        out.push(`<circle cx="${x + 11}" cy="${ry + 7}" r="3.5" fill="var(--sc-ink)"/>`);
        out.push(
          `<text x="${x + 26}" y="${ry + 7}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      } else if (item.kind === "edge") {
        const stroke =
          item.tone === "focal"
            ? "var(--sc-tone-focal-stroke)"
            : item.tone === "link"
              ? "var(--sc-tone-link-stroke)"
              : item.tone === "warn"
                ? "var(--sc-tone-warn-stroke)"
                : "var(--sc-edge)";
        const marker =
          item.tone === "focal"
            ? `${mPrefix}arrow-focal`
            : item.tone === "link"
              ? `${mPrefix}arrow-link`
              : item.tone === "warn"
                ? `${mPrefix}arrow-warn`
                : `${mPrefix}arrow`;
        const dash = item.dotted ? ` stroke-dasharray="3,3"` : item.dashed ? ` stroke-dasharray="5,4"` : "";
        out.push(
          `<line x1="${x}" y1="${ry + 7}" x2="${x + 20}" y2="${ry + 7}" stroke="${stroke}" stroke-width="${item.thick ? "2.2" : "1.5"}"${dash} marker-end="url(#${marker})"/>`,
        );
        out.push(
          `<text x="${x + 28}" y="${ry + 7}" fill="${p.subText}" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      } else {
        const dash = item.dotted ? ` stroke-dasharray="3,3"` : item.dashed ? ` stroke-dasharray="5,4"` : "";
        out.push(
          `<rect x="${x}" y="${ry}" width="22" height="14" rx="4" fill="${p.fill}" stroke="${p.stroke}" stroke-width="1.4"${dash}/>`,
        );
        out.push(
          `<text x="${x + 28}" y="${ry + 7}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(item.label)}</text>`,
        );
      }
    }
  }

  out.push(`</svg>`);
  return { svg: out.join("\n"), width: svgW, height: svgH };
}

