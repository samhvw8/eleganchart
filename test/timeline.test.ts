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
