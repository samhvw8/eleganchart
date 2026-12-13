import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const REPO_ROOT = path.resolve(import.meta.dirname, "../..");
const OUT_DIR = import.meta.dirname;
const SCRATCH_DIR =
  "/Users/samhv/.gemini/antigravity-cli/brain/382174f6-33db-4c45-979c-f75ace214b80/scratch";
const FORMAL_TMP_ROOT = path.join(SCRATCH_DIR, "formal-gallery-tmp");
const RUST_BIN = path.join(REPO_ROOT, "target/release/eleganchart");

function runCmd(bin, args) {
  return execFileSync(bin, args, {
    cwd: REPO_ROOT,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
}

function runRust(args) {
  return runCmd(RUST_BIN, args);
}

function runRustBytes(args) {
  return execFileSync(RUST_BIN, args, {
    cwd: REPO_ROOT,
    maxBuffer: 64 * 1024 * 1024,
  });
}

function extractPngDimensions(buf) {
  const pngMagic = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  if (buf.length < 24 || !buf.subarray(0, 8).equals(pngMagic)) {
    throw new Error(`Invalid PNG bytes (len=${buf.length})`);
  }
  return {
    width: buf.readUInt32BE(16),
    height: buf.readUInt32BE(20),
  };
}

function stripXmlDecl(svg) {
  return svg.replace(/^\s*<\?xml[^?]*\?>\s*/i, "").trim();
}

function assertCleanSvg(svg, label) {
  if (!svg.startsWith("<svg") || !svg.endsWith("</svg>")) {
    throw new Error(`[${label}] Expected complete <svg>...</svg>, got length=${svg.length}, tail=${svg.slice(-80)}`);
  }
  const bad = svg.match(/\b(NaN|Infinity|-Infinity)\b/);
  if (bad) {
    throw new Error(`[${label}] Found invalid numeric token "${bad[0]}" in SVG`);
  }
}

function extractViewBox(svg) {
  const m = svg.match(/<svg\b[^>]*\bviewBox="([^"]+)"/i);
  if (!m) return { width: 0, height: 0, raw: "" };
  const parts = m[1].trim().split(/[\s,]+/).map(Number);
  return {
    width: Math.round(parts[2] || 0),
    height: Math.round(parts[3] || 0),
    raw: m[1],
  };
}

function detectThemeFromSvg(svg) {
  const bgAttr = svg.match(/<svg\b[^>]*style="[^"]*background:\s*([^;"']+)/i);
  if (bgAttr) {
    const c = bgAttr[1].trim().toLowerCase();
    if (/^#(0|1|2)[0-9a-f]/i.test(c) || c.includes("0b1020") || c.includes("0f172a") || c.includes("090d16")) {
      return "dark";
    }
  }
  if (/background:\s*#(0|1|2)[0-9a-f]{2,5}/i.test(svg.slice(0, 1800))) {
    return "dark";
  }
  return "light";
}

function scopeSvgIds(rawSvg, prefix) {
  const ids = new Set();
  const idRe = /\bid="([^"]+)"/g;
  let m;
  while ((m = idRe.exec(rawSvg)) !== null) {
    ids.add(m[1]);
  }
  const sortedIds = [...ids].sort((a, b) => b.length - a.length);
  const idMap = new Map(sortedIds.map((id) => [id, `${prefix}${id}`]));

  let out = rawSvg;
  // Scope id="..." attributes
  out = out.replace(/\bid="([^"]+)"/g, (_, id) => `id="${idMap.get(id) ?? `${prefix}${id}`}"`);
  // Scope url(#...) references
  out = out.replace(/url\(#([^)]+)\)/g, (_, id) => `url(#${idMap.get(id) ?? `${prefix}${id}`})`);
  // Scope href="#..." / xlink:href="#..."
  out = out.replace(
    /((?:xlink:)?href=")#([^"]+)"/g,
    (_, attr, id) => `${attr}#${idMap.get(id) ?? `${prefix}${id}`}"`,
  );
  // Scope #id selectors inside <style> blocks
  if (sortedIds.length > 0) {
    const escaped = sortedIds.map((id) => id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
    const selectorRe = new RegExp(`#(${escaped.join("|")})(?![A-Za-z0-9_-])`, "g");
    out = out.replace(/<style\b[^>]*>([\s\S]*?)<\/style>/gi, (full, css) => {
      const scopedCss = css.replace(selectorRe, (_, id) => `#${idMap.get(id)}`);
      return full.replace(css, scopedCss);
    });
  }
  return out;
}

function escapeHtml(str) {
  return String(str)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

// 1. Clean & prepare formal temp root
fs.rmSync(FORMAL_TMP_ROOT, { recursive: true, force: true });
fs.mkdirSync(FORMAL_TMP_ROOT, { recursive: true });
fs.mkdirSync(SCRATCH_DIR, { recursive: true });

// 2. Output format probes (SVG, HTML, Excalidraw)
console.log("Checking output format probes...");
const rustSvgProbe = stripXmlDecl(runRust(["mermaid", "examples/complex/order-saga-state.mmd", "--format", "svg", "--preset", "live"]));
assertCleanSvg(rustSvgProbe, "format-probe-svg");

const rustHtmlProbe = runRust(["mermaid", "examples/complex/order-saga-state.mmd", "--format", "html", "--preset", "live"]);
if (!/<!doctype html>/i.test(rustHtmlProbe)) {
  throw new Error("Rust --format html probe did not emit <!doctype html>");
}

const rustExcalidrawRaw = runRust(["mermaid", "examples/complex/order-saga-state.mmd", "--format", "excalidraw", "--preset", "c4"]);
const rustExcalidrawJson = JSON.parse(rustExcalidrawRaw);
if (rustExcalidrawJson.type !== "excalidraw" || !Array.isArray(rustExcalidrawJson.elements)) {
  throw new Error("Rust --format excalidraw probe produced invalid Excalidraw JSON");
}

const rustExcalidrawSeqRaw = runRust(["mermaid", "examples/complex/payment-3ds-sequence.mmd", "--format", "excalidraw", "--preset", "c4"]);
const rustExcalidrawSeqJson = JSON.parse(rustExcalidrawSeqRaw);
if (rustExcalidrawSeqJson.type !== "excalidraw" || !Array.isArray(rustExcalidrawSeqJson.elements)) {
  throw new Error("Rust --format excalidraw sequence probe produced invalid Excalidraw JSON");
}

const rustDrawioRaw = runRust(["render", "examples/importers/cloud-arch.d2", "--format", "drawio"]);
const drawioCells = (rustDrawioRaw.match(/<mxCell\b/g) || []).length;
if (!rustDrawioRaw.includes("<mxfile") || drawioCells < 4) {
  throw new Error("Rust --format drawio probe produced invalid Draw.io XML");
}

const rustTextRaw = runRust(["render", "examples/checkout.mmd", "--format", "text"]);
const rustAsciiRaw = runRust(["render", "examples/checkout.mmd", "--format", "ascii"]);
if (rustTextRaw.trim().length < 20 || rustAsciiRaw.trim().length < 20) {
  throw new Error("Rust --format text/ascii probe produced empty terminal output");
}

const rustPngRaw = runRustBytes(["render", "examples/checkout.mmd", "--preset", "c4", "--format", "png"]);
const rustPngDims = extractPngDimensions(rustPngRaw);

const formatProbes = {
  rustSvgBytes: Buffer.byteLength(rustSvgProbe, "utf8"),
  rustHtmlBytes: Buffer.byteLength(rustHtmlProbe, "utf8"),
  rustExcalidrawBytes: Buffer.byteLength(rustExcalidrawRaw, "utf8"),
  rustExcalidrawVersion: rustExcalidrawJson.version,
  rustExcalidrawElements: rustExcalidrawJson.elements.length,
  rustExcalidrawSeqElements: rustExcalidrawSeqJson.elements.length,
  rustDrawioBytes: Buffer.byteLength(rustDrawioRaw, "utf8"),
  rustDrawioCells: drawioCells,
  rustTextLines: rustTextRaw.trimEnd().split("\n").length,
  rustAsciiBytes: Buffer.byteLength(rustAsciiRaw, "utf8"),
  rustPngBytes: rustPngRaw.length,
  rustPngDims: `${rustPngDims.width}x${rustPngDims.height}`,
};
console.log("Format probes verified:", formatProbes);

// 3. Full gallery definitions across all 6 families
const specs = [
  // Category 1: C4, Statecharts & Graphs (Rust CLI)
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Fintech Mega C4 Architecture",
    preset: "c4",
    styleNote: "Flow layout + rounded connectors + semantic role pills",
    engine: "Rust Native",
    input: "examples/extreme/c4-fintech-mega.mmd",
    cliLabel: "eleganchart render examples/extreme/c4-fintech-mega.mmd --preset c4",
    run: () => runRust(["render", "examples/extreme/c4-fintech-mega.mmd", "--preset", "c4"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Fintech Mega C4 — Circuit Dark",
    preset: "circuit",
    styleNote: "Dark blueprint bands + sharp 90° bus corridors",
    engine: "Rust Native",
    input: "examples/extreme/c4-fintech-mega.mmd",
    cliLabel: "eleganchart render examples/extreme/c4-fintech-mega.mmd --preset circuit",
    scratchFile: "gallery_c4_circuit.svg",
    run: () => runRust(["render", "examples/extreme/c4-fintech-mega.mmd", "--preset", "circuit"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Fintech Mega C4 — Spec Columns",
    preset: "spec-columns",
    styleNote: "Stacked parallel columns + orthogonal routing",
    engine: "Rust Native",
    input: "examples/extreme/c4-fintech-mega.mmd",
    cliLabel: "eleganchart render examples/extreme/c4-fintech-mega.mmd --preset spec-columns",
    run: () => runRust(["render", "examples/extreme/c4-fintech-mega.mmd", "--preset", "spec-columns"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Fintech Mega C4 — Print Monochrome",
    preset: "print",
    styleNote: "High-contrast monochrome ink safe for print",
    engine: "Rust Native",
    input: "examples/extreme/c4-fintech-mega.mmd",
    cliLabel: "eleganchart render examples/extreme/c4-fintech-mega.mmd --preset print",
    run: () => runRust(["render", "examples/extreme/c4-fintech-mega.mmd", "--preset", "print"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "E-Commerce Multi-Level C4 (JSON Page IR)",
    preset: "c4",
    styleNote: "Multi-section JSON IR page with KPI header",
    engine: "Rust Native",
    input: "examples/extreme/c4-ecommerce-levels.json",
    cliLabel: "eleganchart json examples/extreme/c4-ecommerce-levels.json --preset c4",
    run: () => runRust(["json", "examples/extreme/c4-ecommerce-levels.json", "--preset", "c4"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Order Saga State Machine — Live Motion",
    preset: "live",
    styleNote: "SVG-only hover 1-hop path trace + animated dash flow",
    engine: "Rust Native",
    input: "examples/complex/order-saga-state.mmd",
    cliLabel: "eleganchart render examples/complex/order-saga-state.mmd --preset live",
    run: () => runRust(["render", "examples/complex/order-saga-state.mmd", "--preset", "live"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Order Saga State Machine — Spec Bands",
    preset: "spec-bands",
    styleNote: "Stage bands with tight orthogonal inter-band channels",
    engine: "Rust Native",
    input: "examples/complex/order-saga-state.mmd",
    cliLabel: "eleganchart render examples/complex/order-saga-state.mmd --preset spec-bands",
    run: () => runRust(["render", "examples/complex/order-saga-state.mmd", "--preset", "spec-bands"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Order Saga State Machine — Report (Editorial Warm)",
    preset: "report",
    styleNote: "Warm paper editorial-warm palette + readable long-form flow",
    engine: "Rust Native",
    input: "examples/complex/order-saga-state.mmd",
    cliLabel: "eleganchart render examples/complex/order-saga-state.mmd --preset report",
    run: () => runRust(["render", "examples/complex/order-saga-state.mmd", "--preset", "report"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Hyper-Mesh Consensus — Neon Dark",
    preset: "neon",
    styleNote: "Curved bezier mesh routing on dark obsidian canvas",
    engine: "Rust Native",
    input: "examples/extreme/hyper-mesh-consensus.mmd",
    cliLabel: "eleganchart render examples/extreme/hyper-mesh-consensus.mmd --preset neon",
    scratchFile: "gallery_hyper_neon.svg",
    run: () => runRust(["render", "examples/extreme/hyper-mesh-consensus.mmd", "--preset", "neon"]),
  },
  {
    category: "c4-state",
    categoryLabel: "C4, Statecharts & Graphs",
    title: "Hyper-Mesh Consensus — Atlas Pattern",
    preset: "pattern",
    styleNote: "2D semantic cluster-island atlas layout",
    engine: "Rust Native",
    input: "examples/extreme/hyper-mesh-consensus.mmd",
    cliLabel: "eleganchart render examples/extreme/hyper-mesh-consensus.mmd --preset pattern",
    run: () => runRust(["render", "examples/extreme/hyper-mesh-consensus.mmd", "--preset", "pattern"]),
  },

  // Category 2: Concept Atlas, Pattern Languages & Mindmaps (Rust CLI)
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "Alexander Pattern Language — Atlas",
    preset: "pattern",
    styleNote: "Force/cluster concept atlas with subtle bridge curves",
    engine: "Rust Native",
    input: "examples/pattern-alexander.mmd",
    cliLabel: "eleganchart render examples/pattern-alexander.mmd --preset pattern",
    run: () => runRust(["render", "examples/pattern-alexander.mmd", "--preset", "pattern"]),
  },
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "Alexander Pattern Language — Dark Atlas",
    preset: "pattern (--theme dark)",
    styleNote: "Dark slate concept atlas surface with glowing bridges",
    engine: "Rust Native",
    input: "examples/pattern-alexander.mmd",
    cliLabel: "eleganchart render examples/pattern-alexander.mmd --preset pattern --theme dark",
    run: () => runRust(["render", "examples/pattern-alexander.mmd", "--preset", "pattern", "--theme", "dark"]),
  },
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "Alexander Pattern Language — Organic Ink",
    preset: "pattern-ink",
    styleNote: "Calligraphic handwritten curves + paper organic layout",
    engine: "Rust Native",
    input: "examples/pattern-alexander.mmd",
    cliLabel: "eleganchart render examples/pattern-alexander.mmd --preset pattern-ink",
    run: () => runRust(["render", "examples/pattern-alexander.mmd", "--preset", "pattern-ink"]),
  },
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "Web Design Strata — Stratified Atlas",
    preset: "pattern",
    styleNote: "Multi-stratum pattern dependency map",
    engine: "Rust Native",
    input: "examples/pattern-web-strata.mmd",
    cliLabel: "eleganchart render examples/pattern-web-strata.mmd --preset pattern",
    run: () => runRust(["render", "examples/pattern-web-strata.mmd", "--preset", "pattern"]),
  },
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "Web Design Strata — Organic Ink",
    preset: "pattern-ink",
    styleNote: "Typographic unboxed nodes with smooth calligraphic links",
    engine: "Rust Native",
    input: "examples/pattern-web-strata.mmd",
    cliLabel: "eleganchart render examples/pattern-web-strata.mmd --preset pattern-ink",
    run: () => runRust(["render", "examples/pattern-web-strata.mmd", "--preset", "pattern-ink"]),
  },
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "System Architecture Mindmap — Default",
    preset: "auto (editorial)",
    styleNote: "Radial/branching Mermaid mindmap tree",
    engine: "Rust Native",
    input: "examples/mindmap-architecture.mmd",
    cliLabel: "eleganchart render examples/mindmap-architecture.mmd",
    run: () => runRust(["render", "examples/mindmap-architecture.mmd"]),
  },
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "System Architecture Mindmap — Organic Ink",
    preset: "pattern-ink",
    styleNote: "Organic ink mindmap layout with semantic coloring",
    engine: "Rust Native",
    input: "examples/mindmap-architecture.mmd",
    cliLabel: "eleganchart render examples/mindmap-architecture.mmd --preset pattern-ink",
    run: () => runRust(["render", "examples/mindmap-architecture.mmd", "--preset", "pattern-ink"]),
  },
  {
    category: "atlas-mindmap",
    categoryLabel: "Concept Atlas & Mindmaps",
    title: "System Architecture Mindmap — Live Motion",
    preset: "live",
    styleNote: "Hover-focused mindmap with animated branch trace",
    engine: "Rust Native",
    input: "examples/mindmap-architecture.mmd",
    cliLabel: "eleganchart render examples/mindmap-architecture.mmd --preset live",
    run: () => runRust(["render", "examples/mindmap-architecture.mmd", "--preset", "live"]),
  },

  // Category 3: Sequence Diagrams (Rust CLI)
  {
    category: "sequence",
    categoryLabel: "Sequence Diagrams",
    title: "Microservices Saga Sequence — C4 Style",
    preset: "c4",
    styleNote: "Alt/opt/loop activation blocks + async & reply lifelines",
    engine: "Rust Native",
    input: "examples/extreme/microservices-saga-sequence.mmd",
    cliLabel: "eleganchart mermaid examples/extreme/microservices-saga-sequence.mmd --preset c4",
    scratchFile: "gallery_seq_saga.svg",
    run: () => runRust(["mermaid", "examples/extreme/microservices-saga-sequence.mmd", "--preset", "c4"]),
  },
  {
    category: "sequence",
    categoryLabel: "Sequence Diagrams",
    title: "Microservices Saga Sequence — Slides",
    preset: "slides",
    styleNote: "Presentation-ready contrast and compact lifeline spacing",
    engine: "Rust Native",
    input: "examples/extreme/microservices-saga-sequence.mmd",
    cliLabel: "eleganchart mermaid examples/extreme/microservices-saga-sequence.mmd --preset slides",
    run: () => runRust(["mermaid", "examples/extreme/microservices-saga-sequence.mmd", "--preset", "slides"]),
  },
  {
    category: "sequence",
    categoryLabel: "Sequence Diagrams",
    title: "3DS Payment Auth Sequence — Report (Warm Editorial)",
    preset: "report",
    styleNote: "Warm editorial sequence flow with crisp box notes",
    engine: "Rust Native",
    input: "examples/complex/payment-3ds-sequence.mmd",
    cliLabel: "eleganchart mermaid examples/complex/payment-3ds-sequence.mmd --preset report",
    run: () => runRust(["mermaid", "examples/complex/payment-3ds-sequence.mmd", "--preset", "report"]),
  },

  // Category 4: ER & Class Diagrams (Rust CLI)
  {
    category: "er-class",
    categoryLabel: "ER & Class Diagrams",
    title: "Enterprise ERP Schema — C4 Style",
    preset: "c4",
    styleNote: "Crow's-foot cardinality + PK/FK entity field tables",
    engine: "Rust Native",
    input: "examples/extreme/enterprise-erp-er.mmd",
    cliLabel: "eleganchart mermaid examples/extreme/enterprise-erp-er.mmd --preset c4",
    scratchFile: "gallery_erp_er.svg",
    run: () => runRust(["mermaid", "examples/extreme/enterprise-erp-er.mmd", "--preset", "c4"]),
  },
  {
    category: "er-class",
    categoryLabel: "ER & Class Diagrams",
    title: "Enterprise ERP Schema — Formal",
    preset: "formal",
    styleNote: "Technical blueprint schema table styling",
    engine: "Rust Native",
    input: "examples/extreme/enterprise-erp-er.mmd",
    cliLabel: "eleganchart mermaid examples/extreme/enterprise-erp-er.mmd --preset formal",
    run: () => runRust(["mermaid", "examples/extreme/enterprise-erp-er.mmd", "--preset", "formal"]),
  },
  {
    category: "er-class",
    categoryLabel: "ER & Class Diagrams",
    title: "SaaS Billing Schema — Executive",
    preset: "executive",
    styleNote: "Executive slate/gold ER palette for architecture reviews",
    engine: "Rust Native",
    input: "examples/complex/saas-billing-er.mmd",
    cliLabel: "eleganchart mermaid examples/complex/saas-billing-er.mmd --preset executive",
    run: () => runRust(["mermaid", "examples/complex/saas-billing-er.mmd", "--preset", "executive"]),
  },
  {
    category: "er-class",
    categoryLabel: "ER & Class Diagrams",
    title: "Domain Shapes Class Diagram — Report (Warm Editorial)",
    preset: "report",
    styleNote: "UML class inheritance, composition & visibility markers",
    engine: "Rust Native",
    input: "examples/shapes-class.mmd",
    cliLabel: "eleganchart mermaid examples/shapes-class.mmd --preset report",
    run: () => runRust(["mermaid", "examples/shapes-class.mmd", "--preset", "report"]),
  },

  // Category 5: Timeline & Layer Stacks (Rust CLI)
  {
    category: "timeline-layers",
    categoryLabel: "Timeline & Layer Stacks",
    title: "Platform Roadmap Timeline — Executive",
    preset: "executive",
    styleNote: "Quarter milestone tracks with grouped initiative cards",
    engine: "Rust Native",
    input: "examples/complex/platform-roadmap-timeline.mmd",
    cliLabel: "eleganchart mermaid examples/complex/platform-roadmap-timeline.mmd --preset executive",
    scratchFile: "gallery_timeline_exec.svg",
    run: () => runRust(["mermaid", "examples/complex/platform-roadmap-timeline.mmd", "--preset", "executive"]),
  },
  {
    category: "timeline-layers",
    categoryLabel: "Timeline & Layer Stacks",
    title: "Platform Roadmap Timeline — Slides",
    preset: "slides",
    styleNote: "High-legibility slide roadmap layout",
    engine: "Rust Native",
    input: "examples/complex/platform-roadmap-timeline.mmd",
    cliLabel: "eleganchart mermaid examples/complex/platform-roadmap-timeline.mmd --preset slides",
    run: () => runRust(["mermaid", "examples/complex/platform-roadmap-timeline.mmd", "--preset", "slides"]),
  },
  {
    category: "timeline-layers",
    categoryLabel: "Timeline & Layer Stacks",
    title: "Cloud Platform Layer Stack — C4 Style",
    preset: "c4",
    styleNote: "Stratified architecture layers + capability tiles",
    engine: "Rust Native",
    input: "examples/complex/cloud-platform-layers.json",
    cliLabel: "eleganchart json examples/complex/cloud-platform-layers.json --preset c4",
    run: () => runRust(["json", "examples/complex/cloud-platform-layers.json", "--preset", "c4"]),
  },
  {
    category: "timeline-layers",
    categoryLabel: "Timeline & Layer Stacks",
    title: "Cloud Platform Layer Stack — Neon Dark",
    preset: "neon",
    styleNote: "Dark obsidian architectural strata with vibrant accents",
    engine: "Rust Native",
    input: "examples/complex/cloud-platform-layers.json",
    cliLabel: "eleganchart json examples/complex/cloud-platform-layers.json --preset neon",
    scratchFile: "gallery_layers_neon.svg",
    run: () => runRust(["json", "examples/complex/cloud-platform-layers.json", "--preset", "neon"]),
  },

  // Category 6: Gantt, Sankey, Quadrant & GitGraph (New Rust Families)
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Rust v2.0 Release Schedule — Gantt (Executive)",
    preset: "executive",
    styleNote: "Multi-section schedule, crit/active/done bars, milestones & dependency connectors",
    engine: "Rust Native",
    input: "examples/complex/release-gantt.mmd",
    cliLabel: "eleganchart mermaid examples/complex/release-gantt.mmd --preset executive",
    scratchFile: "gallery_gantt_exec.svg",
    run: () => runRust(["mermaid", "examples/complex/release-gantt.mmd", "--preset", "executive"]),
  },
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Rust v2.0 Release Schedule — Gantt (Slides Dark)",
    preset: "slides",
    styleNote: "High-contrast dark presentation Gantt timeline",
    engine: "Rust Native",
    input: "examples/complex/release-gantt.mmd",
    cliLabel: "eleganchart mermaid examples/complex/release-gantt.mmd --preset slides",
    run: () => runRust(["mermaid", "examples/complex/release-gantt.mmd", "--preset", "slides"]),
  },
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Acquisition & Revenue Funnel — Sankey (C4 Light)",
    preset: "c4",
    styleNote: "5-stage proportional Bezier flow ribbons with crossing minimization",
    engine: "Rust Native",
    input: "examples/complex/traffic-funnel-sankey.mmd",
    cliLabel: "eleganchart mermaid examples/complex/traffic-funnel-sankey.mmd --preset c4",
    scratchFile: "gallery_sankey_funnel.svg",
    run: () => runRust(["mermaid", "examples/complex/traffic-funnel-sankey.mmd", "--preset", "c4"]),
  },
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Acquisition & Revenue Funnel — Sankey (Neon Dark)",
    preset: "neon",
    styleNote: "Vivid dark-mode Sankey attribution flow ribbons",
    engine: "Rust Native",
    input: "examples/complex/traffic-funnel-sankey.mmd",
    cliLabel: "eleganchart mermaid examples/complex/traffic-funnel-sankey.mmd --preset neon",
    run: () => runRust(["mermaid", "examples/complex/traffic-funnel-sankey.mmd", "--preset", "neon"]),
  },
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Platform Architecture Matrix — Quadrant (Report)",
    preset: "report",
    styleNote: "2x2 strategic quadrant with collision-free point labels and crosshair axes",
    engine: "Rust Native",
    input: "examples/complex/architecture-quadrant.mmd",
    cliLabel: "eleganchart mermaid examples/complex/architecture-quadrant.mmd --preset report",
    scratchFile: "gallery_quadrant_arch.svg",
    run: () => runRust(["mermaid", "examples/complex/architecture-quadrant.mmd", "--preset", "report"]),
  },
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Platform Architecture Matrix — Quadrant (Circuit Dark)",
    preset: "circuit",
    styleNote: "Dark schematic quadrant matrix",
    engine: "Rust Native",
    input: "examples/complex/architecture-quadrant.mmd",
    cliLabel: "eleganchart mermaid examples/complex/architecture-quadrant.mmd --preset circuit",
    run: () => runRust(["mermaid", "examples/complex/architecture-quadrant.mmd", "--preset", "circuit"]),
  },
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Release & Hotfix Branch History — GitGraph (C4)",
    preset: "c4",
    styleNote: "Branch rails, merge arcs, cherry-pick curves, tags & commit highlights",
    engine: "Rust Native",
    input: "examples/complex/release-gitgraph.mmd",
    cliLabel: "eleganchart mermaid examples/complex/release-gitgraph.mmd --preset c4",
    scratchFile: "gallery_gitgraph_rel.svg",
    run: () => runRust(["mermaid", "examples/complex/release-gitgraph.mmd", "--preset", "c4"]),
  },
  {
    category: "new-families",
    categoryLabel: "Gantt, Sankey, Quadrant & GitGraph",
    title: "Release & Hotfix Branch History — GitGraph (Neon Dark)",
    preset: "neon",
    styleNote: "Dark obsidian git branch timeline with luminous release tags",
    engine: "Rust Native",
    input: "examples/complex/release-gitgraph.mmd",
    cliLabel: "eleganchart mermaid examples/complex/release-gitgraph.mmd --preset neon",
    run: () => runRust(["mermaid", "examples/complex/release-gitgraph.mmd", "--preset", "neon"]),
  },

  // Category 7: Formal Verification — TLA+ & Lean 4 (Rust CLI)
  {
    category: "formal",
    categoryLabel: "Formal Verification (TLA+ & Lean 4)",
    title: "TLA+ Distributed Lock State Graph",
    preset: "editorial-warm (light)",
    styleNote: "Verified via everystate + lock-view.json declarative v2 view",
    engine: "Rust Native + everystate",
    input: "examples/formal/DistributedLock.tla",
    cliLabel:
      "eleganchart tla examples/formal/DistributedLock.tla --config examples/formal/DistributedLock.cfg --view examples/formal/lock-view.json --profile editorial-warm --theme light",
    run: () => {
      const dir = path.join(FORMAL_TMP_ROOT, "distributed-lock");
      runRust([
        "tla",
        "examples/formal/DistributedLock.tla",
        "--config",
        "examples/formal/DistributedLock.cfg",
        "--view",
        "examples/formal/lock-view.json",
        "--profile",
        "editorial-warm",
        "--theme",
        "light",
        "--out",
        dir,
      ]);
      return fs.readFileSync(path.join(dir, "chart.svg"), "utf8");
    },
  },
  {
    category: "formal",
    categoryLabel: "Formal Verification (TLA+ & Lean 4)",
    title: "TLA+ Two-Phase Commit Protocol",
    preset: "blueprint (dark)",
    styleNote: "Exhaustive TLC state-space projection with tpc-view.json declarative v2 view",
    engine: "Rust Native + everystate",
    input: "examples/formal/TwoPhaseCommit.tla",
    cliLabel:
      "eleganchart tla examples/formal/TwoPhaseCommit.tla --config examples/formal/TwoPhaseCommit.cfg --view examples/formal/tpc-view.json --profile blueprint --theme dark",
    scratchFile: "gallery_tla_tpc.svg",
    run: () => {
      const dir = path.join(FORMAL_TMP_ROOT, "two-phase-commit");
      runRust([
        "tla",
        "examples/formal/TwoPhaseCommit.tla",
        "--config",
        "examples/formal/TwoPhaseCommit.cfg",
        "--view",
        "examples/formal/tpc-view.json",
        "--profile",
        "blueprint",
        "--theme",
        "dark",
        "--out",
        dir,
      ]);
      return fs.readFileSync(path.join(dir, "chart.svg"), "utf8");
    },
  },
  {
    category: "formal",
    categoryLabel: "Formal Verification (TLA+ & Lean 4)",
    title: "Lean 4 Proof Tree — list_rev_roundtrip",
    preset: "blueprint (dark)",
    styleNote: "Goal-to-tactic derivation tree extracted directly from Lean",
    engine: "Rust Native + Lean 4",
    input: "examples/formal/lean-demo/ComplexProof.lean",
    cliLabel:
      "eleganchart lean examples/formal/lean-demo/ComplexProof.lean EleganchartComplex.list_rev_roundtrip --tactics --profile blueprint --theme dark (proof.svg)",
    scratchFile: "gallery_lean_proof.svg",
    run: () => {
      const dir = path.join(FORMAL_TMP_ROOT, "complex-proof");
      runRust([
        "lean",
        "examples/formal/lean-demo/ComplexProof.lean",
        "EleganchartComplex.list_rev_roundtrip",
        "--tactics",
        "--profile",
        "blueprint",
        "--theme",
        "dark",
        "--out",
        dir,
      ]);
      return fs.readFileSync(path.join(dir, "proof.svg"), "utf8");
    },
  },
  {
    category: "formal",
    categoryLabel: "Formal Verification (TLA+ & Lean 4)",
    title: "Lean 4 Lemma Dependency Graph",
    preset: "blueprint (dark)",
    styleNote: "Auxiliary lemma call/dependency graph (lemmas.svg)",
    engine: "Rust Native + Lean 4",
    input: "examples/formal/lean-demo/ComplexProof.lean",
    cliLabel:
      "eleganchart lean examples/formal/lean-demo/ComplexProof.lean EleganchartComplex.list_rev_roundtrip --tactics --profile blueprint --theme dark (lemmas.svg)",
    run: () => {
      const dir = path.join(FORMAL_TMP_ROOT, "complex-proof");
      return fs.readFileSync(path.join(dir, "lemmas.svg"), "utf8");
    },
  },

  // Category 8: External Importers (DOT, D2, PlantUML, Excalidraw)
  {
    category: "importers",
    categoryLabel: "External Importers",
    title: "Graphviz DOT — Service Mesh",
    preset: "c4 (dot)",
    styleNote: "Imported from Graphviz DOT clusters, styled edges, and rank hierarchy",
    engine: "Rust Native · DOT",
    input: "examples/importers/service-mesh.dot",
    cliLabel: "eleganchart render examples/importers/service-mesh.dot --preset c4",
    run: () => runRust(["render", "examples/importers/service-mesh.dot", "--preset", "c4"]),
  },
  {
    category: "importers",
    categoryLabel: "External Importers",
    title: "D2 — Cloud Architecture (Light)",
    preset: "c4 (d2)",
    styleNote: "Imported from nested D2 containers, shape kinds, and arrow labels",
    engine: "Rust Native · D2",
    input: "examples/importers/cloud-arch.d2",
    cliLabel: "eleganchart render examples/importers/cloud-arch.d2 --preset c4",
    run: () => runRust(["render", "examples/importers/cloud-arch.d2", "--preset", "c4"]),
  },
  {
    category: "importers",
    categoryLabel: "External Importers",
    title: "D2 — Cloud Architecture (Circuit Dark)",
    preset: "circuit (d2)",
    styleNote: "Same D2 architecture routed through dark blueprint bands",
    engine: "Rust Native · D2",
    input: "examples/importers/cloud-arch.d2",
    cliLabel: "eleganchart render examples/importers/cloud-arch.d2 --preset circuit",
    run: () => runRust(["render", "examples/importers/cloud-arch.d2", "--preset", "circuit"]),
  },
  {
    category: "importers",
    categoryLabel: "External Importers",
    title: "PlantUML — Checkout Sequence",
    preset: "light (puml)",
    styleNote: "Imported from @startuml sequence participants, alt/opt blocks, and async calls",
    engine: "Rust Native · PlantUML",
    input: "examples/importers/checkout-seq.puml",
    cliLabel: "eleganchart render examples/importers/checkout-seq.puml --theme light",
    run: () => runRust(["render", "examples/importers/checkout-seq.puml", "--theme", "light"]),
  },
  {
    category: "importers",
    categoryLabel: "External Importers",
    title: "PlantUML — Domain Class Model",
    preset: "dark (puml)",
    styleNote: "Imported from @startuml classes, visibility fields, and UML relations",
    engine: "Rust Native · PlantUML",
    input: "examples/importers/domain-class.puml",
    cliLabel: "eleganchart render examples/importers/domain-class.puml --theme dark",
    run: () => runRust(["render", "examples/importers/domain-class.puml", "--theme", "dark"]),
  },
  {
    category: "importers",
    categoryLabel: "External Importers",
    title: "Excalidraw v2 Round-Trip (Export -> Import -> SVG)",
    preset: "c4 (excalidraw)",
    styleNote: "Exported checkout.mmd to .excalidraw JSON, then re-imported & routed by Rust",
    engine: "Rust Native · Excalidraw",
    input: "examples/checkout.mmd",
    cliLabel:
      "eleganchart render examples/checkout.mmd --format excalidraw --out dev/out/gallery-roundtrip.excalidraw && eleganchart render dev/out/gallery-roundtrip.excalidraw --preset c4",
    run: () => {
      fs.mkdirSync(path.join(REPO_ROOT, "dev/out"), { recursive: true });
      const rtPath = path.join(REPO_ROOT, "dev/out/gallery-roundtrip.excalidraw");
      runRust(["render", "examples/checkout.mmd", "--format", "excalidraw", "--out", rtPath]);
      return runRust(["render", rtPath, "--preset", "c4"]);
    },
  },

  // Category 9: Expanded Diagram Families (Delta, Swimlane, Packet, XY, Pie)
  {
    category: "expanded-families",
    categoryLabel: "Delta, Swimlane, Packet, XY & Pie",
    title: "Architecture Delta — Payments Migration (Light)",
    preset: "light (delta)",
    styleNote: "Side-by-side Before vs After topology diff with added/changed/removed highlights",
    engine: "Rust Native · Delta",
    input: "examples/families/payments-delta.json",
    cliLabel: "eleganchart render examples/families/payments-delta.json --theme light",
    run: () => runRust(["render", "examples/families/payments-delta.json", "--theme", "light"]),
  },
  {
    category: "expanded-families",
    categoryLabel: "Delta, Swimlane, Packet, XY & Pie",
    title: "Architecture Delta — Payments Migration (Dark)",
    preset: "dark (delta)",
    styleNote: "Dark theme side-by-side architecture diff",
    engine: "Rust Native · Delta",
    input: "examples/families/payments-delta.json",
    cliLabel: "eleganchart render examples/families/payments-delta.json --theme dark",
    run: () => runRust(["render", "examples/families/payments-delta.json", "--theme", "dark"]),
  },
  {
    category: "expanded-families",
    categoryLabel: "Delta, Swimlane, Packet, XY & Pie",
    title: "Cross-Functional Swimlane — Order Fulfillment (Light)",
    preset: "light (swimlane)",
    styleNote: "Dedicated actor lane tracks with cross-lane handoff arrows",
    engine: "Rust Native · Swimlane",
    input: "examples/families/order-swimlane.mmd",
    cliLabel: "eleganchart render examples/families/order-swimlane.mmd --theme light",
    run: () => runRust(["render", "examples/families/order-swimlane.mmd", "--theme", "light"]),
  },
  {
    category: "expanded-families",
    categoryLabel: "Delta, Swimlane, Packet, XY & Pie",
    title: "Cross-Functional Swimlane — Order Fulfillment (Dark)",
    preset: "dark (swimlane)",
    styleNote: "Dark editorial swimlane board",
    engine: "Rust Native · Swimlane",
    input: "examples/families/order-swimlane.mmd",
    cliLabel: "eleganchart render examples/families/order-swimlane.mmd --theme dark",
    run: () => runRust(["render", "examples/families/order-swimlane.mmd", "--theme", "dark"]),
  },
  {
    category: "expanded-families",
    categoryLabel: "Delta, Swimlane, Packet, XY & Pie",
    title: "Packet Bit-Field Diagram — TCP Header",
    preset: "light (packet-beta)",
    styleNote: "32-bit aligned network protocol fields with bit rulers and wrapping spans",
    engine: "Rust Native · Packet",
    input: "examples/families/tcp-header-packet.mmd",
    cliLabel: "eleganchart render examples/families/tcp-header-packet.mmd --theme light",
    run: () => runRust(["render", "examples/families/tcp-header-packet.mmd", "--theme", "light"]),
  },
  {
    category: "expanded-families",
    categoryLabel: "Delta, Swimlane, Packet, XY & Pie",
    title: "XY Chart — Quarterly Revenue Bar + Trend Line",
    preset: "light (xychart-beta)",
    styleNote: "Dual bar + spline series chart with labeled gridlines and numeric axes",
    engine: "Rust Native · XY Chart",
    input: "examples/families/revenue-xychart.mmd",
    cliLabel: "eleganchart render examples/families/revenue-xychart.mmd --theme light",
    run: () => runRust(["render", "examples/families/revenue-xychart.mmd", "--theme", "light"]),
  },
  {
    category: "expanded-families",
    categoryLabel: "Delta, Swimlane, Packet, XY & Pie",
    title: "Pie Chart — Edge Traffic Breakdown",
    preset: "light (pie)",
    styleNote: "Proportional radial slices with callout percentages and value legend",
    engine: "Rust Native · Pie",
    input: "examples/families/traffic-pie.mmd",
    cliLabel: "eleganchart render examples/families/traffic-pie.mmd --theme light",
    run: () => runRust(["render", "examples/families/traffic-pie.mmd", "--theme", "light"]),
  },

  // Category 10: Output Formats Showcase (PNG, Terminal Unicode/ASCII, Draw.io XML)
  {
    category: "outputs",
    categoryLabel: "Output Formats",
    renderKind: "png",
    title: "Native resvg PNG Raster — Checkout (Light, 2x)",
    preset: "--format png (light)",
    styleNote: "Zero-browser Rust resvg + tiny-skia PNG with resolved --sc-* CSS tokens",
    engine: "Rust Native · resvg PNG",
    input: "examples/checkout.mmd",
    cliLabel: "eleganchart render examples/checkout.mmd --preset c4 --format png",
    run: () => runRustBytes(["render", "examples/checkout.mmd", "--preset", "c4", "--format", "png"]),
  },
  {
    category: "outputs",
    categoryLabel: "Output Formats",
    renderKind: "png",
    themeOverride: "dark",
    title: "Native resvg PNG Raster — Fintech Mega (Circuit Dark, 2x)",
    preset: "--format png (dark)",
    styleNote: "Complex dark-theme C4 architecture rasterized offline directly to PNG",
    engine: "Rust Native · resvg PNG",
    input: "examples/extreme/c4-fintech-mega.mmd",
    cliLabel: "eleganchart render examples/extreme/c4-fintech-mega.mmd --preset circuit --format png",
    run: () =>
      runRustBytes([
        "render",
        "examples/extreme/c4-fintech-mega.mmd",
        "--preset",
        "circuit",
        "--format",
        "png",
      ]),
  },
  {
    category: "outputs",
    categoryLabel: "Output Formats",
    renderKind: "terminal",
    title: "Terminal Unicode & 7-Bit ASCII Output",
    preset: "--format text / ascii",
    styleNote: "Box-drawing Unicode and pure 7-bit ASCII renders for CI logs and SSH sessions",
    engine: "Rust Native · Terminal",
    input: "examples/checkout.mmd",
    cliLabel:
      "eleganchart render examples/checkout.mmd --format text && eleganchart render examples/checkout.mmd --format ascii",
    run: () => ({
      unicodeCheckout: runRust(["render", "examples/checkout.mmd", "--format", "text"]),
      asciiCheckout: runRust(["render", "examples/checkout.mmd", "--format", "ascii"]),
      unicodePacket: runRust(["render", "examples/families/tcp-header-packet.mmd", "--format", "text"]),
    }),
  },
  {
    category: "outputs",
    categoryLabel: "Output Formats",
    renderKind: "drawio",
    title: "Draw.io XML Export (.drawio mxfile)",
    preset: "--format drawio",
    styleNote: "Editable diagrams.net / Draw.io mxGraphModel XML generated from D2 source",
    engine: "Rust Native · Draw.io",
    input: "examples/importers/cloud-arch.d2",
    cliLabel: "eleganchart render examples/importers/cloud-arch.d2 --format drawio",
    run: () => runRust(["render", "examples/importers/cloud-arch.d2", "--format", "drawio"]),
  },
];

// 4. Execute all renders
const items = [];
for (let i = 0; i < specs.length; i++) {
  const spec = specs[i];
  const renderKind = spec.renderKind || "svg";
  console.log(`[${i + 1}/${specs.length}] Rendering ${spec.title}...`);
  const t0 = performance.now();

  if (renderKind === "png") {
    const pngBuf = spec.run();
    const elapsedMs = Math.round(performance.now() - t0);
    const dims = extractPngDimensions(pngBuf);
    const theme = spec.themeOverride || "light";
    const b64 = pngBuf.toString("base64");
    items.push({
      id: `card-${i}`,
      renderKind,
      category: spec.category,
      categoryLabel: spec.categoryLabel,
      title: spec.title,
      preset: spec.preset,
      styleNote: spec.styleNote,
      engine: spec.engine,
      input: spec.input,
      cliLabel: spec.cliLabel,
      width: dims.width,
      height: dims.height,
      theme,
      elapsedMs,
      bytes: pngBuf.length,
      dlB64: b64,
      dlMime: "image/png",
      dlExt: "png",
      dlLabel: "Download PNG",
      stageHtml: `<img class="png-preview" src="data:image/png;base64,${b64}" alt="${escapeHtml(spec.title)}" width="${dims.width}" height="${dims.height}" />`,
    });
    continue;
  }

  if (renderKind === "terminal") {
    const out = spec.run();
    const elapsedMs = Math.round(performance.now() - t0);
    const combined = `=== Unicode (--format text) ===\n${out.unicodeCheckout}\n=== 7-bit ASCII (--format ascii) ===\n${out.asciiCheckout}\n=== TCP Packet (--format text) ===\n${out.unicodePacket}`;
    const bytes = Buffer.byteLength(combined, "utf8");
    const b64 = Buffer.from(combined, "utf8").toString("base64");
    items.push({
      id: `card-${i}`,
      renderKind,
      category: spec.category,
      categoryLabel: spec.categoryLabel,
      title: spec.title,
      preset: spec.preset,
      styleNote: spec.styleNote,
      engine: spec.engine,
      input: spec.input,
      cliLabel: spec.cliLabel,
      width: 0,
      height: 0,
      dimText: `${out.unicodeCheckout.trimEnd().split("\n").length} lines (Unicode + ASCII)`,
      theme: "dark",
      elapsedMs,
      bytes,
      dlB64: b64,
      dlMime: "text/plain;charset=utf-8",
      dlExt: "txt",
      dlLabel: "Download .txt",
      stageHtml: `<div class="term-grid">
        <div class="term-box"><div class="term-hdr">Unicode (--format text)</div><pre class="term-pane">${escapeHtml(out.unicodeCheckout)}</pre></div>
        <div class="term-box"><div class="term-hdr">7-Bit ASCII (--format ascii)</div><pre class="term-pane">${escapeHtml(out.asciiCheckout)}</pre></div>
        <div class="term-box term-span"><div class="term-hdr">TCP Header Packet (--format text)</div><pre class="term-pane">${escapeHtml(out.unicodePacket)}</pre></div>
      </div>`,
    });
    continue;
  }

  if (renderKind === "drawio") {
    const xml = spec.run();
    const elapsedMs = Math.round(performance.now() - t0);
    if (!xml.includes("<mxfile")) {
      throw new Error(`[${spec.title}] Expected <mxfile> Draw.io XML`);
    }
    const bytes = Buffer.byteLength(xml, "utf8");
    const cells = (xml.match(/<mxCell\b/g) || []).length;
    const vertices = (xml.match(/vertex="1"/g) || []).length;
    const edges = (xml.match(/edge="1"/g) || []).length;
    const b64 = Buffer.from(xml, "utf8").toString("base64");
    const preview = xml.replace(/></g, ">\n<");
    items.push({
      id: `card-${i}`,
      renderKind,
      category: spec.category,
      categoryLabel: spec.categoryLabel,
      title: spec.title,
      preset: spec.preset,
      styleNote: spec.styleNote,
      engine: spec.engine,
      input: spec.input,
      cliLabel: spec.cliLabel,
      width: 0,
      height: 0,
      dimText: `${cells} mxCells (${vertices} vertices · ${edges} edges)`,
      theme: "light",
      elapsedMs,
      bytes,
      dlB64: b64,
      dlMime: "application/xml;charset=utf-8",
      dlExt: "drawio",
      dlLabel: "Download .drawio",
      stageHtml: `<pre class="xml-pane">${escapeHtml(preview)}</pre>`,
    });
    continue;
  }

  const rawSvg = stripXmlDecl(spec.run());
  const elapsedMs = Math.round(performance.now() - t0);
  assertCleanSvg(rawSvg, spec.title);

  if (spec.scratchFile) {
    fs.writeFileSync(path.join(SCRATCH_DIR, spec.scratchFile), rawSvg, "utf8");
  }

  const vb = extractViewBox(rawSvg);
  const theme = detectThemeFromSvg(rawSvg);
  const scopedSvg = scopeSvgIds(rawSvg, `gcard-${i}-`);

  items.push({
    id: `card-${i}`,
    renderKind: "svg",
    category: spec.category,
    categoryLabel: spec.categoryLabel,
    title: spec.title,
    preset: spec.preset,
    styleNote: spec.styleNote,
    engine: spec.engine,
    input: spec.input,
    cliLabel: spec.cliLabel,
    width: vb.width,
    height: vb.height,
    theme,
    elapsedMs,
    bytes: Buffer.byteLength(rawSvg, "utf8"),
    dlB64: Buffer.from(rawSvg, "utf8").toString("base64"),
    dlMime: "image/svg+xml;charset=utf-8",
    dlExt: "svg",
    dlLabel: "Download SVG",
    stageHtml: scopedSvg,
  });
}

// 5. Category summary counts
const categories = [
  { id: "all", label: "All Showcases", count: items.length },
  {
    id: "importers",
    label: "Importers (DOT, D2, PUML, Excalidraw)",
    count: items.filter((x) => x.category === "importers").length,
  },
  {
    id: "expanded-families",
    label: "Delta, Swimlane, Packet, XY & Pie",
    count: items.filter((x) => x.category === "expanded-families").length,
  },
  {
    id: "outputs",
    label: "Outputs (PNG, Draw.io, Terminal)",
    count: items.filter((x) => x.category === "outputs").length,
  },
  {
    id: "c4-state",
    label: "C4, Statecharts & Graphs",
    count: items.filter((x) => x.category === "c4-state").length,
  },
  {
    id: "atlas-mindmap",
    label: "Concept Atlas & Mindmaps",
    count: items.filter((x) => x.category === "atlas-mindmap").length,
  },
  {
    id: "sequence",
    label: "Sequence",
    count: items.filter((x) => x.category === "sequence").length,
  },
  {
    id: "er-class",
    label: "ER & Class",
    count: items.filter((x) => x.category === "er-class").length,
  },
  {
    id: "timeline-layers",
    label: "Timeline & Layers",
    count: items.filter((x) => x.category === "timeline-layers").length,
  },
  {
    id: "new-families",
    label: "Gantt, Sankey, Quadrant & GitGraph",
    count: items.filter((x) => x.category === "new-families").length,
  },
  {
    id: "formal",
    label: "Formal (TLA+ & Lean 4)",
    count: items.filter((x) => x.category === "formal").length,
  },
];

// 6. Emit self-contained offline index.html
const cardsHtml = items
  .map((item) => {
    const isRust = item.engine.startsWith("Rust");
    const engineClass = isRust ? "badge-rust" : "badge-ts";
    const stageClass = item.theme === "dark" ? "stage-dark" : "stage-light";
    const dimLabel = item.dimText ? item.dimText : `${item.width} × ${item.height}px`;
    return `
      <article class="chart-card" data-category="${escapeHtml(item.category)}" id="${item.id}">
        <header class="card-head">
          <div class="card-titles">
            <div class="card-eyebrow">
              <span class="badge ${engineClass}">${escapeHtml(item.engine)}</span>
              <span class="badge badge-preset">${escapeHtml(item.preset)}</span>
              <span class="badge badge-cat">${escapeHtml(item.categoryLabel)}</span>
            </div>
            <h2>${escapeHtml(item.title)}</h2>
            <p class="card-note">${escapeHtml(item.styleNote)}</p>
          </div>
          <div class="card-actions">
            <span class="meta-dim">${escapeHtml(dimLabel)} · ${Math.round(item.bytes / 1024)} KB · ${item.elapsedMs} ms</span>
            <div class="btn-row">
              <button type="button" class="btn btn-copy" data-cli="${escapeHtml(item.cliLabel)}">Copy CLI</button>
              <button type="button" class="btn btn-dl" data-b64="${item.dlB64}" data-mime="${escapeHtml(item.dlMime)}" data-filename="${escapeHtml(path.basename(item.input, path.extname(item.input)) + "-" + item.preset.replace(/[^a-z0-9]+/gi, "-").toLowerCase() + "." + item.dlExt)}">${escapeHtml(item.dlLabel)}</button>
            </div>
          </div>
        </header>
        <div class="cli-pill"><code>${escapeHtml(item.cliLabel)}</code></div>
        <div class="svg-stage ${stageClass}">
          ${item.stageHtml}
        </div>
      </article>
    `;
  })
  .join("\n");

const tabsHtml = categories
  .map(
    (c, idx) =>
      `<button type="button" class="tab-btn${idx === 0 ? " active" : ""}" data-filter="${escapeHtml(c.id)}">${escapeHtml(c.label)} <span class="tab-count">${c.count}</span></button>`,
  )
  .join("\n");

const html = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Eleganchart — Full Output & Complex Style Gallery</title>
  <style>
    :root {
      --bg: #f4f5f7;
      --surface: #ffffff;
      --surface-alt: #f8fafc;
      --ink: #0f172a;
      --muted: #475569;
      --border: #e2e8f0;
      --accent: #2563eb;
      --accent-soft: #eff6ff;
      --rust-bg: #fff7ed;
      --rust-fg: #c2410c;
      --rust-bd: #fed7aa;
      --ts-bg: #eff6ff;
      --ts-fg: #1d4ed8;
      --ts-bd: #bfdbfe;
      --radius: 14px;
    }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      font-family: Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      background: var(--bg);
      color: var(--ink);
      line-height: 1.5;
    }
    .page-wrap {
      max-width: 1480px;
      margin: 0 auto;
      padding: 28px 24px 64px;
    }
    .hero {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: var(--radius);
      padding: 24px 28px;
      margin-bottom: 20px;
      box-shadow: 0 1px 3px rgba(15, 23, 42, 0.05);
    }
    .hero-top {
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: flex-start;
      gap: 16px;
    }
    .hero h1 {
      margin: 0 0 6px;
      font-size: 26px;
      letter-spacing: -0.02em;
    }
    .hero p {
      margin: 0;
      color: var(--muted);
      max-width: 78ch;
      font-size: 14px;
    }
    .stat-strip {
      display: flex;
      gap: 12px;
      flex-wrap: wrap;
    }
    .stat-box {
      background: var(--surface-alt);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 10px 14px;
      min-width: 128px;
    }
    .stat-val {
      font-size: 20px;
      font-weight: 700;
      color: var(--ink);
    }
    .stat-lbl {
      font-size: 11px;
      text-transform: uppercase;
      letter-spacing: 0.05em;
      color: var(--muted);
    }
    .format-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
      gap: 12px;
      margin-top: 18px;
      padding-top: 18px;
      border-top: 1px solid var(--border);
    }
    .format-card {
      background: var(--surface-alt);
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 12px 14px;
      font-size: 13px;
    }
    .format-card h3 {
      margin: 0 0 4px;
      font-size: 14px;
      display: flex;
      align-items: center;
      justify-content: space-between;
    }
    .format-card code {
      font-size: 11.5px;
      background: #e2e8f0;
      padding: 1px 5px;
      border-radius: 4px;
    }
    .format-card p {
      margin: 4px 0 0;
      color: var(--muted);
      font-size: 12.5px;
    }
    .filter-bar {
      position: sticky;
      top: 0;
      z-index: 20;
      background: rgba(244, 245, 247, 0.92);
      backdrop-filter: blur(8px);
      padding: 10px 0 14px;
      display: flex;
      flex-wrap: wrap;
      gap: 8px;
      align-items: center;
    }
    .tab-btn {
      appearance: none;
      border: 1px solid var(--border);
      background: var(--surface);
      color: var(--muted);
      border-radius: 999px;
      padding: 7px 14px;
      font-size: 13px;
      font-weight: 600;
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      gap: 7px;
      transition: all 0.15s ease;
    }
    .tab-btn:hover { border-color: #94a3b8; color: var(--ink); }
    .tab-btn.active {
      background: var(--ink);
      border-color: var(--ink);
      color: #ffffff;
    }
    .tab-count {
      font-size: 11px;
      padding: 1px 6px;
      border-radius: 999px;
      background: rgba(148, 163, 184, 0.22);
    }
    .tab-btn.active .tab-count {
      background: rgba(255, 255, 255, 0.2);
      color: #fff;
    }
    .gallery-list {
      display: flex;
      flex-direction: column;
      gap: 22px;
    }
    .chart-card {
      background: var(--surface);
      border: 1px solid var(--border);
      border-radius: var(--radius);
      padding: 18px 20px 20px;
      box-shadow: 0 1px 3px rgba(15, 23, 42, 0.04);
    }
    .chart-card.hidden { display: none; }
    .card-head {
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: flex-start;
      gap: 12px;
      margin-bottom: 10px;
    }
    .card-eyebrow {
      display: flex;
      flex-wrap: wrap;
      gap: 6px;
      margin-bottom: 6px;
    }
    .badge {
      font-size: 11px;
      font-weight: 600;
      padding: 2px 8px;
      border-radius: 999px;
      border: 1px solid var(--border);
    }
    .badge-rust { background: var(--rust-bg); color: var(--rust-fg); border-color: var(--rust-bd); }
    .badge-ts { background: var(--ts-bg); color: var(--ts-fg); border-color: var(--ts-bd); }
    .badge-preset { background: #f1f5f9; color: #0f172a; }
    .badge-cat { background: #ffffff; color: #64748b; }
    .card-titles h2 {
      margin: 0;
      font-size: 18px;
      letter-spacing: -0.01em;
    }
    .card-note {
      margin: 3px 0 0;
      font-size: 13px;
      color: var(--muted);
    }
    .card-actions {
      display: flex;
      flex-direction: column;
      align-items: flex-end;
      gap: 8px;
    }
    .meta-dim {
      font-size: 12px;
      color: var(--muted);
      font-variant-numeric: tabular-nums;
    }
    .btn-row { display: flex; gap: 8px; }
    .btn {
      appearance: none;
      border: 1px solid var(--border);
      background: var(--surface-alt);
      color: var(--ink);
      border-radius: 8px;
      padding: 5px 11px;
      font-size: 12px;
      font-weight: 600;
      cursor: pointer;
    }
    .btn:hover { background: #e2e8f0; }
    .cli-pill {
      background: #0f172a;
      color: #e2e8f0;
      border-radius: 8px;
      padding: 7px 12px;
      font-size: 12px;
      overflow-x: auto;
      margin-bottom: 12px;
    }
    .cli-pill code {
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      white-space: nowrap;
    }
    .svg-stage {
      border: 1px solid var(--border);
      border-radius: 10px;
      padding: 14px;
      overflow-x: auto;
      display: flex;
      justify-content: center;
      align-items: flex-start;
    }
    .svg-stage.stage-light { background: #ffffff; }
    .svg-stage.stage-dark { background: #090d16; border-color: #1e293b; }
    .svg-stage svg, .svg-stage img.png-preview {
      max-width: 100%;
      height: auto;
      display: block;
    }
    .term-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(420px, 1fr));
      gap: 14px;
      width: 100%;
    }
    .term-box {
      background: #0f172a;
      border: 1px solid #1e293b;
      border-radius: 10px;
      overflow: hidden;
    }
    .term-span { grid-column: 1 / -1; }
    .term-hdr {
      padding: 6px 12px;
      font-size: 11px;
      font-weight: 600;
      text-transform: uppercase;
      letter-spacing: 0.06em;
      color: #94a3b8;
      background: #1e293b;
    }
    .term-pane {
      margin: 0;
      padding: 12px 14px;
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      font-size: 12px;
      line-height: 1.35;
      color: #e2e8f0;
      overflow-x: auto;
    }
    .xml-pane {
      margin: 0;
      width: 100%;
      max-height: 440px;
      overflow: auto;
      background: #0f172a;
      color: #bae6fd;
      padding: 14px;
      border-radius: 10px;
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      font-size: 12px;
      line-height: 1.45;
      white-space: pre-wrap;
      word-break: break-word;
    }
  </style>
</head>
<body>
  <div class="page-wrap">
    <section class="hero">
      <div class="hero-top">
        <div>
          <h1>Eleganchart — 100% Rust Engine Full Gallery</h1>
          <p>Generated offline from the unified Rust Native CLI (<code>./target/release/eleganchart</code>) across all 15 diagram families (C4/Statecharts, Concept Atlas/Mindmaps, Sequence, ER/Class, Timeline, Layers, Gantt, Sankey, Quadrant, GitGraph, Delta, Swimlane, Packet, XY, Pie), 4 external importers (DOT, D2, PlantUML, Excalidraw), 6 output formats (SVG, HTML, Excalidraw, Draw.io, Terminal, PNG), and TLA+ / Lean 4 formal verification.</p>
        </div>
        <div class="stat-strip">
          <div class="stat-box">
            <div class="stat-val">${items.length}</div>
            <div class="stat-lbl">Showcases</div>
          </div>
          <div class="stat-box">
            <div class="stat-val">15</div>
            <div class="stat-lbl">Chart Families</div>
          </div>
          <div class="stat-box">
            <div class="stat-val">4</div>
            <div class="stat-lbl">Importers</div>
          </div>
          <div class="stat-box">
            <div class="stat-val">6</div>
            <div class="stat-lbl">Output Formats</div>
          </div>
        </div>
      </div>
      <div class="format-grid">
        <div class="format-card">
          <h3><span>1. Editorial SVG</span> <code>--format svg</code></h3>
          <p>Default output across all 15 diagram families in Rust. Self-contained vector graphics with semantic tokens and <code>--motion hover|flow</code>. Probe: ${Math.round(formatProbes.rustSvgBytes / 1024)} KB.</p>
        </div>
        <div class="format-card">
          <h3><span>2. Interactive HTML</span> <code>--format html</code></h3>
          <p>Standalone HTML inspector emitted natively by Rust (<code>${Math.round(formatProbes.rustHtmlBytes / 1024)} KB</code> probe), plus <code>recommend</code>, <code>--compare</code> variant picker, and formal <code>tla</code> / <code>lean</code> report pages.</p>
        </div>
        <div class="format-card">
          <h3><span>3. Excalidraw v2 JSON</span> <code>--format excalidraw</code></h3>
          <p>Bidirectional Excalidraw v2 support (<code>version: ${formatProbes.rustExcalidrawVersion}</code>, <code>${formatProbes.rustExcalidrawElements}</code> elements on order-saga, <code>${formatProbes.rustExcalidrawSeqElements}</code> elements on 3DS sequence).</p>
        </div>
        <div class="format-card">
          <h3><span>4. Draw.io XML</span> <code>--format drawio</code></h3>
          <p>Editable <code>&lt;mxfile&gt;</code> XML exported for diagrams.net &amp; Draw.io desktop/web. Probe on cloud-arch.d2: <code>${formatProbes.rustDrawioCells}</code> mxCells (<code>${Math.round(formatProbes.rustDrawioBytes / 1024)} KB</code>).</p>
        </div>
        <div class="format-card">
          <h3><span>5. Terminal Unicode &amp; ASCII</span> <code>--format text|ascii</code></h3>
          <p>Direct box-drawing Unicode and 7-bit ASCII terminal renders for CLI/SSH/logs. Probe on checkout.mmd: <code>${formatProbes.rustTextLines}</code> lines, <code>${formatProbes.rustAsciiBytes} B</code> ASCII.</p>
        </div>
        <div class="format-card">
          <h3><span>6. Native resvg PNG</span> <code>--format png</code></h3>
          <p>Zero-browser offline PNG rasterizer resolving light/dark CSS tokens. Probe on checkout.mmd: <code>${formatProbes.rustPngDims}</code> (<code>${Math.round(formatProbes.rustPngBytes / 1024)} KB</code>).</p>
        </div>
      </div>
    </section>

    <nav class="filter-bar" aria-label="Chart families">
      ${tabsHtml}
    </nav>

    <main class="gallery-list">
      ${cardsHtml}
    </main>
  </div>

  <script>
    const tabs = document.querySelectorAll(".tab-btn");
    const cards = document.querySelectorAll(".chart-card");
    tabs.forEach((btn) => {
      btn.addEventListener("click", () => {
        const filter = btn.dataset.filter;
        tabs.forEach((t) => t.classList.toggle("active", t === btn));
        cards.forEach((c) => {
          c.classList.toggle("hidden", filter !== "all" && c.dataset.category !== filter);
        });
      });
    });

    document.querySelectorAll(".btn-copy").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const txt = btn.dataset.cli;
        try {
          await navigator.clipboard.writeText(txt);
          const orig = btn.textContent;
          btn.textContent = "Copied!";
          setTimeout(() => (btn.textContent = orig), 1200);
        } catch {
          btn.textContent = "Copy failed";
        }
      });
    });

    document.querySelectorAll(".btn-dl").forEach((btn) => {
      btn.addEventListener("click", () => {
        const bin = atob(btn.dataset.b64);
        const bytes = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
        const blob = new Blob([bytes], { type: btn.dataset.mime || "image/svg+xml;charset=utf-8" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = btn.dataset.filename;
        document.body.appendChild(a);
        a.click();
        a.remove();
        URL.revokeObjectURL(url);
      });
    });
  </script>
</body>
</html>
`;

const outHtmlPath = path.join(OUT_DIR, "index.html");
fs.writeFileSync(outHtmlPath, html, "utf8");
console.log(`Wrote ${outHtmlPath} (${items.length} charts, ${Math.round(Buffer.byteLength(html, "utf8") / 1024)} KB)`);
