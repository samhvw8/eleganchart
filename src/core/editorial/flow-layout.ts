import type { EdgeStyle, LayoutDensity, LayoutMode, ThemeProfile } from "../profiles.ts";
import { buildBandedSectionSvg } from "./banded-layout.ts";
import { finalizeAndEmitSectionSvg } from "./emit-svg.ts";
import {
  assignRanks,
  ceil4,
  computeZoneOrder,
  formatEdgeParts,
  mergeParallelEdges,
  nodeSize,
  orderRanks,
  rectsOverlap,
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

export function buildSectionSvg(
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
  if (options?.layout === "bands" || options?.layout === "columns") {
    return buildBandedSectionSvg(section, sectionIndex, slugPrefix, options);
  }
  const density: LayoutDensity = options?.density ?? "balanced";
  const edgeStyle: EdgeStyle = options?.edgeStyle ?? "rounded";
  const dir = section.direction;
  const mergedEdges = mergeParallelEdges(section.edges);
  const ranks = assignRanks(section.nodes, mergedEdges, dir);

  const nodeMap = new Map<string, LayoutNode>();
  const leftPortsCount = new Map<string, number>();
  const rightPortsCount = new Map<string, number>();
  const topPortsCount = new Map<string, number>();
  const bottomPortsCount = new Map<string, number>();
  const bumpSide = (m: Map<string, number>, id: string) => m.set(id, (m.get(id) ?? 0) + 1);

  for (const n of section.nodes) {
    if (n.start) {
      bumpSide(dir === "LR" ? leftPortsCount : topPortsCount, n.id);
    }
  }
  for (const e of mergedEdges) {
    if (e.from === e.to) continue;
    const rf = ranks.get(e.from) ?? 0;
    const rt = ranks.get(e.to) ?? 0;
    if (rf === rt) {
      if (dir === "LR") {
        bumpSide(bottomPortsCount, e.from);
        bumpSide(topPortsCount, e.to);
      } else {
        bumpSide(rightPortsCount, e.from);
        bumpSide(leftPortsCount, e.to);
      }
      continue;
    }
    const fwd = rt > rf;
    if (dir === "LR") {
      bumpSide(fwd ? rightPortsCount : leftPortsCount, e.from);
      bumpSide(fwd ? leftPortsCount : rightPortsCount, e.to);
    } else {
      bumpSide(fwd ? bottomPortsCount : topPortsCount, e.from);
      bumpSide(fwd ? topPortsCount : bottomPortsCount, e.to);
    }
  }

  for (const n of section.nodes) {
    const lrMax = Math.max(leftPortsCount.get(n.id) ?? 0, rightPortsCount.get(n.id) ?? 0);
    const tbMax = Math.max(topPortsCount.get(n.id) ?? 0, bottomPortsCount.get(n.id) ?? 0);
    const isHealthyPhase =
      Boolean(n.phaseColor) &&
      (n.tone === undefined || n.tone === "default" || n.tone === "muted");
    const sized = nodeSize(n, dir, lrMax, tbMax, isHealthyPhase, density);
    nodeMap.set(n.id, {
      ...n,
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

  const maxRank = Math.max(0, ...[...nodeMap.values()].map((n) => n.rank));
  const byRank: LayoutNode[][] = Array.from({ length: maxRank + 1 }, () => []);
  for (const n of nodeMap.values()) byRank[n.rank].push(n);

  const zonePartsOf = (z?: string): string[] =>
    z ? z.split(" / ").map((s) => s.trim()).filter(Boolean) : [];

  // Build hierarchical tree-DFS order so nested C4 boundaries stay contiguous across every rank
  type ZoneTreeNode = { children: Map<string, ZoneTreeNode>; fullPath?: string };
  const zoneTreeRoot: ZoneTreeNode = { children: new Map() };
  const distinctZonedPaths = new Set<string>();
  let maxZoneDepth = 0;
  for (const n of section.nodes) {
    const parts = zonePartsOf(n.zone);
    if (!parts.length) continue;
    distinctZonedPaths.add(parts.join(" / "));
    maxZoneDepth = Math.max(maxZoneDepth, parts.length);
    let cur = zoneTreeRoot;
    for (let pi = 0; pi < parts.length; pi++) {
      const part = parts[pi];
      let next = cur.children.get(part);
      if (!next) {
        next = { children: new Map() };
        cur.children.set(part, next);
      }
      cur = next;
    }
    cur.fullPath = parts.join(" / ");
  }

  const zoneOrder = new Map<string, number>();
  const walkZoneTree = (node: ZoneTreeNode) => {
    if (node.fullPath && !zoneOrder.has(node.fullPath)) {
      zoneOrder.set(node.fullPath, zoneOrder.size);
    }
    for (const child of node.children.values()) {
      walkZoneTree(child);
    }
  };
  walkZoneTree(zoneTreeRoot);
  zoneOrder.set("", zoneOrder.size);

  // Normalize stored n.zone strings identically to " / "-joined paths
  for (const n of nodeMap.values()) {
    const parts = zonePartsOf(n.zone);
    n.zone = parts.length ? parts.join(" / ") : undefined;
  }

  orderRanks(byRank, mergedEdges, zoneOrder);

  // Pair reciprocal edges (u->v and v->u) so they travel in clean parallel tracks
  const pairIndexMap = new Map<string, number>();
  for (const e of mergedEdges) {
    if (e.from === e.to) continue;
    const rev = mergedEdges.find((other) => other.from === e.to && other.to === e.from);
    if (rev) {
      const pairKey = [e.from, e.to].sort().join("\0");
      if (!pairIndexMap.has(pairKey)) pairIndexMap.set(pairKey, pairIndexMap.size);
    }
  }

  // Classify every merged edge
  const classEdges: ClassEdge[] = [];
  for (let idx = 0; idx < mergedEdges.length; idx++) {
    const edge = mergedEdges[idx];
    const u = nodeMap.get(edge.from);
    const v = nodeMap.get(edge.to);
    if (!u || !v) continue;

    const parts = formatEdgeParts(edge.label, edge.badges);

    let kind: EdgeKind;
    if (u.id === v.id) {
      kind = "self";
    } else if (u.rank === v.rank) {
      kind = Math.abs(u.order - v.order) === 1 ? "sameRankAdjacent" : "sameRankNonAdjacent";
    } else if (Math.abs(v.rank - u.rank) === 1) {
      kind = "adjacent";
    } else {
      kind = "bus";
    }

    const pairOrder = u.id < v.id ? 0 : 1;
    classEdges.push({
      idx,
      edge,
      u,
      v,
      kind,
      shortLabel: parts.shortLabel,
      labelText: parts.labelText,
      badgeList: parts.badgeList,
      pillW: parts.pillW,
      pillH: parts.pillH,
      minR: Math.min(u.rank, v.rank),
      maxR: Math.max(u.rank, v.rank),
      pairOrder,
    });
  }

  // Phase 1: Cross-axis placement (y/cy in LR, x/cx in TD) so actual vertical/horizontal coordinates
  // inform bus-side assignment, direct vertical bus exits, 1-bend L-edge port selection, and gutter sizes.
  const hasZones = [...nodeMap.values()].some((n) => n.zone);
  const useBandZones = hasZones && (distinctZonedPaths.size >= 2 || maxZoneDepth >= 2);
  const zonePadX = density === "compact" ? 10 : density === "spacious" ? 22 : 18;
  const zonePadTop = density === "compact" ? 28 : density === "spacious" ? 40 : 34;
  const zonePadBottom = density === "compact" ? 10 : density === "spacious" ? 22 : 18;
  const zoneWallGap = density === "compact" ? 8 : density === "spacious" ? 24 : 16;

  // Compute exact rank span of every zone prefix for per-gutter wall sizing & 2D interval packing
  const prefixRankSpan = new Map<string, { minR: number; maxR: number; parts: string[] }>();
  if (useBandZones) {
    for (const n of nodeMap.values()) {
      const parts = zonePartsOf(n.zone);
      for (let d = 1; d <= parts.length; d++) {
        const pk = parts.slice(0, d).join(" / ");
        const cur = prefixRankSpan.get(pk);
        if (!cur) {
          prefixRankSpan.set(pk, { minR: n.rank, maxR: n.rank, parts: parts.slice(0, d) });
        } else {
          cur.minR = Math.min(cur.minR, n.rank);
          cur.maxR = Math.max(cur.maxR, n.rank);
        }
      }
    }
  }

  const hasDirectSameAdj = (a: LayoutNode, b: LayoutNode) =>
    classEdges.some(
      (ce) =>
        ce.kind === "sameRankAdjacent" &&
        ((ce.u.id === a.id && ce.v.id === b.id) || (ce.u.id === b.id && ce.v.id === a.id)),
    );

  const selfLoopCount = classEdges.filter((ce) => ce.kind === "self").length;
  const selfLoopNodesSet = new Set(classEdges.filter((ce) => ce.kind === "self").map((ce) => ce.u.id));

  const lrSameEdgeGap = density === "compact" ? 50 : density === "spacious" ? 76 : 68;
  const lrNodeGap = density === "compact" ? 24 : density === "spacious" ? 50 : 40;
  const lrZonedSameEdgeGap = density === "compact" ? 46 : density === "spacious" ? 68 : 58;
  const lrZonedNodeGap = density === "compact" ? 20 : density === "spacious" ? 40 : 32;
  const lrZoneSep = density === "compact" ? 16 : density === "spacious" ? 34 : 28;
  const tdSameEdgeGap = density === "compact" ? 100 : density === "spacious" ? 156 : 140;
  const tdNodeGap = density === "compact" ? 24 : density === "spacious" ? 50 : 40;
  const tdZonedSameEdgeGap = density === "compact" ? 92 : density === "spacious" ? 136 : 120;
  const tdZonedNodeGap = density === "compact" ? 20 : density === "spacious" ? 44 : 34;
  const tdZoneSep = density === "compact" ? 18 : density === "spacious" ? 40 : 32;
  const trackGapLR = density === "compact" ? 10 : density === "spacious" ? 24 : 16;
  const trackGapTD = density === "compact" ? 14 : density === "spacious" ? 26 : 18;

  if (useBandZones) {
    const isRankInsideZones = (r: number) =>
      [...prefixRankSpan.values()].some((sp) => sp.minR <= r && r <= sp.maxR);

    const memberSpanLR = (members: LayoutNode[], sameGap: number, normalGap: number) => {
      let sum = 0;
      for (let i = 0; i < members.length; i++) {
        const selfGap = selfLoopNodesSet.has(members[i].id) ? 64 : 0;
        if (i > 0) sum += Math.max(hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap, selfGap);
        else if (selfGap) sum += 56;
        sum += members[i].h;
      }
      return sum;
    };

    const placeMembersCrossLR = (members: LayoutNode[], topY: number, sameGap: number, normalGap: number) => {
      let y = topY;
      for (let i = 0; i < members.length; i++) {
        const selfGap = selfLoopNodesSet.has(members[i].id) ? 64 : 0;
        if (i > 0) y += Math.max(hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap, selfGap);
        else if (selfGap) y += 56;
        const n = members[i];
        n.y = y;
        n.cy = n.y + round4(n.h / 2);
        y += n.h;
      }
    };

    const memberSpanTD = (members: LayoutNode[], sameGap: number, normalGap: number) => {
      let sum = 0;
      for (let i = 0; i < members.length; i++) {
        if (i > 0) sum += hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap;
        sum += members[i].w;
      }
      return sum;
    };

    const placeMembersCrossTD = (members: LayoutNode[], leftX: number, sameGap: number, normalGap: number) => {
      let x = leftX;
      for (let i = 0; i < members.length; i++) {
        if (i > 0) x += hasDirectSameAdj(members[i - 1], members[i]) ? sameGap : normalGap;
        const n = members[i];
        n.x = x;
        n.cx = n.x + round4(n.w / 2);
        x += n.w;
      }
    };

    type ZonePackTrack = { lastMaxR: number; items: ZonePackItem[]; size: number };
    type ZonePackItem =
      | {
          kind: "zone";
          fullPath: string;
          minR: number;
          maxR: number;
          orderKey: number;
          tracks: ZonePackTrack[];
          leafMembersByRank?: Map<number, LayoutNode[]>;
          leafSpan?: number;
          outerSize: number;
          trackPos: number;
          trackSize: number;
        }
      | {
          kind: "direct";
          rank: number;
          members: LayoutNode[];
          minR: number;
          maxR: number;
          orderKey: number;
          outerSize: number;
          trackPos: number;
          trackSize: number;
        };

    const packIntoTracks = (items: ZonePackItem[], gap: number): { tracks: ZonePackTrack[]; innerSize: number } => {
      const sorted = [...items].sort((a, b) => a.minR - b.minR || a.maxR - b.maxR || a.orderKey - b.orderKey);
      const tracks: ZonePackTrack[] = [];
      for (const it of sorted) {
        let chosen = tracks.find((t) => it.minR > t.lastMaxR);
        if (!chosen) {
          chosen = { lastMaxR: -1, items: [], size: 0 };
          tracks.push(chosen);
        }
        chosen.items.push(it);
        chosen.lastMaxR = Math.max(chosen.lastMaxR, it.maxR);
        chosen.size = Math.max(chosen.size, it.outerSize);
      }
      const innerSize = tracks.reduce((s, t) => s + t.size, 0) + Math.max(0, tracks.length - 1) * gap;
      return { tracks, innerSize };
    };

    const axisAxisDir = dir === "LR";
    const trackGap = axisAxisDir ? trackGapLR : trackGapTD;
    const padStart = axisAxisDir ? zonePadTop : zonePadX;
    const padEnd = axisAxisDir ? zonePadBottom : zonePadX;

    const buildZonePackNode = (pk: string): ZonePackItem => {
      const depth = zonePartsOf(pk).length;
      const childPrefixes = [...prefixRankSpan.entries()]
        .filter(([, sp]) => sp.parts.length === depth + 1 && sp.parts.slice(0, depth).join(" / ") === pk)
        .map(([ck]) => ck);
      const span = prefixRankSpan.get(pk)!;

      if (!childPrefixes.length) {
        const leafMembersByRank = new Map<number, LayoutNode[]>();
        let leafSpan = axisAxisDir ? 48 : 132;
        for (let r = span.minR; r <= span.maxR; r++) {
          const members = byRank[r].filter((n) => n.zone === pk);
          if (!members.length) continue;
          leafMembersByRank.set(r, members);
          const s = axisAxisDir
            ? memberSpanLR(members, lrZonedSameEdgeGap, lrZonedNodeGap)
            : memberSpanTD(members, tdZonedSameEdgeGap, tdZonedNodeGap);
          leafSpan = Math.max(leafSpan, s);
        }
        return {
          kind: "zone",
          fullPath: pk,
          minR: span.minR,
          maxR: span.maxR,
          orderKey: zoneOrder.get(pk) ?? 0,
          tracks: [],
          leafMembersByRank,
          leafSpan,
          outerSize: padStart + leafSpan + padEnd,
          trackPos: 0,
          trackSize: 0,
        };
      }

      const subItems: ZonePackItem[] = childPrefixes.map((ck) => buildZonePackNode(ck));
      for (let r = span.minR; r <= span.maxR; r++) {
        const directMembers = byRank[r].filter((n) => n.zone === pk);
        if (!directMembers.length) continue;
        const ds = axisAxisDir
          ? memberSpanLR(directMembers, lrZonedSameEdgeGap, lrZonedNodeGap)
          : memberSpanTD(directMembers, tdZonedSameEdgeGap, tdZonedNodeGap);
        subItems.push({
          kind: "direct",
          rank: r,
          members: directMembers,
          minR: r,
          maxR: r,
          orderKey: zoneOrder.get(pk) ?? 0,
          outerSize: ds,
          trackPos: 0,
          trackSize: 0,
        });
      }
      const { tracks, innerSize } = packIntoTracks(subItems, trackGap);
      return {
        kind: "zone",
        fullPath: pk,
        minR: span.minR,
        maxR: span.maxR,
        orderKey: zoneOrder.get(pk) ?? 0,
        tracks,
        outerSize: padStart + Math.max(axisAxisDir ? 48 : 132, innerSize) + padEnd,
        trackPos: 0,
        trackSize: 0,
      };
    };

    const topPrefixes = [...prefixRankSpan.entries()]
      .filter(([, sp]) => sp.parts.length === 1)
      .map(([pk]) => pk);
    const rootPack = packIntoTracks(
      topPrefixes.map((pk) => buildZonePackNode(pk)),
      trackGap,
    );

    const leafBands = new Map<string, { start: number; size: number }>();
    const directPlacements: Array<{ rank: number; members: LayoutNode[]; start: number; size: number }> = [];

    const assignPackCoords = (tracks: ZonePackTrack[], origin: number) => {
      let cur = origin;
      for (const tr of tracks) {
        for (const it of tr.items) {
          const itemStart = cur + ceil4((tr.size - it.outerSize) / 2);
          it.trackPos = itemStart;
          it.trackSize = it.outerSize;
          if (it.kind === "direct") {
            directPlacements.push({ rank: it.rank, members: it.members, start: itemStart, size: it.outerSize });
          } else if (it.leafMembersByRank) {
            leafBands.set(it.fullPath, { start: itemStart + padStart, size: it.leafSpan ?? it.outerSize - padStart - padEnd });
          } else {
            assignPackCoords(it.tracks, itemStart + padStart);
          }
        }
        cur += tr.size + trackGap;
      }
    };

    if (dir === "LR") {
      assignPackCoords(rootPack.tracks, 0);
      const zonedBottom = rootPack.innerSize;
      for (let r = 0; r <= maxRank; r++) {
        const list = byRank[r];
        const rankHasZoned = isRankInsideZones(r);
        for (const [zk, band] of leafBands) {
          const members = list.filter((n) => n.zone === zk);
          if (!members.length) continue;
          const totalH = memberSpanLR(members, lrZonedSameEdgeGap, lrZonedNodeGap);
          const y0 = ceil4(band.start + Math.max(0, (band.size - totalH) / 2));
          placeMembersCrossLR(members, y0, lrZonedSameEdgeGap, lrZonedNodeGap);
        }
        for (const dp of directPlacements) {
          if (dp.rank !== r) continue;
          placeMembersCrossLR(dp.members, dp.start, lrZonedSameEdgeGap, lrZonedNodeGap);
        }
        const unzoned = list.filter((n) => !n.zone);
        if (unzoned.length) {
          const totalH = memberSpanLR(unzoned, lrSameEdgeGap, lrNodeGap);
          const y0 = rankHasZoned
            ? ceil4(zonedBottom + (density === "compact" ? 30 : 48))
            : ceil4(Math.max(0, (zonedBottom - totalH) / 2));
          placeMembersCrossLR(unzoned, y0, lrSameEdgeGap, lrNodeGap);
        }
      }
    } else {
      assignPackCoords(rootPack.tracks, 0);
      const zonedRight = rootPack.innerSize;
      for (let r = 0; r <= maxRank; r++) {
        const list = byRank[r];
        const rankHasZoned = isRankInsideZones(r);
        for (const [zk, band] of leafBands) {
          const members = list.filter((n) => n.zone === zk);
          if (!members.length) continue;
          const totalW = memberSpanTD(members, tdZonedSameEdgeGap, tdZonedNodeGap);
          const x0 = ceil4(band.start + Math.max(0, (band.size - totalW) / 2));
          placeMembersCrossTD(members, x0, tdZonedSameEdgeGap, tdZonedNodeGap);
        }
        for (const dp of directPlacements) {
          if (dp.rank !== r) continue;
          placeMembersCrossTD(dp.members, dp.start, tdZonedSameEdgeGap, tdZonedNodeGap);
        }
        const unzoned = list.filter((n) => !n.zone);
        if (unzoned.length) {
          const totalW = memberSpanTD(unzoned, tdSameEdgeGap, tdNodeGap);
          const x0 = rankHasZoned
            ? ceil4(zonedRight + (density === "compact" ? 28 : 40))
            : ceil4(Math.max(0, (zonedRight - totalW) / 2));
          placeMembersCrossTD(unzoned, x0, tdSameEdgeGap, tdNodeGap);
        }
      }
    }
  } else if (dir === "LR") {
    const rankHeights: number[] = byRank.map((list) => {
      let total = 0;
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? lrZoneSep : 0;
          total += (sameEdge ? lrSameEdgeGap : lrNodeGap) + extraZone;
        }
        total += list[i].h;
      }
      return total;
    });
    const maxColH = Math.max(88, ...rankHeights);

    for (let r = 0; r <= maxRank; r++) {
      const list = byRank[r];
      let y = ceil4(Math.max(0, (maxColH - rankHeights[r]) / 2));
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? lrZoneSep : 0;
          y += (sameEdge ? lrSameEdgeGap : lrNodeGap) + extraZone;
        }
        const n = list[i];
        n.y = y;
        n.cy = n.y + round4(n.h / 2);
        y += n.h;
      }
    }

    // Balanced vertical alignment pass: gently center sparse ranks toward their peers
    if (!hasZones) {
      for (let vPass = 0; vPass < 2; vPass++) {
        for (let r = 0; r <= maxRank; r++) {
          const list = byRank[r];
          if (list.length !== 1) continue;
          const n = list[0];
          const peers = mergedEdges
            .filter((e) => (e.from === n.id || e.to === n.id) && e.from !== e.to)
            .map((e) => nodeMap.get(e.from === n.id ? e.to : e.from)!)
            .filter((p) => p && p.rank !== n.rank);
          if (!peers.length) continue;
          let wSum = 0;
          let cySum = 0;
          for (const p of peers) {
            const w = Math.abs(p.rank - n.rank) === 1 ? 2 : 1;
            wSum += w;
            cySum += p.cy * w;
          }
          const targetCy = round4(cySum / wSum);
          const clampedCy = Math.max(round4(n.h / 2), Math.min(maxColH - round4(n.h / 2), targetCy));
          n.cy = clampedCy;
          n.y = clampedCy - round4(n.h / 2);
        }
      }
    }
  } else {
    const rankWidths: number[] = byRank.map((list) => {
      let total = 0;
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? tdZoneSep : 0;
          total += (sameEdge ? tdSameEdgeGap : tdNodeGap) + extraZone;
        }
        total += list[i].w;
      }
      return total;
    });
    const maxRowW = Math.max(260, ...rankWidths);

    for (let r = 0; r <= maxRank; r++) {
      const list = byRank[r];
      let x = ceil4(Math.max(0, (maxRowW - rankWidths[r]) / 2));
      for (let i = 0; i < list.length; i++) {
        if (i > 0) {
          const sameEdge = hasDirectSameAdj(list[i - 1], list[i]);
          const extraZone = list[i].zone !== list[i - 1].zone ? tdZoneSep : 0;
          x += (sameEdge ? tdSameEdgeGap : tdNodeGap) + extraZone;
        }
        const n = list[i];
        n.x = x;
        n.cx = n.x + round4(n.w / 2);
        x += n.w;
      }
    }
  }

  // Geometric normalized cross-axis position after Phase 1 placement
  const crossNodes = [...nodeMap.values()];
  const crossMin =
    dir === "LR" ? Math.min(...crossNodes.map((n) => n.y)) : Math.min(...crossNodes.map((n) => n.x));
  const crossMax =
    dir === "LR"
      ? Math.max(...crossNodes.map((n) => n.y + n.h))
      : Math.max(...crossNodes.map((n) => n.x + n.w));
  const normCrossPos = (n: LayoutNode) =>
    ((dir === "LR" ? n.cy : n.cx) - crossMin) / Math.max(1, crossMax - crossMin);

  // Assign outer bus sides geometrically by actual cross-axis position, keeping reciprocal pairs together
  const busPairSide = new Map<string, Side>();
  const busEdges = classEdges.filter((ce) => ce.kind === "bus");
  const sideCounts: Record<Side, number> = { top: 0, bottom: 0, left: 0, right: 0 };
  for (const ce of busEdges) {
    const pairKey = [ce.u.id, ce.v.id].sort().join("\0");
    let side = busPairSide.get(pairKey);
    if (!side) {
      const posAvg = (normCrossPos(ce.u) + normCrossPos(ce.v)) / 2;
      if (dir === "LR") {
        if (posAvg < 0.48) side = "top";
        else if (posAvg > 0.52) side = "bottom";
        else side = sideCounts.top <= sideCounts.bottom ? "top" : "bottom";
      } else {
        if (posAvg < 0.48) side = "left";
        else if (posAvg > 0.52) side = "right";
        else side = sideCounts.right <= sideCounts.left ? "right" : "left";
      }
      busPairSide.set(pairKey, side);
    }
    ce.busSide = side;
    sideCounts[side]++;
  }

  busEdges.sort((a, b) => {
    const spanA = a.maxR - a.minR;
    const spanB = b.maxR - b.minR;
    if (spanA !== spanB) return spanA - spanB;
    if ((a.pairOrder ?? 0) !== (b.pairOrder ?? 0)) return (b.pairOrder ?? 0) - (a.pairOrder ?? 0);
    return a.idx - b.idx;
  });

  const assignedBySide: Record<Side, ClassEdge[]> = { top: [], bottom: [], left: [], right: [] };
  const busMaxTracks: Record<Side, number> = { top: 0, bottom: 0, left: 0, right: 0 };
  const spansOverlap = (a: ClassEdge, b: ClassEdge) => a.minR <= b.maxR && b.minR <= a.maxR;

  const selfLoopNodes = selfLoopNodesSet;
  const selfLoopBothSidesTop = new Set<string>();
  if (dir === "LR") {
    for (const nodeId of selfLoopNodes) {
      let hasLeft = false;
      let hasRight = false;
      for (const ce of busEdges) {
        if ((ce.busSide ?? "top") !== "top") continue;
        if (ce.u.id === nodeId) {
          if (ce.v.rank < ce.u.rank) hasLeft = true;
          else if (ce.v.rank > ce.u.rank) hasRight = true;
        } else if (ce.v.id === nodeId) {
          if (ce.u.rank < ce.v.rank) hasLeft = true;
          else if (ce.u.rank > ce.v.rank) hasRight = true;
        }
      }
      if (hasLeft && hasRight) selfLoopBothSidesTop.add(nodeId);
    }
  }

  const hasZoneOpeningAt = (node: LayoutNode): boolean => {
    if (!node.zone || !prefixRankSpan.size) return false;
    const parts = zonePartsOf(node.zone);
    for (let d = 1; d <= parts.length; d++) {
      const sp = prefixRankSpan.get(parts.slice(0, d).join(" / "));
      if (sp && sp.minR === node.rank) return true;
    }
    return false;
  };

  // Allow direct orthogonal bus connections on topmost/bottommost (or leftmost/rightmost) nodes,
  // including zoned nodes except top exits right under a zone-opening header title.
  const canDirectBus = (node: LayoutNode, side: Side): boolean => {
    const col = byRank[node.rank];
    if (dir === "LR") {
      if (side === "top") {
        return (
          !col.some((o) => o.id !== node.id && o.y < node.y) &&
          !selfLoopBothSidesTop.has(node.id) &&
          !hasZoneOpeningAt(node)
        );
      }
      if (side === "bottom") {
        return !col.some((o) => o.id !== node.id && o.y + o.h > node.y + node.h);
      }
      return false;
    }
    if (side === "left") return !col.some((o) => o.id !== node.id && o.x < node.x);
    if (side === "right") return !col.some((o) => o.id !== node.id && o.x + o.w > node.x + node.w);
    return false;
  };

  const directBusSides = new Set<string>();
  const enableBusPalette = busEdges.length >= 3;
  const preferredBusColor = (ce: ClassEdge): number => {
    if (ce.u.tone === "closed") return 5;
    if (ce.u.tone === "warn") return 3;
    switch (ce.u.phaseColor) {
      case "blue":
        return 0;
      case "teal":
        return 1;
      case "purple":
        return 2;
      case "orange":
      case "tan":
      case "yellow":
        return 3;
      case "pink":
        return 4;
      default:
        return 0;
    }
  };
  for (const ce of busEdges) {
    const side = ce.busSide ?? (dir === "LR" ? "top" : "right");
    let maxOverlapTrack = -1;
    const usedColors = new Set<number>();
    for (const prev of assignedBySide[side]) {
      if (spansOverlap(ce, prev)) {
        maxOverlapTrack = Math.max(maxOverlapTrack, prev.busTrack ?? 0);
        if (prev.busColorIdx !== undefined) usedColors.add(prev.busColorIdx);
      }
    }
    ce.busTrack = maxOverlapTrack + 1;
    if (enableBusPalette && (ce.edge.tone ?? "muted") === "muted") {
      const pref = preferredBusColor(ce);
      if (!usedColors.has(pref)) {
        ce.busColorIdx = pref;
      } else {
        let picked: number | undefined;
        for (let ci = 0; ci < 6; ci++) {
          if (!usedColors.has(ci)) {
            picked = ci;
            break;
          }
        }
        ce.busColorIdx = picked ?? (assignedBySide[side].length % 6);
      }
    }
    ce.busDirectFrom = canDirectBus(ce.u, side);
    ce.busDirectTo = canDirectBus(ce.v, side);
    if (ce.busDirectFrom) directBusSides.add(`${ce.u.id}:${side}`);
    if (ce.busDirectTo) directBusSides.add(`${ce.v.id}:${side}`);
    assignedBySide[side].push(ce);
    busMaxTracks[side] = Math.max(busMaxTracks[side], ce.busTrack + 1);
  }

  // Detect steep cross-track adjacent edges that can cleanly use a 1-bend L-connector (top/bottom in LR, left/right in TD)
  const sameRankUsedSides = new Set<string>();
  for (const ce of classEdges) {
    if (ce.kind !== "sameRankAdjacent") continue;
    if (dir === "LR") {
      const uAbove = ce.u.y < ce.v.y;
      sameRankUsedSides.add(`${ce.u.id}:${uAbove ? "bottom" : "top"}`);
      sameRankUsedSides.add(`${ce.v.id}:${uAbove ? "top" : "bottom"}`);
    } else {
      const uLeft = ce.u.x < ce.v.x;
      sameRankUsedSides.add(`${ce.u.id}:${uLeft ? "right" : "left"}`);
      sameRankUsedSides.add(`${ce.v.id}:${uLeft ? "left" : "right"}`);
    }
  }
  const lEdgeClaims = new Map<string, number>();
  const claimLEdgeSide = (id: string, side: Side) => {
    const k = `${id}:${side}`;
    lEdgeClaims.set(k, (lEdgeClaims.get(k) ?? 0) + 1);
  };
  const sideFreeForLEdge = (node: LayoutNode, side: Side): boolean => {
    if (side === "top" && selfLoopNodes.has(node.id)) return false;
    if (directBusSides.has(`${node.id}:${side}`)) return false;
    if (sameRankUsedSides.has(`${node.id}:${side}`)) return false;
    if (side === "top" && hasZoneOpeningAt(node)) return false;
    return (lEdgeClaims.get(`${node.id}:${side}`) ?? 0) < 2;
  };
  const columnVerticallyClear = (rank: number, yA: number, yB: number, skipA: string, skipB: string): boolean => {
    const lo = Math.min(yA, yB);
    const hi = Math.max(yA, yB);
    return !byRank[rank].some(
      (o) => o.id !== skipA && o.id !== skipB && o.y - 8 < hi && o.y + o.h + 8 > lo,
    );
  };
  const columnHorizontallyClear = (rank: number, xA: number, xB: number, skipA: string, skipB: string): boolean => {
    const lo = Math.min(xA, xB);
    const hi = Math.max(xA, xB);
    return !byRank[rank].some(
      (o) => o.id !== skipA && o.id !== skipB && o.x - 8 < hi && o.x + o.w + 8 > lo,
    );
  };

  for (const ce of classEdges) {
    if (ce.kind !== "adjacent") continue;
    if (dir === "LR") {
      if (Math.abs(ce.v.cy - ce.u.cy) < (ce.u.h + ce.v.h) / 2 + 24) continue;
      const targetSideFrom: Side = ce.v.cy > ce.u.cy ? "bottom" : "top";
      const targetSideTo: Side = ce.u.cy < ce.v.cy ? "top" : "bottom";
      if (
        sideFreeForLEdge(ce.u, targetSideFrom) &&
        columnVerticallyClear(ce.u.rank, ce.u.cy, ce.v.cy, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "exit-cross";
        ce.lCrossSide = targetSideFrom;
        claimLEdgeSide(ce.u.id, targetSideFrom);
      } else if (
        sideFreeForLEdge(ce.v, targetSideTo) &&
        columnVerticallyClear(ce.v.rank, ce.u.cy, ce.v.cy, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "enter-cross";
        ce.lCrossSide = targetSideTo;
        claimLEdgeSide(ce.v.id, targetSideTo);
      }
    } else {
      if (Math.abs(ce.v.cx - ce.u.cx) < (ce.u.w + ce.v.w) / 2 + 28) continue;
      const targetSideFrom: Side = ce.v.cx > ce.u.cx ? "right" : "left";
      const targetSideTo: Side = ce.u.cx < ce.v.cx ? "left" : "right";
      if (
        sideFreeForLEdge(ce.u, targetSideFrom) &&
        columnHorizontallyClear(ce.u.rank, ce.u.cx, ce.v.cx, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "exit-cross";
        ce.lCrossSide = targetSideFrom;
        claimLEdgeSide(ce.u.id, targetSideFrom);
      } else if (
        sideFreeForLEdge(ce.v, targetSideTo) &&
        columnHorizontallyClear(ce.v.rank, ce.u.cx, ce.v.cx, ce.u.id, ce.v.id)
      ) {
        ce.lEdgeMode = "enter-cross";
        ce.lCrossSide = targetSideTo;
        claimLEdgeSide(ce.v.id, targetSideTo);
      }
    }
  }

  // Wrap long adjacent/sameRankNonAdjacent pills cleanly into 2 compact lines when density is compact
  if (density === "compact" && dir === "LR") {
    for (const ce of classEdges) {
      if (ce.kind !== "adjacent" && ce.kind !== "sameRankNonAdjacent") continue;
      const wrapped = formatEdgeParts(ce.edge.label, ce.edge.badges, ce.lEdgeMode ? 14 : 11);
      ce.shortLabel = wrapped.shortLabel;
      ce.labelText = wrapped.labelText;
      ce.pillLines = wrapped.pillLines;
      ce.pillW = wrapped.pillW;
      ce.pillH = wrapped.pillH;
    }
  }

  // Now compute exact gutter lanes & label widths after smart L-edges & compact pill wrapping
  const gutterLanes = new Map<number, number>();
  const gutterMaxLabel = new Map<number, number>();
  for (let r = -1; r <= maxRank; r++) {
    gutterLanes.set(r, 0);
    gutterMaxLabel.set(r, 0);
  }
  const bumpGutter = (g: number, pillW: number, addLane = true) => {
    if (addLane) gutterLanes.set(g, (gutterLanes.get(g) ?? 0) + 1);
    gutterMaxLabel.set(g, Math.max(gutterMaxLabel.get(g) ?? 0, pillW));
  };

  for (const ce of classEdges) {
    if (ce.kind === "sameRankNonAdjacent") {
      const r = ce.u.rank;
      const gRight = r < maxRank ? r : r - 1;
      const gLeft = r > 0 ? r - 1 : r;
      const g = (gutterLanes.get(gRight) ?? 0) <= (gutterLanes.get(gLeft) ?? 0) ? gRight : gLeft;
      ce.gutterIdx = g;
      bumpGutter(g, ce.pillW, true);
    } else if (ce.kind === "adjacent") {
      const g = Math.min(ce.u.rank, ce.v.rank);
      ce.gutterIdx = g;
      if (ce.lEdgeMode) {
        if (dir === "LR") {
          const vertDrop = Math.abs(ce.v.cy - ce.u.cy) - (ce.u.h + ce.v.h) / 2;
          const halfSpan = Math.floor((ce.lEdgeMode === "exit-cross" ? ce.u.w : ce.v.w) / 2);
          const extraNeed = vertDrop >= 56 ? 0 : Math.max(0, ce.pillW - halfSpan + 12);
          bumpGutter(g, extraNeed, false);
        } else {
          const horizSpan = Math.abs(ce.v.cx - ce.u.cx) - (ce.u.w + ce.v.w) / 2;
          const halfSpan = Math.floor((ce.lEdgeMode === "exit-cross" ? ce.u.h : ce.v.h) / 2);
          const extraNeed = horizSpan >= 56 ? 0 : Math.max(0, ce.pillH - halfSpan + 12);
          bumpGutter(g, extraNeed, false);
        }
      } else {
        bumpGutter(g, ce.pillW, true);
      }
    }
  }

  for (const ce of busEdges) {
    const gOut = ce.v.rank > ce.u.rank ? ce.u.rank : ce.u.rank - 1;
    const gIn = ce.v.rank > ce.u.rank ? ce.v.rank - 1 : ce.v.rank;
    if (!ce.busDirectFrom) bumpGutter(gOut, 0, true);
    if (!ce.busDirectTo) bumpGutter(gIn, 0, true);
  }

  const gutterLeftSlots = new Map<number, ClassEdge[]>();
  const gutterRightSlots = new Map<number, ClassEdge[]>();
  for (const ce of busEdges) {
    const gOut = ce.v.rank > ce.u.rank ? ce.u.rank : ce.u.rank - 1;
    const gIn = ce.v.rank > ce.u.rank ? ce.v.rank - 1 : ce.v.rank;
    if (ce.v.rank > ce.u.rank) {
      if (!ce.busDirectFrom) {
        const l = gutterLeftSlots.get(gOut) ?? [];
        l.push(ce);
        gutterLeftSlots.set(gOut, l);
      }
      if (!ce.busDirectTo) {
        const r = gutterRightSlots.get(gIn) ?? [];
        r.push(ce);
        gutterRightSlots.set(gIn, r);
      }
    } else {
      if (!ce.busDirectFrom) {
        const r = gutterRightSlots.get(gOut) ?? [];
        r.push(ce);
        gutterRightSlots.set(gOut, r);
      }
      if (!ce.busDirectTo) {
        const l = gutterLeftSlots.get(gIn) ?? [];
        l.push(ce);
        gutterLeftSlots.set(gIn, l);
      }
    }
  }

  const closingChainAt = (r: number): number => {
    if (!useBandZones || r < 0 || r > maxRank) return 0;
    let best = 0;
    for (const [, span] of prefixRankSpan) {
      if (span.maxR !== r) continue;
      let chain = 0;
      for (let d = span.parts.length; d >= 1; d--) {
        const anc = prefixRankSpan.get(span.parts.slice(0, d).join(" / "));
        if (anc && anc.maxR === r) chain++;
        else break;
      }
      if (chain > best) best = chain;
    }
    return best;
  };

  const openingChainAt = (r: number): number => {
    if (!useBandZones || r < 0 || r > maxRank) return 0;
    let best = 0;
    for (const [, span] of prefixRankSpan) {
      if (span.minR !== r) continue;
      let chain = 0;
      for (let d = span.parts.length; d >= 1; d--) {
        const anc = prefixRankSpan.get(span.parts.slice(0, d).join(" / "));
        if (anc && anc.minR === r) chain++;
        else break;
      }
      if (chain > best) best = chain;
    }
    return best;
  };

  // Compute non-double-counted per-gutter sizes (walls added only to lane/wall channel)
  const minGutterLR = density === "compact" ? 68 : density === "spacious" ? 152 : 128;
  const minGutterTD = density === "compact" ? 52 : density === "spacious" ? 104 : 88;
  const labelNeedPad = density === "compact" ? 20 : density === "spacious" ? 64 : 52;
  const laneStep = density === "compact" ? 11 : density === "spacious" ? 18 : 16;
  const laneBase = density === "compact" ? 36 : density === "spacious" ? 76 : 64;
  const laneBaseTD = density === "compact" ? 36 : density === "spacious" ? 72 : 60;
  const wallEmptyPad = density === "compact" ? 28 : 48;

  const gutterSize = (r: number) => {
    const lanes = gutterLanes.get(r) ?? 0;
    const labelNeed = gutterMaxLabel.get(r) ?? 0;
    const closing = closingChainAt(r);
    const opening = openingChainAt(r + 1);
    const wallNeed =
      dir === "LR"
        ? closing * zonePadX + opening * zonePadX + (closing > 0 || opening > 0 ? zoneWallGap : 0)
        : closing * zonePadBottom + opening * zonePadTop + (closing > 0 || opening > 0 ? zoneWallGap : 0);
    if (r < 0 || r >= maxRank) {
      return Math.max(lanes > 0 ? Math.max(48, ceil4(lanes * 14 + 24)) : 24, wallNeed > 0 ? wallNeed + 8 : 0);
    }
    if (dir === "LR") {
      const pillNeed = labelNeed > 0 ? labelNeed + labelNeedPad : 0;
      const laneWallNeed =
        lanes > 0 ? lanes * laneStep + laneBase + wallNeed : wallNeed > 0 ? wallNeed + wallEmptyPad : 0;
      return Math.max(minGutterLR, ceil4(Math.max(pillNeed, laneWallNeed)));
    }
    const tdWallNeed =
      lanes > 0 ? lanes * laneStep + laneBaseTD + wallNeed : wallNeed > 0 ? wallNeed + wallEmptyPad : 0;
    return Math.max(minGutterTD, ceil4(tdWallNeed));
  };

  if (dir === "LR") {
    for (const ce of classEdges) {
      if (ce.kind !== "self") continue;
      const n = ce.u;
      const directTopCount = busEdges.filter(
        (b) =>
          (b.busSide ?? "top") === "top" &&
          ((b.u.id === n.id && b.busDirectFrom) || (b.v.id === n.id && b.busDirectTo)),
      ).length;
      const topBusSpan = directTopCount > 0 ? Math.max(44, 24 + (directTopCount - 1) * 18) : 0;
      const minW = directTopCount > 0 ? ceil4(topBusSpan + ce.pillW - 8) : ceil4(ce.pillW - 24);
      if (n.w < minW) n.w = minW;
    }
  }

  const busSpacing = density === "compact" ? 20 : density === "spacious" ? 30 : 26;
  const busBasePad = density === "compact" ? 18 : 24;
  const topBusBand =
    dir === "LR" ? Math.max(selfLoopCount ? 64 : 0, busMaxTracks.top * busSpacing + (busMaxTracks.top ? 14 : 0)) : selfLoopCount ? 64 : 0;
  const bottomBusBand = dir === "LR" ? busMaxTracks.bottom * busSpacing + (busMaxTracks.bottom ? 14 : 0) : 0;
  const leftBusBand = dir === "TD" ? busMaxTracks.left * busSpacing + (busMaxTracks.left ? 16 : 0) : 0;
  const rightBusBand = dir === "TD" ? busMaxTracks.right * busSpacing + (busMaxTracks.right ? 16 : 0) : 0;

  const startCount = [...nodeMap.values()].filter((n) => n.start).length;
  const marginX = density === "compact" ? 20 : density === "spacious" ? 44 : 36;
  const marginTop = density === "compact" ? 18 : density === "spacious" ? 40 : 32;

  const contentLeft =
    marginX +
    leftBusBand +
    (dir === "LR" && startCount ? 36 : 0) +
    (dir === "LR" ? Math.max(0, gutterSize(-1) - 24) : 0) +
    (hasZones ? Math.max(zonePadX, maxZoneDepth * zonePadX) : 0);
  const contentTop =
    marginTop + topBusBand + (dir === "TD" && startCount ? 28 : 0) + (hasZones ? Math.max(24, maxZoneDepth * zonePadTop) : 0);

  // Phase 2: Rank-axis placement (x/cx in LR, y/cy in TD) & cross-axis offset shift
  if (dir === "LR") {
    const rankMaxW: number[] = byRank.map((list) =>
      Math.max(density === "compact" ? 128 : 148, ...list.map((n) => n.w)),
    );
    let x = contentLeft;
    for (let r = 0; r <= maxRank; r++) {
      for (const n of byRank[r]) {
        n.x = x + ceil4((rankMaxW[r] - n.w) / 2);
        n.cx = n.x + round4(n.w / 2);
        n.y += contentTop;
        n.cy += contentTop;
      }
      x += rankMaxW[r] + gutterSize(r);
    }
  } else {
    const rankMaxH: number[] = byRank.map((list) =>
      Math.max(density === "compact" ? 48 : 56, ...list.map((n) => n.h)),
    );
    let y = contentTop;
    for (let r = 0; r <= maxRank; r++) {
      for (const n of byRank[r]) {
        n.x += contentLeft;
        n.cx += contentLeft;
        n.y = y + ceil4((rankMaxH[r] - n.h) / 2);
        n.cy = n.y + round4(n.h / 2);
      }
      y += rankMaxH[r] + gutterSize(r);
    }
  }

  // Compute safe hierarchical zone frames bottom-up (deepest C4 containers first -> outermost parent last)
  const zoneFrames: { title: string; fullPath: string; depth: number; rect: Rect }[] = [];
  if (hasZones) {
    const prefixMap = new Map<string, string[]>();
    for (const n of nodeMap.values()) {
      const parts = zonePartsOf(n.zone);
      for (let d = 1; d <= parts.length; d++) {
        const key = parts.slice(0, d).join(" / ");
        if (!prefixMap.has(key)) prefixMap.set(key, parts.slice(0, d));
      }
    }
    const isUnderPrefix = (pathStr: string | undefined, prefix: string): boolean =>
      pathStr === prefix || Boolean(pathStr && pathStr.startsWith(`${prefix} / `));

    const sortedPrefixes = [...prefixMap.entries()].sort((a, b) => b[1].length - a[1].length);
    for (const [pk, parts] of sortedPrefixes) {
      const members = [...nodeMap.values()].filter((n) => isUnderPrefix(n.zone, pk));
      if (!members.length) continue;
      const memberIds = new Set(members.map((m) => m.id));
      const childFrames = zoneFrames.filter(
        (zf) => zf.depth === parts.length && isUnderPrefix(zf.fullPath, pk),
      );
      const minX = Math.min(...members.map((m) => m.x), ...childFrames.map((cf) => cf.rect.x)) - zonePadX;
      const minY = Math.min(...members.map((m) => m.y), ...childFrames.map((cf) => cf.rect.y)) - zonePadTop;
      const maxX = Math.max(...members.map((m) => m.x + m.w), ...childFrames.map((cf) => cf.rect.x + cf.rect.w)) + zonePadX;
      const maxY = Math.max(...members.map((m) => m.y + m.h), ...childFrames.map((cf) => cf.rect.y + cf.rect.h)) + zonePadBottom;
      const rect: Rect = { x: minX, y: minY, w: maxX - minX, h: maxY - minY };

      const enclosesForeign = [...nodeMap.values()].some(
        (other) => !memberIds.has(other.id) && rectsOverlap(rect, other, 2),
      );
      const overlapsNonFamily = zoneFrames.some(
        (zf) => !isUnderPrefix(zf.fullPath, pk) && !isUnderPrefix(pk, zf.fullPath) && rectsOverlap(rect, zf.rect, 4),
      );
      if (!enclosesForeign && !overlapsNonFamily) {
        zoneFrames.push({
          title: parts[parts.length - 1],
          fullPath: pk,
          depth: parts.length - 1,
          rect,
        });
      }
    }
    zoneFrames.sort((a, b) => a.depth - b.depth);
  }

  const allNodes = [...nodeMap.values()];
  const boxMinX = Math.min(...allNodes.map((n) => n.x), ...zoneFrames.map((z) => z.rect.x));
  const boxMinY = Math.min(...allNodes.map((n) => n.y), ...zoneFrames.map((z) => z.rect.y));
  const boxMaxX = Math.max(...allNodes.map((n) => n.x + n.w), ...zoneFrames.map((z) => z.rect.x + z.rect.w));
  const boxMaxY = Math.max(...allNodes.map((n) => n.y + n.h), ...zoneFrames.map((z) => z.rect.y + z.rect.h));

  // Allocate ports along node sides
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
    if (!n.start) continue;
    addPortReq(n.id, {
      kind: "start",
      node: n,
      side: dir === "LR" ? "left" : "top",
      peerPos: dir === "LR" ? n.cy : n.cx,
    });
  }

  for (const ce of classEdges) {
    if (ce.kind === "self") continue;
    if (ce.kind === "sameRankAdjacent") {
      if (dir === "LR") {
        const uAbove = ce.u.y < ce.v.y;
        const off = ce.sameRankOffset ?? 0;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: uAbove ? "bottom" : "top",
          peerPos: ce.u.cx + off,
        });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: uAbove ? "top" : "bottom",
          peerPos: ce.v.cx + off,
        });
      } else {
        const uLeft = ce.u.x < ce.v.x;
        const off = ce.sameRankOffset ?? 0;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: uLeft ? "right" : "left",
          peerPos: ce.u.cy + off,
        });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: uLeft ? "left" : "right",
          peerPos: ce.v.cy + off,
        });
      }
      continue;
    }

    if (ce.kind === "sameRankNonAdjacent") {
      const g = ce.gutterIdx ?? ce.u.rank;
      const side: Side = dir === "LR" ? (g >= ce.u.rank ? "right" : "left") : g >= ce.u.rank ? "bottom" : "top";
      addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side, peerPos: dir === "LR" ? ce.v.cy : ce.v.cx });
      addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side, peerPos: dir === "LR" ? ce.u.cy : ce.u.cx });
      continue;
    }

    if (ce.kind === "bus") {
      const side = ce.busSide ?? (dir === "LR" ? "top" : "right");
      if (ce.busDirectFrom) {
        const peerBefore = ce.v.rank < ce.u.rank;
        const peerPos = peerBefore ? -100000 + (ce.busTrack ?? 0) * 1000 : 100000 - (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side, peerPos });
      } else if (dir === "LR") {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "top" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "right" : "left", peerPos: ce.v.cy + busBias });
      } else {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "left" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "bottom" : "top", peerPos: ce.v.cx + busBias });
      }

      if (ce.busDirectTo) {
        const peerBefore = ce.u.rank < ce.v.rank;
        const peerPos = peerBefore ? -100000 + (ce.busTrack ?? 0) * 1000 : 100000 - (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side, peerPos });
      } else if (dir === "LR") {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "top" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "left" : "right", peerPos: ce.u.cy + busBias });
      } else {
        const fwd = ce.v.rank > ce.u.rank;
        const busBias = side === "left" ? -100000 - (ce.busTrack ?? 0) * 1000 : 100000 + (ce.busTrack ?? 0) * 1000;
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "top" : "bottom", peerPos: ce.u.cx + busBias });
      }
      continue;
    }

    if (dir === "LR") {
      const fwd = ce.v.rank > ce.u.rank;
      if (ce.lEdgeMode === "exit-cross" && ce.lCrossSide) {
        const sign = fwd ? -1 : 1;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cy - ce.u.cy),
        });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "left" : "right", peerPos: ce.u.cy });
      } else if (ce.lEdgeMode === "enter-cross" && ce.lCrossSide) {
        const sign = fwd ? 1 : -1;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "right" : "left", peerPos: ce.v.cy });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cy - ce.u.cy),
        });
      } else {
        const exitSide: Side = fwd ? "right" : "left";
        const enterSide: Side = fwd ? "left" : "right";
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: exitSide, peerPos: ce.v.cy });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: enterSide, peerPos: ce.u.cy });
      }
    } else {
      const fwd = ce.v.rank > ce.u.rank;
      if (ce.lEdgeMode === "exit-cross" && ce.lCrossSide) {
        const sign = fwd ? -1 : 1;
        addPortReq(ce.u.id, {
          kind: "edge",
          ce,
          role: "from",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cx - ce.u.cx),
        });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: fwd ? "top" : "bottom", peerPos: ce.u.cx });
      } else if (ce.lEdgeMode === "enter-cross" && ce.lCrossSide) {
        const sign = fwd ? 1 : -1;
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: fwd ? "bottom" : "top", peerPos: ce.v.cx });
        addPortReq(ce.v.id, {
          kind: "edge",
          ce,
          role: "to",
          side: ce.lCrossSide,
          peerPos: sign * Math.abs(ce.v.cx - ce.u.cx),
        });
      } else {
        const exitSide: Side = fwd ? "bottom" : "top";
        const enterSide: Side = fwd ? "top" : "bottom";
        addPortReq(ce.u.id, { kind: "edge", ce, role: "from", side: exitSide, peerPos: ce.v.cx });
        addPortReq(ce.v.id, { kind: "edge", ce, role: "to", side: enterSide, peerPos: ce.u.cx });
      }
    }
  }

  const portKey = (req: PortReq): string =>
    req.kind === "start" ? `start:${req.node.id}` : `${req.ce.idx}:${req.role}`;

  const portCoord = new Map<string, { x: number; y: number }>();
  const portOrderByGroup = new Map<string, { req: PortReq; span: number; start: number; isVert: boolean }[]>();
  const reqGroupKey = new Map<string, { groupKey: string; index: number }>();

  for (const [key, reqs] of portGroups) {
    const splitAt = key.lastIndexOf(":");
    const nodeId = key.slice(0, splitAt);
    const side = key.slice(splitAt + 1) as Side;
    const node = nodeMap.get(nodeId);
    if (!node) continue;
    reqs.sort((a, b) => {
      if (a.peerPos !== b.peerPos) return a.peerPos - b.peerPos;
      const pa = a.kind === "edge" ? (a.ce.pairOrder ?? 0) : -1;
      const pb = b.kind === "edge" ? (b.ce.pairOrder ?? 0) : -1;
      if (pa !== pb) return pa - pb;
      const ia = a.kind === "edge" ? a.ce.idx : -1;
      const ib = b.kind === "edge" ? b.ce.idx : -1;
      return ia - ib;
    });
    const n = reqs.length;
    const isVertEdge = side === "left" || side === "right";
    let span = isVertEdge ? node.h : node.w;
    let start = isVertEdge ? node.y : node.x;
    if (side === "top" && dir === "LR" && selfLoopNodes.has(nodeId) && reqs.every((r) => r.kind === "edge" && r.ce.kind === "bus")) {
      const allLeft = reqs.every((r) => r.peerPos < 0);
      const allRight = reqs.every((r) => r.peerPos > 0);
      if (allLeft) {
        start = node.x + 4;
        span = Math.max(44, Math.min(Math.floor(node.w * 0.36), 24 + (n - 1) * 18));
      } else if (allRight) {
        const rightSpan = Math.max(44, Math.min(Math.floor(node.w * 0.36), 24 + (n - 1) * 18));
        start = node.x + node.w - rightSpan - 4;
        span = rightSpan;
      }
    }
    const usable = Math.max(0, span - 24);
    const desiredGap = n >= 2 ? Math.min(22, Math.max(12, Math.floor(usable / (n - 1)))) : 12;

    const groupList: { req: PortReq; span: number; start: number; isVert: boolean }[] = [];
    for (let k = 0; k < n; k++) {
      let off = round4((span * (k + 1)) / (n + 1));
      off = Math.max(12, Math.min(span - 12, off));
      if (k > 0) {
        const prev = portCoord.get(portKey(reqs[k - 1]));
        if (prev) {
          const prevVal = isVertEdge ? prev.y - node.y : prev.x - node.x;
          if (off - prevVal < desiredGap) off = Math.min(span - 12, prevVal + desiredGap);
        }
      }
      const pt = isVertEdge
        ? { x: side === "left" ? node.x : node.x + node.w, y: start + off }
        : { x: start + off, y: side === "top" ? node.y : node.y + node.h };
      const pk = portKey(reqs[k]);
      portCoord.set(pk, pt);
      groupList.push({ req: reqs[k], span, start, isVert: isVertEdge });
      reqGroupKey.set(pk, { groupKey: key, index: k });
    }
    // Pull ports symmetrically backward if trailing ports compressed at span - 12
    for (let k = n - 2; k >= 0; k--) {
      const cur = portCoord.get(portKey(reqs[k]))!;
      const nxt = portCoord.get(portKey(reqs[k + 1]))!;
      const curPos = isVertEdge ? cur.y : cur.x;
      const nxtPos = isVertEdge ? nxt.y : nxt.x;
      if (nxtPos - curPos < desiredGap) {
        const pulled = Math.max(start + 12, nxtPos - desiredGap);
        if (isVertEdge) cur.y = pulled;
        else cur.x = pulled;
      }
    }
    portOrderByGroup.set(key, groupList);
  }

  // Opposing-port alignment pass: snap near-horizontal/near-vertical adjacent edges to straight 0-bend lines
  const adjForAlign = classEdges
    .filter((ce) => ce.kind === "adjacent" && !ce.lEdgeMode)
    .sort((a, b) => {
      const pa = portCoord.get(`${a.idx}:from`)!;
      const pb = portCoord.get(`${a.idx}:to`)!;
      const qa = portCoord.get(`${b.idx}:from`)!;
      const qb = portCoord.get(`${b.idx}:to`)!;
      const da = dir === "LR" ? Math.abs(pa.y - pb.y) : Math.abs(pa.x - pb.x);
      const db = dir === "LR" ? Math.abs(qa.y - qb.y) : Math.abs(qa.x - qb.x);
      return da - db || a.idx - b.idx;
    });

  const allowedPortInterval = (pk: string): [number, number] => {
    const info = reqGroupKey.get(pk)!;
    const list = portOrderByGroup.get(info.groupKey)!;
    const entry = list[info.index];
    const minEdge = entry.start + 12;
    const maxEdge = entry.start + entry.span - 12;
    const gap = list.length >= 2 ? 14 : 12;
    let lo = minEdge;
    let hi = maxEdge;
    if (info.index > 0) {
      const prevPt = portCoord.get(portKey(list[info.index - 1].req))!;
      lo = Math.max(lo, (entry.isVert ? prevPt.y : prevPt.x) + gap);
    }
    if (info.index + 1 < list.length) {
      const nextPt = portCoord.get(portKey(list[info.index + 1].req))!;
      hi = Math.min(hi, (entry.isVert ? nextPt.y : nextPt.x) - gap);
    }
    return [lo, hi];
  };

  for (let alignPass = 0; alignPass < 2; alignPass++) {
    for (const ce of adjForAlign) {
      const fk = `${ce.idx}:from`;
      const tk = `${ce.idx}:to`;
      const pFrom = portCoord.get(fk)!;
      const pTo = portCoord.get(tk)!;
      const curValFrom = dir === "LR" ? pFrom.y : pFrom.x;
      const curValTo = dir === "LR" ? pTo.y : pTo.x;
      if (Math.abs(curValFrom - curValTo) > 40) continue;

      const [loF, hiF] = allowedPortInterval(fk);
      const [loT, hiT] = allowedPortInterval(tk);
      const lo = Math.max(loF, loT);
      const hi = Math.min(hiF, hiT);
      if (lo <= hi) {
        const snapped = round4(Math.max(lo, Math.min(hi, (curValFrom + curValTo) / 2)));
        if (dir === "LR") {
          pFrom.y = snapped;
          pTo.y = snapped;
        } else {
          pFrom.x = snapped;
          pTo.x = snapped;
        }
      }
    }
  }

  // Project ports on sloped polygons (diamond / hexagon) onto exact perimeter points
  for (const [, list] of portOrderByGroup) {
    for (const entry of list) {
      const req = entry.req;
      const node = req.kind === "start" ? req.node : req.role === "from" ? req.ce.u : req.ce.v;
      const shape = node.shape ?? "box";
      if (shape !== "diamond" && shape !== "hexagon") continue;
      const pt = portCoord.get(portKey(req));
      if (!pt) continue;
      if (shape === "diamond") {
        if (req.side === "left" || req.side === "right") {
          const ratio = Math.min(0.85, Math.abs(pt.y - node.cy) / Math.max(1, node.h / 2));
          const inset = round4((node.w / 2) * ratio);
          pt.x = req.side === "left" ? node.x + inset : node.x + node.w - inset;
        } else {
          const ratio = Math.min(0.85, Math.abs(pt.x - node.cx) / Math.max(1, node.w / 2));
          const inset = round4((node.h / 2) * ratio);
          pt.y = req.side === "top" ? node.y + inset : node.y + node.h - inset;
        }
      } else if (shape === "hexagon" && (req.side === "left" || req.side === "right")) {
        const cut = 14;
        const ratio = Math.min(1, Math.abs(pt.y - node.cy) / Math.max(1, node.h / 2));
        const inset = round4(cut * ratio);
        pt.x = req.side === "left" ? node.x + inset : node.x + node.w - inset;
      }
    }
  }

  // Precompute rank boundaries for gutter lane placement
  const rankRightEdge = new Map<number, number>();
  const rankLeftEdge = new Map<number, number>();
  const rankBottomEdge = new Map<number, number>();
  const rankTopEdge = new Map<number, number>();
  for (let r = 0; r <= maxRank; r++) {
    const list = byRank[r];
    if (!list.length) continue;
    rankLeftEdge.set(r, Math.min(...list.map((n) => n.x)));
    rankRightEdge.set(r, Math.max(...list.map((n) => n.x + n.w)));
    rankTopEdge.set(r, Math.min(...list.map((n) => n.y)));
    rankBottomEdge.set(r, Math.max(...list.map((n) => n.y + n.h)));
  }

  const gutterUsed = new Map<number, number>();
  const nextGutterLane = (g: number) => {
    const leftReserve = gutterLeftSlots.get(g)?.length ?? 0;
    const c = gutterUsed.get(g) ?? leftReserve;
    gutterUsed.set(g, c + 1);
    return c;
  };

  const laneX = (g: number, lane: number, totalOverride?: number) => {
    const total = Math.max(1, totalOverride ?? (gutterLanes.get(g) ?? 1));
    const gLeft =
      g < 0
        ? (rankLeftEdge.get(0) ?? boxMinX) - gutterSize(g) + 14
        : (rankRightEdge.get(g) ?? boxMaxX) + 18;
    const gRight =
      g >= maxRank
        ? (rankRightEdge.get(maxRank) ?? boxMaxX) + gutterSize(g) - 14
        : (rankLeftEdge.get(g + 1) ?? boxMinX) - 18;
    return round4(gLeft + (Math.max(16, gRight - gLeft) * (lane + 1)) / (total + 1));
  };

  const laneY = (g: number, lane: number, totalOverride?: number) => {
    const total = Math.max(1, totalOverride ?? (gutterLanes.get(g) ?? 1));
    const gTop =
      g < 0
        ? (rankTopEdge.get(0) ?? boxMinY) - gutterSize(g) + 14
        : (rankBottomEdge.get(g) ?? boxMaxY) + 18;
    const gBot =
      g >= maxRank
        ? (rankBottomEdge.get(maxRank) ?? boxMaxY) + gutterSize(g) - 14
        : (rankTopEdge.get(g + 1) ?? boxMinY) - 18;
    return round4(gTop + (Math.max(16, gBot - gTop) * (lane + 1)) / (total + 1));
  };

  // Assign non-overlapping concentric gutter lanes for bus edges:
  // outer arches (larger busTrack) sit closer to their endpoint rank (0.. on left, total-1.. on right).
  const busGutterLane = new Map<string, number>();
  for (const [g, list] of gutterLeftSlots) {
    list.sort((a, b) => (b.busTrack ?? 0) - (a.busTrack ?? 0) || a.idx - b.idx);
    list.forEach((ce, idx) => {
      const role = ce.v.rank > ce.u.rank ? "out" : "in";
      busGutterLane.set(`${ce.idx}:${role}`, idx);
    });
    void g;
  }
  for (const [g, list] of gutterRightSlots) {
    const total = Math.max(1, gutterLanes.get(g) ?? 1);
    list.sort((a, b) => (b.busTrack ?? 0) - (a.busTrack ?? 0) || a.idx - b.idx);
    list.forEach((ce, idx) => {
      const role = ce.v.rank > ce.u.rank ? "in" : "out";
      busGutterLane.set(`${ce.idx}:${role}`, total - 1 - idx);
    });
  }

  // Order non-bus gutter edges consistently to minimize gutter crossings
  const nonBusSorted = [...classEdges].filter((ce) => ce.kind !== "bus");
  nonBusSorted.sort((a, b) => {
    const ya = a.u.cy + a.v.cy;
    const yb = b.u.cy + b.v.cy;
    return ya - yb || a.idx - b.idx;
  });

  const routes: EdgeRoute[] = [];
  const allPlacedSegs: Seg[] = [];

  for (const ce of [...nonBusSorted, ...busEdges]) {
    let pts: { x: number; y: number }[];

    if (ce.kind === "self") {
      const topReqs = portGroups.get(`${ce.u.id}:top`) ?? [];
      const busTopReqs = topReqs.filter((rq) => rq.kind === "edge" && rq.ce.kind === "bus");
      let x1 = ce.u.cx - 28;
      let x2 = ce.u.cx + 28;
      if (dir === "LR" && busTopReqs.length) {
        if (busTopReqs.every((rq) => rq.peerPos < 0)) {
          x1 = ce.u.x + ce.u.w - 64;
          x2 = ce.u.x + ce.u.w - 16;
        } else if (busTopReqs.every((rq) => rq.peerPos > 0)) {
          x1 = ce.u.x + 16;
          x2 = ce.u.x + 64;
        }
      }
      const yTop = ce.u.y - 36;
      pts = [
        { x: x1, y: ce.u.y },
        { x: x1, y: yTop },
        { x: x2, y: yTop },
        { x: x2, y: ce.u.y },
      ];
    } else if (ce.kind === "sameRankAdjacent") {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      pts = [pFrom, pTo];
    } else if (ce.kind === "sameRankNonAdjacent") {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const g = ce.gutterIdx ?? ce.u.rank;
      const lane = nextGutterLane(g);
      if (dir === "LR") {
        const gx = laneX(g, lane);
        pts = [pFrom, { x: gx, y: pFrom.y }, { x: gx, y: pTo.y }, pTo];
      } else {
        const gy = laneY(g, lane);
        pts = [pFrom, { x: pFrom.x, y: gy }, { x: pTo.x, y: gy }, pTo];
      }
    } else if (ce.kind === "adjacent") {
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const g = ce.gutterIdx ?? Math.min(ce.u.rank, ce.v.rank);
      if (ce.lEdgeMode) {
        const corner =
          dir === "LR"
            ? ce.lEdgeMode === "exit-cross"
              ? { x: pFrom.x, y: pTo.y }
              : { x: pTo.x, y: pFrom.y }
            : ce.lEdgeMode === "exit-cross"
              ? { x: pTo.x, y: pFrom.y }
              : { x: pFrom.x, y: pTo.y };
        const candPts = [pFrom, corner, pTo];
        const hitsForeign = segmentsOf(candPts).some((s) =>
          allNodes.some((n) => n.id !== ce.u.id && n.id !== ce.v.id && segIntersectsRect(s, n, 2)),
        );
        if (!hitsForeign) {
          pts = candPts;
        } else if (dir === "LR") {
          const gx = laneX(g, nextGutterLane(g));
          pts = [pFrom, { x: gx, y: pFrom.y }, { x: gx, y: pTo.y }, pTo];
        } else {
          const gy = laneY(g, nextGutterLane(g));
          pts = [pFrom, { x: pFrom.x, y: gy }, { x: pTo.x, y: gy }, pTo];
        }
      } else if (dir === "LR") {
        if (Math.abs(pFrom.y - pTo.y) <= 2) {
          const midY = round4((pFrom.y + pTo.y) / 2);
          pts = [
            { x: pFrom.x, y: midY },
            { x: pTo.x, y: midY },
          ];
        } else {
          const gx = laneX(g, nextGutterLane(g));
          pts = [pFrom, { x: gx, y: pFrom.y }, { x: gx, y: pTo.y }, pTo];
        }
      } else {
        if (Math.abs(pFrom.x - pTo.x) <= 2) {
          const midX = round4((pFrom.x + pTo.x) / 2);
          pts = [
            { x: midX, y: pFrom.y },
            { x: midX, y: pTo.y },
          ];
        } else {
          const gy = laneY(g, nextGutterLane(g));
          pts = [pFrom, { x: pFrom.x, y: gy }, { x: pTo.x, y: gy }, pTo];
        }
      }
    } else {
      // Bus edge (|v.rank - u.rank| >= 2): local-span concentric outer highway arches
      const pFrom = portCoord.get(`${ce.idx}:from`)!;
      const pTo = portCoord.get(`${ce.idx}:to`)!;
      const gOut = ce.v.rank > ce.u.rank ? ce.u.rank : ce.u.rank - 1;
      const gIn = ce.v.rank > ce.u.rank ? ce.v.rank - 1 : ce.v.rank;
      const lOut = busGutterLane.get(`${ce.idx}:out`) ?? nextGutterLane(gOut);
      const lIn = busGutterLane.get(`${ce.idx}:in`) ?? nextGutterLane(gIn);

      const spanNodes = allNodes.filter((n) => n.rank >= ce.minR && n.rank <= ce.maxR);
      const spanZones = zoneFrames.filter((z) =>
        spanNodes.some((n) => rectsOverlap(z.rect, n, 2)),
      );

      if (dir === "LR") {
        const gxOut = laneX(gOut, lOut);
        const gxIn = laneX(gIn, lIn);
        const side = ce.busSide ?? "top";
        const overlappingInner = assignedBySide[side].filter(
          (o) => o !== ce && (o.busTrack ?? 0) < (ce.busTrack ?? 0) && o.busAxisCoord !== undefined && spansOverlap(ce, o),
        );
        let yBus: number;
        if (side === "top") {
          const localMinY = Math.min(
            ...spanNodes.map((n) => n.y - (selfLoopNodes.has(n.id) ? 64 : 0)),
            ...spanZones.map((z) => z.rect.y),
          );
          yBus = round4(
            Math.min(
              localMinY - busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! - busSpacing),
            ),
          );
        } else {
          const localMaxY = Math.max(
            ...spanNodes.map((n) => n.y + n.h),
            ...spanZones.map((z) => z.rect.y + z.rect.h),
          );
          yBus = round4(
            Math.max(
              localMaxY + busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! + busSpacing),
            ),
          );
        }
        ce.busAxisCoord = yBus;
        pts = [
          pFrom,
          ...(ce.busDirectFrom
            ? [{ x: pFrom.x, y: yBus }]
            : [
                { x: gxOut, y: pFrom.y },
                { x: gxOut, y: yBus },
              ]),
          ...(ce.busDirectTo
            ? [{ x: pTo.x, y: yBus }]
            : [
                { x: gxIn, y: yBus },
                { x: gxIn, y: pTo.y },
              ]),
          pTo,
        ];
      } else {
        const gyOut = laneY(gOut, lOut);
        const gyIn = laneY(gIn, lIn);
        const side = ce.busSide ?? "right";
        const overlappingInner = assignedBySide[side].filter(
          (o) => o !== ce && (o.busTrack ?? 0) < (ce.busTrack ?? 0) && o.busAxisCoord !== undefined && spansOverlap(ce, o),
        );
        let xBus: number;
        if (side === "left") {
          const localMinX = Math.min(
            ...spanNodes.map((n) => n.x),
            ...spanZones.map((z) => z.rect.x),
          );
          xBus = round4(
            Math.min(
              localMinX - busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! - busSpacing),
            ),
          );
        } else {
          const localMaxX = Math.max(
            ...spanNodes.map((n) => n.x + n.w),
            ...spanZones.map((z) => z.rect.x + z.rect.w),
          );
          xBus = round4(
            Math.max(
              localMaxX + busBasePad,
              ...overlappingInner.map((o) => o.busAxisCoord! + busSpacing),
            ),
          );
        }
        ce.busAxisCoord = xBus;
        pts = [
          pFrom,
          ...(ce.busDirectFrom
            ? [{ x: xBus, y: pFrom.y }]
            : [
                { x: pFrom.x, y: gyOut },
                { x: xBus, y: gyOut },
              ]),
          ...(ce.busDirectTo
            ? [{ x: xBus, y: pTo.y }]
            : [
                { x: xBus, y: gyIn },
                { x: pTo.x, y: gyIn },
              ]),
          pTo,
        ];
      }
    }

    const segs = segmentsOf(pts);
    allPlacedSegs.push(...segs);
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

  // Restore original edge declaration order for deterministic halo/drawing order
  routes.sort((a, b) => a.ce.idx - b.ce.idx);

  // Flag long highway connectors and reserve directional chevron room inside their edge pills
  for (const r of routes) {
    const pathLen = r.segments.reduce((s, seg) => s + Math.hypot(seg.x2 - seg.x1, seg.y2 - seg.y1), 0);
    r.ce.isLongEdge = r.ce.kind === "bus" && pathLen >= 480;
    if (r.ce.isLongEdge && r.shortLabel && !r.badgeList.length) {
      r.ce.pillW = ceil4(r.ce.pillW + 12);
    }
  }

  return finalizeAndEmitSectionSvg({
    section,
    sectionIndex,
    slugPrefix,
    options,
    dir,
    busAxis: dir === "LR" ? "y" : "x",
    density,
    edgeStyle,
    allNodes,
    zoneFrames,
    maxZoneDepth,
    routes,
    portCoord,
    marginX,
    marginTop,
  });
}

