import type { EdgeStyle, LayoutDensity, LayoutMode, ThemeProfile } from "../profiles.ts";
import { finalizeAndEmitSectionSvg } from "./emit-svg.ts";
import {
  assignRanks,
  ceil4,
  computeZoneOrder,
  formatEdgeParts,
  mergeParallelEdges,
  nodeSize,
  orderRanks,
  round4,
  segIntersectsRect,
  segmentsOf,
  textWidth,
} from "./geometry.ts";
import type {
  ClassEdge,
  EdgeKind,
  EdgeRoute,
  EditorialSection,
  LayoutNode,
  Rect,
  Seg,
  Side,
} from "./types.ts";

export function buildBandedSectionSvg(
  section: EditorialSection,
  sectionIndex: number,
  slugPrefix: string,
  options?: {
    theme?: "auto" | "light" | "dark";
    profile?: ThemeProfile;
    density?: LayoutDensity;
    layout?: LayoutMode;
    edgeStyle?: EdgeStyle;
  },
): { svg: string; width: number; height: number } {
  const layout: "bands" | "columns" = options?.layout === "columns" ? "columns" : "bands";
  const isBands = layout === "bands";
  const density: LayoutDensity = options?.density ?? "balanced";
  const edgeStyle: EdgeStyle = options?.edgeStyle ?? "rounded";
  const mergedEdges = mergeParallelEdges(section.edges);
  const marginX = density === "compact" ? 20 : density === "spacious" ? 40 : 32;
  const marginTop = density === "compact" ? 18 : density === "spacious" ? 36 : 28;

  if (!section.nodes.length) {
    return {
      svg: `<svg id="${slugPrefix}-${sectionIndex}-svg" viewBox="0 0 600 160" width="600" height="160" xmlns="http://www.w3.org/2000/svg"><rect width="100%" height="100%" rx="10" fill="var(--sc-paper)"/></svg>`,
      width: 600,
      height: 160,
    };
  }

  const { zonePartsOf, zoneOrder } = computeZoneOrder(section.nodes);
  const ranks = assignRanks(section.nodes, mergedEdges, "LR");
  const maxRank = Math.max(0, ...[...ranks.values()]);

  // Initial LayoutNodes for ordering within ranks
  const nodeMap = new Map<string, LayoutNode>();
  for (const n of section.nodes) {
    const parts = zonePartsOf(n.zone);
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const sized = nodeSize(n, isBands ? "LR" : "TD", 2, 2, isHealthyPhase, density);
    nodeMap.set(n.id, {
      ...n,
      zone: parts.length ? parts.join(" / ") : undefined,
      titleLines: sized.titleLines,
      subLines: sized.subLines,
      rank: ranks.get(n.id) ?? 0,
      order: 0,
      x: 0,
      y: 0,
      w: sized.w,
      h: sized.h,
      cx: 0,
      cy: 0,
    });
  }

  const byRank: LayoutNode[][] = Array.from({ length: maxRank + 1 }, () => []);
  for (const n of nodeMap.values()) byRank[n.rank].push(n);
  orderRanks(byRank, mergedEdges, zoneOrder);

  // Partition non-empty rank groups into balanced contiguous stage buckets
  const rankGroups = byRank.filter((g) => g.length > 0);
  const totalN = nodeMap.size;
  const targetStages =
    rankGroups.length <= 1
      ? 1
      : !isBands && rankGroups.length <= 4 && totalN <= 8
        ? rankGroups.length
        : Math.min(5, rankGroups.length, Math.max(2, Math.ceil(totalN / (isBands ? 4.5 : 5))));

  const stages: LayoutNode[][] = [];
  if (rankGroups.length <= targetStages) {
    for (const g of rankGroups) stages.push([...g]);
  } else {
    let cur: LayoutNode[] = [];
    let remainingNodes = totalN;
    for (let ri = 0; ri < rankGroups.length; ri++) {
      const g = rankGroups[ri];
      const remainingRanks = rankGroups.length - ri;
      const remainingStagesNeeded = targetStages - stages.length;
      const ideal = remainingNodes / Math.max(1, remainingStagesNeeded);
      if (
        cur.length > 0 &&
        remainingRanks >= remainingStagesNeeded &&
        (cur.length >= ideal || (cur.length + g.length > Math.max(6, Math.ceil(ideal * 1.35)) && remainingStagesNeeded > 1))
      ) {
        stages.push(cur);
        cur = [];
      }
      cur.push(...g);
      remainingNodes -= g.length;
    }
    if (cur.length) stages.push(cur);
  }

  const stageOf = new Map<string, number>();
  stages.forEach((st, si) => {
    for (const n of st) stageOf.set(n.id, si);
  });

  // Derive stage header titles from dominant leaf zone or phaseLabel
  const usedBaseTitles = new Map<string, number>();
  const stageTitles = stages.map((st, si) => {
    const counts = new Map<string, number>();
    for (const n of st) {
      const zParts = zonePartsOf(n.zone);
      const rawTag = zParts.length ? zParts[zParts.length - 1] : (n.phaseLabel || n.sublabel);
      if (rawTag) counts.set(rawTag, (counts.get(rawTag) ?? 0) + 1);
    }
    let best = "";
    let bestC = 0;
    for (const [k, c] of counts) {
      if (c > bestC) {
        best = k;
        bestC = c;
      }
    }
    if (!best) return `STAGE ${si + 1}`;
    const seen = (usedBaseTitles.get(best) ?? 0) + 1;
    usedBaseTitles.set(best, seen);
    const suffix = seen > 1 ? ` (${seen})` : "";
    return `STAGE ${si + 1} · ${best}${suffix}`;
  });

  // Build dynamic 2D internal rank grid for every stage (mixes LR & TD based on content)
  type StageGrid = {
    internalDir: "LR" | "TD";
    slices: LayoutNode[][]; // slices along internal flow: rows if TD, cols if LR
  };
  const stageGrids: StageGrid[] = stages.map((st) => {
    const rankBuckets = new Map<number, LayoutNode[]>();
    for (const n of st) {
      const arr = rankBuckets.get(n.rank) ?? [];
      arr.push(n);
      rankBuckets.set(n.rank, arr);
    }
    const subRanks = [...rankBuckets.entries()].sort((a, b) => a[0] - b[0]).map(([, list]) => list);
    const numSubRanks = subRanks.length;
    const maxSubRankSize = Math.max(...subRanks.map((r) => r.length));

    if (isBands) {
      if (numSubRanks === 1) {
        const oneRow = subRanks[0];
        const estSumW = oneRow.reduce((s, n) => s + n.w, 0) + Math.max(0, oneRow.length - 1) * 44;
        const maxRowW = density === "compact" ? 1140 : 1340;
        const byW = Math.max(1, Math.ceil(estSumW / maxRowW));
        const byC = oneRow.length <= 5 && estSumW <= maxRowW ? 1 : Math.ceil(oneRow.length / 4);
        const numRows = Math.max(byW, byC);
        const perRow = Math.ceil(oneRow.length / numRows);
        const rows: LayoutNode[][] = [];
        for (let i = 0; i < oneRow.length; i += perRow) rows.push(oneRow.slice(i, i + perRow));
        return { internalDir: "TD", slices: rows };
      }
      if (numSubRanks === 2 && maxSubRankSize >= 3) {
        // Wide fan-in or fan-out inside band: top sub-rank row -> bottom sub-rank row (TD)
        const rows: LayoutNode[][] = [];
        const maxRowW = density === "compact" ? 1140 : 1340;
        for (const sr of subRanks) {
          const estW = sr.reduce((s, n) => s + n.w, 0) + Math.max(0, sr.length - 1) * 44;
          const byW = Math.max(1, Math.ceil(estW / maxRowW));
          const perRow = Math.ceil(sr.length / byW);
          for (let i = 0; i < sr.length; i += perRow) rows.push(sr.slice(i, i + perRow));
        }
        return { internalDir: "TD", slices: rows };
      }
      // Sequential chain or 3-rank fan-out/fan-in inside band: sub-ranks Left -> Right, parallel stacked vertically
      const cols: LayoutNode[][] = [];
      for (const sr of subRanks) {
        const maxPerCol = sr.length <= 4 ? sr.length : Math.ceil(sr.length / 2);
        for (let i = 0; i < sr.length; i += maxPerCol) cols.push(sr.slice(i, i + maxPerCol));
      }
      return { internalDir: "LR", slices: cols };
    }

    // Columns mode
    if (numSubRanks === 1) {
      const oneCol = subRanks[0];
      const maxPerCol = oneCol.length <= 5 ? oneCol.length : Math.ceil(oneCol.length / 2);
      const cols: LayoutNode[][] = [];
      for (let i = 0; i < oneCol.length; i += maxPerCol) cols.push(oneCol.slice(i, i + maxPerCol));
      return { internalDir: "LR", slices: cols };
    }
    // Multi-rank column: flow Top -> Bottom across internal sub-ranks, placing <=2 siblings side-by-side
    const rows: LayoutNode[][] = [];
    for (const sr of subRanks) {
      const perRow = sr.length <= 2 ? 2 : sr.length <= 4 ? 2 : 1;
      for (let i = 0; i < sr.length; i += perRow) rows.push(sr.slice(i, i + perRow));
    }
    return { internalDir: "TD", slices: rows };
  });

  const subSliceOf = new Map<string, number>();
  const posInSliceOf = new Map<string, number>();
  stageGrids.forEach((grid) => {
    grid.slices.forEach((slice, slIdx) => {
      slice.forEach((n, pIdx) => {
        subSliceOf.set(n.id, slIdx);
        posInSliceOf.set(n.id, pIdx);
      });
    });
  });

  // Count ports per node side using actual 2D internal + inter-stage roles
  const sideCounts = new Map<string, { left: number; right: number; top: number; bottom: number }>();
  const bump = (id: string, s: Side) => {
    const rec = sideCounts.get(id) ?? { left: 0, right: 0, top: 0, bottom: 0 };
    rec[s]++;
    sideCounts.set(id, rec);
  };
  for (const n of nodeMap.values()) {
    if (n.start) bump(n.id, "left");
  }
  for (const e of mergedEdges) {
    if (e.from === e.to) continue;
    const su = stageOf.get(e.from);
    const sv = stageOf.get(e.to);
    if (su === undefined || sv === undefined) continue;
    if (su === sv) {
      const dir = stageGrids[su].internalDir;
      const slU = subSliceOf.get(e.from)!;
      const slV = subSliceOf.get(e.to)!;
      if (dir === "LR") {
        if (slU === slV) {
          const pU = posInSliceOf.get(e.from)!;
          const pV = posInSliceOf.get(e.to)!;
          if (Math.abs(pU - pV) === 1) {
            bump(e.from, pU < pV ? "bottom" : "top");
            bump(e.to, pU < pV ? "top" : "bottom");
          } else {
            bump(e.from, "right");
            bump(e.to, "right");
          }
        } else {
          bump(e.from, slU < slV ? "right" : "left");
          bump(e.to, slU < slV ? "left" : "right");
        }
      } else {
        if (slU === slV) {
          const pU = posInSliceOf.get(e.from)!;
          const pV = posInSliceOf.get(e.to)!;
          if (Math.abs(pU - pV) === 1) {
            bump(e.from, pU < pV ? "right" : "left");
            bump(e.to, pU < pV ? "left" : "right");
          } else {
            bump(e.from, "bottom");
            bump(e.to, "bottom");
          }
        } else {
          bump(e.from, slU < slV ? "bottom" : "top");
          bump(e.to, slU < slV ? "top" : "bottom");
        }
      }
    } else if (isBands) {
      const fwd = sv > su;
      bump(e.from, fwd ? "bottom" : "top");
      bump(e.to, fwd ? "top" : "bottom");
    } else if (Math.abs(sv - su) === 1) {
      const fwd = sv > su;
      bump(e.from, fwd ? "right" : "left");
      bump(e.to, fwd ? "left" : "right");
    } else {
      const fwd = sv > su;
      bump(e.from, fwd ? "top" : "bottom");
      bump(e.to, fwd ? "top" : "bottom");
    }
  }
  for (const n of nodeMap.values()) {
    const rec = sideCounts.get(n.id) ?? { left: 0, right: 0, top: 0, bottom: 0 };
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const sized = nodeSize(
      n,
      isBands ? "LR" : "TD",
      Math.max(rec.left, rec.right),
      Math.max(rec.top, rec.bottom),
      isHealthyPhase,
      density,
    );
    n.titleLines = sized.titleLines;
    n.subLines = sized.subLines;
    n.w = sized.w;
    n.h = sized.h;
  }

  // Classify edges cleanly BEFORE layout so internal & inter-stage gutters expand proportionally
  const classEdges: ClassEdge[] = [];
  const intraSkipCounts = new Array(stages.length).fill(0);
  const intraGutterEdgeCounts = stageGrids.map((g) => new Array(Math.max(0, g.slices.length - 1)).fill(0));
  const corridorEdgeCounts = new Array(Math.max(0, stages.length - 1)).fill(0);

  for (let idx = 0; idx < mergedEdges.length; idx++) {
    const edge = mergedEdges[idx];
    const u = nodeMap.get(edge.from);
    const v = nodeMap.get(edge.to);
    if (!u || !v) continue;
    const su = stageOf.get(u.id)!;
    const sv = stageOf.get(v.id)!;
    const parts = formatEdgeParts(edge.label, edge.badges, density === "compact" ? 18 : undefined);
    let kind: EdgeKind;
    if (u.id === v.id) {
      kind = "self";
    } else if (su === sv) {
      const slU = subSliceOf.get(u.id)!;
      const slV = subSliceOf.get(v.id)!;
      const pU = posInSliceOf.get(u.id)!;
      const pV = posInSliceOf.get(v.id)!;
      if (slU === slV && Math.abs(pU - pV) === 1) {
        kind = "sameRankAdjacent";
      } else if (Math.abs(slU - slV) === 1) {
        // Adjacent internal sub-ranks across a stage's internal vertical/horizontal gutter
        kind = "sameRankAdjacent";
        intraGutterEdgeCounts[su][Math.min(slU, slV)]++;
      } else {
        kind = "sameRankNonAdjacent";
        intraSkipCounts[su]++;
      }
    } else if (Math.abs(su - sv) === 1) {
      kind = "adjacent";
      corridorEdgeCounts[Math.min(su, sv)]++;
    } else {
      kind = "bus";
    }
    classEdges.push({
      idx,
      edge,
      u,
      v,
      kind,
      ...parts,
      minR: Math.min(su, sv),
      maxR: Math.max(su, sv),
    });
  }

  const busEdges = classEdges.filter((ce) => ce.kind === "bus");
  busEdges.forEach((ce, bi) => {
    ce.busColorIdx = bi % 6;
  });

  // Assign clean left/right sides for intra-stage skips in columns so 2D rows don't wrap across siblings
  const sameRankSkipSide = new Map<number, "left" | "right" | "bottom">();
  const intraSkipLeftCounts = new Array(stages.length).fill(0);
  const intraSkipRightCounts = new Array(stages.length).fill(0);
  for (const ce of classEdges) {
    if (ce.kind !== "sameRankNonAdjacent") continue;
    const su = stageOf.get(ce.u.id)!;
    if (isBands) {
      sameRankSkipSide.set(ce.idx, "bottom");
    } else if (
      stageGrids[su].internalDir === "TD" &&
      posInSliceOf.get(ce.u.id) === 0 &&
      posInSliceOf.get(ce.v.id) === 0 &&
      stageGrids[su].slices.some((sl) => sl.length > 1)
    ) {
      sameRankSkipSide.set(ce.idx, "left");
      intraSkipLeftCounts[su]++;
    } else {
      sameRankSkipSide.set(ce.idx, "right");
      intraSkipRightCounts[su]++;
    }
  }

  // Count unified physical bus stub strips per inter-stage corridor (bands) & columns
  const startBusStubs = new Array(Math.max(0, stages.length - 1)).fill(0);
  const endBusStubs = new Array(Math.max(0, stages.length - 1)).fill(0);
  if (isBands) {
    for (const be of busEdges) {
      const su = stageOf.get(be.u.id)!;
      const sv = stageOf.get(be.v.id)!;
      if (sv > su) {
        if (su < stages.length - 1) startBusStubs[su]++;
        if (sv - 1 >= 0 && sv - 1 < stages.length - 1) endBusStubs[sv - 1]++;
      } else {
        if (su - 1 >= 0 && su - 1 < stages.length - 1) endBusStubs[su - 1]++;
        if (sv < stages.length - 1) startBusStubs[sv]++;
      }
    }
  } else {
    // Reserve modest safety margin in column corridors for potential blocked vertical bus detours
    for (const be of busEdges) {
      const su = stageOf.get(be.u.id)!;
      const sv = stageOf.get(be.v.id)!;
      if (su < stages.length - 1) startBusStubs[su] += stages[su].length > 2 ? 1 : 0;
      if (sv > 0 && sv - 1 < stages.length - 1) endBusStubs[sv - 1] += stages[sv].length > 2 ? 1 : 0;
    }
  }

  const sibGapH = isBands
    ? density === "compact"
      ? 34
      : density === "spacious"
        ? 56
        : 44
    : density === "compact"
      ? 48
      : density === "spacious"
        ? 68
        : 56;
  const sibGapV = density === "compact" ? 48 : density === "spacious" ? 68 : 58;
  const innerPadX = density === "compact" ? 22 : density === "spacious" ? 32 : 26;
  const innerPadTop = 38;
  const innerPadBottom = density === "compact" ? 20 : density === "spacious" ? 28 : 24;
  const intraTrackStep = 24;
  const startPadInside = 34;

  const trackStep = density === "compact" ? 26 : 30;
  const baseCorridor = density === "compact" ? 48 : density === "spacious" ? 72 : 58;
  const corridorSizes = corridorEdgeCounts.map((cnt, ci) => {
    const stubSpace = (startBusStubs[ci] + endBusStubs[ci]) * 16;
    return Math.max(baseCorridor, cnt * trackStep + 28 + stubSpace);
  });

  // Measure each 2D stage grid symmetrically around centerline
  const stageDims = stageGrids.map((grid, si) => {
    const { internalDir, slices } = grid;
    const gutterBase = density === "compact" ? 46 : density === "spacious" ? 66 : 56;
    const gutters = intraGutterEdgeCounts[si].map((c) => Math.max(gutterBase, c * 22 + 24));
    const hasStart = stages[si].some((n) => n.start);
    const leftSkipPad = !isBands && intraSkipLeftCounts[si] > 0 ? intraSkipLeftCounts[si] * intraTrackStep + 14 : 0;
    const rightSkipPad = !isBands && intraSkipRightCounts[si] > 0 ? intraSkipRightCounts[si] * intraTrackStep + 14 : 0;
    const skipPad = isBands
      ? (intraSkipCounts[si] > 0 ? intraSkipCounts[si] * intraTrackStep + 14 : 0)
      : leftSkipPad + rightSkipPad;

    if (internalDir === "TD") {
      // slices = rows horizontally, stacked vertically
      const rowWidths = slices.map((r) => r.reduce((s, n) => s + n.w, 0) + Math.max(0, r.length - 1) * sibGapH);
      const rowHeights = slices.map((r) => Math.max(...r.map((n) => n.h)));
      const contentW = Math.max(...rowWidths, 200) + (hasStart ? startPadInside * 2 : 0) + (isBands ? 0 : skipPad);
      const contentH =
        rowHeights.reduce((s, h) => s + h, 0) +
        gutters.reduce((s, g) => s + g, 0) +
        (isBands ? skipPad : 0);
      const titleW = ceil4(textWidth(stageTitles[si].toUpperCase(), 9, true, 0.12) + 64);
      return {
        internalDir,
        sliceSizes: rowWidths,
        sliceCrossSizes: rowHeights,
        gutters,
        contentW: Math.max(contentW, titleW - innerPadX * 2),
        contentH,
        skipPad,
        leftSkipPad,
        rightSkipPad,
        hasStart,
      };
    }

    // internalDir === "LR": slices = vertical columns laid Left -> Right
    const colWidths = slices.map((c) => Math.max(...c.map((n) => n.w)));
    const colHeights = slices.map((c) => c.reduce((s, n) => s + n.h, 0) + Math.max(0, c.length - 1) * sibGapV);
    const rawW = colWidths.reduce((s, w) => s + w, 0) + gutters.reduce((s, g) => s + g, 0);
    const contentW = rawW + (hasStart ? startPadInside * 2 : 0) + (isBands ? 0 : skipPad);
    const contentH = Math.max(...colHeights, 120) + (isBands ? skipPad : 0);
    const titleW = ceil4(textWidth(stageTitles[si].toUpperCase(), 9, true, 0.12) + 64);
    return {
      internalDir,
      sliceSizes: colHeights,
      sliceCrossSizes: colWidths,
      gutters,
      contentW: Math.max(contentW, titleW - innerPadX * 2),
      contentH,
      skipPad,
      leftSkipPad,
      rightSkipPad,
      hasStart,
    };
  });

  const stageRects: Rect[] = [];
  if (isBands) {
    const uniformW = Math.max(480, ...stageDims.map((d) => d.contentW + innerPadX * 2));
    let curY = 0;
    for (let si = 0; si < stages.length; si++) {
      const d = stageDims[si];
      const h = innerPadTop + d.contentH + innerPadBottom;
      const rect: Rect = { x: 0, y: curY, w: uniformW, h };
      stageRects.push(rect);
      const grid = stageGrids[si];

      if (d.internalDir === "TD") {
        let ry = rect.y + innerPadTop;
        grid.slices.forEach((row, rIdx) => {
          const rw = d.sliceSizes[rIdx];
          const rh = d.sliceCrossSizes[rIdx];
          // Symmetrical centering on rect.x + rect.w / 2 keeps cross-band nodes aligned
          let rx = rect.x + round4((rect.w - rw) / 2);
          for (const n of row) {
            n.x = rx;
            n.y = ry + round4((rh - n.h) / 2);
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            rx += n.w + sibGapH;
          }
          ry += rh + (rIdx < grid.slices.length - 1 ? d.gutters[rIdx] : 0);
        });
      } else {
        const rawW = d.sliceCrossSizes.reduce((s, w) => s + w, 0) + d.gutters.reduce((s, g) => s + g, 0);
        const rawH = d.contentH - d.skipPad;
        let cx = rect.x + round4((rect.w - rawW) / 2);
        const baseY = rect.y + innerPadTop + round4((d.contentH - d.skipPad - rawH) / 2);
        grid.slices.forEach((col, cIdx) => {
          const cw = d.sliceCrossSizes[cIdx];
          const ch = d.sliceSizes[cIdx];
          let cy = baseY + round4((rawH - ch) / 2);
          for (const n of col) {
            n.x = cx + round4((cw - n.w) / 2);
            n.y = cy;
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            cy += n.h + sibGapV;
          }
          cx += cw + (cIdx < grid.slices.length - 1 ? d.gutters[cIdx] : 0);
        });
      }
      curY += h + (si < stages.length - 1 ? corridorSizes[si] : 0);
    }
  } else {
    const uniformH = Math.max(240, ...stageDims.map((d) => innerPadTop + d.contentH + innerPadBottom));
    let curX = 0;
    for (let si = 0; si < stages.length; si++) {
      const d = stageDims[si];
      const w = d.contentW + innerPadX * 2;
      const rect: Rect = { x: curX, y: 0, w, h: uniformH };
      stageRects.push(rect);
      const grid = stageGrids[si];
      const innerAvailH = uniformH - innerPadTop - innerPadBottom;

      if (d.internalDir === "TD") {
        let ry = rect.y + innerPadTop + Math.max(0, round4((innerAvailH - d.contentH) / 2));
        grid.slices.forEach((row, rIdx) => {
          const rw = d.sliceSizes[rIdx];
          const rh = d.sliceCrossSizes[rIdx];
          let rx = rect.x + d.leftSkipPad + round4((rect.w - d.leftSkipPad - d.rightSkipPad - rw) / 2);
          for (const n of row) {
            n.x = rx;
            n.y = ry + round4((rh - n.h) / 2);
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            rx += n.w + sibGapH;
          }
          ry += rh + (rIdx < grid.slices.length - 1 ? d.gutters[rIdx] : 0);
        });
      } else {
        const rawW = d.sliceCrossSizes.reduce((s, cw) => s + cw, 0) + d.gutters.reduce((s, g) => s + g, 0);
        let cx = rect.x + d.leftSkipPad + round4((rect.w - d.leftSkipPad - d.rightSkipPad - rawW) / 2);
        grid.slices.forEach((col, cIdx) => {
          const cw = d.sliceCrossSizes[cIdx];
          const ch = d.sliceSizes[cIdx];
          let cy = rect.y + innerPadTop + Math.max(0, round4((innerAvailH - ch) / 2));
          for (const n of col) {
            n.x = cx + round4((cw - n.w) / 2);
            n.y = cy;
            n.cx = n.x + round4(n.w / 2);
            n.cy = n.y + round4(n.h / 2);
            cy += n.h + sibGapV;
          }
          cx += cw + (cIdx < grid.slices.length - 1 ? d.gutters[cIdx] : 0);
        });
      }
      curX += w + (si < stages.length - 1 ? corridorSizes[si] + 12 : 0);
    }
  }

  const allNodes = [...nodeMap.values()];
  const zoneFrames = stageRects.map((rect, si) => ({
    title: stageTitles[si],
    fullPath: stageTitles[si],
    depth: 0,
    rect,
  }));

  // Allocate & spread ports along node boundaries
  type PortReq =
    | { kind: "edge"; ce: ClassEdge; role: "from" | "to"; side: Side; peerPos: number }
    | { kind: "start"; node: LayoutNode; side: Side; peerPos: number };
  const portGroups = new Map<string, PortReq[]>();
  const addPortReq = (nodeId: string, req: PortReq) => {
    const key = `${nodeId}:${req.side}`;
    const arr = portGroups.get(key) ?? [];
    arr.push(req);
    portGroups.set(key, arr);
  };
  for (const n of allNodes) {
    if (n.start) addPortReq(n.id, { kind: "start", node: n, side: "left", peerPos: n.cy });
  }

  const edgePorts = new Map<number, { fromSide: Side; toSide: Side }>();
  for (const ce of classEdges) {
    if (ce.kind === "self") continue;
    const su = stageOf.get(ce.u.id)!;
    const sv = stageOf.get(ce.v.id)!;
    let fromSide: Side;
    let toSide: Side;
    if (ce.kind === "sameRankAdjacent" || ce.kind === "sameRankNonAdjacent") {
      const dir = stageGrids[su].internalDir;
      const slU = subSliceOf.get(ce.u.id)!;
      const slV = subSliceOf.get(ce.v.id)!;
      const pU = posInSliceOf.get(ce.u.id)!;
      const pV = posInSliceOf.get(ce.v.id)!;
      if (ce.kind === "sameRankAdjacent") {
        if (slU === slV) {
          if (dir === "LR") {
            fromSide = pU < pV ? "bottom" : "top";
            toSide = pU < pV ? "top" : "bottom";
          } else {
            fromSide = pU < pV ? "right" : "left";
            toSide = pU < pV ? "left" : "right";
          }
        } else if (dir === "LR") {
          fromSide = slU < slV ? "right" : "left";
          toSide = slU < slV ? "left" : "right";
        } else {
          fromSide = slU < slV ? "bottom" : "top";
          toSide = slU < slV ? "top" : "bottom";
        }
      } else {
        // Non-adjacent skip inside same stage
        fromSide = sameRankSkipSide.get(ce.idx) ?? (isBands ? "bottom" : "right");
        toSide = fromSide;
      }
    } else if (ce.kind === "adjacent") {
      const fwd = sv > su;
      if (isBands) {
        fromSide = fwd ? "bottom" : "top";
        toSide = fwd ? "top" : "bottom";
      } else {
        fromSide = fwd ? "right" : "left";
        toSide = fwd ? "left" : "right";
      }
    } else {
      const fwd = sv > su;
      if (isBands) {
        fromSide = fwd ? "bottom" : "top";
        toSide = fwd ? "top" : "bottom";
      } else {
        fromSide = fwd ? "top" : "bottom";
        toSide = fwd ? "top" : "bottom";
      }
    }
    edgePorts.set(ce.idx, { fromSide, toSide });
    addPortReq(ce.u.id, {
      kind: "edge",
      ce,
      role: "from",
      side: fromSide,
      peerPos: fromSide === "left" || fromSide === "right" ? ce.v.cy : ce.v.cx,
    });
    addPortReq(ce.v.id, {
      kind: "edge",
      ce,
      role: "to",
      side: toSide,
      peerPos: toSide === "left" || toSide === "right" ? ce.u.cy : ce.u.cx,
    });
  }

  const portCoord = new Map<string, { x: number; y: number }>();
  for (const [key, reqs] of portGroups) {
    const [nodeId, side] = key.split(":") as [string, Side];
    const n = nodeMap.get(nodeId)!;
    reqs.sort(
      (a, b) =>
        a.peerPos - b.peerPos || (a.kind === "edge" && b.kind === "edge" ? a.ce.idx - b.ce.idx : 0),
    );
    const isHorizSide = side === "top" || side === "bottom";
    const span = isHorizSide ? Math.max(24, n.w - 36) : Math.max(20, n.h - 24);
    const step = reqs.length <= 1 ? 0 : Math.min(isHorizSide ? 26 : 22, span / Math.max(1, reqs.length - 1));
    const total = step * (reqs.length - 1);
    const base = (isHorizSide ? n.cx : n.cy) - total / 2;
    reqs.forEach((req, ri) => {
      const pos = round4(base + ri * step);
      const coord =
        side === "left"
          ? { x: n.x, y: pos }
          : side === "right"
            ? { x: n.x + n.w, y: pos }
            : side === "top"
              ? { x: pos, y: n.y }
              : { x: pos, y: n.y + n.h };
      if (req.kind === "start") {
        portCoord.set(`start:${nodeId}`, coord);
      } else {
        portCoord.set(`${req.ce.idx}:${req.role}`, coord);
      }
    });
  }

  // Opposing-port alignment snap (makes bidirectional pairs & nearby aligned arrows straight 0-bend lines)
  const portClearOnSide = (
    nodeId: string,
    side: Side,
    skipKeys: Set<string>,
    coordPos: number,
  ): boolean => {
    const reqs = portGroups.get(`${nodeId}:${side}`) ?? [];
    const isHorizSide = side === "top" || side === "bottom";
    for (const r of reqs) {
      const k = r.kind === "start" ? `start:${nodeId}` : `${r.ce.idx}:${r.role}`;
      if (skipKeys.has(k)) continue;
      const pt = portCoord.get(k);
      if (!pt) continue;
      if (Math.abs((isHorizSide ? pt.x : pt.y) - coordPos) < 14) return false;
    }
    return true;
  };

  const straightSnappedIds = new Set<number>();

  // 1. Joint bidirectional opposing-pair alignment snap (e.g., forward + return between the same 2 nodes)
  const eligibleSnap = classEdges.filter(
    (ce) => ce.kind === "adjacent" || ce.kind === "sameRankAdjacent",
  );
  for (let i = 0; i < eligibleSnap.length; i++) {
    const e1 = eligibleSnap[i];
    if (straightSnappedIds.has(e1.idx)) continue;
    const e2 = eligibleSnap.find(
      (cand, j) =>
        j > i &&
        !straightSnappedIds.has(cand.idx) &&
        cand.u.id === e1.v.id &&
        cand.v.id === e1.u.id,
    );
    if (!e2) continue;
    const ports1 = edgePorts.get(e1.idx);
    const ports2 = edgePorts.get(e2.idx);
    const pf1 = portCoord.get(`${e1.idx}:from`);
    const pt1 = portCoord.get(`${e1.idx}:to`);
    const pf2 = portCoord.get(`${e2.idx}:from`);
    const pt2 = portCoord.get(`${e2.idx}:to`);
    if (!ports1 || !ports2 || !pf1 || !pt1 || !pf2 || !pt2) continue;
    const vertBoth =
      ((ports1.fromSide === "bottom" && ports1.toSide === "top") ||
        (ports1.fromSide === "top" && ports1.toSide === "bottom")) &&
      ((ports2.fromSide === "bottom" && ports2.toSide === "top") ||
        (ports2.fromSide === "top" && ports2.toSide === "bottom"));
    const horizBoth =
      ((ports1.fromSide === "right" && ports1.toSide === "left") ||
        (ports1.fromSide === "left" && ports1.toSide === "right")) &&
      ((ports2.fromSide === "right" && ports2.toSide === "left") ||
        (ports2.fromSide === "left" && ports2.toSide === "right"));
    if (vertBoth) {
      const ovMin = Math.max(e1.u.x + 14, e1.v.x + 14);
      const ovMax = Math.min(e1.u.x + e1.u.w - 14, e1.v.x + e1.v.w - 14);
      if (ovMax - ovMin >= 24) {
        const mid = (ovMin + ovMax) / 2;
        const gap = Math.min(28, Math.max(20, round4((ovMax - ovMin) * 0.4)));
        const skipU = new Set([`${e1.idx}:from`, `${e2.idx}:to`]);
        const skipV = new Set([`${e1.idx}:to`, `${e2.idx}:from`]);
        const e1Left = pf1.x + pt1.x <= pf2.x + pt2.x;
        for (const shift of [0, -12, 12, -24, 24]) {
          const cLeft = round4(mid + shift - gap / 2);
          const cRight = round4(mid + shift + gap / 2);
          if (cLeft < ovMin || cRight > ovMax) continue;
          const c1 = e1Left ? cLeft : cRight;
          const c2 = e1Left ? cRight : cLeft;
          const s1: Seg = { x1: c1, y1: pf1.y, x2: c1, y2: pt1.y };
          const s2: Seg = { x1: c2, y1: pf2.y, x2: c2, y2: pt2.y };
          const clearNodes = !allNodes.some(
            (n) =>
              n.id !== e1.u.id &&
              n.id !== e1.v.id &&
              (segIntersectsRect(s1, n, 6) || segIntersectsRect(s2, n, 6)),
          );
          if (
            clearNodes &&
            portClearOnSide(e1.u.id, ports1.fromSide, skipU, c1) &&
            portClearOnSide(e1.u.id, ports2.toSide, skipU, c2) &&
            portClearOnSide(e1.v.id, ports1.toSide, skipV, c1) &&
            portClearOnSide(e1.v.id, ports2.fromSide, skipV, c2)
          ) {
            pf1.x = c1;
            pt1.x = c1;
            pf2.x = c2;
            pt2.x = c2;
            straightSnappedIds.add(e1.idx);
            straightSnappedIds.add(e2.idx);
            break;
          }
        }
      }
    } else if (horizBoth) {
      const ovMin = Math.max(e1.u.y + 12, e1.v.y + 12);
      const ovMax = Math.min(e1.u.y + e1.u.h - 12, e1.v.y + e1.v.h - 12);
      if (ovMax - ovMin >= 24) {
        const mid = (ovMin + ovMax) / 2;
        const gap = Math.min(26, Math.max(18, round4((ovMax - ovMin) * 0.4)));
        const skipU = new Set([`${e1.idx}:from`, `${e2.idx}:to`]);
        const skipV = new Set([`${e1.idx}:to`, `${e2.idx}:from`]);
        const e1Top = pf1.y + pt1.y <= pf2.y + pt2.y;
        for (const shift of [0, -10, 10, -20, 20]) {
          const cTop = round4(mid + shift - gap / 2);
          const cBot = round4(mid + shift + gap / 2);
          if (cTop < ovMin || cBot > ovMax) continue;
          const c1 = e1Top ? cTop : cBot;
          const c2 = e1Top ? cBot : cTop;
          const s1: Seg = { x1: pf1.x, y1: c1, x2: pt1.x, y2: c1 };
          const s2: Seg = { x1: pf2.x, y1: c2, x2: pt2.x, y2: c2 };
          const clearNodes = !allNodes.some(
            (n) =>
              n.id !== e1.u.id &&
              n.id !== e1.v.id &&
              (segIntersectsRect(s1, n, 6) || segIntersectsRect(s2, n, 6)),
          );
          if (
            clearNodes &&
            portClearOnSide(e1.u.id, ports1.fromSide, skipU, c1) &&
            portClearOnSide(e1.u.id, ports2.toSide, skipU, c2) &&
            portClearOnSide(e1.v.id, ports1.toSide, skipV, c1) &&
            portClearOnSide(e1.v.id, ports2.fromSide, skipV, c2)
          ) {
            pf1.y = c1;
            pt1.y = c1;
            pf2.y = c2;
            pt2.y = c2;
            straightSnappedIds.add(e1.idx);
            straightSnappedIds.add(e2.idx);
            break;
          }
        }
      }
    }
  }

  // 2. Single-edge opposing-port alignment snap across candidates
  const snapCandidates = eligibleSnap
    .filter((ce) => !straightSnappedIds.has(ce.idx))
    .map((ce) => {
      const pf = portCoord.get(`${ce.idx}:from`);
      const pt = portCoord.get(`${ce.idx}:to`);
      return { ce, delta: pf && pt ? Math.hypot(pf.x - pt.x, pf.y - pt.y) : 9999 };
    })
    .sort((a, b) => a.delta - b.delta);

  for (const { ce } of snapCandidates) {
    const ports = edgePorts.get(ce.idx);
    const pFrom = portCoord.get(`${ce.idx}:from`);
    const pTo = portCoord.get(`${ce.idx}:to`);
    if (!ports || !pFrom || !pTo) continue;
    const vertOpp =
      (ports.fromSide === "bottom" && ports.toSide === "top") ||
      (ports.fromSide === "top" && ports.toSide === "bottom");
    const horizOpp =
      (ports.fromSide === "right" && ports.toSide === "left") ||
      (ports.fromSide === "left" && ports.toSide === "right");
    const skipFrom = new Set([`${ce.idx}:from`]);
    const skipTo = new Set([`${ce.idx}:to`]);
    if (vertOpp) {
      const ovMin = Math.max(ce.u.x + 14, ce.v.x + 14);
      const ovMax = Math.min(ce.u.x + ce.u.w - 14, ce.v.x + ce.v.w - 14);
      if (ovMin <= ovMax && Math.abs(pFrom.x - pTo.x) <= 76) {
        const mid = (pFrom.x + pTo.x) / 2;
        const ovMid = (ovMin + ovMax) / 2;
        const rawCands = [mid, pTo.x, pFrom.x, ovMid, mid - 8, mid + 8, mid - 16, mid + 16];
        const tested = new Set<number>();
        for (const rc of rawCands) {
          const snapX = round4(Math.min(ovMax, Math.max(ovMin, rc)));
          if (tested.has(snapX)) continue;
          tested.add(snapX);
          const straightSeg: Seg = { x1: snapX, y1: pFrom.y, x2: snapX, y2: pTo.y };
          const clearNodes = !allNodes.some(
            (n) => n.id !== ce.u.id && n.id !== ce.v.id && segIntersectsRect(straightSeg, n, 6),
          );
          if (
            clearNodes &&
            portClearOnSide(ce.u.id, ports.fromSide, skipFrom, snapX) &&
            portClearOnSide(ce.v.id, ports.toSide, skipTo, snapX)
          ) {
            pFrom.x = snapX;
            pTo.x = snapX;
            straightSnappedIds.add(ce.idx);
            break;
          }
        }
      }
    } else if (horizOpp) {
      const ovMin = Math.max(ce.u.y + 12, ce.v.y + 12);
      const ovMax = Math.min(ce.u.y + ce.u.h - 12, ce.v.y + ce.v.h - 12);
      if (ovMin <= ovMax && Math.abs(pFrom.y - pTo.y) <= 76) {
        const mid = (pFrom.y + pTo.y) / 2;
        const ovMid = (ovMin + ovMax) / 2;
        const rawCands = [mid, pTo.y, pFrom.y, ovMid, mid - 8, mid + 8, mid - 16, mid + 16];
        const tested = new Set<number>();
        for (const rc of rawCands) {
          const snapY = round4(Math.min(ovMax, Math.max(ovMin, rc)));
          if (tested.has(snapY)) continue;
          tested.add(snapY);
          const straightSeg: Seg = { x1: pFrom.x, y1: snapY, x2: pTo.x, y2: snapY };
          const clearNodes = !allNodes.some(
            (n) => n.id !== ce.u.id && n.id !== ce.v.id && segIntersectsRect(straightSeg, n, 6),
          );
          if (
            clearNodes &&
            portClearOnSide(ce.u.id, ports.fromSide, skipFrom, snapY) &&
            portClearOnSide(ce.v.id, ports.toSide, skipTo, snapY)
          ) {
            pFrom.y = snapY;
            pTo.y = snapY;
            straightSnappedIds.add(ce.idx);
            break;
          }
        }
      }
    }
  }

  // Order tracks in a corridor/gutter so an edge leaving the near wall completes its turn
  // before another edge dropping to/from the far wall crosses that same perpendicular line.
  const orderGutterTracks = (list: ClassEdge[], horizGutter: boolean): ClassEdge[] => {
    if (list.length <= 1) return list;
    const base = [...list].sort((a, b) =>
      horizGutter ? (a.u.cx + a.v.cx) - (b.u.cx + b.v.cx) : (a.u.cy + a.v.cy) - (b.u.cy + b.v.cy),
    );
    const n = base.length;
    const adj: number[][] = Array.from({ length: n }, () => []);
    const indeg = new Array<number>(n).fill(0);
    const getLegs = (ce: ClassEdge) => {
      const pf = portCoord.get(`${ce.idx}:from`)!;
      const pt = portCoord.get(`${ce.idx}:to`)!;
      const ports = edgePorts.get(ce.idx)!;
      const nearSide = horizGutter ? "bottom" : "right";
      const farSide = horizGutter ? "top" : "left";
      return {
        nearCoord: ports.fromSide === nearSide ? (horizGutter ? pf.x : pf.y) : ports.toSide === nearSide ? (horizGutter ? pt.x : pt.y) : undefined,
        farCoord: ports.fromSide === farSide ? (horizGutter ? pf.x : pf.y) : ports.toSide === farSide ? (horizGutter ? pt.x : pt.y) : undefined,
      };
    };
    const legs = base.map(getLegs);
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        if (i === j) continue;
        const nc = legs[i].nearCoord;
        const fc = legs[j].farCoord;
        if (nc !== undefined && fc !== undefined && Math.abs(nc - fc) < 12) {
          adj[i].push(j);
          indeg[j]++;
        }
      }
    }
    const ordered: ClassEdge[] = [];
    const used = new Array<boolean>(n).fill(false);
    while (ordered.length < n) {
      let pick = -1;
      for (let i = 0; i < n; i++) {
        if (!used[i] && indeg[i] === 0) {
          pick = i;
          break;
        }
      }
      if (pick === -1) pick = used.findIndex((u) => !u);
      used[pick] = true;
      ordered.push(base[pick]);
      for (const nxt of adj[pick]) indeg[nxt]--;
    }
    return ordered;
  };

  // Assign corridor track coordinates (excluding already-straight snapped arrows)
  const corridorTracks = new Map<number, number>();
  for (let c = 0; c < stages.length - 1; c++) {
    const rawCorridor = classEdges.filter(
      (ce) => ce.kind === "adjacent" && ce.minR === c && !straightSnappedIds.has(ce.idx),
    );
    const bentInCorridor = orderGutterTracks(rawCorridor, isBands);
    if (!bentInCorridor.length) continue;
    const cStart =
      (isBands ? stageRects[c].y + stageRects[c].h : stageRects[c].x + stageRects[c].w) +
      startBusStubs[c] * 14 +
      6;
    const cEnd =
      (isBands ? stageRects[c + 1].y : stageRects[c + 1].x) - endBusStubs[c] * 14 - 6;
    const usable = Math.max(18, cEnd - cStart - 16);
    bentInCorridor.forEach((ce, ti) => {
      const pos = round4(cStart + 8 + ((ti + 0.5) / bentInCorridor.length) * usable);
      corridorTracks.set(ce.idx, pos);
    });
  }

  // Assign internal gutter track coordinates for bent adjacent-slice edges inside stages
  const intraGutterTracks = new Map<number, number>();
  for (let si = 0; si < stages.length; si++) {
    const grid = stageGrids[si];
    for (let gi = 0; gi < grid.slices.length - 1; gi++) {
      const rawGutter = classEdges.filter((ce) => {
        if (ce.kind !== "sameRankAdjacent" || straightSnappedIds.has(ce.idx)) return false;
        const su = stageOf.get(ce.u.id)!;
        if (su !== si) return false;
        const slU = subSliceOf.get(ce.u.id)!;
        const slV = subSliceOf.get(ce.v.id)!;
        return slU !== slV && Math.min(slU, slV) === gi;
      });
      const bentInGutter = orderGutterTracks(rawGutter, grid.internalDir === "TD");
      if (!bentInGutter.length) continue;
      const sliceA = grid.slices[gi];
      const sliceB = grid.slices[gi + 1];
      const gStart =
        grid.internalDir === "LR"
          ? Math.max(...sliceA.map((n) => n.x + n.w))
          : Math.max(...sliceA.map((n) => n.y + n.h));
      const gEnd =
        grid.internalDir === "LR"
          ? Math.min(...sliceB.map((n) => n.x))
          : Math.min(...sliceB.map((n) => n.y));
      const usable = Math.max(16, gEnd - gStart - 16);
      bentInGutter.forEach((ce, ti) => {
        const pos = round4(gStart + 8 + ((ti + 0.5) / bentInGutter.length) * usable);
        intraGutterTracks.set(ce.idx, pos);
      });
    }
  }

  const busTrackStep = density === "compact" ? 26 : 30;
  const fwdBus = busEdges.filter((ce) => stageOf.get(ce.v.id)! > stageOf.get(ce.u.id)!);
  const bwdBus = busEdges.filter((ce) => stageOf.get(ce.v.id)! < stageOf.get(ce.u.id)!);
  const busCoordMap = new Map<number, number>();

  if (isBands) {
    const rightBase = stageRects[0].x + stageRects[0].w + 28;
    const leftBase = stageRects[0].x - 28;
    fwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    bwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    fwdBus.forEach((ce, i) => {
      const xBus = round4(rightBase + i * busTrackStep);
      busCoordMap.set(ce.idx, xBus);
      ce.busAxisCoord = xBus;
      ce.longDir = "down";
    });
    bwdBus.forEach((ce, i) => {
      const xBus = round4(leftBase - i * busTrackStep);
      busCoordMap.set(ce.idx, xBus);
      ce.busAxisCoord = xBus;
      ce.longDir = "up";
    });
  } else {
    const topBase = stageRects[0].y - 28;
    const botBase = stageRects[0].y + stageRects[0].h + 28;
    fwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    bwdBus.sort((a, b) => (a.maxR - a.minR) - (b.maxR - b.minR) || a.minR - b.minR);
    fwdBus.forEach((ce, i) => {
      const yBus = round4(topBase - i * busTrackStep);
      busCoordMap.set(ce.idx, yBus);
      ce.busAxisCoord = yBus;
      ce.longDir = "right";
    });
    bwdBus.forEach((ce, i) => {
      const yBus = round4(botBase + i * busTrackStep);
      busCoordMap.set(ce.idx, yBus);
      ce.busAxisCoord = yBus;
      ce.longDir = "left";
    });
  }

  // Helper to detour around sibling nodes inside a 2D stage grid using 2D span-aware collision intervals
  type SpanSlot = { pos: number; a: number; b: number };
  const stageDetourCounter = new Array(stages.length).fill(0);
  const usedDetourLanes: SpanSlot[][] = Array.from({ length: stages.length }, () => []);
  const usedDetourGaps: SpanSlot[][] = Array.from({ length: stages.length }, () => []);
  const spansOverlap = (a1: number, b1: number, a2: number, b2: number) =>
    Math.max(Math.min(a1, b1), Math.min(a2, b2)) <= Math.min(Math.max(a1, b1), Math.max(a2, b2)) + 6;
  for (const ce of classEdges) {
    const gp = intraGutterTracks.get(ce.idx);
    if (gp !== undefined) {
      const si = stageOf.get(ce.u.id)!;
      const pf = portCoord.get(`${ce.idx}:from`)!;
      const pt = portCoord.get(`${ce.idx}:to`)!;
      const horiz = stageGrids[si].internalDir === "TD";
      const isGapCoord = isBands ? horiz : !horiz;
      (isGapCoord ? usedDetourGaps[si] : usedDetourLanes[si]).push({
        pos: gp,
        a: Math.min(horiz ? pf.x : pf.y, horiz ? pt.x : pt.y),
        b: Math.max(horiz ? pf.x : pf.y, horiz ? pt.x : pt.y),
      });
    }
    if (ce.kind === "adjacent" || ce.kind === "bus" || ce.kind === "sameRankNonAdjacent") {
      const pf = portCoord.get(`${ce.idx}:from`);
      const pt = portCoord.get(`${ce.idx}:to`);
      if (pf) {
        const srU = stageRects[stageOf.get(ce.u.id)!];
        usedDetourLanes[stageOf.get(ce.u.id)!].push({
          pos: isBands ? pf.x : pf.y,
          a: isBands ? srU.y : srU.x,
          b: isBands ? srU.y + srU.h : srU.x + srU.w,
        });
      }
      if (pt) {
        const srV = stageRects[stageOf.get(ce.v.id)!];
        usedDetourLanes[stageOf.get(ce.v.id)!].push({
          pos: isBands ? pt.x : pt.y,
          a: isBands ? srV.y : srV.x,
          b: isBands ? srV.y + srV.h : srV.x + srV.w,
        });
      }
    }
  }
  const overlapsSlot = (slots: SpanSlot[], cand: number, sa: number, sb: number, minSep: number) =>
    slots.some((s) => Math.abs(s.pos - cand) < minSep && spansOverlap(s.a, s.b, sa, sb));
  const pickUnique = (
    val: number,
    used: SpanSlot[],
    sa: number,
    sb: number,
    step: number,
    isValid?: (cand: number) => boolean,
    minSep = 10,
  ): number => {
    const cands: number[] = [round4(val)];
    for (let k = 1; k <= 16; k++) {
      const dir = k % 2 === 1 ? 1 : -1;
      const mult = Math.ceil(k / 2);
      cands.push(round4(val + dir * mult * step));
    }
    const chosen =
      cands.find((c) => !overlapsSlot(used, c, sa, sb, minSep) && (!isValid || isValid(c))) ??
      cands.find((c) => !isValid || isValid(c)) ??
      cands[0];
    used.push({ pos: chosen, a: Math.min(sa, sb), b: Math.max(sa, sb) });
    return chosen;
  };
  const buildOffsetCands = (val: number, step = 8, count = 16): number[] => {
    const res = [round4(val)];
    for (let k = 1; k <= count; k++) {
      const dir = k % 2 === 1 ? 1 : -1;
      const mult = Math.ceil(k / 2);
      res.push(round4(val + dir * mult * step));
    }
    return res;
  };
  const clearStageExit = (
    node: LayoutNode,
    pStart: { x: number; y: number },
    towardEnd: number,
    stageIdx: number,
    targetCross?: number,
  ): { pts: { x: number; y: number }[]; laneCoord: number } => {
    const siblings = stages[stageIdx].filter((s) => s.id !== node.id);
    const grid = stageGrids[stageIdx];
    const slIdx = subSliceOf.get(node.id)!;
    if (isBands) {
      const seg: Seg = { x1: pStart.x, y1: pStart.y, x2: pStart.x, y2: towardEnd };
      const blockers = siblings.filter((s) => segIntersectsRect(seg, s, 6));
      if (!blockers.length) return { pts: [], laneCoord: pStart.x };
      const detIdx = stageDetourCounter[stageIdx]++;
      const goDown = towardEnd > node.cy;
      const inGutter =
        (grid.internalDir === "TD" && goDown && slIdx + 1 < grid.slices.length) ||
        (grid.internalDir === "TD" && !goDown && slIdx > 0);
      const baseGapY =
        grid.internalDir === "TD" && goDown && slIdx + 1 < grid.slices.length
          ? round4((Math.max(...grid.slices[slIdx].map((x) => x.y + x.h)) + Math.min(...grid.slices[slIdx + 1].map((x) => x.y))) / 2)
          : grid.internalDir === "TD" && !goDown && slIdx > 0
            ? round4((Math.max(...grid.slices[slIdx - 1].map((x) => x.y + x.h)) + Math.min(...grid.slices[slIdx].map((x) => x.y))) / 2)
            : round4(pStart.y + (goDown ? 12 : -12));
      const validGapY = (gy: number) =>
        (inGutter || (goDown ? gy >= pStart.y + 4 : gy <= pStart.y - 4)) &&
        !siblings.some((s) => segIntersectsRect({ x1: pStart.x, y1: pStart.y, x2: pStart.x, y2: gy }, s, 4));
      const sr = stageRects[stageIdx];
      const candidates = [sr.x + 14 + detIdx * 10, sr.x + sr.w - 14 - detIdx * 10];
      for (const b of blockers) {
        candidates.push(b.x - 14, b.x + b.w + 14);
      }
      // Mid-gaps between adjacent sibling nodes in the blocking row
      const sortedBlockers = [...siblings]
        .filter((s) => Math.min(s.y + s.h, Math.max(pStart.y, towardEnd)) > Math.max(s.y, Math.min(pStart.y, towardEnd)))
        .sort((a, b) => a.x - b.x);
      for (let bi = 0; bi + 1 < sortedBlockers.length; bi++) {
        if (sortedBlockers[bi + 1].x - (sortedBlockers[bi].x + sortedBlockers[bi].w) >= 24) {
          candidates.push(round4((sortedBlockers[bi].x + sortedBlockers[bi].w + sortedBlockers[bi + 1].x) / 2));
        }
      }
      candidates.sort(
        (a, b) =>
          Math.abs(a - pStart.x) +
          (targetCross !== undefined ? Math.abs(a - targetCross) : 0) -
          (Math.abs(b - pStart.x) + (targetCross !== undefined ? Math.abs(b - targetCross) : 0)),
      );
      const validBestXAt = (gy: number, cx: number) =>
        !siblings.some(
          (s) =>
            segIntersectsRect({ x1: pStart.x, y1: gy, x2: cx, y2: gy }, s, 4) ||
            segIntersectsRect({ x1: cx, y1: gy, x2: cx, y2: towardEnd }, s, 4),
        );
      let chosenGapY: number | undefined;
      let chosenBestX: number | undefined;
      let fallbackPair: { gy: number; bx: number; minSepDist: number } | undefined;
      for (const gy of buildOffsetCands(baseGapY, 8, 16)) {
        if (!validGapY(gy)) continue;
        const rawX =
          candidates.find((cx) => !overlapsSlot(usedDetourLanes[stageIdx], cx, gy, towardEnd, 10) && validBestXAt(gy, cx)) ??
          candidates.find((cx) => validBestXAt(gy, cx)) ??
          (pStart.x < sr.x + sr.w / 2 ? sr.x + 14 + detIdx * 10 : sr.x + sr.w - 14 - detIdx * 10);
        const bxCands = buildOffsetCands(rawX, 8, 16);
        const bx =
          bxCands.find((cx) => !overlapsSlot(usedDetourLanes[stageIdx], cx, gy, towardEnd, 6) && validBestXAt(gy, cx)) ??
          bxCands.find((cx) => validBestXAt(gy, cx)) ??
          bxCands[0];
        const gapClear = !overlapsSlot(usedDetourGaps[stageIdx], gy, Math.min(pStart.x, bx), Math.max(pStart.x, bx), 6);
        const laneClear = !overlapsSlot(usedDetourLanes[stageIdx], bx, Math.min(gy, towardEnd), Math.max(gy, towardEnd), 6);
        if (gapClear && laneClear) {
          chosenGapY = gy;
          chosenBestX = bx;
          break;
        }
        const sa = Math.min(pStart.x, bx);
        const sb = Math.max(pStart.x, bx);
        const sepDist = usedDetourGaps[stageIdx].reduce(
          (best, s) => (spansOverlap(s.a, s.b, sa, sb) ? Math.min(best, Math.abs(s.pos - gy)) : best),
          999,
        );
        if (!fallbackPair || sepDist > fallbackPair.minSepDist) {
          fallbackPair = { gy, bx, minSepDist: sepDist };
        }
      }
      const gapY = chosenGapY ?? fallbackPair?.gy ?? round4(baseGapY);
      const bestX = chosenBestX ?? fallbackPair?.bx ?? round4(pStart.x < sr.x + sr.w / 2 ? sr.x + 14 + detIdx * 10 : sr.x + sr.w - 14 - detIdx * 10);
      usedDetourGaps[stageIdx].push({ pos: gapY, a: Math.min(pStart.x, bestX), b: Math.max(pStart.x, bestX) });
      usedDetourLanes[stageIdx].push({ pos: bestX, a: Math.min(gapY, towardEnd), b: Math.max(gapY, towardEnd) });
      return { pts: [{ x: pStart.x, y: gapY }, { x: bestX, y: gapY }], laneCoord: bestX };
    }
    const seg: Seg = { x1: pStart.x, y1: pStart.y, x2: towardEnd, y2: pStart.y };
    const blockers = siblings.filter((s) => segIntersectsRect(seg, s, 6));
    if (!blockers.length) return { pts: [], laneCoord: pStart.y };
    const detIdx = stageDetourCounter[stageIdx]++;
    const goRight = towardEnd > node.cx;
    const inGutter =
      (grid.internalDir === "LR" && goRight && slIdx + 1 < grid.slices.length) ||
      (grid.internalDir === "LR" && !goRight && slIdx > 0);
    const baseGapX =
      grid.internalDir === "LR" && goRight && slIdx + 1 < grid.slices.length
        ? round4((Math.max(...grid.slices[slIdx].map((x) => x.x + x.w)) + Math.min(...grid.slices[slIdx + 1].map((x) => x.x))) / 2)
        : grid.internalDir === "LR" && !goRight && slIdx > 0
          ? round4((Math.max(...grid.slices[slIdx - 1].map((x) => x.x + x.w)) + Math.min(...grid.slices[slIdx].map((x) => x.x))) / 2)
          : round4(pStart.x + (goRight ? 12 : -12));
    const validGapX = (gx: number) =>
      (inGutter || (goRight ? gx >= pStart.x + 4 : gx <= pStart.x - 4)) &&
      !siblings.some((s) => segIntersectsRect({ x1: pStart.x, y1: pStart.y, x2: gx, y2: pStart.y }, s, 4));
    const sr = stageRects[stageIdx];
    const candidates = [sr.y + innerPadTop - 6, sr.y + sr.h - 12 - detIdx * 10];
    for (const b of blockers) {
      candidates.push(b.y - 14, b.y + b.h + 14);
    }
    const sortedBlockers = [...siblings]
      .filter((s) => Math.min(s.x + s.w, Math.max(pStart.x, towardEnd)) > Math.max(s.x, Math.min(pStart.x, towardEnd)))
      .sort((a, b) => a.y - b.y);
    for (let bi = 0; bi + 1 < sortedBlockers.length; bi++) {
      if (sortedBlockers[bi + 1].y - (sortedBlockers[bi].y + sortedBlockers[bi].h) >= 24) {
        candidates.push(round4((sortedBlockers[bi].y + sortedBlockers[bi].h + sortedBlockers[bi + 1].y) / 2));
      }
    }
    candidates.sort(
      (a, b) =>
        Math.abs(a - pStart.y) +
        (targetCross !== undefined ? Math.abs(a - targetCross) : 0) -
        (Math.abs(b - pStart.y) + (targetCross !== undefined ? Math.abs(b - targetCross) : 0)),
    );
    const validBestYAt = (gx: number, cy: number) =>
      !siblings.some(
        (s) =>
          segIntersectsRect({ x1: gx, y1: pStart.y, x2: gx, y2: cy }, s, 4) ||
          segIntersectsRect({ x1: gx, y1: cy, x2: towardEnd, y2: cy }, s, 4),
      );
    let chosenGapX: number | undefined;
    let chosenBestY: number | undefined;
    let fallbackColPair: { gx: number; by: number; minSepDist: number } | undefined;
    for (const gx of buildOffsetCands(baseGapX, 8, 16)) {
      if (!validGapX(gx)) continue;
      const rawY =
        candidates.find((cy) => !overlapsSlot(usedDetourLanes[stageIdx], cy, gx, towardEnd, 10) && validBestYAt(gx, cy)) ??
        candidates.find((cy) => validBestYAt(gx, cy)) ??
        round4(sr.y + sr.h - 12 - detIdx * 10);
      const byCands = buildOffsetCands(rawY, 8, 16);
      const by =
        byCands.find((cy) => !overlapsSlot(usedDetourLanes[stageIdx], cy, gx, towardEnd, 6) && validBestYAt(gx, cy)) ??
        byCands.find((cy) => validBestYAt(gx, cy)) ??
        byCands[0];
      const gapClear = !overlapsSlot(usedDetourGaps[stageIdx], gx, Math.min(pStart.y, by), Math.max(pStart.y, by), 6);
      const laneClear = !overlapsSlot(usedDetourLanes[stageIdx], by, Math.min(gx, towardEnd), Math.max(gx, towardEnd), 6);
      if (gapClear && laneClear) {
        chosenGapX = gx;
        chosenBestY = by;
        break;
      }
      const sa = Math.min(pStart.y, by);
      const sb = Math.max(pStart.y, by);
      const sepDist = usedDetourGaps[stageIdx].reduce(
        (best, s) => (spansOverlap(s.a, s.b, sa, sb) ? Math.min(best, Math.abs(s.pos - gx)) : best),
        999,
      );
      if (!fallbackColPair || sepDist > fallbackColPair.minSepDist) {
        fallbackColPair = { gx, by, minSepDist: sepDist };
      }
    }
    const gapX = chosenGapX ?? fallbackColPair?.gx ?? round4(baseGapX);
    const bestY = chosenBestY ?? fallbackColPair?.by ?? round4(sr.y + sr.h - 12 - detIdx * 10);
    usedDetourGaps[stageIdx].push({ pos: gapX, a: Math.min(pStart.y, bestY), b: Math.max(pStart.y, bestY) });
    usedDetourLanes[stageIdx].push({ pos: bestY, a: Math.min(gapX, towardEnd), b: Math.max(gapX, towardEnd) });
    return { pts: [{ x: gapX, y: pStart.y }, { x: gapX, y: bestY }], laneCoord: bestY };
  };

  // Unified physical strip counters for bus entry/exit stubs so lines never stack collinearly
  const corridorTopStubUsed = new Array(Math.max(0, stages.length - 1)).fill(0);
  const corridorBotStubUsed = new Array(Math.max(0, stages.length - 1)).fill(0);
  let outerTopStubUsed = 0;
  let outerBotStubUsed = 0;
  const colRightStubUsed = new Array(stages.length).fill(0);
  const colLeftStubUsed = new Array(stages.length).fill(0);

  // Route every edge cleanly
  const intraSkipCounter = new Array(stages.length).fill(0);
  const intraSkipLeftCounter = new Array(stages.length).fill(0);
  const intraSkipRightCounter = new Array(stages.length).fill(0);
  const routes: EdgeRoute[] = [];
  for (const ce of classEdges) {
    let pts: { x: number; y: number }[];
    if (ce.kind === "self") {
      const n = ce.u;
      const sxCands = [0.76, 0.84, 0.88, 0.68, 0.6, 0.24].map((f) =>
        round4(Math.min(n.x + n.w - 12, Math.max(n.x + 12, n.x + n.w * f))),
      );
      const sx = sxCands.find((cx) => portClearOnSide(n.id, "top", new Set(), cx)) ?? sxCands[0];
      const ryCands = [12, 20, 28, n.h - 12].map((off) =>
        round4(Math.min(n.y + n.h - 10, Math.max(n.y + 10, n.y + off))),
      );
      const ry = ryCands.find((cy) => portClearOnSide(n.id, "right", new Set(), cy)) ?? ryCands[0];
      const tx = round4(n.x + n.w * 0.88);
      const topY = round4(n.y - 22);
      pts = [
        { x: sx, y: n.y },
        { x: sx, y: topY },
        { x: tx + 14, y: topY },
        { x: tx + 14, y: ry },
        { x: n.x + n.w, y: ry },
      ];
    } else {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const su = stageOf.get(ce.u.id)!;
      const sv = stageOf.get(ce.v.id)!;

      if (ce.kind === "sameRankAdjacent") {
        const dir = stageGrids[su].internalDir;
        const slU = subSliceOf.get(ce.u.id)!;
        const slV = subSliceOf.get(ce.v.id)!;
        if (straightSnappedIds.has(ce.idx)) {
          pts = [pFrom, pTo];
        } else if (slU === slV) {
          if (dir === "LR" ? pFrom.x === pTo.x : pFrom.y === pTo.y) {
            pts = [pFrom, pTo];
          } else if (dir === "TD") {
            const midX = round4((pFrom.x + pTo.x) / 2);
            pts = [pFrom, { x: midX, y: pFrom.y }, { x: midX, y: pTo.y }, pTo];
          } else {
            const midY = round4((pFrom.y + pTo.y) / 2);
            pts = [pFrom, { x: pFrom.x, y: midY }, { x: pTo.x, y: midY }, pTo];
          }
        } else {
          const gPos = intraGutterTracks.get(ce.idx)!;
          if (dir === "LR") {
            pts = [pFrom, { x: gPos, y: pFrom.y }, { x: gPos, y: pTo.y }, pTo];
          } else {
            pts = [pFrom, { x: pFrom.x, y: gPos }, { x: pTo.x, y: gPos }, pTo];
          }
        }
      } else if (ce.kind === "sameRankNonAdjacent") {
        const sr = stageRects[su];
        const stageMaxBottom = Math.max(...stages[su].map((n) => n.y + n.h));
        const stageMaxRight = Math.max(...stages[su].map((n) => n.x + n.w));
        const stageMinLeft = Math.min(...stages[su].map((n) => n.x));
        if (isBands) {
          const track = intraSkipCounter[su]++;
          const laneY = round4(Math.min(sr.y + sr.h - 6, stageMaxBottom + 16 + track * intraTrackStep));
          const ex = clearStageExit(ce.u, pFrom, laneY, su, pTo.x);
          const en = clearStageExit(ce.v, pTo, laneY, sv, pFrom.x);
          pts = [
            pFrom,
            ...ex.pts,
            { x: ex.laneCoord, y: laneY },
            { x: en.laneCoord, y: laneY },
            ...[...en.pts].reverse(),
            pTo,
          ];
        } else if ((sameRankSkipSide.get(ce.idx) ?? "right") === "left") {
          const track = intraSkipLeftCounter[su]++;
          const laneX = round4(Math.max(sr.x + 8, stageMinLeft - 16 - track * intraTrackStep));
          const ex = clearStageExit(ce.u, pFrom, laneX, su, pTo.y);
          const en = clearStageExit(ce.v, pTo, laneX, sv, pFrom.y);
          pts = [
            pFrom,
            ...ex.pts,
            { x: laneX, y: ex.laneCoord },
            { x: laneX, y: en.laneCoord },
            ...[...en.pts].reverse(),
            pTo,
          ];
        } else {
          const track = intraSkipRightCounter[su]++;
          const laneX = round4(Math.min(sr.x + sr.w - 8, stageMaxRight + 16 + track * intraTrackStep));
          const ex = clearStageExit(ce.u, pFrom, laneX, su, pTo.y);
          const en = clearStageExit(ce.v, pTo, laneX, sv, pFrom.y);
          pts = [
            pFrom,
            ...ex.pts,
            { x: laneX, y: ex.laneCoord },
            { x: laneX, y: en.laneCoord },
            ...[...en.pts].reverse(),
            pTo,
          ];
        }
      } else if (ce.kind === "adjacent") {
        if (straightSnappedIds.has(ce.idx)) {
          pts = [pFrom, pTo];
        } else {
          const track = corridorTracks.get(ce.idx)!;
          const ex = clearStageExit(ce.u, pFrom, track, su, isBands ? pTo.x : pTo.y);
          const en = clearStageExit(ce.v, pTo, track, sv, isBands ? pFrom.x : pFrom.y);
          if (isBands) {
            pts = [
              pFrom,
              ...ex.pts,
              { x: ex.laneCoord, y: track },
              { x: en.laneCoord, y: track },
              ...[...en.pts].reverse(),
              pTo,
            ];
          } else {
            pts = [
              pFrom,
              ...ex.pts,
              { x: track, y: ex.laneCoord },
              { x: track, y: en.laneCoord },
              ...[...en.pts].reverse(),
              pTo,
            ];
          }
        }
      } else {
        // Multi-stage bypass bus through dedicated outer lanes + non-overlapping corridor strips
        const busCoord = busCoordMap.get(ce.idx)!;
        const srU = stageRects[su];
        const srV = stageRects[sv];
        if (isBands) {
          const fwd = sv > su;
          const allocBelow = (stIdx: number) => {
            if (stIdx < stages.length - 1) {
              const k = corridorTopStubUsed[stIdx]++;
              return round4(stageRects[stIdx].y + stageRects[stIdx].h + 12 + k * 14);
            }
            const k = outerBotStubUsed++;
            return round4(stageRects[stIdx].y + stageRects[stIdx].h + 12 + k * 14);
          };
          const allocAbove = (stIdx: number) => {
            if (stIdx > 0) {
              const k = corridorBotStubUsed[stIdx - 1]++;
              return round4(stageRects[stIdx].y - 12 - k * 14);
            }
            const k = outerTopStubUsed++;
            return round4(stageRects[stIdx].y - 12 - k * 14);
          };
          const yOut = fwd ? allocBelow(su) : allocAbove(su);
          const yIn = fwd ? allocAbove(sv) : allocBelow(sv);
          const ex = clearStageExit(ce.u, pFrom, yOut, su, busCoord);
          const en = clearStageExit(ce.v, pTo, yIn, sv, busCoord);
          pts = [
            pFrom,
            ...ex.pts,
            { x: ex.laneCoord, y: yOut },
            { x: busCoord, y: yOut },
            { x: busCoord, y: yIn },
            { x: en.laneCoord, y: yIn },
            ...[...en.pts].reverse(),
            pTo,
          ];
        } else {
          const sibU = stages[su].filter((s) => s.id !== ce.u.id);
          const sibV = stages[sv].filter((s) => s.id !== ce.v.id);
          const uBlocked = sibU.some((s) => segIntersectsRect({ x1: pFrom.x, y1: pFrom.y, x2: pFrom.x, y2: busCoord }, s, 6));
          const vBlocked = sibV.some((s) => segIntersectsRect({ x1: pTo.x, y1: pTo.y, x2: pTo.x, y2: busCoord }, s, 6));
          const outStub = uBlocked ? colRightStubUsed[su]++ : 0;
          const inStub = vBlocked ? colLeftStubUsed[sv]++ : 0;
          const xU = uBlocked ? round4(srU.x + srU.w + 12 + outStub * 14) : pFrom.x;
          const xV = vBlocked ? round4(srV.x - 12 - inStub * 14) : pTo.x;
          const stepOutY = fwdDirY(pFrom.y, busCoord, uBlocked, outStub);
          const stepInY = fwdDirY(pTo.y, busCoord, vBlocked, inStub);
          pts = [
            pFrom,
            ...(uBlocked ? [{ x: pFrom.x, y: stepOutY }, { x: xU, y: stepOutY }] : []),
            { x: xU, y: busCoord },
            { x: xV, y: busCoord },
            ...(vBlocked ? [{ x: xV, y: stepInY }, { x: pTo.x, y: stepInY }] : []),
            pTo,
          ];
        }
      }
    }
    const segs = segmentsOf(pts);
    routes.push({
      ce,
      edge: ce.edge,
      shortLabel: ce.shortLabel,
      labelText: ce.labelText,
      pillLines: ce.pillLines,
      badgeList: ce.badgeList,
      pts,
      pathD: "",
      segments: segs,
    });
  }

  routes.sort((a, b) => a.ce.idx - b.ce.idx);
  for (const r of routes) {
    const pathLen = r.segments.reduce((s, seg) => s + Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1), 0);
    r.ce.isLongEdge = r.ce.kind === "bus" && pathLen >= 380;
    if (r.ce.isLongEdge && r.shortLabel && !r.badgeList.length) {
      r.ce.pillW = ceil4(r.ce.pillW + 12);
    }
  }

  return finalizeAndEmitSectionSvg({
    section,
    sectionIndex,
    slugPrefix,
    options,
    dir: "LR",
    busAxis: isBands ? "x" : "y",
    density,
    edgeStyle,
    allNodes,
    zoneFrames,
    maxZoneDepth: 0,
    routes,
    portCoord,
    marginX,
    marginTop,
  });
}

function fwdDirY(y: number, targetY: number, blocked: boolean, stubIdx = 0): number {
  if (!blocked) return y;
  return round4(y + (targetY < y ? -10 - stubIdx * 10 : 10 + stubIdx * 10));
}

