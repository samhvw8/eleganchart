import type { EdgeStyle, LayoutDensity } from "../profiles.ts";
import type { EditorialEdge, EditorialNode, EditorialSection, LayoutNode, Rect, SectionTopology, Seg } from "./types.ts";

export const FONT_SANS = "'Inter', 'Geist', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif";
export const FONT_MONO = "'JetBrains Mono', 'Geist Mono', ui-monospace, Menlo, monospace";

export const ceil4 = (n: number) => Math.ceil(n / 4) * 4;
export const round4 = (n: number) => Math.round(n / 4) * 4;

export function escXml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function charAdvance(ch: string, mono: boolean): number {
  const cp = ch.codePointAt(0) ?? 0;
  if (
    cp >= 0x1100 &&
    (cp <= 0x11ff ||
      (cp >= 0x2e80 && cp <= 0x9fff) ||
      (cp >= 0xac00 && cp <= 0xd7af) ||
      (cp >= 0xf900 && cp <= 0xfaff) ||
      cp >= 0x1f300)
  ) {
    return 1.0;
  }
  if (mono) return 0.62;
  if ("ilIjtfr.,:;!|'\" ".includes(ch)) return 0.36;
  if ("mwMWGOQ@#%&".includes(ch)) return 0.78;
  return 0.56;
}

export function textWidth(text: string, fontSize: number, mono: boolean, letterSpacingEm = 0): number {
  let em = 0;
  let chars = 0;
  for (const ch of text) {
    em += charAdvance(ch, mono);
    chars++;
  }
  return em * fontSize + Math.max(0, chars - 1) * letterSpacingEm * fontSize;
}

export function wrapText(text: string, maxChars: number, maxLines: number): string[] {
  const clean = text.replace(/\s+/g, " ").trim();
  if (!clean) return [""];
  const words = clean.split(" ");
  const lines: string[] = [];
  let cur = "";
  for (let i = 0; i < words.length; i++) {
    const w = words[i];
    const next = cur ? `${cur} ${w}` : w;
    if (next.length <= maxChars || !cur) {
      cur = next;
    } else {
      lines.push(cur);
      cur = w;
      if (lines.length === maxLines - 1) {
        const rest = words.slice(i).join(" ");
        cur = rest.length > maxChars ? `${rest.slice(0, Math.max(4, maxChars - 1))}…` : rest;
        break;
      }
    }
  }
  if (cur) lines.push(cur);
  if (lines.length > maxLines) {
    lines.length = maxLines;
    const last = lines[maxLines - 1];
    if (last.length > maxChars) lines[maxLines - 1] = `${last.slice(0, maxChars - 1)}…`;
  }
  return lines;
}

export function formatEdgeParts(
  raw: string | undefined,
  badges?: string[],
  wrapCols?: number,
): { shortLabel?: string; labelText?: string; pillLines?: string[]; badgeList: string[]; pillW: number; pillH: number } {
  const clean = (raw ?? "").replace(/\s+/g, " ").trim();
  const badgeList = badges?.length ? [...badges] : [];
  if (!clean && !badgeList.length) {
    return { badgeList: [], pillW: 0, pillH: 22 };
  }
  const maxBody = badgeList.length ? 26 : 30;
  const labelText = clean
    ? clean.length > maxBody
      ? `${clean.slice(0, maxBody - 1)}…`
      : clean
    : badgeList.length
      ? "Step"
      : undefined;
  const shortLabel = badgeList.length
    ? `${badgeList.join(",")} · ${labelText}`
    : labelText;
  if (wrapCols && wrapCols > 0 && !badgeList.length && labelText && labelText.length > wrapCols) {
    const prepped = labelText.replace(/\s*\/\s*/g, "/ ");
    const longestWord = Math.max(...prepped.split(/\s+/).map((w) => w.length));
    let safeCols = Math.max(wrapCols, Math.min(20, longestWord));
    let wrapped = wrapText(prepped, safeCols, 2).map((l) => l.replace(/\/\s+$/, "/").trim());
    while (
      safeCols < prepped.length &&
      wrapped.length === 2 &&
      wrapped[1].endsWith("…") &&
      !labelText.endsWith("…")
    ) {
      safeCols += 2;
      wrapped = wrapText(prepped, safeCols, 2).map((l) => l.replace(/\/\s+$/, "/").trim());
    }
    if (wrapped.length > 1) {
      const maxLineW = Math.max(...wrapped.map((l) => textWidth(l, 10, false, 0)));
      const pillW = Math.max(40, ceil4(16 + maxLineW));
      return { shortLabel, labelText, pillLines: wrapped, badgeList, pillW, pillH: 30 };
    }
  }
  const chipWidths = badgeList.map((b) =>
    Math.max(20, ceil4(textWidth(b, 7.5, true, 0.06) + 9)),
  );
  const chipsW =
    chipWidths.reduce((s, bw) => s + bw, 0) + Math.max(0, chipWidths.length - 1) * 3;
  const textW = labelText ? textWidth(labelText, 10.5, false, 0) : 0;
  const pillW = Math.max(
    40,
    ceil4(16 + chipsW + (chipsW && textW ? 6 : 0) + textW),
  );
  return { shortLabel, labelText, badgeList, pillW, pillH: 22 };
}

export function rectsOverlap(a: Rect, b: Rect, pad = 0): boolean {
  return (
    a.x < b.x + b.w + pad &&
    a.x + a.w + pad > b.x &&
    a.y < b.y + b.h + pad &&
    a.y + a.h + pad > b.y
  );
}

export function segIntersectsRect(s: Seg, r: Rect, pad = 2): boolean {
  const minX = Math.min(s.x1, s.x2);
  const maxX = Math.max(s.x1, s.x2);
  const minY = Math.min(s.y1, s.y2);
  const maxY = Math.max(s.y1, s.y2);
  return (
    maxX > r.x - pad &&
    minX < r.x + r.w + pad &&
    maxY > r.y - pad &&
    minY < r.y + r.h + pad
  );
}

export function orthoPath(points: { x: number; y: number }[], radius = 10): string {
  const pts: { x: number; y: number }[] = [];
  for (const p of points) {
    const prev = pts.at(-1);
    if (prev && prev.x === p.x && prev.y === p.y) continue;
    if (pts.length >= 2) {
      const a = pts[pts.length - 2];
      const b = pts[pts.length - 1];
      if ((a.x === b.x && b.x === p.x) || (a.y === b.y && b.y === p.y)) {
        pts[pts.length - 1] = p;
        continue;
      }
    }
    pts.push(p);
  }
  if (pts.length < 2) return "";
  if (pts.length === 2) return `M ${pts[0].x} ${pts[0].y} L ${pts[1].x} ${pts[1].y}`;

  const d: string[] = [`M ${pts[0].x} ${pts[0].y}`];
  for (let i = 1; i < pts.length - 1; i++) {
    const prev = pts[i - 1];
    const cur = pts[i];
    const next = pts[i + 1];
    const dx1 = cur.x - prev.x;
    const dy1 = cur.y - prev.y;
    const dx2 = next.x - cur.x;
    const dy2 = next.y - cur.y;
    const len1 = Math.hypot(dx1, dy1);
    const len2 = Math.hypot(dx2, dy2);
    const r = Math.min(radius, Math.floor(len1 / 2), Math.floor(len2 / 2));
    if (r < 2) {
      d.push(`L ${cur.x} ${cur.y}`);
      continue;
    }
    const sx1 = Math.sign(dx1);
    const sy1 = Math.sign(dy1);
    const sx2 = Math.sign(dx2);
    const sy2 = Math.sign(dy2);
    const p1x = cur.x - sx1 * r;
    const p1y = cur.y - sy1 * r;
    const p2x = cur.x + sx2 * r;
    const p2y = cur.y + sy2 * r;
    d.push(`L ${p1x} ${p1y} Q ${cur.x} ${cur.y} ${p2x} ${p2y}`);
  }
  const last = pts[pts.length - 1];
  d.push(`L ${last.x} ${last.y}`);
  return d.join(" ");
}

/** Format an orthogonal polyline path according to the chosen edge elbow style. */
export function formatEdgePath(
  points: { x: number; y: number }[],
  style: EdgeStyle = "rounded",
  radius = 10,
): string {
  if (style === "sharp") {
    return orthoPath(points, 0);
  }
  if (style !== "curved") {
    return orthoPath(points, radius);
  }
  const pts: { x: number; y: number }[] = [];
  for (const p of points) {
    const prev = pts.at(-1);
    if (prev && prev.x === p.x && prev.y === p.y) continue;
    if (pts.length >= 2) {
      const a = pts[pts.length - 2];
      const b = pts[pts.length - 1];
      if ((a.x === b.x && b.x === p.x) || (a.y === b.y && b.y === p.y)) {
        pts[pts.length - 1] = p;
        continue;
      }
    }
    pts.push(p);
  }
  if (pts.length < 2) return "";
  if (pts.length === 2) return `M ${pts[0].x} ${pts[0].y} L ${pts[1].x} ${pts[1].y}`;
  if (pts.length === 3) {
    return `M ${pts[0].x} ${pts[0].y} Q ${pts[1].x} ${pts[1].y} ${pts[2].x} ${pts[2].y}`;
  }
  if (pts.length === 4) {
    const [p0, p1, p2, p3] = pts;
    const isHorizZ = p0.y === p1.y && p1.x === p2.x && p2.y === p3.y;
    const isVertZ = p0.x === p1.x && p1.y === p2.y && p2.x === p3.x;
    if (isHorizZ && Math.sign(p1.x - p0.x) * Math.sign(p3.x - p2.x) >= 0) {
      const midX = round4((p1.x + p2.x) / 2);
      return `M ${p0.x} ${p0.y} C ${midX} ${p0.y} ${midX} ${p3.y} ${p3.x} ${p3.y}`;
    }
    if (isVertZ && Math.sign(p1.y - p0.y) * Math.sign(p3.y - p2.y) >= 0) {
      const midY = round4((p1.y + p2.y) / 2);
      return `M ${p0.x} ${p0.y} C ${p0.x} ${midY} ${p3.x} ${midY} ${p3.x} ${p3.y}`;
    }
  }
  return orthoPath(pts, Math.max(16, radius + 8));
}

export function segmentsOf(points: { x: number; y: number }[]): Seg[] {
  const out: Seg[] = [];
  for (let i = 0; i < points.length - 1; i++) {
    const a = points[i];
    const b = points[i + 1];
    if (a.x !== b.x || a.y !== b.y) out.push({ x1: a.x, y1: a.y, x2: b.x, y2: b.y });
  }
  return out;
}

/** Merge duplicate same-direction edges with identical style (prismantis #647/#656). */
export function mergeParallelEdges(edges: EditorialEdge[]): EditorialEdge[] {
  const groups = new Map<string, EditorialEdge>();
  const labelsByKey = new Map<string, string[]>();
  const ordered: string[] = [];

  for (const e of edges) {
    const key = [
      e.from,
      e.to,
      e.tone ?? "muted",
      e.dotted ? "1" : "0",
      e.dashed ? "1" : "0",
      e.thick ? "1" : "0",
    ].join("\0");

    const existing = groups.get(key);
    const lbl = (e.label ?? "").replace(/\s+/g, " ").trim();
    if (!existing) {
      ordered.push(key);
      groups.set(key, {
        ...e,
        badges: e.badges ? [...e.badges] : undefined,
        rules: e.rules ? [...e.rules] : undefined,
      });
      labelsByKey.set(key, lbl ? [lbl] : []);
    } else {
      const list = labelsByKey.get(key)!;
      if (lbl && !list.includes(lbl)) list.push(lbl);
      if (e.badges?.length) {
        const merged = new Set([...(existing.badges ?? []), ...e.badges]);
        existing.badges = [...merged].sort((a, b) => Number(a.slice(1)) - Number(b.slice(1)));
      }
      if (e.rules?.length) {
        existing.rules = [...new Set([...(existing.rules ?? []), ...e.rules])];
      }
    }
  }

  return ordered.map((k) => {
    const e = groups.get(k)!;
    const labels = labelsByKey.get(k)!;
    if (labels.length) e.label = labels.join(" / ");
    return e;
  });
}

/**
 * Sugiyama cycle-breaking (DFS feedback-arc removal) + longest-path DAG layering.
 * Keeps forward chains uncollapsed and sinks pushed cleanly to the terminal rank.
 */
export function assignRanks(
  nodes: EditorialNode[],
  edges: EditorialEdge[],
  direction: "LR" | "TD",
): Map<string, number> {
  const rank = new Map<string, number>();
  if (!nodes.length) return rank;

  const nodeIdx = new Map<string, number>();
  const adj = new Map<string, string[]>();
  const indeg = new Map<string, number>();
  const outdeg = new Map<string, number>();

  nodes.forEach((n, i) => {
    nodeIdx.set(n.id, i);
    adj.set(n.id, []);
    indeg.set(n.id, 0);
    outdeg.set(n.id, 0);
  });

  for (const e of edges) {
    if (e.from === e.to || !adj.has(e.from) || !adj.has(e.to)) continue;
    adj.get(e.from)!.push(e.to);
    indeg.set(e.to, (indeg.get(e.to) ?? 0) + 1);
    outdeg.set(e.from, (outdeg.get(e.from) ?? 0) + 1);
  }

  const isSink = (id: string) => (outdeg.get(id) ?? 0) === 0;
  const feedsSink = new Set<string>();
  for (const [u, vs] of adj) {
    if (vs.some((v) => isSink(v))) feedsSink.add(u);
  }

  const roots = nodes.filter((n) => n.start).map((n) => n.id);
  const zeroIn = nodes.filter((n) => (indeg.get(n.id) ?? 0) === 0).map((n) => n.id);
  const rootSet = new Set<string>(roots.length ? roots : zeroIn.length ? zeroIn : [nodes[0].id]);

  // DFS to classify back-edges. From start/root nodes, explore non-sink-feeding paths
  // before sink-feeding hubs so pre-settlement steps stay in intermediate ranks;
  // from inner nodes, prefer higher out-degree hubs before leaves/dead-ends.
  const state = new Map<string, 0 | 1 | 2>();
  for (const n of nodes) state.set(n.id, 0);
  const backEdges = new Set<string>();

  const dfs = (u: string) => {
    state.set(u, 1);
    const fromRoot = rootSet.has(u);
    const neighbors = [...(adj.get(u) ?? [])].sort((a, b) => {
      const sa = isSink(a) ? 2 : fromRoot && feedsSink.has(a) ? 1 : 0;
      const sb = isSink(b) ? 2 : fromRoot && feedsSink.has(b) ? 1 : 0;
      if (sa !== sb) return sa - sb;
      if (!fromRoot) {
        const oa = outdeg.get(a) ?? 0;
        const ob = outdeg.get(b) ?? 0;
        if (oa !== ob) return ob - oa;
      }
      return (nodeIdx.get(a) ?? 0) - (nodeIdx.get(b) ?? 0);
    });

    for (const v of neighbors) {
      const st = state.get(v) ?? 0;
      if (st === 1) {
        backEdges.add(`${u}->${v}`);
      } else if (st === 0) {
        dfs(v);
      }
    }
    state.set(u, 2);
  };

  for (const r of rootSet) {
    if (state.get(r) === 0) dfs(r);
  }
  for (const n of nodes) {
    if (state.get(n.id) === 0) dfs(n.id);
  }

  // Build DAG forward adjacency (skipping self-loops and back-edges)
  const dagAdj = new Map<string, string[]>();
  const dagIndeg = new Map<string, number>();
  for (const n of nodes) {
    dagAdj.set(n.id, []);
    dagIndeg.set(n.id, 0);
  }
  const seenFwd = new Set<string>();
  for (const e of edges) {
    if (e.from === e.to || !dagAdj.has(e.from) || !dagAdj.has(e.to)) continue;
    const key = `${e.from}->${e.to}`;
    if (backEdges.has(key) || seenFwd.has(key)) continue;
    seenFwd.add(key);
    dagAdj.get(e.from)!.push(e.to);
    dagIndeg.set(e.to, (dagIndeg.get(e.to) ?? 0) + 1);
  }

  // Kahn topological longest-path layering
  const queue: string[] = [];
  for (const n of nodes) {
    if ((dagIndeg.get(n.id) ?? 0) === 0) {
      rank.set(n.id, 0);
      queue.push(n.id);
    }
  }
  for (let i = 0; i < queue.length; i++) {
    const u = queue[i];
    const ru = rank.get(u) ?? 0;
    for (const v of dagAdj.get(u) ?? []) {
      rank.set(v, Math.max(rank.get(v) ?? 0, ru + 1));
      const nextIn = (dagIndeg.get(v) ?? 1) - 1;
      dagIndeg.set(v, nextIn);
      if (nextIn === 0) queue.push(v);
    }
  }

  for (const n of nodes) {
    if (!rank.has(n.id)) rank.set(n.id, 0);
  }

  // In TD mode, push pure zero-outdegree leaf nodes at least 1 rank below their predecessors
  if (direction === "TD") {
    for (const n of nodes) {
      if (!rank.has(n.id)) rank.set(n.id, 0);
    }
  }
  return rank;
}

/** Crossing minimization: 6 alternating barycenter sweeps + adjacent-pair local sifting. */
export function orderRanks(
  byRank: LayoutNode[][],
  edges: EditorialEdge[],
  zoneOrder: Map<string, number>,
): void {
  const maxRank = byRank.length - 1;
  const nodeById = new Map<string, LayoutNode>();
  const incident = new Map<string, string[]>();
  const outDeg = new Map<string, number>();

  for (const list of byRank) {
    for (const n of list) {
      nodeById.set(n.id, n);
      incident.set(n.id, []);
      outDeg.set(n.id, 0);
    }
  }
  for (const e of edges) {
    if (e.from === e.to || !nodeById.has(e.from) || !nodeById.has(e.to)) continue;
    incident.get(e.from)!.push(e.to);
    incident.get(e.to)!.push(e.from);
    outDeg.set(e.from, (outDeg.get(e.from) ?? 0) + 1);
  }

  const syncOrder = () => {
    for (const list of byRank) {
      list.forEach((n, i) => {
        n.order = i;
      });
    }
  };

  for (const list of byRank) {
    list.sort((a, b) => {
      const za = zoneOrder.get(a.zone ?? "") ?? 0;
      const zb = zoneOrder.get(b.zone ?? "") ?? 0;
      if (za !== zb) return za - zb;
      const sa = a.start ? 0 : 1;
      const sb = b.start ? 0 : 1;
      if (sa !== sb) return sa - sb;
      // Keep terminal sinks grouped together above continuing/loopback nodes on tie-breaks
      const sinkA = (outDeg.get(a.id) ?? 0) === 0 ? 0 : 1;
      const sinkB = (outDeg.get(b.id) ?? 0) === 0 ? 0 : 1;
      if (sinkA !== sinkB) return sinkA - sinkB;
      return (a.phaseColor ?? "").localeCompare(b.phaseColor ?? "");
    });
  }
  syncOrder();

  const barycenter = (n: LayoutNode, targetRank: number | "all") => {
    const peers = (incident.get(n.id) ?? []).filter((pid) => {
      const p = nodeById.get(pid);
      if (!p) return false;
      if (targetRank === "all") return p.rank !== n.rank;
      return p.rank === targetRank;
    });
    if (!peers.length) return n.order;
    return peers.reduce((s, pid) => s + nodeById.get(pid)!.order, 0) / peers.length;
  };

  for (let pass = 0; pass < 6; pass++) {
    if (pass % 2 === 0) {
      for (let r = 1; r <= maxRank; r++) {
        byRank[r].sort((a, b) => {
          const za = zoneOrder.get(a.zone ?? "") ?? 0;
          const zb = zoneOrder.get(b.zone ?? "") ?? 0;
          if (za !== zb) return za - zb;
          return barycenter(a, r - 1) - barycenter(b, r - 1) || a.order - b.order;
        });
        byRank[r].forEach((n, i) => {
          n.order = i;
        });
      }
    } else {
      for (let r = maxRank - 1; r >= 0; r--) {
        byRank[r].sort((a, b) => {
          const za = zoneOrder.get(a.zone ?? "") ?? 0;
          const zb = zoneOrder.get(b.zone ?? "") ?? 0;
          if (za !== zb) return za - zb;
          return barycenter(a, r + 1) - barycenter(b, r + 1) || a.order - b.order;
        });
        byRank[r].forEach((n, i) => {
          n.order = i;
        });
      }
    }
  }

  // Count crossings involving two nodes in the same rank against adjacent & nearby ranks
  const pairCrossings = (a: LayoutNode, b: LayoutNode): number => {
    let cross = 0;
    const aPeers = (incident.get(a.id) ?? [])
      .map((id) => nodeById.get(id)!)
      .filter((p) => p && p.rank !== a.rank);
    const bPeers = (incident.get(b.id) ?? [])
      .map((id) => nodeById.get(id)!)
      .filter((p) => p && p.rank !== b.rank);
    for (const pa of aPeers) {
      for (const pb of bPeers) {
        const sameSide = (pa.rank < a.rank && pb.rank < b.rank) || (pa.rank > a.rank && pb.rank > b.rank);
        if (!sameSide) continue;
        if (pa.order > pb.order) cross++;
      }
    }
    return cross;
  };

  for (let pass = 0; pass < 4; pass++) {
    let improved = false;
    for (const list of byRank) {
      for (let i = 0; i < list.length - 1; i++) {
        const a = list[i];
        const b = list[i + 1];
        if ((a.zone ?? "") !== (b.zone ?? "")) continue;
        if (pairCrossings(b, a) < pairCrossings(a, b)) {
          list[i] = b;
          list[i + 1] = a;
          b.order = i;
          a.order = i + 1;
          improved = true;
        }
      }
    }
    if (!improved) break;
  }
  syncOrder();
}

export function nodeSize(
  n: EditorialNode,
  dir: "LR" | "TD",
  portsLeftRight: number,
  portsTopBottom: number,
  hasPhasePill: boolean,
  density: LayoutDensity = "balanced",
): { w: number; h: number; titleLines: string[]; subLines: string[] } {
  const titleWrap =
    density === "compact" ? (dir === "LR" ? 20 : 24) : density === "spacious" ? (dir === "LR" ? 26 : 30) : dir === "LR" ? 24 : 28;
  const subWrap = density === "compact" ? 24 : density === "spacious" ? 30 : 28;
  const subMultiWrap = density === "compact" ? (dir === "LR" ? 24 : 22) : dir === "LR" ? 28 : 26;
  const titleLines = wrapText(n.label, titleWrap, 3);
  let subLines: string[] = [];
  if (n.sublabelLines?.length) {
    for (const rawSub of n.sublabelLines) {
      for (const wl of wrapText(rawSub, subMultiWrap, 2)) {
        if (subLines.length < 4) subLines.push(wl);
      }
    }
  } else if (n.sublabel) {
    subLines = wrapText(n.sublabel, subWrap, 3);
  }

  const maxTitleW = Math.max(...titleLines.map((l) => textWidth(l, 13, false, 0)));
  const maxSubW = subLines.length
    ? Math.max(...subLines.map((l) => textWidth(l, 10, false, 0))) + (hasPhasePill ? 20 : 0)
    : 0;
  const tagW = n.tag ? ceil4(textWidth(n.tag, 7.5, true, 0.08) + 12) : 0;
  const badgeWidths = (n.badges ?? []).map((b) =>
    Math.max(22, ceil4(textWidth(b, 7.5, true, 0.06) + 10)),
  );
  const totalBadgesW =
    badgeWidths.reduce((s, bw) => s + bw, 0) + Math.max(0, badgeWidths.length - 1) * 4;
  const shape = n.shape ?? "box";
  const hasTopPersonIcon = shape === "person";
  const hasHeaderStrip = Boolean(n.tag || badgeWidths.length || hasTopPersonIcon);
  const headerW =
    (hasTopPersonIcon ? 22 : 0) +
    (tagW ? tagW + 10 : 0) +
    (totalBadgesW ? totalBadgesW + 10 : 0) +
    12;
  const endPad = n.end ? 22 : shape === "external" ? 16 : 0;

  const minNodeW = density === "compact" ? 128 : density === "spacious" ? 164 : 148;
  const titlePadX = density === "compact" ? 26 : density === "spacious" ? 42 : 36;
  const subPadX = density === "compact" ? 24 : density === "spacious" ? 38 : 32;
  const basePadY = density === "compact" ? 18 : density === "spacious" ? 28 : 24;
  const minNodeH = density === "compact" ? 48 : density === "spacious" ? 64 : 56;

  const titleSideNeed = n.end ? Math.max(titlePadX + endPad, 58) : titlePadX + endPad;
  let w = ceil4(Math.max(minNodeW, maxTitleW + titleSideNeed, maxSubW + subPadX, headerW + endPad));
  let h = ceil4(
    basePadY +
      titleLines.length * 17 +
      (subLines.length ? subLines.length * 14 + (hasPhasePill ? 10 : 4) : 0) +
      (hasHeaderStrip ? 20 : 0),
  );
  h = Math.max(minNodeH, h);

  if (shape === "database") {
    w = Math.max(w, density === "compact" ? 136 : 156);
    h = ceil4(h + (density === "compact" ? 12 : 16));
  } else if (shape === "queue") {
    w = ceil4(w + (density === "compact" ? 18 : 22));
  } else if (shape === "diamond") {
    w = ceil4(Math.max(w + (density === "compact" ? 42 : 52), density === "compact" ? 160 : 184));
    h = ceil4(Math.max(h + (density === "compact" ? 20 : 26), density === "compact" ? 76 : 86));
  } else if (shape === "hexagon") {
    w = ceil4(w + (density === "compact" ? 22 : 28));
  } else if (shape === "subroutine") {
    w = ceil4(w + (density === "compact" ? 20 : 24));
  } else if (shape === "circle") {
    w = ceil4(w + (density === "compact" ? 12 : 16));
  } else if (shape === "person") {
    h = ceil4(h + 6);
  }

  if (dir === "LR") {
    const portGap = portsLeftRight >= 2 ? (density === "compact" ? 20 : 24) : 14;
    h = Math.max(h, ceil4(28 + Math.max(0, portsLeftRight - 1) * portGap));
  } else {
    const portGap = portsTopBottom >= 2 ? (density === "compact" ? 20 : 24) : 18;
    w = Math.max(w, ceil4(36 + Math.max(0, portsTopBottom - 1) * portGap));
  }

  return { w, h, titleLines, subLines };
}

export function computeZoneOrder(nodes: EditorialNode[]): {
  zonePartsOf: (z?: string) => string[];
  zoneOrder: Map<string, number>;
  maxZoneDepth: number;
} {
  const zonePartsOf = (z?: string): string[] =>
    z ? z.split(" / ").map((s) => s.trim()).filter(Boolean) : [];
  type ZoneTreeNode = { children: Map<string, ZoneTreeNode>; fullPath?: string };
  const zoneTreeRoot: ZoneTreeNode = { children: new Map() };
  let maxZoneDepth = 0;
  for (const n of nodes) {
    const parts = zonePartsOf(n.zone);
    if (!parts.length) continue;
    maxZoneDepth = Math.max(maxZoneDepth, parts.length);
    let cur = zoneTreeRoot;
    for (const part of parts) {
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
    for (const child of node.children.values()) walkZoneTree(child);
  };
  walkZoneTree(zoneTreeRoot);
  zoneOrder.set("", zoneOrder.size);
  return { zonePartsOf, zoneOrder, maxZoneDepth };
}

export type SectionTopology = {
  nodeCount: number;
  edgeCount: number;
  maxRank: number;
  zoneCount: number;
  maxZoneDepth: number;
  backEdgeCount: number;
};

/** Inspect structural metrics of a graph section for presentation mode selection. */
export function analyzeSectionTopology(section: EditorialSection): SectionTopology {
  const merged = mergeParallelEdges(section.edges);
  const ranks = assignRanks(section.nodes, merged, section.direction);
  const { zoneOrder, maxZoneDepth } = computeZoneOrder(section.nodes);
  const maxRank = section.nodes.length ? Math.max(0, ...[...ranks.values()]) : 0;
  let backEdgeCount = 0;
  for (const e of merged) {
    if (e.from === e.to) continue;
    if ((ranks.get(e.to) ?? 0) < (ranks.get(e.from) ?? 0)) backEdgeCount++;
  }
  return {
    nodeCount: section.nodes.length,
    edgeCount: section.edges.length,
    maxRank,
    zoneCount: Math.max(0, zoneOrder.size - 1),
    maxZoneDepth,
    backEdgeCount,
  };
}
