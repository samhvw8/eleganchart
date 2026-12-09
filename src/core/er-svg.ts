import {
  type EditorialPhaseColor,
  type EditorialTone,
  FONT_MONO,
  FONT_SANS,
  PHASE_PALETTE,
  TONES,
  ceil4,
  escXml,
  orthoPath,
  rectsOverlap,
  renderHtmlShell,
  round4,
  segIntersectsRect,
  svgThemeStyle,
  textWidth,
} from "./editorial-svg.ts";
import { type RenderOptions, resolveThemeProfile } from "./profiles.ts";

export type ErField = {
  name: string;
  type?: string;
  keys?: string[];
  visibility?: string;
};

export type ErEntity = {
  id: string;
  label: string;
  subtitle?: string;
  phaseColor?: EditorialPhaseColor;
  tone?: EditorialTone;
  fields: ErField[];
};

export type ErRelation = {
  from: string;
  to: string;
  label?: string;
  fromCard?: string;
  toCard?: string;
  dashed?: boolean;
  kind?: "er" | "extends" | "implements" | "composition" | "aggregation";
};

export type ErDiagram = {
  kind: "er";
  id?: string;
  title?: string;
  subtitle?: string;
  direction?: "LR" | "TD";
  mode?: "er" | "class";
  entities: ErEntity[];
  relations: ErRelation[];
};

type Rect = { x: number; y: number; w: number; h: number };
type Seg = { x1: number; y1: number; x2: number; y2: number };

type SizedEntity = ErEntity & {
  rank: number;
  order: number;
  x: number;
  y: number;
  w: number;
  h: number;
  cx: number;
  cy: number;
  headerH: number;
};

function paletteOf(e: ErEntity) {
  if (e.phaseColor && (!e.tone || e.tone === "default" || e.tone === "muted")) {
    return PHASE_PALETTE[e.phaseColor];
  }
  return TONES[e.tone ?? "default"];
}

function assignEntityRanks(entities: ErEntity[], relations: ErRelation[]): Map<string, number> {
  const rank = new Map<string, number>();
  const inDeg = new Map<string, number>();
  const fwd = new Map<string, string[]>();
  for (const e of entities) {
    inDeg.set(e.id, 0);
    fwd.set(e.id, []);
  }
  // Break back-edges with simple DFS
  const visiting = new Set<string>();
  const visited = new Set<string>();
  const adj = new Map<string, string[]>();
  for (const e of entities) adj.set(e.id, []);
  for (const r of relations) {
    if (r.from !== r.to && adj.has(r.from) && adj.has(r.to)) {
      adj.get(r.from)!.push(r.to);
    }
  }
  const back = new Set<string>();
  const dfs = (u: string) => {
    visiting.add(u);
    for (const v of adj.get(u) ?? []) {
      if (visiting.has(v)) back.add(`${u}->${v}`);
      else if (!visited.has(v)) dfs(v);
    }
    visiting.delete(u);
    visited.add(u);
  };
  for (const e of entities) if (!visited.has(e.id)) dfs(e.id);

  for (const r of relations) {
    if (r.from === r.to || !fwd.has(r.from) || !fwd.has(r.to)) continue;
    if (back.has(`${r.from}->${r.to}`)) continue;
    fwd.get(r.from)!.push(r.to);
    inDeg.set(r.to, (inDeg.get(r.to) ?? 0) + 1);
  }

  const queue: string[] = [];
  for (const e of entities) {
    if ((inDeg.get(e.id) ?? 0) === 0) {
      rank.set(e.id, 0);
      queue.push(e.id);
    }
  }
  for (let head = 0; head < queue.length; head++) {
    const u = queue[head];
    const ru = rank.get(u) ?? 0;
    for (const v of fwd.get(u) ?? []) {
      rank.set(v, Math.max(rank.get(v) ?? 0, ru + 1));
      const d = (inDeg.get(v) ?? 0) - 1;
      inDeg.set(v, d);
      if (d <= 0 && !queue.includes(v)) queue.push(v);
    }
  }
  for (const e of entities) {
    if (!rank.has(e.id)) rank.set(e.id, 0);
  }
  return rank;
}

export function renderErSvg(
  diagram: ErDiagram,
  slugPrefix = "er",
  options?: RenderOptions,
): { svg: string; width: number; height: number } {
  const profile = resolveThemeProfile(options?.profile);
  const entities = diagram.entities;
  if (!entities.length) {
    throw new Error("ER/Class diagram must define at least one entity.");
  }

  const dir = diagram.direction ?? "LR";
  const ranks = assignEntityRanks(entities, diagram.relations);

  const entityMap = new Map<string, SizedEntity>();
  for (const e of entities) {
    const titleW = textWidth(e.label, 12.5, false, 0);
    const subW = e.subtitle ? textWidth(e.subtitle, 9.5, false, 0) : 0;
    let maxRowW = Math.max(titleW + 32, subW + 28, 176);
    for (const f of e.fields) {
      const nameStr = f.visibility ? `${f.visibility} ${f.name}` : f.name;
      const nameW = textWidth(nameStr, 10.5, true, 0);
      const typeW = f.type ? textWidth(f.type, 10, true, 0) + 18 : 0;
      const keyW = (f.keys ?? []).reduce((s, k) => s + Math.max(20, ceil4(textWidth(k, 7.5, true, 0.05) + 10)) + 4, 0);
      maxRowW = Math.max(maxRowW, nameW + typeW + keyW + 34);
    }
    const headerH = e.subtitle ? 44 : 34;
    const rowsH = e.fields.length ? e.fields.length * 21 + 10 : 12;
    const w = ceil4(maxRowW);
    const h = ceil4(headerH + rowsH);
    entityMap.set(e.id, {
      ...e,
      rank: ranks.get(e.id) ?? 0,
      order: 0,
      x: 0,
      y: 0,
      w,
      h,
      cx: 0,
      cy: 0,
      headerH,
    });
  }

  const maxRank = Math.max(0, ...[...entityMap.values()].map((n) => n.rank));
  const byRank: SizedEntity[][] = Array.from({ length: maxRank + 1 }, () => []);
  for (const n of entityMap.values()) byRank[n.rank].push(n);
  for (const list of byRank) {
    list.forEach((n, i) => {
      n.order = i;
    });
  }

  // Simple 4-pass barycenter ordering per rank
  for (let pass = 0; pass < 4; pass++) {
    const seq = pass % 2 === 0 ? [...Array(maxRank + 1).keys()] : [...Array(maxRank + 1).keys()].reverse();
    for (const r of seq) {
      const list = byRank[r];
      if (list.length < 2) continue;
      list.sort((a, b) => {
        const score = (node: SizedEntity) => {
          const peers = diagram.relations
            .filter((rel) => rel.from === node.id || rel.to === node.id)
            .map((rel) => entityMap.get(rel.from === node.id ? rel.to : rel.from))
            .filter((p): p is SizedEntity => Boolean(p && p.rank !== node.rank));
          if (!peers.length) return node.order;
          return peers.reduce((s, p) => s + p.order, 0) / peers.length;
        };
        return score(a) - score(b);
      });
      list.forEach((n, i) => {
        n.order = i;
      });
    }
  }

  const marginX = 40;
  const marginY = 36;
  const gutterX = 148;
  const gutterY = 96;
  const gapSameRank = 36;

  if (dir === "LR") {
    let x = marginX;
    const colHeights = byRank.map(
      (list) => list.reduce((s, n) => s + n.h, 0) + Math.max(0, list.length - 1) * gapSameRank,
    );
    const maxColH = Math.max(80, ...colHeights);
    for (let r = 0; r <= maxRank; r++) {
      const list = byRank[r];
      const maxW = Math.max(160, ...list.map((n) => n.w));
      let y = ceil4(marginY + Math.max(0, (maxColH - colHeights[r]) / 2));
      for (const n of list) {
        n.x = x + ceil4((maxW - n.w) / 2);
        n.y = y;
        n.cx = n.x + round4(n.w / 2);
        n.cy = n.y + round4(n.h / 2);
        y += n.h + gapSameRank;
      }
      x += maxW + gutterX;
    }
  } else {
    let y = marginY;
    const rowWidths = byRank.map(
      (list) => list.reduce((s, n) => s + n.w, 0) + Math.max(0, list.length - 1) * gapSameRank,
    );
    const maxRowW = Math.max(240, ...rowWidths);
    for (let r = 0; r <= maxRank; r++) {
      const list = byRank[r];
      const maxH = Math.max(80, ...list.map((n) => n.h));
      let x = ceil4(marginX + Math.max(0, (maxRowW - rowWidths[r]) / 2));
      for (const n of list) {
        n.x = x;
        n.y = y + ceil4((maxH - n.h) / 2);
        n.cx = n.x + round4(n.w / 2);
        n.cy = n.y + round4(n.h / 2);
        x += n.w + gapSameRank;
      }
      y += maxH + gutterY;
    }
  }

  // Allocate ports and route orthogonal relations
  type RelRoute = {
    rel: ErRelation;
    u: SizedEntity;
    v: SizedEntity;
    pts: { x: number; y: number }[];
    segs: Seg[];
    pathD: string;
    labelBox?: Rect & { text: string };
    fromCardPos?: { x: number; y: number };
    toCardPos?: { x: number; y: number };
  };

  const portCounts = new Map<string, number>();
  const portUsed = new Map<string, number>();
  for (const r of diagram.relations) {
    const u = entityMap.get(r.from);
    const v = entityMap.get(r.to);
    if (!u || !v) continue;
    if (u === v) continue;
    const sideU = dir === "LR" ? (v.rank >= u.rank ? "R" : "L") : v.rank >= u.rank ? "B" : "T";
    const sideV = dir === "LR" ? (v.rank >= u.rank ? "L" : "R") : v.rank >= u.rank ? "T" : "B";
    portCounts.set(`${u.id}:${sideU}`, (portCounts.get(`${u.id}:${sideU}`) ?? 0) + 1);
    portCounts.set(`${v.id}:${sideV}`, (portCounts.get(`${v.id}:${sideV}`) ?? 0) + 1);
  }

  const nextPort = (n: SizedEntity, side: "L" | "R" | "T" | "B") => {
    const k = `${n.id}:${side}`;
    const total = portCounts.get(k) ?? 1;
    const idx = portUsed.get(k) ?? 0;
    portUsed.set(k, idx + 1);
    if (side === "L" || side === "R") {
      const usableTop = n.y + Math.min(n.headerH + 10, n.h * 0.4);
      const span = Math.max(16, n.y + n.h - 12 - usableTop);
      return {
        x: side === "L" ? n.x : n.x + n.w,
        y: round4(usableTop + (span * (idx + 1)) / (total + 1)),
      };
    }
    return {
      x: round4(n.x + 12 + (Math.max(16, n.w - 24) * (idx + 1)) / (total + 1)),
      y: side === "T" ? n.y : n.y + n.h,
    };
  };

  const routes: RelRoute[] = [];
  const placedBoxes: Rect[] = [...entityMap.values()].map((n) => ({ x: n.x, y: n.y, w: n.w, h: n.h }));
  const gutterOffset = new Map<number, number>();
  const boxMinY = Math.min(...[...entityMap.values()].map((n) => n.y));
  const boxMaxY = Math.max(...[...entityMap.values()].map((n) => n.y + n.h));
  const boxMaxX = Math.max(...[...entityMap.values()].map((n) => n.x + n.w));

  for (const rel of diagram.relations) {
    const u = entityMap.get(rel.from);
    const v = entityMap.get(rel.to);
    if (!u || !v) continue;

    let pts: { x: number; y: number }[];
    if (u === v) {
      pts = [
        { x: u.cx - 22, y: u.y },
        { x: u.cx - 22, y: u.y - 32 },
        { x: u.cx + 22, y: u.y - 32 },
        { x: u.cx + 22, y: u.y },
      ];
    } else if (dir === "LR") {
      const fwd = v.rank > u.rank;
      const sameRank = v.rank === u.rank;
      const p1 = nextPort(u, sameRank || fwd ? "R" : "L");
      const p2 = nextPort(v, sameRank ? "R" : fwd ? "L" : "R");
      if (Math.abs(v.rank - u.rank) >= 2) {
        const gIdx = gutterOffset.get(-1) ?? 0;
        gutterOffset.set(-1, gIdx + 1);
        const yBus = boxMinY - 26 - gIdx * 22;
        const gOut = fwd ? u.x + u.w + 20 : u.x - 20;
        const gIn = fwd ? v.x - 20 : v.x + v.w + 20;
        pts = [p1, { x: gOut, y: p1.y }, { x: gOut, y: yBus }, { x: gIn, y: yBus }, { x: gIn, y: p2.y }, p2];
      } else if (sameRank) {
        const gIdx = gutterOffset.get(u.rank) ?? 0;
        gutterOffset.set(u.rank, gIdx + 1);
        const gx = Math.max(u.x + u.w, v.x + v.w) + 26 + gIdx * 20;
        pts = [p1, { x: gx, y: p1.y }, { x: gx, y: p2.y }, p2];
      } else if (Math.abs(p1.y - p2.y) <= 4) {
        const my = round4((p1.y + p2.y) / 2);
        pts = [{ x: p1.x, y: my }, { x: p2.x, y: my }];
      } else {
        const gIdx = gutterOffset.get(Math.min(u.rank, v.rank)) ?? 0;
        gutterOffset.set(Math.min(u.rank, v.rank), gIdx + 1);
        const midX = round4((p1.x + p2.x) / 2 + ((gIdx % 3) - 1) * 16);
        pts = [p1, { x: midX, y: p1.y }, { x: midX, y: p2.y }, p2];
      }
    } else {
      const fwd = v.rank > u.rank;
      const sameRank = v.rank === u.rank;
      const p1 = nextPort(u, sameRank || fwd ? "B" : "T");
      const p2 = nextPort(v, sameRank ? "B" : fwd ? "T" : "B");
      if (Math.abs(v.rank - u.rank) >= 2) {
        const gIdx = gutterOffset.get(-1) ?? 0;
        gutterOffset.set(-1, gIdx + 1);
        const xBus = boxMaxX + 32 + gIdx * 24;
        const gOut = fwd ? u.y + u.h + 18 : u.y - 18;
        const gIn = fwd ? v.y - 18 : v.y + v.h + 18;
        pts = [p1, { x: p1.x, y: gOut }, { x: xBus, y: gOut }, { x: xBus, y: gIn }, { x: p2.x, y: gIn }, p2];
      } else if (sameRank) {
        const gIdx = gutterOffset.get(u.rank) ?? 0;
        gutterOffset.set(u.rank, gIdx + 1);
        const gy = Math.max(u.y + u.h, v.y + v.h) + 24 + gIdx * 18;
        pts = [p1, { x: p1.x, y: gy }, { x: p2.x, y: gy }, p2];
      } else if (Math.abs(p1.x - p2.x) <= 4) {
        const mx = round4((p1.x + p2.x) / 2);
        pts = [{ x: mx, y: p1.y }, { x: mx, y: p2.y }];
      } else {
        const gIdx = gutterOffset.get(Math.min(u.rank, v.rank)) ?? 0;
        gutterOffset.set(Math.min(u.rank, v.rank), gIdx + 1);
        const midY = round4((p1.y + p2.y) / 2 + ((gIdx % 3) - 1) * 14);
        pts = [p1, { x: p1.x, y: midY }, { x: p2.x, y: midY }, p2];
      }
    }

    const segs: Seg[] = [];
    for (let i = 0; i + 1 < pts.length; i++) {
      segs.push({ x1: pts[i].x, y1: pts[i].y, x2: pts[i + 1].x, y2: pts[i + 1].y });
    }

    // Endpoint cardinality positions offset cleanly outside the entity boxes
    const ep1 = pts[0];
    const ep1Next = pts[1];
    const ep2 = pts[pts.length - 1];
    const ep2Prev = pts[pts.length - 2];
    const fromCardPos = rel.fromCard
      ? {
          x: round4(ep1.x + Math.sign(ep1Next.x - ep1.x) * 16),
          y: round4(ep1.y + Math.sign(ep1Next.y - ep1.y) * 14 - (ep1.y === ep1Next.y ? 10 : 0)),
        }
      : undefined;
    const toCardPos = rel.toCard
      ? {
          x: round4(ep2.x + Math.sign(ep2Prev.x - ep2.x) * 16),
          y: round4(ep2.y + Math.sign(ep2Prev.y - ep2.y) * 14 - (ep2.y === ep2Prev.y ? 10 : 0)),
        }
      : undefined;

    routes.push({ rel, u, v, pts, segs, pathD: "", fromCardPos, toCardPos });
  }

  // Place relationship labels without colliding with nodes or other pills
  for (const r of routes) {
    const clean = (r.rel.label ?? "").replace(/\s+/g, " ").trim();
    if (!clean) continue;
    const w = Math.max(46, ceil4(textWidth(clean, 10.5, false, 0) + 18));
    const h = 22;
    const sortedSegs = [...r.segs]
      .map((s) => ({ s, len: Math.hypot(s.x2 - s.x1, s.y2 - s.y1), isHoriz: s.y1 === s.y2 }))
      .sort((a, b) => (b.isHoriz ? 1000 : 0) + b.len - ((a.isHoriz ? 1000 : 0) + a.len));

    let chosen: Rect | undefined;
    outer: for (const item of sortedSegs) {
      if (item.len < 24) continue;
      for (const t of [0.5, 0.4, 0.6, 0.3, 0.7]) {
        const cx = round4(item.s.x1 + (item.s.x2 - item.s.x1) * t);
        const cy = round4(item.s.y1 + (item.s.y2 - item.s.y1) * t);
        const cand: Rect = { x: round4(cx - w / 2), y: round4(cy - h / 2), w, h };
        if (placedBoxes.some((b) => rectsOverlap(cand, b, 6))) continue;
        const hitsOther = routes.some(
          (other) => other !== r && other.segs.some((os) => segIntersectsRect(os, cand, 3)),
        );
        if (!hitsOther) {
          chosen = cand;
          break outer;
        }
      }
    }
    if (!chosen && sortedSegs.length) {
      const s = sortedSegs[0].s;
      const ax = round4((s.x1 + s.x2) / 2);
      const ay = round4((s.y1 + s.y2) / 2);
      for (const dy of [0, -16, 16, -28, 28, -40, 40]) {
        for (const dx of [0, -24, 24]) {
          const cand: Rect = { x: round4(ax + dx - w / 2), y: round4(ay + dy - h / 2), w, h };
          if (!placedBoxes.some((b) => rectsOverlap(cand, b, 4))) {
            chosen = cand;
            break;
          }
        }
        if (chosen) break;
      }
      chosen ??= { x: round4(ax - w / 2), y: round4(ay - h / 2), w, h };
    }
    if (chosen) {
      placedBoxes.push(chosen);
      r.labelBox = { ...chosen, text: clean };
    }
  }

  // Normalize bounds cleanly
  const allPts = [
    ...[...entityMap.values()].flatMap((n) => [
      { x: n.x, y: n.y },
      { x: n.x + n.w, y: n.y + n.h },
    ]),
    ...routes.flatMap((r) => r.pts),
    ...placedBoxes.flatMap((b) => [
      { x: b.x, y: b.y },
      { x: b.x + b.w, y: b.y + b.h },
    ]),
  ];
  const minX = Math.min(...allPts.map((p) => p.x));
  const minY = Math.min(...allPts.map((p) => p.y));
  const maxX = Math.max(...allPts.map((p) => p.x));
  const maxY = Math.max(...allPts.map((p) => p.y));
  const shiftX = ceil4(36 - minX);
  const shiftY = ceil4(32 - minY);

  for (const n of entityMap.values()) {
    n.x += shiftX;
    n.y += shiftY;
    n.cx += shiftX;
    n.cy += shiftY;
  }
  for (const r of routes) {
    r.pts = r.pts.map((p) => ({ x: p.x + shiftX, y: p.y + shiftY }));
    r.pathD = orthoPath(r.pts, 10);
    if (r.labelBox) {
      r.labelBox.x += shiftX;
      r.labelBox.y += shiftY;
    }
    if (r.fromCardPos) {
      r.fromCardPos.x += shiftX;
      r.fromCardPos.y += shiftY;
    }
    if (r.toCardPos) {
      r.toCardPos.x += shiftX;
      r.toCardPos.y += shiftY;
    }
  }

  const svgW = Math.max(760, ceil4(maxX + shiftX + 36));
  const svgH = Math.max(240, ceil4(maxY + shiftY + 32));
  const rootId = `${slugPrefix}-0-svg`;
  const titleId = `${slugPrefix}-0-title`;
  const descId = `${slugPrefix}-0-desc`;
  const mPrefix = `${slugPrefix}-0-`;
  const themeAttr =
    options?.theme === "light" || options?.theme === "dark" ? ` data-theme="${options.theme}"` : "";

  const out: string[] = [
    `<?xml version="1.0" encoding="UTF-8"?>`,
    `<svg id="${rootId}"${themeAttr} viewBox="0 0 ${svgW} ${svgH}" width="${svgW}" height="${svgH}" style="min-width:min(100%,${svgW}px)" xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="${titleId} ${descId}">`,
    `<title id="${titleId}">${escXml(diagram.title || "Entity & Class Schema")}</title>`,
    `<desc id="${descId}">${escXml(diagram.subtitle || "Orthogonal ER/Class diagram generated deterministically.")}</desc>`,
    `<defs>`,
    `  <style>${svgThemeStyle(rootId, profile)}</style>`,
    `  <pattern id="${mPrefix}grid" width="20" height="20" patternUnits="userSpaceOnUse"><circle cx="1" cy="1" r="0.85" fill="var(--sc-grid)" opacity="0.45"/></pattern>`,
    `  <filter id="${mPrefix}shadow" x="-6%" y="-8%" width="112%" height="122%"><feDropShadow dx="0" dy="1.5" stdDeviation="2.2" flood-color="#000000" flood-opacity="0.10"/></filter>`,
    `  <marker id="${mPrefix}arrow" markerWidth="9" markerHeight="7" refX="7.5" refY="3.5" orient="auto"><polygon points="0 0.5, 8.5 3.5, 0 6.5, 2 3.5" fill="var(--sc-arrow)"/></marker>`,
    `  <marker id="${mPrefix}inherit" markerWidth="11" markerHeight="9" refX="10" refY="4.5" orient="auto"><polygon points="0 0.8, 10 4.5, 0 8.2" fill="var(--sc-paper)" stroke="var(--sc-arrow)" stroke-width="1.3"/></marker>`,
  ];
  let ei = 0;
  for (const n of entityMap.values()) {
    out.push(`  <clipPath id="${mPrefix}eclip-${ei++}"><rect x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="10"/></clipPath>`);
  }
  out.push(
    `</defs>`,
    `<rect class="svg-paper" width="100%" height="100%" rx="10" fill="var(--sc-paper)" stroke="var(--sc-paper-border)" stroke-width="1"/>`,
    `<rect width="${svgW}" height="${svgH}" fill="url(#${mPrefix}grid)"/>`,
  );

  // Connectors
  for (const r of routes) {
    const dash = r.rel.dashed || r.rel.kind === "implements" ? ` stroke-dasharray="5,4"` : "";
    const marker =
      r.rel.kind === "extends" || r.rel.kind === "implements"
        ? ` marker-end="url(#${mPrefix}inherit)"`
        : r.rel.kind === "er" || !r.rel.kind
          ? ""
          : ` marker-end="url(#${mPrefix}arrow)"`;
    out.push(
      `<g class="edge" data-from="${escXml(r.rel.from)}" data-to="${escXml(r.rel.to)}"><path d="${r.pathD}" fill="none" stroke="var(--sc-paper)" stroke-width="5.5" stroke-linecap="round"/><path d="${r.pathD}" fill="none" stroke="var(--sc-edge)" stroke-width="1.5" stroke-linecap="round"${dash}${marker}/></g>`,
    );
    if (r.fromCardPos && r.rel.fromCard) {
      out.push(
        `<text x="${r.fromCardPos.x}" y="${r.fromCardPos.y}" fill="var(--sc-ink)" font-size="9.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">${escXml(r.rel.fromCard)}</text>`,
      );
    }
    if (r.toCardPos && r.rel.toCard) {
      out.push(
        `<text x="${r.toCardPos.x}" y="${r.toCardPos.y}" fill="var(--sc-ink)" font-size="9.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">${escXml(r.rel.toCard)}</text>`,
      );
    }
  }

  // Relation pills
  for (const r of routes) {
    if (!r.labelBox) continue;
    const lb = r.labelBox;
    out.push(
      `<g class="edge-label" data-from="${escXml(r.rel.from)}" data-to="${escXml(r.rel.to)}"><rect class="pill-bg" x="${lb.x}" y="${lb.y}" width="${lb.w}" height="${lb.h}" rx="11" fill="var(--sc-pill-bg)" stroke="var(--sc-pill-border)" stroke-width="1"/><text x="${lb.x + round4(lb.w / 2)}" y="${lb.y + 11}" fill="var(--sc-pill-text)" font-size="10.5" font-weight="500" font-family="${FONT_SANS}" text-anchor="middle" dominant-baseline="central">${escXml(lb.text)}</text></g>`,
    );
  }

  // Entity / Class Cards
  ei = 0;
  for (const n of entityMap.values()) {
    const pal = paletteOf(n);
    const clipId = `${mPrefix}eclip-${ei++}`;
    out.push(`<g class="node ${pal.cssClass}" data-id="${escXml(n.id)}">`);
    out.push(
      `  <rect class="node-bg" x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="10" fill="var(--sc-pill-bg)" stroke="${pal.stroke}" stroke-width="1.35" filter="url(#${mPrefix}shadow)"/>`,
      `  <g clip-path="url(#${clipId})">`,
      `    <rect x="${n.x}" y="${n.y}" width="${n.w}" height="${n.headerH}" fill="${pal.fill}"/>`,
      `    <rect x="${n.x}" y="${n.y}" width="4.5" height="${n.h}" fill="${pal.accent}"/>`,
      `  </g>`,
      `  <line x1="${n.x}" y1="${n.y + n.headerH}" x2="${n.x + n.w}" y2="${n.y + n.headerH}" stroke="${pal.stroke}" stroke-width="0.9" stroke-opacity="0.45"/>`,
      `  <text x="${n.x + 14}" y="${n.y + (n.subtitle ? 15 : 17)}" fill="var(--sc-ink)" font-size="12.5" font-weight="700" font-family="${FONT_SANS}" dominant-baseline="central">${escXml(n.label)}</text>`,
    );
    if (n.subtitle) {
      out.push(
        `  <text x="${n.x + 14}" y="${n.y + 31}" fill="${pal.subText}" font-size="9.5" font-weight="600" font-family="${FONT_MONO}" dominant-baseline="central">${escXml(n.subtitle)}</text>`,
      );
    }

    let ry = n.y + n.headerH + 14;
    for (const f of n.fields) {
      const nameStr = f.visibility ? `${f.visibility} ${f.name}` : f.name;
      out.push(
        `  <text x="${n.x + 14}" y="${ry}" fill="var(--sc-ink)" font-size="10.5" font-weight="500" font-family="${FONT_MONO}" dominant-baseline="central">${escXml(nameStr)}</text>`,
      );
      let cursorX = n.x + n.w - 10;
      for (let ki = (f.keys?.length ?? 0) - 1; ki >= 0; ki--) {
        const k = f.keys![ki];
        const kw = Math.max(20, ceil4(textWidth(k, 7.5, true, 0.05) + 10));
        const kx = cursorX - kw;
        const isPk = k.toUpperCase() === "PK";
        out.push(
          `  <rect x="${kx}" y="${ry - 7}" width="${kw}" height="14" rx="4" fill="${isPk ? "var(--sc-badge-fill)" : "var(--sc-badge-neutral-fill)"}" stroke="${isPk ? "var(--sc-badge-stroke)" : "var(--sc-pill-border)"}" stroke-width="0.8"/>`,
          `  <text x="${kx + round4(kw / 2)}" y="${ry}" fill="${isPk ? "var(--sc-badge-text)" : "var(--sc-muted)"}" font-size="7.5" font-weight="700" font-family="${FONT_MONO}" text-anchor="middle" dominant-baseline="central">${escXml(k)}</text>`,
        );
        cursorX = kx - 4;
      }
      if (f.type) {
        out.push(
          `  <text x="${cursorX}" y="${ry}" fill="var(--sc-soft)" font-size="10" font-family="${FONT_MONO}" text-anchor="end" dominant-baseline="central">${escXml(f.type)}</text>`,
        );
      }
      ry += 21;
    }
    out.push(`</g>`);
  }

  out.push(`</svg>`);
  return { svg: out.join("\n"), width: svgW, height: svgH };
}

export function renderErHtml(diagram: ErDiagram, options?: RenderOptions): string {
  const { svg, width, height } = renderErSvg(diagram, diagram.id || "er", options);
  const nameOf = new Map(diagram.entities.map((e) => [e.id, e.label]));
  const totalFields = diagram.entities.reduce((s, e) => s + e.fields.length, 0);
  return renderHtmlShell(
    {
      title: diagram.title || (diagram.mode === "class" ? "Class Diagram" : "Entity Relationship Diagram"),
      eyebrow: diagram.mode === "class" ? "ELEGANCHART · CLASS SCHEMA" : "ELEGANCHART · ER SCHEMA",
      subtitle: diagram.subtitle || `${diagram.entities.length} entities · ${diagram.relations.length} relationships`,
      metrics: [
        { label: "Entities", value: String(diagram.entities.length) },
        { label: "Fields", value: String(totalFields) },
        { label: "Relations", value: String(diagram.relations.length) },
      ],
      blocks: [
        {
          title: diagram.title || "Schema Graph",
          meta: `${diagram.entities.length} entities · ${diagram.relations.length} relations · ${width}×${height}`,
          svg,
        },
      ],
      tableHeading: "Full relationship index",
      tableHeaders: ["From", "Cardinality", "Relation", "To"],
      tableRows: diagram.relations.map((r) => [
        nameOf.get(r.from) ?? r.from,
        [r.fromCard, r.toCard].filter(Boolean).join(" → ") || (r.kind ?? "rel"),
        r.label || "→",
        nameOf.get(r.to) ?? r.to,
      ]),
      footerLeft: "eleganchart · schema family",
      footerRight: "Offline self-contained",
    },
    options,
  );
}
