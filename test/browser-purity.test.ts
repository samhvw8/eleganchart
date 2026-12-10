import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import {
  parseJsonInput,
  parseMermaidAny,
  parseThemeProfileJson,
  recommendGraphPresentation,
  renderCompareHtml,
  renderEditorialSvg,
  resolveThemeProfile,
} from "../src/core.ts";

const REPO = path.resolve(import.meta.dirname, "..");

function walkRelativeImports(entryFile: string): string[] {
  const visited = new Set<string>();
  const stack = [path.resolve(entryFile)];
  const importRe = /(?:import|export)\s+(?:type\s+)?(?:[^"'()]*?\s+from\s+)?["']([^"']+)["']/g;

  while (stack.length > 0) {
    const file = stack.pop()!;
    if (visited.has(file)) continue;
    visited.add(file);
    const src = fs.readFileSync(file, "utf8");
    assert.ok(!/\bnode:[a-z0-9_/-]+/.test(src), `${path.relative(REPO, file)} must not import node:* builtins`);
    assert.ok(!/\brequire\s*\(/.test(src), `${path.relative(REPO, file)} must not call require()`);
    for (const m of src.matchAll(importRe)) {
      const spec = m[1];
      assert.ok(!spec.startsWith("node:"), `${path.relative(REPO, file)} imports ${spec}`);
      if (spec.startsWith(".")) {
        const resolved = path.resolve(path.dirname(file), spec);
        assert.ok(fs.existsSync(resolved), `Missing imported file ${resolved}`);
        stack.push(resolved);
      }
    }
  }
  return [...visited].map((f) => path.relative(REPO, f)).sort();
}

test("Browser-pure src/core.ts graph has zero Node built-ins and editorial-svg facade stays concise", () => {
  const entry = path.join(REPO, "src/core.ts");
  const files = walkRelativeImports(entry);
  assert.ok(files.length >= 12, `expected >= 12 pure modules in src/core.ts graph, got ${files.length}`);
  assert.ok(files.every((f) => f === "src/core.ts" || f.startsWith("src/core/") || f.startsWith("src/frontends/")));
  assert.ok(!files.some((f) => f.startsWith("src/node/") || f.startsWith("src/formal/")));

  const facadeLines = fs.readFileSync(path.join(REPO, "src/core/editorial-svg.ts"), "utf8").split("\n").length;
  assert.ok(facadeLines <= 160, `expected src/core/editorial-svg.ts facade <= 160 lines, got ${facadeLines}`);
});

test("Pure core entrypoint parses Mermaid/JSON, loads JSON theme strings, renders SVG, and compares variants", () => {
  const checkoutMmd = fs.readFileSync(path.join(REPO, "examples/checkout.mmd"), "utf8");
  const parsed = parseMermaidAny(checkoutMmd);
  assert.equal(parsed.family, "graph");

  const profile = parseThemeProfileJson(
    JSON.stringify({ name: "browser-brand", light: { paper: "#fffbf5", accent: "#0f766e" } }),
    "memory.json",
  );
  assert.equal(profile.name, "browser-brand");
  assert.throws(() => resolveThemeProfile("custom-brand.json"), /Node entrypoint/);

  const { svg, width, height } = renderEditorialSvg([parsed.section], "pure-ck", {
    layout: "bands",
    edgeStyle: "sharp",
    profile,
  });
  assert.ok(svg.includes("--sc-paper: #fffbf5;"));
  assert.ok(svg.includes('<g class="zone-header"'));
  assert.ok(width > 0 && height > 0);

  const rec = recommendGraphPresentation(parsed.section, "report", { title: parsed.section.title });
  assert.ok(rec.candidates.length >= 4);
  const pickerHtml = renderCompareHtml(rec, parsed.section.title, "checkout.mmd");
  assert.ok(pickerHtml.includes("All Variants Grid"));

  const jsonInput = parseJsonInput(
    JSON.stringify({
      title: "Pure JSON",
      direction: "LR",
      nodes: [
        { id: "a", label: "One", start: true },
        { id: "b", label: "Two", end: true },
      ],
      edges: [{ from: "a", to: "b", label: "go" }],
    }),
  );
  assert.equal(jsonInput.kind, "section");
});
