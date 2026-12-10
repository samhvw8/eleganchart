import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import {
  parseJsonInput,
  parseMermaidAny,
  renderLayerStackHtml,
  renderLayerStackSvg,
  renderTimelineHtml,
  renderTimelineSvg,
} from "../src/index.ts";

const EXAMPLES = path.resolve(import.meta.dirname, "../examples");

test("Mermaid timeline parses sections, periods, and stacked events cleanly", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "release-timeline.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "timeline");
  assert.equal(parsed.diagram.sections.length, 3);

  const { svg } = renderTimelineSvg(parsed.diagram, "roadmap");
  assert.ok(svg.includes("PHASE 1"));
  assert.ok(svg.includes("Foundation"));
  assert.ok(svg.includes("Layered Sugiyama engine"));

  const html = renderTimelineHtml(parsed.diagram);
  assert.ok(html.includes("Full milestone schedule"));
});

test("JSON layer stack parses layers, badges, details, and renders SVG + HTML", () => {
  const raw = fs.readFileSync(path.join(EXAMPLES, "arch-layers.json"), "utf8");
  const parsed = parseJsonInput(raw);
  assert.equal(parsed.kind, "layers");
  assert.equal(parsed.diagram.layers.length, 3);

  const { svg } = renderLayerStackSvg(parsed.diagram, "arch", { profile: "blueprint" });
  assert.ok(svg.includes("Input Frontends"));
  assert.ok(svg.includes("Layout Engines"));
  assert.ok(svg.includes("TLA+"));

  const html = renderLayerStackHtml(parsed.diagram);
  assert.ok(html.includes("Full layer inventory"));
});

test("Complex timeline widens long single-period section bars to prevent label overflow", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "complex/platform-roadmap-timeline.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "timeline");
  const { svg } = renderTimelineSvg(parsed.diagram, "complex-timeline");
  const bars = [...svg.matchAll(/<rect x="[^"]+" y="32" width="([^"]+)" height="28" rx="8"[^>]*\/>\n<text x="[^"]+" y="46"[^>]*>([^<]*)<\/text>/g)];
  assert.equal(bars.length, 4);
  for (const m of bars) {
    const bw = Number(m[1]);
    const label = m[2];
    assert.ok(bw >= label.length * 6.9 + 18, `section bar width ${bw} too narrow for "${label}"`);
  }
});

test("Complex 6-layer architecture stack wraps rows within balanced width and aligns per-layer clipPaths", () => {
  const raw = fs.readFileSync(path.join(EXAMPLES, "complex/cloud-platform-layers.json"), "utf8");
  const parsed = parseJsonInput(raw);
  assert.equal(parsed.kind, "layers");
  const { svg, width } = renderLayerStackSvg(parsed.diagram, "cloud-stack", { theme: "dark", profile: "blueprint" });
  assert.ok(width <= 1250, `wrapped layer stack should remain <= 1250px wide, got ${width}`);
  const layerYs = [...svg.matchAll(/<rect class="node-bg" x="[^"]+" y="([^"]+)"/g)].map((m) => Number(m[1]));
  const clipYs = [...svg.matchAll(/<clipPath id="[^"]*lclip-\d+"><rect x="[^"]+" y="([^"]+)"/g)].map((m) => Number(m[1]));
  assert.equal(layerYs.length, 6);
  assert.deepEqual(clipYs, layerYs);
  const accentClips = [...svg.matchAll(/<rect x="36" y="[^"]+" width="5\.5"[^>]*>/g)];
  assert.equal(accentClips.length, 6);
  for (const tag of accentClips) {
    assert.ok(tag[0].includes('clip-path="url('), `left accent bar must be clipped: ${tag[0]}`);
  }
});
