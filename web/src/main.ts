import { InteractiveSvgController } from "./canvas/interactiveSvg";
import { EXAMPLES } from "./examples";

interface Diagnostic {
  line: number | null;
  column: number | null;
  severity: "error" | "warning";
  message: string;
  snippet: string | null;
}

interface WorkerResultMsg {
  type: "result";
  rev: number;
  format: string;
  ok: boolean;
  recovered: boolean;
  cached?: boolean;
  family: string | null;
  title: string | null;
  output: string | null;
  durationMs: number;
  diagnostics: Diagnostic[];
}

interface WorkerReadyMsg {
  type: "ready";
  catalog: {
    presets: Array<{ name: string }>;
  };
}

type WorkerOutMsg = WorkerResultMsg | WorkerReadyMsg;

interface AppState {
  exampleId: string;
  source: string;
  from: string;
  preset: string;
  layout: string;
  edgeStyle: string;
  motion: string;
  theme: string;
  activeTab: "svg" | "html";
  studio: "paper" | "dark";
}

function encodeUtf8Base64(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin);
}

function decodeUtf8Base64(b64: string): string {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return new TextDecoder().decode(bytes);
}

const el = {
  exampleSelect: document.getElementById("example-select") as HTMLSelectElement,
  fromSelect: document.getElementById("from-select") as HTMLSelectElement,
  presetSelect: document.getElementById("preset-select") as HTMLSelectElement,
  presetSwatchStrip: document.getElementById("preset-swatch-strip") as HTMLElement,
  galleryBtn: document.getElementById("gallery-btn") as HTMLButtonElement,
  galleryModal: document.getElementById("plate-gallery-modal") as HTMLElement,
  galleryCount: document.getElementById("gallery-count") as HTMLElement,
  galleryCloseBtn: document.getElementById("gallery-close-btn") as HTMLButtonElement,
  gallerySearch: document.getElementById("gallery-search") as HTMLInputElement,
  galleryGroupPills: document.getElementById("gallery-group-pills") as HTMLElement,
  galleryGrid: document.getElementById("gallery-grid") as HTMLElement,
  layoutSelect: document.getElementById("layout-select") as HTMLSelectElement,
  edgeSelect: document.getElementById("edge-select") as HTMLSelectElement,
  motionSelect: document.getElementById("motion-select") as HTMLSelectElement,
  themeSelect: document.getElementById("theme-select") as HTMLSelectElement,
  studioBtn: document.getElementById("studio-theme-btn") as HTMLButtonElement,
  shareBtn: document.getElementById("share-btn") as HTMLButtonElement,
  shoulderRail: document.getElementById("shoulder-rail") as HTMLElement,
  guideWords: document.getElementById("guide-words") as HTMLElement,
  plateCaption: document.getElementById("plate-caption") as HTMLElement,
  plateColophon: document.getElementById("plate-colophon") as HTMLElement,
  mobileViewPlate: document.getElementById("mobile-view-plate") as HTMLButtonElement,
  mobileViewSource: document.getElementById("mobile-view-source") as HTMLButtonElement,
  mobileParamsBtn: document.getElementById("mobile-params-btn") as HTMLButtonElement,
  toolbarControls: document.getElementById("toolbar-controls") as HTMLElement,
  editorPane: document.getElementById("editor-pane") as HTMLElement,
  fileInput: document.getElementById("file-input") as HTMLInputElement,
  dropOverlay: document.getElementById("drop-overlay") as HTMLElement,
  gutter: document.getElementById("gutter") as HTMLElement,
  editor: document.getElementById("source-editor") as HTMLTextAreaElement,
  familyBadge: document.getElementById("family-badge") as HTMLElement,
  diagSummary: document.getElementById("diag-summary") as HTMLElement,
  diagList: document.getElementById("diag-list") as HTMLUListElement,
  tabSvg: document.getElementById("tab-svg") as HTMLButtonElement,
  tabHtml: document.getElementById("tab-html") as HTMLButtonElement,
  statusPill: document.getElementById("status-pill") as HTMLElement,
  staleBanner: document.getElementById("stale-banner") as HTMLElement,
  resetNodesBtn: document.getElementById("reset-nodes-btn") as HTMLButtonElement,
  zoomOutBtn: document.getElementById("zoom-out-btn") as HTMLButtonElement,
  zoomInBtn: document.getElementById("zoom-in-btn") as HTMLButtonElement,
  zoomFitBtn: document.getElementById("zoom-fit-btn") as HTMLButtonElement,
  zoomReadout: document.getElementById("zoom-readout") as HTMLElement,
  zoomControls: document.getElementById("zoom-controls") as HTMLElement,
  svgStage: document.getElementById("svg-stage") as HTMLElement,
  svgViewport: document.getElementById("svg-viewport") as HTMLElement,
  htmlStage: document.getElementById("html-stage") as HTMLElement,
  htmlIframe: document.getElementById("html-iframe") as HTMLIFrameElement,
  htmlSourceCode: document.getElementById("html-source-code") as HTMLElement,
  downloadSvgBtn: document.getElementById("download-svg-btn") as HTMLButtonElement,
  downloadPngBtn: document.getElementById("download-png-btn") as HTMLButtonElement,
  downloadHtmlBtn: document.getElementById("download-html-btn") as HTMLButtonElement,
  copyOutputBtn: document.getElementById("copy-output-btn") as HTMLButtonElement,
  dragSvgChip: document.getElementById("drag-svg-chip") as HTMLElement,
  dragHtmlChip: document.getElementById("drag-html-chip") as HTMLElement,
  splitResizer: document.getElementById("split-resizer") as HTMLElement,
  workspace: document.querySelector(".workspace") as HTMLElement,
};

function loadInitialState(): AppState {
  const first = EXAMPLES.find((ex) => ex.id === "c4-checkout") ?? EXAMPLES[0];
  const base: AppState = {
    exampleId: first.id,
    source: first.source,
    from: first.from,
    preset: first.preset,
    layout: first.layout,
    edgeStyle: "rounded",
    motion: "off",
    theme: "auto",
    activeTab: "svg",
    studio: "paper",
  };
  if (location.hash.startsWith("#state=")) {
    try {
      const parsed = JSON.parse(decodeUtf8Base64(location.hash.slice(7)));
      return { ...base, ...parsed };
    } catch {
      return base;
    }
  }
  return base;
}

const RAIL_META: Record<string, { short: string; label: string }> = {
  "Pattern & Concept Atlas": { short: "ATLAS", label: "ATLAS" },
  "Architecture & C4": { short: "C4", label: "STACK" },
  "Statecharts, Flows & Swimlanes": { short: "FLOW", label: "FLOW" },
  "Sequence, ER & UML": { short: "SEQ", label: "SCHEMA" },
  "Planning, Data & Systems": { short: "DATA", label: "CHARTS" },
  "Importers (D2, DOT, PlantUML)": { short: "DSL", label: "IMPORT" },
};

function getGroupRange(grp: string): { short: string; range: string } {
  const firstIdx = EXAMPLES.findIndex((ex) => ex.group === grp);
  let lastIdx = firstIdx;
  for (let i = EXAMPLES.length - 1; i >= 0; i--) {
    if (EXAMPLES[i].group === grp) {
      lastIdx = i;
      break;
    }
  }
  const meta = RAIL_META[grp] ?? {
    short: grp.slice(0, 6).toUpperCase(),
    label: grp.slice(0, 8).toUpperCase(),
  };
  const start = String(Math.max(1, firstIdx + 1)).padStart(2, "0");
  const end = String(Math.max(1, lastIdx + 1)).padStart(2, "0");
  return {
    short: `${start} ${meta.short}`,
    range: `${start} — ${end} ${meta.label}`,
  };
}

const state = loadInitialState();
let lastValidSvg = "";
let lastValidHtml = "";
let hasFittedOnce = false;
let currentDiagnostics: Diagnostic[] = [];
let renderRev = 0;
let debounceHandle: number | null = null;
let importedLabel: string | null = null;

const svgController = new InteractiveSvgController(el.svgStage, el.svgViewport, {
  onOverrideChange(count) {
    el.resetNodesBtn.disabled = count === 0;
    el.resetNodesBtn.textContent = `Reset (${count})`;
  },
  onZoomChange(pct) {
    el.zoomReadout.textContent = `${pct}%`;
  },
});

function createWorker(): Worker {
  const worker = new Worker(new URL("./worker/render.worker.ts", import.meta.url), {
    type: "module",
  });
  worker.addEventListener("message", (ev: MessageEvent<WorkerOutMsg>) => {
    const msg = ev.data;
    if (msg.type === "ready") {
      const prevPreset = state.preset;
      const names = new Set<string>();
      const optsHtml = ['<option value="">default</option>'];
      for (const p of msg.catalog.presets ?? []) {
        if (p?.name && !names.has(p.name)) {
          names.add(p.name);
          optsHtml.push(`<option value="${p.name}">${p.name}</option>`);
        }
      }
      el.presetSelect.innerHTML = optsHtml.join("");
      el.presetSelect.value = prevPreset;
      scheduleRender(true);
      return;
    }
    if (msg.type === "result") {
      handleRenderResult(msg);
    }
  });
  worker.addEventListener("error", (ev) => {
    setStatus(`Worker restarted (${ev.message})`, "pill-warn");
    renderWorker = createWorker();
    renderWorker.postMessage({ type: "init" });
  });
  return worker;
}

let renderWorker = createWorker();
renderWorker.postMessage({ type: "init" });

function setStatus(text: string, cls: "pill-muted" | "pill-good" | "pill-warn" | "pill-bad"): void {
  el.statusPill.textContent = text;
  el.statusPill.className = `pill ${cls}`;
}

function updateGutter(): void {
  const lineCount = Math.max(1, state.source.split("\n").length);
  const diagByLine = new Map<number, "error" | "warning">();
  for (const d of currentDiagnostics) {
    if (d.line) {
      const prev = diagByLine.get(d.line);
      if (prev !== "error") diagByLine.set(d.line, d.severity);
    }
  }
  const rows: string[] = [];
  for (let i = 1; i <= lineCount; i++) {
    const sev = diagByLine.get(i);
    const cls = sev ? `gutter-line is-${sev}` : "gutter-line";
    rows.push(`<div class="${cls}">${i}</div>`);
  }
  el.gutter.innerHTML = rows.join("");
}

function renderDiagnostics(diags: Diagnostic[]): void {
  currentDiagnostics = diags;
  updateGutter();
  if (diags.length === 0) {
    el.diagSummary.textContent = "✓ 0 issues";
    el.diagSummary.className = "pill pill-good";
    el.diagList.innerHTML = "";
    return;
  }
  const hasErr = diags.some((d) => d.severity === "error");
  const icon = hasErr ? "✕" : "▲";
  el.diagSummary.textContent = `${icon} ${diags.length} ${diags.length === 1 ? "issue" : "issues"}`;
  el.diagSummary.className = `pill ${hasErr ? "pill-bad" : "pill-warn"}`;
  el.diagList.innerHTML = "";
  for (const d of diags) {
    const li = document.createElement("li");
    li.className = "diag-item";
    const loc = document.createElement("span");
    loc.className = "diag-loc";
    loc.textContent = d.line ? `L${d.line}${d.column ? `:${d.column}` : ""}` : d.severity.toUpperCase();
    const msg = document.createElement("span");
    msg.textContent = d.snippet ? `${d.message} — "${d.snippet}"` : d.message;
    li.append(loc, msg);
    if (d.line) {
      const targetLine = d.line;
      li.addEventListener("click", () => jumpToLine(targetLine));
    }
    el.diagList.appendChild(li);
  }
}

function jumpToLine(line1Based: number): void {
  const lines = el.editor.value.split("\n");
  let offset = 0;
  for (let i = 0; i < Math.min(lines.length, line1Based - 1); i++) {
    offset += lines[i].length + 1;
  }
  const end = offset + (lines[line1Based - 1]?.length ?? 0);
  el.editor.focus();
  el.editor.setSelectionRange(offset, end);
}

function currentOptions(): Record<string, unknown> {
  const resolvedTheme =
    state.theme === "auto"
      ? state.studio === "dark"
        ? "dark"
        : "light"
      : state.theme;
  const opts: Record<string, unknown> = {
    edgeStyle: state.edgeStyle,
    motion: state.motion,
    theme: resolvedTheme,
  };
  if (state.preset) opts.preset = state.preset;
  if (state.layout && state.layout !== "auto") opts.layout = state.layout;
  return opts;
}

function dispatchRender(format: "svg" | "html", rev: number): void {
  renderWorker.postMessage({
    type: "render",
    rev,
    input: state.source,
    from: state.from,
    format,
    options: currentOptions(),
  });
}

function scheduleRender(immediate = false): void {
  if (debounceHandle !== null) {
    window.clearTimeout(debounceHandle);
    debounceHandle = null;
  }
  const run = () => {
    renderRev += 1;
    setStatus("Rendering…", "pill-muted");
    dispatchRender(state.activeTab, renderRev);
  };
  if (immediate) {
    run();
  } else {
    debounceHandle = window.setTimeout(run, 80);
  }
}

function handleRenderResult(msg: WorkerResultMsg): void {
  if (msg.rev !== renderRev && msg.rev !== 0) {
    return;
  }
  if (msg.family) {
    el.familyBadge.textContent = msg.family;
  }
  renderDiagnostics(msg.diagnostics ?? []);

  if (msg.output) {
    if (msg.format === "html") {
      lastValidHtml = msg.output;
      const finalHtml = svgController.bakeOverridesIntoHtml(msg.output);
      el.htmlIframe.srcdoc = finalHtml;
      el.htmlSourceCode.textContent = finalHtml;
      updatePlateCaption(msg.title);
    } else {
      lastValidSvg = msg.output;
      svgController.mountSvg(msg.output, !hasFittedOnce);
      hasFittedOnce = true;
      const svgEl = el.svgViewport.querySelector("svg");
      const nodeCount = svgEl ? svgEl.querySelectorAll("g.node, g.er-entity").length : 0;
      const edgeCount = svgEl ? svgEl.querySelectorAll("g.edge").length : 0;
      updatePlateCaption(msg.title, nodeCount, edgeCount);
    }

    if (msg.recovered) {
      el.staleBanner.hidden = false;
      el.staleBanner.textContent = "▲ Partial diagram recovered while skipping incomplete line(s).";
      setStatus(`▲ Recovered · ${msg.durationMs} ms`, "pill-warn");
    } else {
      el.staleBanner.hidden = true;
      const tag = msg.cached ? "✓ Cached" : "✓ Ready";
      setStatus(`${tag} · ${msg.durationMs} ms`, "pill-good");
    }
    return;
  }

  // Unrecoverable error: preserve last valid output on screen cleanly.
  el.staleBanner.hidden = false;
  const firstMsg = msg.diagnostics?.[0]?.message ?? "Parse error";
  el.staleBanner.textContent = `✕ Syntax error (showing last valid diagram): ${firstMsg}`;
  setStatus("✕ Error — showing last valid", "pill-bad");
}

function switchTab(nextTab: "svg" | "html"): void {
  state.activeTab = nextTab;
  const isSvg = nextTab === "svg";
  el.tabSvg.classList.toggle("active", isSvg);
  el.tabSvg.setAttribute("aria-selected", String(isSvg));
  el.tabHtml.classList.toggle("active", !isSvg);
  el.tabHtml.setAttribute("aria-selected", String(!isSvg));
  el.svgStage.hidden = !isSvg;
  el.htmlStage.hidden = isSvg;
  el.zoomControls.style.display = isSvg ? "inline-flex" : "none";
  scheduleRender(true);
}

function getExportSvg(): string {
  return svgController.serializeSvgWithOverrides(lastValidSvg);
}

const PRESET_SWATCHES: Array<{
  name: string;
  short: string;
  label: string;
  colors: [string, string, string];
}> = [
  { name: "c4", short: "C4", label: "C4 Architectural", colors: ["#f7f9fc", "#102a43", "#b45309"] },
  { name: "report", short: "Rep", label: "Report Editorial", colors: ["#f5f5f5", "#2d3142", "#bf4520"] },
  { name: "terminal", short: "Term", label: "Terminal Dark", colors: ["#0a0a0a", "#f5f5f5", "#ff5a36"] },
  { name: "graphite", short: "Grph", label: "Graphite Mono", colors: ["#1c1b1a", "#f3efe8", "#e38b62"] },
  { name: "editorial-cool", short: "Cool", label: "Editorial Cool", colors: ["#f5f5f5", "#2d3142", "#0f766e"] },
  { name: "editorial-focus", short: "Foc", label: "Editorial Focus", colors: ["#f5f5f5", "#2d3142", "#dc2626"] },
  { name: "circuit", short: "Circ", label: "Circuit Blueprint", colors: ["#081426", "#e2edf8", "#60a5fa"] },
  { name: "live", short: "Live", label: "Live Trace", colors: ["#f8fafc", "#0f172a", "#dc2626"] },
  { name: "pattern", short: "Pat", label: "Pattern Atlas", colors: ["#f8fafc", "#0f172a", "#b45309"] },
  { name: "slides", short: "Sld", label: "Nord Slides", colors: ["#242933", "#eceff4", "#ebcb8b"] },
];

function ensurePresetSwatchStrip(): void {
  if (el.presetSwatchStrip.childElementCount > 0) return;
  for (const sw of PRESET_SWATCHES) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "swatch-chip";
    btn.dataset.preset = sw.name;
    btn.title = `${sw.label} (${sw.name})`;
    btn.innerHTML = `<span class="swatch-dots" aria-hidden="true">${sw.colors
      .map((c) => `<span class="swatch-dot" style="background:${c}"></span>`)
      .join("")}</span><span>${sw.short}</span>`;
    btn.addEventListener("click", () => {
      state.preset = sw.name;
      el.presetSelect.value = sw.name;
      syncPresetSwatchStrip();
      scheduleRender(true);
    });
    el.presetSwatchStrip.appendChild(btn);
  }
}

function syncPresetSwatchStrip(): void {
  ensurePresetSwatchStrip();
  for (const node of el.presetSwatchStrip.querySelectorAll<HTMLButtonElement>(".swatch-chip")) {
    const active = node.dataset.preset === state.preset;
    node.classList.toggle("is-active", active);
    node.setAttribute("aria-pressed", String(active));
  }
}

let gallerySelectedGroup = "ALL";
let galleryFilteredIds: string[] = [];
let galleryActiveIndex = 0;
let galleryPrevFocus: HTMLElement | null = null;

function fuzzyMatchScore(query: string, hay: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 1;
  const h = hay.toLowerCase();
  const subIdx = h.indexOf(q);
  if (subIdx >= 0) return 1000 - subIdx;
  let qi = 0;
  let score = 0;
  let streak = 0;
  for (let i = 0; i < h.length && qi < q.length; i++) {
    if (h[i] === q[qi]) {
      qi += 1;
      streak += 1;
      score += 10 + streak * 4;
    } else {
      streak = 0;
    }
  }
  return qi === q.length ? score : -1;
}

function renderGalleryGroupPills(): void {
  const groups: Array<[string, string]> = [["ALL", `All (${EXAMPLES.length})`]];
  for (const [grp, items] of getGroupedExamples()) {
    const meta = RAIL_META[grp]?.short ?? grp.slice(0, 6).toUpperCase();
    groups.push([grp, `${meta} (${items.length})`]);
  }
  el.galleryGroupPills.innerHTML = "";
  for (const [key, label] of groups) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `gallery-group-pill${gallerySelectedGroup === key ? " is-active" : ""}`;
    btn.textContent = label;
    btn.addEventListener("click", () => {
      gallerySelectedGroup = key;
      galleryActiveIndex = 0;
      renderGalleryGroupPills();
      renderGalleryGrid();
    });
    el.galleryGroupPills.appendChild(btn);
  }
}

function renderGalleryGrid(): void {
  const q = el.gallerySearch.value;
  const scored: Array<{ ex: (typeof EXAMPLES)[number]; index: number; score: number }> = [];
  for (let i = 0; i < EXAMPLES.length; i++) {
    const ex = EXAMPLES[i];
    if (gallerySelectedGroup !== "ALL" && ex.group !== gallerySelectedGroup) continue;
    const hay = `${ex.label} ${ex.id} ${ex.group} ${ex.from} ${ex.preset} ${ex.layout}`;
    const score = fuzzyMatchScore(q, hay);
    if (score > 0) scored.push({ ex, index: i, score });
  }
  if (q.trim()) {
    scored.sort((a, b) => b.score - a.score || a.index - b.index);
  }
  galleryFilteredIds = scored.map((s) => s.ex.id);
  if (galleryActiveIndex >= galleryFilteredIds.length) {
    galleryActiveIndex = Math.max(0, galleryFilteredIds.length - 1);
  }
  el.galleryCount.textContent = `${scored.length} / ${EXAMPLES.length} plates`;
  el.galleryGrid.innerHTML = "";
  if (scored.length === 0) {
    const empty = document.createElement("div");
    empty.className = "gallery-empty";
    empty.textContent = `No plates match "${q}". Clear the filter or choose All.`;
    el.galleryGrid.appendChild(empty);
    return;
  }
  for (let pos = 0; pos < scored.length; pos++) {
    const { ex, index } = scored[pos];
    const num = String(index + 1).padStart(2, "0");
    const isCurrent = ex.id === state.exampleId;
    const isSelected = pos === galleryActiveIndex;
    const card = document.createElement("button");
    card.type = "button";
    card.role = "option";
    card.setAttribute("aria-selected", String(isSelected));
    card.className = `gallery-card${isCurrent ? " is-current" : ""}${isSelected ? " is-selected" : ""}`;
    card.innerHTML = `<div class="gallery-card-top"><span class="gallery-card-num">PLATE ${num}</span><span class="gallery-card-meta">${ex.from} · ${ex.preset || "default"}</span></div><div class="gallery-card-title"></div><div class="gallery-card-group"></div>`;
    (card.querySelector(".gallery-card-title") as HTMLElement).textContent = ex.label;
    (card.querySelector(".gallery-card-group") as HTMLElement).textContent = ex.group;
    card.addEventListener("mouseenter", () => {
      galleryActiveIndex = pos;
      for (const [k, node] of el.galleryGrid.querySelectorAll<HTMLButtonElement>(".gallery-card").entries()) {
        node.classList.toggle("is-selected", k === pos);
      }
    });
    card.addEventListener("click", () => {
      closeGallery();
      selectExampleById(ex.id);
    });
    el.galleryGrid.appendChild(card);
  }
  const activeCard = el.galleryGrid.querySelector<HTMLElement>(".gallery-card.is-selected");
  activeCard?.scrollIntoView({ block: "nearest" });
}

function openGallery(): void {
  galleryPrevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  el.galleryModal.hidden = false;
  gallerySelectedGroup = "ALL";
  const curPos = EXAMPLES.findIndex((ex) => ex.id === state.exampleId);
  galleryActiveIndex = curPos >= 0 ? curPos : 0;
  el.gallerySearch.value = "";
  renderGalleryGroupPills();
  renderGalleryGrid();
  window.requestAnimationFrame(() => el.gallerySearch.focus());
}

function closeGallery(): void {
  el.galleryModal.hidden = true;
  if (galleryPrevFocus && galleryPrevFocus.isConnected) {
    galleryPrevFocus.focus();
  }
  galleryPrevFocus = null;
}

async function exportSvgAsPng(): Promise<void> {
  const rawSvg = getExportSvg();
  if (!rawSvg) return;

  const doc = new DOMParser().parseFromString(rawSvg, "image/svg+xml");
  const svgEl = doc.documentElement as unknown as SVGSVGElement;
  if (!svgEl || svgEl.tagName.toLowerCase() !== "svg") return;

  const liveSvg = el.svgViewport.querySelector("svg");
  const cs = liveSvg ? getComputedStyle(liveSvg) : null;
  const varMatches = rawSvg.match(/--sc-[a-z0-9-]+/gi) ?? [];
  const varNames = new Set<string>(["--sc-paper", "--sc-ink", ...varMatches]);
  let resolvedPaper = state.studio === "dark" ? "#1b1917" : "#fcf9f2";
  if (cs) {
    for (const name of varNames) {
      const val = cs.getPropertyValue(name).trim();
      if (val) {
        svgEl.style.setProperty(name, val);
        if (name === "--sc-paper") resolvedPaper = val;
      }
    }
  }

  let w = parseFloat(svgEl.getAttribute("width") || "0");
  let h = parseFloat(svgEl.getAttribute("height") || "0");
  const vbAttr = svgEl.getAttribute("viewBox");
  if ((!w || !h) && vbAttr) {
    const parts = vbAttr.trim().split(/[\s,]+/).map(Number);
    if (parts.length === 4 && parts[2] > 0 && parts[3] > 0) {
      w = parts[2];
      h = parts[3];
    }
  }
  w = Math.max(1, Math.round(w || 1200));
  h = Math.max(1, Math.round(h || 800));
  svgEl.setAttribute("width", String(w));
  svgEl.setAttribute("height", String(h));
  svgEl.setAttribute("xmlns", "http://www.w3.org/2000/svg");

  const serialized = new XMLSerializer().serializeToString(svgEl);
  const svgBlob = new Blob([serialized], { type: "image/svg+xml;charset=utf-8" });
  const svgUrl = URL.createObjectURL(svgBlob);
  try {
    const img = new Image();
    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error("Failed decoding SVG image"));
      img.src = svgUrl;
    });
    const scale = 2;
    const canvas = document.createElement("canvas");
    canvas.width = Math.min(16384, w * scale);
    canvas.height = Math.min(16384, h * scale);
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.fillStyle = resolvedPaper;
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const pngBlob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob((b) => resolve(b), "image/png")
    );
    if (!pngBlob) return;
    const pngUrl = URL.createObjectURL(pngBlob);
    const a = document.createElement("a");
    a.href = pngUrl;
    a.download = `${state.exampleId || "diagram"}.png`;
    a.click();
    window.setTimeout(() => URL.revokeObjectURL(pngUrl), 1000);
  } finally {
    URL.revokeObjectURL(svgUrl);
  }
}

async function renderHtmlForExport(): Promise<string> {
  if (state.activeTab === "html" && lastValidHtml) {
    return svgController.bakeOverridesIntoHtml(lastValidHtml);
  }
  return await new Promise<string>((resolve) => {
    const rev = ++renderRev;
    const onMsg = (ev: MessageEvent<WorkerOutMsg>) => {
      const m = ev.data;
      if (m.type === "result" && m.rev === rev) {
        renderWorker.removeEventListener("message", onMsg);
        resolve(svgController.bakeOverridesIntoHtml(m.output ?? lastValidHtml));
      }
    };
    renderWorker.addEventListener("message", onMsg);
    dispatchRender("html", rev);
  });
}

function downloadBlob(filename: string, mime: string, text: string): void {
  const blob = new Blob([text], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function detectFormatFromFilename(name: string): string {
  const lower = name.toLowerCase();
  if (lower.endsWith(".json") || lower.endsWith(".excalidraw")) return lower.endsWith(".excalidraw") ? "excalidraw" : "json";
  if (lower.endsWith(".d2")) return "d2";
  if (lower.endsWith(".dot") || lower.endsWith(".gv")) return "dot";
  if (lower.endsWith(".puml") || lower.endsWith(".plantuml")) return "puml";
  if (lower.endsWith(".mmd") || lower.endsWith(".mermaid")) return "mermaid";
  return "auto";
}

async function importDiagramFile(file: File): Promise<void> {
  const text = await file.text();
  importedLabel = file.name;
  state.source = text;
  state.from = detectFormatFromFilename(file.name);
  el.editor.value = text;
  el.fromSelect.value = state.from;
  hasFittedOnce = false;
  svgController.resetOverrides();
  updateLexiconChrome();
  updateGutter();
  scheduleRender(true);
}

function getGroupedExamples(): Array<[string, typeof EXAMPLES]> {
  const groups = new Map<string, typeof EXAMPLES>();
  for (const ex of EXAMPLES) {
    const bucket = groups.get(ex.group);
    if (bucket) bucket.push(ex);
    else groups.set(ex.group, [ex]);
  }
  return Array.from(groups.entries());
}

function ensureShoulderRail(): void {
  if (el.shoulderRail.childElementCount > 0) return;
  for (const [grp, items] of getGroupedExamples()) {
    const meta = getGroupRange(grp);
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "rail-tab";
    btn.dataset.group = grp;
    btn.dataset.firstId = items[0].id;
    btn.title = `${grp} (${items.length} plates)`;
    btn.innerHTML = `<span class="rail-tab-dot" aria-hidden="true"></span><span class="rail-tab-label">${meta.short}</span>`;
    btn.addEventListener("click", () => {
      const targetId = btn.dataset.firstId;
      if (targetId) selectExampleById(targetId);
    });
    el.shoulderRail.appendChild(btn);
  }
}

function updateLexiconChrome(): void {
  const idx = EXAMPLES.findIndex((ex) => ex.id === state.exampleId);
  const active = idx >= 0 ? EXAMPLES[idx] : EXAMPLES[0];
  const plateNum = String(idx >= 0 ? idx + 1 : 1).padStart(2, "0");
  const totalStr = String(EXAMPLES.length).padStart(2, "0");
  const meta = getGroupRange(active.group);
  const rangeText = meta.range;
  el.guideWords.textContent = importedLabel
    ? `IMPORT · ${importedLabel.toUpperCase()}`
    : `${rangeText} · PLATE ${plateNum} / ${totalStr}`;

  for (const node of el.shoulderRail.querySelectorAll<HTMLButtonElement>(".rail-tab")) {
    const isActive = !importedLabel && node.dataset.group === active.group;
    node.classList.toggle("is-active", isActive);
    node.setAttribute("aria-pressed", String(isActive));
  }
}

function updatePlateCaption(renderedTitle: string | null, nodeCount = 0, edgeCount = 0): void {
  const idx = EXAMPLES.findIndex((ex) => ex.id === state.exampleId);
  const active = idx >= 0 ? EXAMPLES[idx] : EXAMPLES[0];
  const plateNum = String(idx >= 0 ? idx + 1 : 1).padStart(2, "0");
  const title = importedLabel || renderedTitle || active.label.replace(/\s*\([^)]*\)\s*$/, "");
  const prefix = importedLabel
    ? `Imported Specimen — ${title}`
    : state.activeTab === "html"
      ? `Plate ${plateNum} (HTML Standalone) — ${title}`
      : `Plate ${plateNum}. ${title}`;
  const metrics = nodeCount > 0 ? ` — ${nodeCount} nodes, ${edgeCount} edges.` : ".";
  el.plateCaption.textContent = `${prefix}${metrics}`;

  const resolvedTheme =
    state.theme === "auto"
      ? state.studio === "dark"
        ? "dark"
        : "light"
      : state.theme;
  const presetTag = (state.preset || "default").toUpperCase();
  const layoutTag = (state.layout || "auto").toUpperCase();
  el.plateColophon.textContent = `${presetTag} · ${layoutTag} · ${resolvedTheme.toUpperCase()}`;
}

function selectExampleById(exampleId: string): void {
  const picked = EXAMPLES.find((ex) => ex.id === exampleId);
  if (!picked) return;
  importedLabel = null;
  state.exampleId = picked.id;
  state.source = picked.source;
  state.from = picked.from;
  state.preset = picked.preset;
  state.layout = picked.layout;
  hasFittedOnce = false;
  svgController.resetOverrides();
  syncControlsFromState();
  scheduleRender(true);
}

function syncControlsFromState(): void {
  ensureShoulderRail();
  el.exampleSelect.innerHTML = getGroupedExamples()
    .map(([grp, items]) => {
      const opts = items
        .map((ex) => `<option value="${ex.id}">${ex.label}</option>`)
        .join("");
      return `<optgroup label="${grp}">${opts}</optgroup>`;
    })
    .join("");
  el.exampleSelect.value = state.exampleId;
  el.editor.value = state.source;
  el.fromSelect.value = state.from;
  el.presetSelect.value = state.preset;
  el.layoutSelect.value = state.layout;
  el.edgeSelect.value = state.edgeStyle;
  el.motionSelect.value = state.motion;
  el.themeSelect.value = state.theme;
  document.body.dataset.studio = state.studio;
  el.studioBtn.textContent = state.studio === "dark" ? "Studio: Night" : "Studio: Alabaster";
  syncPresetSwatchStrip();
  updateLexiconChrome();
  updatePlateCaption(null);
  updateGutter();
}

function bindEvents(): void {
  const setMobileView = (view: "plate" | "source"): void => {
    el.workspace.dataset.mobileView = view;
    const isPlate = view === "plate";
    el.mobileViewPlate.classList.toggle("active", isPlate);
    el.mobileViewPlate.setAttribute("aria-selected", String(isPlate));
    el.mobileViewSource.classList.toggle("active", !isPlate);
    el.mobileViewSource.setAttribute("aria-selected", String(!isPlate));
    if (isPlate && state.activeTab === "svg") {
      window.requestAnimationFrame(() => svgController.fit());
    }
  };

  el.mobileViewPlate.addEventListener("click", () => setMobileView("plate"));
  el.mobileViewSource.addEventListener("click", () => setMobileView("source"));
  el.mobileParamsBtn.addEventListener("click", () => {
    const nextOpen = !el.toolbarControls.classList.contains("is-open");
    el.toolbarControls.classList.toggle("is-open", nextOpen);
    el.mobileParamsBtn.setAttribute("aria-expanded", String(nextOpen));
  });

  el.editor.addEventListener("input", () => {
    state.source = el.editor.value;
    updateGutter();
    scheduleRender(false);
  });

  el.editor.addEventListener("scroll", () => {
    el.gutter.scrollTop = el.editor.scrollTop;
  });

  el.editor.addEventListener("keydown", (ev) => {
    if (ev.key === "Tab") {
      ev.preventDefault();
      const s = el.editor.selectionStart;
      const e = el.editor.selectionEnd;
      el.editor.value = `${el.editor.value.slice(0, s)}  ${el.editor.value.slice(e)}`;
      el.editor.selectionStart = el.editor.selectionEnd = s + 2;
      state.source = el.editor.value;
      updateGutter();
      scheduleRender(false);
    }
  });

  el.exampleSelect.addEventListener("change", () => {
    selectExampleById(el.exampleSelect.value);
  });

  const bindSelect = (select: HTMLSelectElement, key: keyof AppState) => {
    select.addEventListener("change", () => {
      (state[key] as string) = select.value;
      scheduleRender(true);
    });
  };
  bindSelect(el.fromSelect, "from");
  bindSelect(el.presetSelect, "preset");
  el.presetSelect.addEventListener("change", () => syncPresetSwatchStrip());
  bindSelect(el.layoutSelect, "layout");
  bindSelect(el.edgeSelect, "edgeStyle");
  bindSelect(el.motionSelect, "motion");
  bindSelect(el.themeSelect, "theme");

  el.studioBtn.addEventListener("click", () => {
    state.studio = state.studio === "paper" ? "dark" : "paper";
    document.body.dataset.studio = state.studio;
    el.studioBtn.textContent = state.studio === "dark" ? "Studio: Night" : "Studio: Alabaster";
    if (state.theme === "auto") {
      scheduleRender(true);
    }
  });

  el.shareBtn.addEventListener("click", async () => {
    const encoded = encodeUtf8Base64(JSON.stringify(state));
    const nextUrl = `${location.pathname}#state=${encoded}`;
    history.replaceState(null, "", nextUrl);
    try {
      await navigator.clipboard.writeText(location.href);
      el.shareBtn.textContent = "Copied URL";
      window.setTimeout(() => {
        el.shareBtn.textContent = "Share URL";
      }, 1500);
    } catch {
      el.shareBtn.textContent = "URL Updated";
    }
  });

  el.tabSvg.addEventListener("click", () => switchTab("svg"));
  el.tabHtml.addEventListener("click", () => switchTab("html"));

  el.resetNodesBtn.addEventListener("click", () => svgController.resetOverrides());
  el.zoomInBtn.addEventListener("click", () => svgController.zoomIn());
  el.zoomOutBtn.addEventListener("click", () => svgController.zoomOut());
  el.zoomFitBtn.addEventListener("click", () => svgController.fit());

  el.downloadSvgBtn.addEventListener("click", () => {
    const svg = getExportSvg();
    if (svg) downloadBlob(`${state.exampleId || "diagram"}.svg`, "image/svg+xml", svg);
  });

  el.downloadPngBtn.addEventListener("click", async () => {
    el.downloadPngBtn.disabled = true;
    el.downloadPngBtn.textContent = "Rendering…";
    try {
      await exportSvgAsPng();
    } finally {
      el.downloadPngBtn.disabled = false;
      el.downloadPngBtn.textContent = "Download PNG";
    }
  });

  el.galleryBtn.addEventListener("click", () => openGallery());
  el.galleryCloseBtn.addEventListener("click", () => closeGallery());
  el.galleryModal.addEventListener("click", (ev) => {
    if (ev.target === el.galleryModal) closeGallery();
  });
  el.gallerySearch.addEventListener("input", () => {
    galleryActiveIndex = 0;
    renderGalleryGrid();
  });
  el.galleryModal.addEventListener("keydown", (ev) => {
    if (ev.key === "Escape") {
      ev.preventDefault();
      closeGallery();
      return;
    }
    if (galleryFilteredIds.length === 0) return;
    if (ev.key === "ArrowDown" || ev.key === "ArrowRight") {
      ev.preventDefault();
      galleryActiveIndex = (galleryActiveIndex + 1) % galleryFilteredIds.length;
      renderGalleryGrid();
    } else if (ev.key === "ArrowUp" || ev.key === "ArrowLeft") {
      ev.preventDefault();
      galleryActiveIndex = (galleryActiveIndex - 1 + galleryFilteredIds.length) % galleryFilteredIds.length;
      renderGalleryGrid();
    } else if (ev.key === "Enter") {
      ev.preventDefault();
      const targetId = galleryFilteredIds[galleryActiveIndex];
      if (targetId) {
        closeGallery();
        selectExampleById(targetId);
      }
    }
  });
  window.addEventListener("keydown", (ev) => {
    if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "k") {
      ev.preventDefault();
      if (el.galleryModal.hidden) openGallery();
      else closeGallery();
      return;
    }
    if (!el.galleryModal.hidden || ev.metaKey || ev.ctrlKey || ev.altKey) return;
    const target = ev.target as HTMLElement | null;
    if (
      target &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.tagName === "SELECT" ||
        target.isContentEditable)
    ) {
      return;
    }
    if (ev.key === "0") {
      ev.preventDefault();
      svgController.fit();
    } else if (ev.key === "+" || ev.key === "=") {
      ev.preventDefault();
      svgController.zoomIn();
    } else if (ev.key === "-" || ev.key === "_") {
      ev.preventDefault();
      svgController.zoomOut();
    }
  });

  el.downloadHtmlBtn.addEventListener("click", async () => {
    const html = await renderHtmlForExport();
    if (html) downloadBlob(`${state.exampleId || "diagram"}.html`, "text/html", html);
  });

  el.copyOutputBtn.addEventListener("click", async () => {
    const text = state.activeTab === "html" ? await renderHtmlForExport() : getExportSvg();
    if (!text) return;
    await navigator.clipboard.writeText(text);
    el.copyOutputBtn.textContent = "Copied";
    window.setTimeout(() => {
      el.copyOutputBtn.textContent = "Copy Output";
    }, 1500);
  });

  el.dragSvgChip.addEventListener("dragstart", (ev) => {
    const svg = getExportSvg();
    if (!ev.dataTransfer || !svg) return;
    ev.dataTransfer.setData("text/plain", svg);
    ev.dataTransfer.setData("image/svg+xml", svg);
    const dataUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
    ev.dataTransfer.setData("DownloadURL", `image/svg+xml:diagram.svg:${dataUrl}`);
  });

  el.dragHtmlChip.addEventListener("dragstart", (ev) => {
    const html = lastValidHtml ? svgController.bakeOverridesIntoHtml(lastValidHtml) : "";
    const payload = html || getExportSvg();
    if (!ev.dataTransfer || !payload) return;
    ev.dataTransfer.setData("text/plain", payload);
    ev.dataTransfer.setData("text/html", payload);
    const dataUrl = `data:text/html;charset=utf-8,${encodeURIComponent(payload)}`;
    ev.dataTransfer.setData("DownloadURL", `text/html:diagram.html:${dataUrl}`);
  });

  el.fileInput.addEventListener("change", () => {
    const file = el.fileInput.files?.[0];
    if (file) void importDiagramFile(file);
    el.fileInput.value = "";
  });

  let dragDepth = 0;
  const acceptDrop = (target: HTMLElement) => {
    target.addEventListener("dragenter", (ev) => {
      if (ev.dataTransfer?.types?.includes("Files")) {
        ev.preventDefault();
        dragDepth += 1;
        el.dropOverlay.hidden = false;
      }
    });
    target.addEventListener("dragover", (ev) => {
      if (ev.dataTransfer?.types?.includes("Files")) {
        ev.preventDefault();
      }
    });
    target.addEventListener("dragleave", () => {
      dragDepth = Math.max(0, dragDepth - 1);
      if (dragDepth === 0) el.dropOverlay.hidden = true;
    });
    target.addEventListener("drop", (ev) => {
      dragDepth = 0;
      el.dropOverlay.hidden = true;
      const file = ev.dataTransfer?.files?.[0];
      if (file) {
        ev.preventDefault();
        void importDiagramFile(file);
      }
    });
  };
  acceptDrop(el.editorPane);
  acceptDrop(el.svgStage);

  let resizing = false;
  el.splitResizer.addEventListener("pointerdown", (ev) => {
    resizing = true;
    el.splitResizer.setPointerCapture(ev.pointerId);
  });
  el.splitResizer.addEventListener("pointermove", (ev) => {
    if (!resizing) return;
    const rect = el.workspace.getBoundingClientRect();
    const pct = Math.min(72, Math.max(24, ((ev.clientX - rect.left) / rect.width) * 100));
    el.workspace.style.setProperty("--editor-width", `${pct.toFixed(1)}%`);
  });
  const stopResize = (ev: PointerEvent) => {
    if (!resizing) return;
    resizing = false;
    if (el.splitResizer.hasPointerCapture(ev.pointerId)) {
      el.splitResizer.releasePointerCapture(ev.pointerId);
    }
  };
  el.splitResizer.addEventListener("pointerup", stopResize);
  el.splitResizer.addEventListener("pointercancel", stopResize);
  el.splitResizer.addEventListener("keydown", (ev) => {
    if (ev.key !== "ArrowLeft" && ev.key !== "ArrowRight") return;
    ev.preventDefault();
    const cur = parseFloat(el.workspace.style.getPropertyValue("--editor-width") || "41");
    const delta = ev.key === "ArrowRight" ? 2 : -2;
    const next = Math.min(72, Math.max(24, cur + delta));
    el.workspace.style.setProperty("--editor-width", `${next.toFixed(1)}%`);
  });
}

syncControlsFromState();
bindEvents();
