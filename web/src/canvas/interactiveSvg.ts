export interface NodeOffset {
  dx: number;
  dy: number;
}

interface PathToken {
  cmd: string;
  vals: number[];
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

function shiftPathD(
  baseD: string,
  fromDelta: NodeOffset,
  toDelta: NodeOffset,
  sameNode: boolean,
): string {
  const tokens = parsePathTokens(baseD);
  if (tokens.length === 0) return baseD;

  if (sameNode) {
    return tokens
      .map((tk) => {
        if (tk.vals.length === 0) return tk.cmd;
        const shifted: string[] = [];
        for (let i = 0; i < tk.vals.length; i += 2) {
          shifted.push(
            `${(tk.vals[i] + fromDelta.dx).toFixed(1)} ${(tk.vals[i + 1] + fromDelta.dy).toFixed(1)}`,
          );
        }
        return `${tk.cmd} ${shifted.join(" ")}`;
      })
      .join(" ");
  }

  let totalPairs = 0;
  for (const tk of tokens) totalPairs += tk.vals.length / 2;
  if (totalPairs <= 1) return baseD;

  let pairIdx = 0;
  return tokens
    .map((tk) => {
      if (tk.vals.length === 0) return tk.cmd;
      const shifted: string[] = [];
      for (let i = 0; i < tk.vals.length; i += 2) {
        const w = pairIdx / (totalPairs - 1);
        const dx = fromDelta.dx * (1 - w) + toDelta.dx * w;
        const dy = fromDelta.dy * (1 - w) + toDelta.dy * w;
        shifted.push(`${(tk.vals[i] + dx).toFixed(1)} ${(tk.vals[i + 1] + dy).toFixed(1)}`);
        pairIdx += 1;
      }
      return `${tk.cmd} ${shifted.join(" ")}`;
    })
    .join(" ");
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
    for (const el of clone.querySelectorAll("[data-base-transform], [data-base-d]")) {
      el.removeAttribute("data-base-transform");
      el.removeAttribute("data-base-d");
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

    const edges = svg.querySelectorAll("g.edge[data-from][data-to]");
    for (const edge of edges) {
      const from = edge.getAttribute("data-from") ?? "";
      const to = edge.getAttribute("data-to") ?? "";
      const dFrom = this.overrides.get(from) ?? { dx: 0, dy: 0 };
      const dTo = this.overrides.get(to) ?? { dx: 0, dy: 0 };
      const paths = edge.querySelectorAll("path");
      for (const path of paths) {
        let baseD = path.getAttribute("data-base-d");
        if (baseD === null) {
          baseD = path.getAttribute("d") ?? "";
          path.setAttribute("data-base-d", baseD);
        }
        if (dFrom.dx === 0 && dFrom.dy === 0 && dTo.dx === 0 && dTo.dy === 0) {
          path.setAttribute("d", baseD);
        } else {
          path.setAttribute("d", shiftPathD(baseD, dFrom, dTo, from === to));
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
      const mx = (dFrom.dx + dTo.dx) / 2;
      const my = (dFrom.dy + dTo.dy) / 2;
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
