import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import fs from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { promisify } from "node:util";
import {
  compareHtml,
  createIncrementalRenderer,
  listPresets,
  recommend,
  render,
  renderHtml,
  renderResilient,
  renderSvg,
} from "./index.mjs";

const execFileAsync = promisify(execFile);

test("renders Mermaid, D2, DOT, Excalidraw, and HTML formats", async () => {
  const mmd = "flowchart LR\n  A[Client] --> B[Gateway]\n  B --> C[(Database)]\n";
  const svg = await renderSvg(mmd, { preset: "c4", layout: "flow", edgeStyle: "rounded" });
  assert.ok(svg.includes("<svg") && svg.includes("Client") && svg.includes("Gateway"));

  const html = await renderHtml(mmd, { motion: "hover" });
  assert.ok(html.startsWith("<!doctype html>") && html.includes("<svg"));

  const exc = JSON.parse(await render(mmd, { format: "excalidraw" }));
  assert.equal(exc.type, "excalidraw");
  assert.ok(Array.isArray(exc.elements) && exc.elements.length > 0);

  const ascii = await render(mmd, { format: "ascii" });
  assert.ok(ascii.includes("Client") && ascii.includes("Gateway"));

  const d2Svg = await renderSvg("web -> api: HTTPS\napi -> db: SQL\n", { from: "d2" });
  assert.ok(d2Svg.includes("<svg") && d2Svg.includes("web"));

  const dotSvg = await renderSvg("digraph G { edge -> auth; auth -> ledger; }", { from: "dot" });
  assert.ok(dotSvg.includes("<svg") && dotSvg.includes("edge"));
});

test("listPresets, recommend, and compareHtml return valid structured data", async () => {
  const catalog = await listPresets();
  assert.ok(Array.isArray(catalog.presets) && catalog.presets.length > 0);
  assert.ok(catalog.layouts.includes("bands"));

  const mmd = "flowchart LR\n  A[Start] --> B[Finish]\n";
  const rec = await recommend(mmd, "report");
  assert.ok(Array.isArray(rec.candidates) && rec.candidates.length > 0);

  const cmp = await compareHtml(mmd, "slides");
  assert.ok(cmp.includes("<!doctype html>") && cmp.includes("<svg"));
});

test("renderResilient recovers truncated Mermaid and diagnoses malformed JSON cleanly", async () => {
  const partial = await renderResilient("flowchart LR\n  A[Ingress] --> B[Router]\n  B -->");
  assert.equal(partial.ok, false);
  assert.equal(partial.recovered, true);
  assert.ok(partial.output && partial.output.includes("<svg"));
  assert.equal(partial.diagnostics.length, 1);
  assert.equal(partial.diagnostics[0].line, 3);

  const badJson = '{\n  "title": "Broken",\n  "nodes": [1, 2,\n';
  const failed = await renderResilient(badJson, { from: "json" });
  assert.equal(failed.ok, false);
  assert.equal(failed.recovered, false);
  assert.equal(failed.output, null);
  assert.ok(failed.diagnostics.length >= 1 && failed.diagnostics[0].line !== null);
});

test("createIncrementalRenderer caches unchanged edits and format switches", async () => {
  const renderer = await createIncrementalRenderer();
  try {
    const src = "flowchart LR\n  A[Alpha] --> B[Beta]\n";
    const first = await renderer.render(src, { format: "svg", preset: "c4" });
    assert.equal(first.ok, true);
    assert.equal(first.cached, false);
    assert.ok(first.output && first.output.includes("Alpha"));

    const second = await renderer.render(src, { format: "svg", preset: "c4" });
    assert.equal(second.ok, true);
    assert.equal(second.cached, true);
    assert.equal(second.output, first.output);

    const toggled = await renderer.render(src, { format: "html", preset: "c4" });
    assert.equal(toggled.ok, true);
    assert.equal(toggled.cached, true);
    assert.ok(toggled.output && toggled.output.startsWith("<!doctype html>"));
  } finally {
    renderer.dispose();
  }
});

test("Node WASM CLI renders examples/checkout.mmd to SVG and HTML", async () => {
  const tmpDir = await fs.mkdtemp(path.join(os.tmpdir(), "eleganchart-js-cli-"));
  const svgOut = path.join(tmpDir, "checkout.svg");
  const htmlOut = path.join(tmpDir, "checkout.html");
  try {
    await execFileAsync("node", ["js/cli.mjs", "render", "examples/checkout.mmd", "--out", svgOut]);
    await execFileAsync("node", ["js/cli.mjs", "render", "examples/checkout.mmd", "--format", "html", "--out", htmlOut]);
    const svg = await fs.readFile(svgOut, "utf8");
    const html = await fs.readFile(htmlOut, "utf8");
    assert.ok(svg.includes("<svg") && svg.includes("Fresh referral"));
    assert.ok(html.startsWith("<!doctype html>") && html.includes("Fresh referral"));
  } finally {
    await fs.rm(tmpDir, { recursive: true, force: true });
  }
});
