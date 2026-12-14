import wasmInit, {
  IncrementalSession,
  initSync,
  list_presets_json,
  recommend_json_json,
  recommend_mermaid_json,
  render_auto_svg,
  render_compare_json_html,
  render_compare_mermaid_html,
  render_diagram,
  render_resilient_json,
} from "../pkg/eleganchart_wasm.js";

let initPromise = null;
let initialized = false;

function isNodeRuntime() {
  return typeof process !== "undefined" && Boolean(process.versions && process.versions.node);
}

/**
 * Initialize the eleganchart WebAssembly runtime.
 * Safe to call repeatedly; concurrent calls share one initialization promise.
 */
export async function init(wasmInput) {
  if (initialized && wasmInput === undefined) {
    return;
  }
  if (!initPromise) {
    initPromise = (async () => {
      if (wasmInput !== undefined) {
        const arg =
          typeof wasmInput === "object" && wasmInput !== null && "module_or_path" in wasmInput
            ? wasmInput
            : { module_or_path: wasmInput };
        const res = await wasmInit(arg);
        initialized = true;
        return res;
      }
      if (isNodeRuntime()) {
        const fs = await import("node:fs/promises");
        const wasmUrl = new URL("../pkg/eleganchart_wasm_bg.wasm", import.meta.url);
        const bytes = await fs.readFile(wasmUrl);
        const res = initSync({ module: bytes });
        initialized = true;
        return res;
      }
      const res = await wasmInit();
      initialized = true;
      return res;
    })().catch((err) => {
      initPromise = null;
      initialized = false;
      throw err;
    });
  }
  return await initPromise;
}

function serializeOptions(options = {}) {
  const payload = {};
  if (options.preset !== undefined) payload.preset = options.preset;
  if (options.layout !== undefined) payload.layout = options.layout;
  if (options.edgeStyle !== undefined) payload.edgeStyle = options.edgeStyle;
  if (options.density !== undefined) payload.density = options.density;
  if (options.motion !== undefined) payload.motion = options.motion;
  if (options.theme !== undefined) payload.theme = options.theme;
  if (options.target !== undefined) payload.target = options.target;
  if (options.profile !== undefined) payload.profile = options.profile;
  return JSON.stringify(payload);
}

function nowMs() {
  return typeof performance !== "undefined" && typeof performance.now === "function"
    ? performance.now()
    : Date.now();
}

function looksLikeJson(input) {
  const t = String(input ?? "").trimStart();
  return t.startsWith("{") || t.startsWith("[");
}

/** Render any supported diagram syntax to the chosen output format. */
export async function render(input, options = {}) {
  if (!initialized) await init();
  const from = options.from ?? "auto";
  const format = options.format ?? "svg";
  return render_diagram(String(input ?? ""), from, format, serializeOptions(options));
}

/** Render any supported diagram syntax directly to SVG markup. */
export async function renderSvg(input, options) {
  if (!initialized) await init();
  if (!options) {
    return render_auto_svg(String(input ?? ""));
  }
  return render_diagram(
    String(input ?? ""),
    options.from ?? "auto",
    "svg",
    serializeOptions(options),
  );
}

/** Render any supported diagram syntax directly to a standalone interactive HTML document. */
export async function renderHtml(input, options = {}) {
  return await render(input, { ...options, format: "html" });
}

/**
 * Parse and render with resilient error recovery and structured diagnostics.
 * Never throws on syntax or JSON errors.
 */
export async function renderResilient(input, options = {}) {
  await init();
  const from = options.from ?? "auto";
  const format = options.format ?? "svg";
  const t0 = nowMs();
  const raw = render_resilient_json(String(input ?? ""), from, format, serializeOptions(options));
  const durationMs = Math.round((nowMs() - t0) * 100) / 100;
  return { ...JSON.parse(raw), durationMs };
}

/** Rank layout/style recommendations for a diagram and return measured candidate metadata. */
export async function recommend(input, target = "auto") {
  await init();
  const src = String(input ?? "");
  const json = looksLikeJson(src)
    ? recommend_json_json(src, target)
    : recommend_mermaid_json(src, target);
  return JSON.parse(json);
}

/** Build a standalone interactive HTML variant comparison picker for a diagram. */
export async function compareHtml(input, target = "auto") {
  await init();
  const src = String(input ?? "");
  return looksLikeJson(src)
    ? render_compare_json_html(src, target)
    : render_compare_mermaid_html(src, target);
}

/** List built-in presets, profiles, layouts, edge styles, motions, densities, and targets. */
export async function listPresets() {
  await init();
  return JSON.parse(list_presets_json());
}

/**
 * Create a stateful incremental renderer that caches the last parsed DiagramDocument
 * and rendered outputs across unchanged edits or format toggles (`svg` <-> `html`).
 */
export async function createIncrementalRenderer() {
  await init();
  let session = new IncrementalSession();

  return {
    async render(input, options = {}) {
      if (!session) {
        throw new Error("IncrementalRenderer has been disposed");
      }
      const from = options.from ?? "auto";
      const format = options.format ?? "svg";
      const t0 = nowMs();
      const raw = session.render_json(String(input ?? ""), from, format, serializeOptions(options));
      const durationMs = Math.round((nowMs() - t0) * 100) / 100;
      return { ...JSON.parse(raw), durationMs };
    },
    clearCache() {
      if (session) session.clear();
    },
    dispose() {
      if (session) {
        session.free();
        session = null;
      }
    },
  };
}
