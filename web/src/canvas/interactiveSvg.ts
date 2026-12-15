export interface NodeOffset {
  dx: number;
  dy: number;
}

interface PathToken {
  cmd: string;
  vals: number[];
}

interface Point2D {
  x: number;
  y: number;
}

interface ShiftedPathResult {
  d: string;
  baseVerts: Point2D[];
  shiftedVerts: Point2D[];
}

function parsePathTokens(d: string): PathToken[] {
  const raw = d.match(/[MLQCTZHVSAmqlctzhvsa]|[-+]?(?:\d*\.\d+|\d+)(?:[eE][-+]?\d+)?/g);
  if (!raw) return [];
  const out: PathToken[] = [];
  let i = 0;
  let cmd = "";
  const arity: Record<string, number> = {
    M: 2,
    L: 2,
    T: 2,
    Q: 4,
    S: 4,
    C: 6,
  };
  while (i < raw.length) {
    const t = raw[i];
    if (/^[MLQCTZHVSAmqlctzhvsa]$/.test(t)) {
      cmd = t;
      i += 1;
      if (cmd === "Z" || cmd === "z") {
        out.push({ cmd, vals: [] });
      }
      continue;
    }
    const need = arity[cmd];
    if (!need || i + need > raw.length) {
      i += 1;
      continue;
    }
    const vals: number[] = [];
    for (let k = 0; k < need; k++) {
      vals.push(Number(raw[i + k]));
    }
    out.push({ cmd, vals });
    i += need;
    if (cmd === "M") cmd = "L";
  }
  return out;
}

function shiftPathWithSegments(
  baseD: string,
  fromDelta: NodeOffset,
  toDelta: NodeOffset,
  sameNode: boolean,
): ShiftedPathResult {
  const tokens = parsePathTokens(baseD);
  if (tokens.length === 0) {
    return { d: baseD, baseVerts: [], shiftedVerts: [] };
  }

  const baseVerts: Point2D[] = [];
  const shiftedVerts: Point2D[] = [];

  if (sameNode) {
    const d = tokens
      .map((tk) => {
        if (tk.vals.length === 0) return tk.cmd;
        const shifted: string[] = [];
        for (let i = 0; i < tk.vals.length; i += 2) {
          const sx = tk.vals[i] + fromDelta.dx;
          const sy = tk.vals[i + 1] + fromDelta.dy;
          shifted.push(`${sx.toFixed(1)} ${sy.toFixed(1)}`);
          if (i + 2 === tk.vals.length) {
            baseVerts.push({ x: tk.vals[i], y: tk.vals[i + 1] });
            shiftedVerts.push({ x: sx, y: sy });
          }
        }
        return `${tk.cmd} ${shifted.join(" ")}`;
      })
      .join(" ");
    return { d, baseVerts, shiftedVerts };
  }

  let totalPairs = 0;
  for (const tk of tokens) totalPairs += tk.vals.length / 2;
  if (totalPairs <= 1) {
    return { d: baseD, baseVerts: [], shiftedVerts: [] };
  }

  let pairIdx = 0;
  const d = tokens
    .map((tk) => {
      if (tk.vals.length === 0) return tk.cmd;
      const shifted: string[] = [];
      for (let i = 0; i < tk.vals.length; i += 2) {
        const w = pairIdx / (totalPairs - 1);
        const dx = fromDelta.dx * (1 - w) + toDelta.dx * w;
        const dy = fromDelta.dy * (1 - w) + toDelta.dy * w;
        const sx = tk.vals[i] + dx;
        const sy = tk.vals[i + 1] + dy;
        shifted.push(`${sx.toFixed(1)} ${sy.toFixed(1)}`);
        if (i + 2 === tk.vals.length) {
          baseVerts.push({ x: tk.vals[i], y: tk.vals[i + 1] });
          shiftedVerts.push({ x: sx, y: sy });
        }
        pairIdx += 1;
      }
      return `${tk.cmd} ${shifted.join(" ")}`;
    })
    .join(" ");
  return { d, baseVerts, shiftedVerts };
}

function projectOntoPolyline(
  pt: Point2D,
  verts: Point2D[],
): { segIdx: number; u: number; distSq: number } | null {
  if (verts.length < 2) return null;
  let best: { segIdx: number; u: number; distSq: number } | null = null;
  for (let k = 0; k < verts.length - 1; k++) {
    const a = verts[k];
    const b = verts[k + 1];
    const vx = b.x - a.x;
    const vy = b.y - a.y;
    const lenSq = vx * vx + vy * vy;
    const u =
      lenSq > 1e-9 ? Math.max(0, Math.min(1, ((pt.x - a.x) * vx + (pt.y - a.y) * vy) / lenSq)) : 0;
    const px = a.x + u * vx;
    const py = a.y + u * vy;
    const dx = pt.x - px;
    const dy = pt.y - py;
    const distSq = dx * dx + dy * dy;
    if (!best || distSq < best.distSq) {
      best = { segIdx: k, u, distSq };
    }
  }
  return best;
}

function parsePointsAttr(pointsAttr: string): Point2D[] {
  const nums = pointsAttr.match(/[-+]?(?:\d*\.\d+|\d+)(?:[eE][-+]?\d+)?/g);
  if (!nums) return [];
  const pts: Point2D[] = [];
  for (let i = 0; i + 1 < nums.length; i += 2) {
    pts.push({ x: Number(nums[i]), y: Number(nums[i + 1]) });
  }
  return pts;
}

function shiftChevronPoints(
  basePointsAttr: string,
  baseVerts: Point2D[],
  shiftedVerts: Point2D[],
  fallbackDelta: NodeOffset,
): string {
  const pts = parsePointsAttr(basePointsAttr);
  if (pts.length === 0) return basePointsAttr;

  if (pts.length === 3 && baseVerts.length >= 2 && shiftedVerts.length === baseVerts.length) {
    const midWing = {
      x: (pts[0].x + pts[2].x) / 2,
      y: (pts[0].y + pts[2].y) / 2,
    };
    const baseCenter = {
      x: (midWing.x * 3.0 + pts[1].x * 2.5) / 5.5,
      y: (midWing.y * 3.0 + pts[1].y * 2.5) / 5.5,
    };
    const dirDx = pts[1].x - midWing.x;
    const dirDy = pts[1].y - midWing.y;
    const dirLen = Math.hypot(dirDx, dirDy);
    const origDir =
      dirLen > 1e-6 ? { x: dirDx / dirLen, y: dirDy / dirLen } : { x: 1, y: 0 };
    const wingHalfRaw = Math.hypot(pts[0].x - pts[2].x, pts[0].y - pts[2].y) / 2;
    const wingHalf = wingHalfRaw > 0.5 ? wingHalfRaw : 3.5;
    const backLen = 2.5;
    const tipLen = 3.0;

    const proj = projectOntoPolyline(baseCenter, baseVerts);
    if (proj) {
      const a = shiftedVerts[proj.segIdx];
      const b = shiftedVerts[proj.segIdx + 1];
      const newCenter = {
        x: a.x + proj.u * (b.x - a.x),
        y: a.y + proj.u * (b.y - a.y),
      };
      const sdx = b.x - a.x;
      const sdy = b.y - a.y;
      const slen = Math.hypot(sdx, sdy);
      const uVec = slen > 1e-6 ? { x: sdx / slen, y: sdy / slen } : { ...origDir };
      if (uVec.x * origDir.x + uVec.y * origDir.y < 0) {
        uVec.x = -uVec.x;
        uVec.y = -uVec.y;
      }
      const nVec = { x: -uVec.y, y: uVec.x };
      const q0 = {
        x: newCenter.x - backLen * uVec.x + wingHalf * nVec.x,
        y: newCenter.y - backLen * uVec.y + wingHalf * nVec.y,
      };
      const q1 = {
        x: newCenter.x + tipLen * uVec.x,
        y: newCenter.y + tipLen * uVec.y,
      };
      const q2 = {
        x: newCenter.x - backLen * uVec.x - wingHalf * nVec.x,
        y: newCenter.y - backLen * uVec.y - wingHalf * nVec.y,
      };
      return `${q0.x.toFixed(1)},${q0.y.toFixed(1)} ${q1.x.toFixed(1)},${q1.y.toFixed(1)} ${q2.x.toFixed(1)},${q2.y.toFixed(1)}`;
    }
  }

  return pts
    .map(
      (p) => `${(p.x + fallbackDelta.dx).toFixed(1)},${(p.y + fallbackDelta.dy).toFixed(1)}`,
    )
    .join(" ");
}

function cacheBaseAttr(el: Element, baseAttr: string, attr: string): string {
  let cached = el.getAttribute(baseAttr);
  if (cached === null) {
    cached = el.getAttribute(attr) ?? "";
    el.setAttribute(baseAttr, cached);
  }
  return cached;
}

function getNodeKey(el: Element): string | null {
  return el.getAttribute("data-id") || el.getAttribute("data-entity");
}

function splitBaseTransform(el: Element): string {
  const cached = el.getAttribute("data-base-transform");
  if (cached !== null) return cached;
  const current = el.getAttribute("transform") ?? "";
  el.setAttribute("data-base-transform", current);
  return current;
}

export class InteractiveSvgController {
  private readonly stage: HTMLElement;
  private readonly viewport: HTMLElement;
  private readonly onOverrideChange: (count: number) => void;
  private readonly onZoomChange: (zoomPct: number) => void;

  private readonly overrides = new Map<string, NodeOffset>();
  private scale = 1;
  private tx = 20;
  private ty = 20;

  private dragMode: "none" | "pan" | "node" = "none";
  private dragNodeId = "";
  private dragStartClientX = 0;
  private dragStartClientY = 0;
  private dragOriginX = 0;
  private dragOriginY = 0;

  constructor(
    stage: HTMLElement,
    viewport: HTMLElement,
    opts: {
      onOverrideChange: (count: number) => void;
      onZoomChange: (zoomPct: number) => void;
    },
  ) {
    this.stage = stage;
    this.viewport = viewport;
    this.onOverrideChange = opts.onOverrideChange;
    this.onZoomChange = opts.onZoomChange;
    this.bindStageEvents();
  }

  mountSvg(svgMarkup: string, autoFit: boolean): void {
    const parser = new DOMParser();
    const parsed = parser.parseFromString(svgMarkup, "image/svg+xml");
    const svg = parsed.querySelector("svg");
    if (!svg || parsed.querySelector("parsererror")) {
      this.viewport.innerHTML = svgMarkup;
    } else {
      this.viewport.replaceChildren(document.importNode(svg, true));
    }
    this.applyAllOverridesToDom();
    if (autoFit) {
      this.fit();
    } else {
      this.applyViewportTransform();
    }
  }

  overrideCount(): number {
    return this.overrides.size;
  }

  resetOverrides(): void {
    this.overrides.clear();
    this.applyAllOverridesToDom();
    this.onOverrideChange(0);
  }

  zoomIn(): void {
    this.setZoom(this.scale * 1.18);
  }

  zoomOut(): void {
    this.setZoom(this.scale / 1.18);
  }

  setZoom(nextScale: number): void {
    this.scale = Math.min(4, Math.max(0.12, nextScale));
    this.applyViewportTransform();
  }

  fit(): void {
    const svg = this.viewport.querySelector("svg");
    if (!svg) return;
    const vb = svg.viewBox?.baseVal;
    const svgW = vb && vb.width > 0 ? vb.width : Number(svg.getAttribute("width")) || 800;
    const svgH = vb && vb.height > 0 ? vb.height : Number(svg.getAttribute("height")) || 500;
    const rect = this.stage.getBoundingClientRect();
    const pad = Math.min(44, Math.max(16, Math.round(rect.width * 0.06)));
    const availW = Math.max(140, rect.width - pad);
    const availH = Math.max(140, rect.height - pad);
    const nextScale = Math.min(1.15, Math.max(0.12, Math.min(availW / svgW, availH / svgH)));
    this.scale = nextScale;
    this.tx = Math.max(10, (rect.width - svgW * nextScale) / 2);
    this.ty = Math.max(10, (rect.height - svgH * nextScale) / 2);
    this.applyViewportTransform();
  }

  serializeSvgWithOverrides(fallbackSvg: string): string {
    const svg = this.viewport.querySelector("svg");
    if (!svg) return fallbackSvg;
    const clone = svg.cloneNode(true) as SVGSVGElement;
    if (!clone.getAttribute("xmlns")) {
      clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");
    }
    for (const el of clone.querySelectorAll(
      "[data-base-transform], [data-base-d], [data-base-cx], [data-base-cy], [data-base-points], [data-base-x1], [data-base-y1], [data-base-x2], [data-base-y2]",
    )) {
      el.removeAttribute("data-base-transform");
      el.removeAttribute("data-base-d");
      el.removeAttribute("data-base-cx");
      el.removeAttribute("data-base-cy");
      el.removeAttribute("data-base-points");
      el.removeAttribute("data-base-x1");
      el.removeAttribute("data-base-y1");
      el.removeAttribute("data-base-x2");
      el.removeAttribute("data-base-y2");
    }
    return new XMLSerializer().serializeToString(clone);
  }

  bakeOverridesIntoHtml(rawHtml: string): string {
    if (this.overrides.size === 0) return rawHtml;
    const svg = this.viewport.querySelector("svg");
    if (!svg) return rawHtml;
    const updatedSvg = this.serializeSvgWithOverrides("");
    if (!updatedSvg) return rawHtml;

    const firstStart = rawHtml.indexOf("<svg");
    if (firstStart === -1) return rawHtml;
    let depth = 0;
    let pos = firstStart;
    while (pos < rawHtml.length) {
      const nextOpen = rawHtml.indexOf("<svg", pos);
      const nextClose = rawHtml.indexOf("</svg>", pos);
      if (nextClose === -1) break;
      if (nextOpen !== -1 && nextOpen < nextClose) {
        depth += 1;
        pos = nextOpen + 4;
      } else {
        depth -= 1;
        pos = nextClose + 6;
        if (depth === 0) {
          return rawHtml.slice(0, firstStart) + updatedSvg + rawHtml.slice(pos);
        }
      }
    }
    return rawHtml;
  }

  private applyViewportTransform(): void {
    this.viewport.style.transform = `translate(${this.tx.toFixed(1)}px, ${this.ty.toFixed(1)}px) scale(${this.scale.toFixed(4)})`;
    this.onZoomChange(Math.round(this.scale * 100));
  }

  private applyAllOverridesToDom(): void {
    const svg = this.viewport.querySelector("svg");
    if (!svg) return;

    const nodes = svg.querySelectorAll("g.node[data-id], g.er-entity[data-entity]");
    for (const node of nodes) {
      const id = getNodeKey(node);
      if (!id) continue;
      const base = splitBaseTransform(node);
      const delta = this.overrides.get(id);
      if (delta && (Math.abs(delta.dx) > 0.05 || Math.abs(delta.dy) > 0.05)) {
        const next = `${base} translate(${delta.dx.toFixed(1)}, ${delta.dy.toFixed(1)})`.trim();
        node.setAttribute("transform", next);
        node.classList.add("is-repositioned");
      } else {
        if (base) node.setAttribute("transform", base);
        else node.removeAttribute("transform");
        node.classList.remove("is-repositioned");
      }
    }

    const edgePaths = new Map<string, Array<{ baseVerts: Point2D[]; shiftedVerts: Point2D[] }>>();
    const edges = svg.querySelectorAll("g.edge[data-from][data-to]");
    for (const edge of edges) {
      const from = edge.getAttribute("data-from") ?? "";
      const to = edge.getAttribute("data-to") ?? "";
      const dFrom = this.overrides.get(from) ?? { dx: 0, dy: 0 };
      const dTo = this.overrides.get(to) ?? { dx: 0, dy: 0 };
      const hasDelta = dFrom.dx !== 0 || dFrom.dy !== 0 || dTo.dx !== 0 || dTo.dy !== 0;
      const midDelta = { dx: (dFrom.dx + dTo.dx) / 2, dy: (dFrom.dy + dTo.dy) / 2 };

      let primaryBaseVerts: Point2D[] = [];
      let primaryShiftedVerts: Point2D[] = [];
      const paths = edge.querySelectorAll("path");
      for (const path of paths) {
        const baseD = cacheBaseAttr(path, "data-base-d", "d");
        if (!hasDelta) {
          path.setAttribute("d", baseD);
          continue;
        }
        const shifted = shiftPathWithSegments(baseD, dFrom, dTo, from === to);
        path.setAttribute("d", shifted.d);
        if (shifted.baseVerts.length >= 2) {
          if (primaryBaseVerts.length === 0 || path.classList.contains("edge-stroke")) {
            primaryBaseVerts = shifted.baseVerts;
            primaryShiftedVerts = shifted.shiftedVerts;
          }
          const key = `${from}\0${to}`;
          let list = edgePaths.get(key);
          if (!list) {
            list = [];
            edgePaths.set(key, list);
          }
          list.push({ baseVerts: shifted.baseVerts, shiftedVerts: shifted.shiftedVerts });
        }
      }

      for (const circle of edge.querySelectorAll("circle")) {
        const baseCx = cacheBaseAttr(circle, "data-base-cx", "cx");
        const baseCy = cacheBaseAttr(circle, "data-base-cy", "cy");
        if (!hasDelta) {
          circle.setAttribute("cx", baseCx);
          circle.setAttribute("cy", baseCy);
          continue;
        }
        const cx = Number(baseCx);
        const cy = Number(baseCy);
        if (circle.classList.contains("edge-origin") || primaryBaseVerts.length < 2) {
          circle.setAttribute("cx", (cx + dFrom.dx).toFixed(1));
          circle.setAttribute("cy", (cy + dFrom.dy).toFixed(1));
        } else {
          const proj = projectOntoPolyline({ x: cx, y: cy }, primaryBaseVerts);
          if (proj && primaryShiftedVerts.length === primaryBaseVerts.length) {
            const a = primaryShiftedVerts[proj.segIdx];
            const b = primaryShiftedVerts[proj.segIdx + 1];
            circle.setAttribute("cx", (a.x + proj.u * (b.x - a.x)).toFixed(1));
            circle.setAttribute("cy", (a.y + proj.u * (b.y - a.y)).toFixed(1));
          } else {
            circle.setAttribute("cx", (cx + midDelta.dx).toFixed(1));
            circle.setAttribute("cy", (cy + midDelta.dy).toFixed(1));
          }
        }
      }

      for (const poly of edge.querySelectorAll("polyline")) {
        const basePoints = cacheBaseAttr(poly, "data-base-points", "points");
        if (!hasDelta) {
          poly.setAttribute("points", basePoints);
        } else {
          poly.setAttribute(
            "points",
            shiftChevronPoints(basePoints, primaryBaseVerts, primaryShiftedVerts, midDelta),
          );
        }
      }

      for (const line of edge.querySelectorAll("line")) {
        const baseX1 = cacheBaseAttr(line, "data-base-x1", "x1");
        const baseY1 = cacheBaseAttr(line, "data-base-y1", "y1");
        const baseX2 = cacheBaseAttr(line, "data-base-x2", "x2");
        const baseY2 = cacheBaseAttr(line, "data-base-y2", "y2");
        if (!hasDelta) {
          line.setAttribute("x1", baseX1);
          line.setAttribute("y1", baseY1);
          line.setAttribute("x2", baseX2);
          line.setAttribute("y2", baseY2);
        } else {
          line.setAttribute("x1", (Number(baseX1) + dFrom.dx).toFixed(1));
          line.setAttribute("y1", (Number(baseY1) + dFrom.dy).toFixed(1));
          line.setAttribute("x2", (Number(baseX2) + dTo.dx).toFixed(1));
          line.setAttribute("y2", (Number(baseY2) + dTo.dy).toFixed(1));
        }
      }
    }

    const pills = svg.querySelectorAll("g.edge-label[data-from][data-to]");
    for (const pill of pills) {
      const from = pill.getAttribute("data-from") ?? "";
      const to = pill.getAttribute("data-to") ?? "";
      const dFrom = this.overrides.get(from) ?? { dx: 0, dy: 0 };
      const dTo = this.overrides.get(to) ?? { dx: 0, dy: 0 };
      const base = splitBaseTransform(pill);
      let mx = (dFrom.dx + dTo.dx) / 2;
      let my = (dFrom.dy + dTo.dy) / 2;
      if (from !== to && (dFrom.dx !== 0 || dFrom.dy !== 0 || dTo.dx !== 0 || dTo.dy !== 0)) {
        const candidates = edgePaths.get(`${from}\0${to}`);
        const rect = pill.querySelector("rect.pill-bg") ?? pill.querySelector("rect");
        if (candidates && candidates.length > 0 && rect) {
          const rx = Number(rect.getAttribute("x") ?? "0");
          const ry = Number(rect.getAttribute("y") ?? "0");
          const rw = Number(rect.getAttribute("width") ?? "0");
          const rh = Number(rect.getAttribute("height") ?? "0");
          const center = { x: rx + rw / 2, y: ry + rh / 2 };
          let bestDistSq = Infinity;
          for (const cand of candidates) {
            const proj = projectOntoPolyline(center, cand.baseVerts);
            if (proj && proj.distSq < bestDistSq) {
              bestDistSq = proj.distSq;
              const ba = cand.baseVerts[proj.segIdx];
              const bb = cand.baseVerts[proj.segIdx + 1];
              const sa = cand.shiftedVerts[proj.segIdx];
              const sb = cand.shiftedVerts[proj.segIdx + 1];
              const basePtX = ba.x + proj.u * (bb.x - ba.x);
              const basePtY = ba.y + proj.u * (bb.y - ba.y);
              const shiftedPtX = sa.x + proj.u * (sb.x - sa.x);
              const shiftedPtY = sa.y + proj.u * (sb.y - sa.y);
              mx = shiftedPtX - basePtX;
              my = shiftedPtY - basePtY;
            }
          }
        }
      }
      if (Math.abs(mx) > 0.05 || Math.abs(my) > 0.05) {
        pill.setAttribute("transform", `${base} translate(${mx.toFixed(1)}, ${my.toFixed(1)})`.trim());
      } else if (base) {
        pill.setAttribute("transform", base);
      } else {
        pill.removeAttribute("transform");
      }
    }
  }

  private bindStageEvents(): void {
    this.stage.addEventListener(
      "wheel",
      (ev) => {
        ev.preventDefault();
        const rect = this.stage.getBoundingClientRect();
        const cx = ev.clientX - rect.left;
        const cy = ev.clientY - rect.top;
        const factor = ev.deltaY < 0 ? 1.1 : 0.91;
        const nextScale = Math.min(4, Math.max(0.2, this.scale * factor));
        const ratio = nextScale / this.scale;
        this.tx = cx - (cx - this.tx) * ratio;
        this.ty = cy - (cy - this.ty) * ratio;
        this.scale = nextScale;
        this.applyViewportTransform();
      },
      { passive: false },
    );

    this.stage.addEventListener("pointerdown", (ev) => {
      if (ev.button !== 0) return;
      const target = ev.target as Element | null;
      const nodeEl = target?.closest("g.node[data-id], g.er-entity[data-entity]");
      this.dragStartClientX = ev.clientX;
      this.dragStartClientY = ev.clientY;

      if (nodeEl) {
        const key = getNodeKey(nodeEl);
        if (!key) return;
        const prev = this.overrides.get(key) ?? { dx: 0, dy: 0 };
        this.dragMode = "node";
        this.dragNodeId = key;
        this.dragOriginX = prev.dx;
        this.dragOriginY = prev.dy;
        this.stage.classList.add("is-dragging-node");
        this.stage.setPointerCapture(ev.pointerId);
        ev.preventDefault();
        return;
      }

      this.dragMode = "pan";
      this.dragOriginX = this.tx;
      this.dragOriginY = this.ty;
      this.stage.classList.add("is-panning");
      this.stage.setPointerCapture(ev.pointerId);
    });

    this.stage.addEventListener("pointermove", (ev) => {
      if (this.dragMode === "none") return;
      const dxScreen = ev.clientX - this.dragStartClientX;
      const dyScreen = ev.clientY - this.dragStartClientY;

      if (this.dragMode === "pan") {
        this.tx = this.dragOriginX + dxScreen;
        this.ty = this.dragOriginY + dyScreen;
        this.applyViewportTransform();
        return;
      }

      if (this.dragMode === "node") {
        const nextDx = this.dragOriginX + dxScreen / this.scale;
        const nextDy = this.dragOriginY + dyScreen / this.scale;
        if (Math.abs(nextDx) < 0.5 && Math.abs(nextDy) < 0.5) {
          this.overrides.delete(this.dragNodeId);
        } else {
          this.overrides.set(this.dragNodeId, { dx: nextDx, dy: nextDy });
        }
        this.applyAllOverridesToDom();
        this.onOverrideChange(this.overrides.size);
      }
    });

    const endDrag = (ev: PointerEvent) => {
      if (this.dragMode === "none") return;
      if (this.stage.hasPointerCapture(ev.pointerId)) {
        this.stage.releasePointerCapture(ev.pointerId);
      }
      this.dragMode = "none";
      this.dragNodeId = "";
      this.stage.classList.remove("is-dragging-node", "is-panning");
    };

    this.stage.addEventListener("pointerup", endDrag);
    this.stage.addEventListener("pointercancel", endDrag);
  }
}
