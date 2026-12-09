import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { parseMermaidAny, renderErHtml, renderErSvg } from "../src/index.ts";

const EXAMPLES = path.resolve(import.meta.dirname, "../examples");

test("Mermaid erDiagram parses entities, PK/FK/UK keys, cardinality labels, and renders structured cards", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "commerce-er.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "er");
  assert.equal(parsed.diagram.mode, "er");
  assert.equal(parsed.diagram.entities.length, 4);
  assert.equal(parsed.diagram.relations.length, 3);

  const { svg, width, height } = renderErSvg(parsed.diagram, "commerce");
  assert.ok(width >= 760 && height >= 240);
  assert.ok(svg.includes("CUSTOMER"));
  assert.ok(svg.includes("LINE_ITEM"));
  assert.ok(svg.includes("PK"));
  assert.ok(svg.includes("FK"));
  assert.ok(svg.includes("0..*"));
  assert.ok(svg.includes("1..*"));
});

test("Mermaid classDiagram parses stereotypes, members, inheritance arrows, and renders HTML inspector", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "shapes-class.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "er");
  assert.equal(parsed.diagram.mode, "class");
  assert.equal(parsed.diagram.entities.length, 4);
  assert.equal(parsed.diagram.relations.filter((r) => r.kind === "implements").length, 3);

  const html = renderErHtml(parsed.diagram, { profile: "editorial-warm" });
  assert.ok(html.includes("Renderer"));
  assert.ok(html.includes("GraphRenderer"));
  assert.ok(html.includes("--color-accent: #bf4520;"));
});
