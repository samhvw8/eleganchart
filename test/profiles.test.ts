import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  BUILTIN_PRESETS,
  BUILTIN_PROFILES,
  parseMermaidAny,
  renderEditorialHtml,
  renderEditorialSvg,
  renderErSvg,
  renderLayerStackSvg,
  renderSequenceSvg,
  resolveEdgeStyle,
  resolveLayoutDensity,
  resolveLayoutMode,
  resolveLayoutOption,
  resolvePresentationTarget,
  resolveRenderOptions,
  resolveThemeProfile,
  type EditorialSection,
} from "../src/index.ts";

const sampleSection: EditorialSection = {
  id: "prof",
  title: "Profile Sample",
  direction: "LR",
  nodes: [
    { id: "a", label: "Start", start: true },
    { id: "b", label: "Broken", tone: "focal", tag: "ERR", end: true },
  ],
  edges: [{ from: "a", to: "b", label: "trigger", tone: "link", thick: true }],
  legend: [
    { label: "Initial state", tone: "default", kind: "start" },
    { label: "Terminal state", tone: "default", kind: "end" },
    { label: "Error", tone: "focal" },
  ],
};

test("Built-in profiles inject themed SVG and HTML custom properties cleanly", () => {
  const warm = BUILTIN_PROFILES["editorial-warm"];
  assert.ok(warm);

  const { svg } = renderEditorialSvg([sampleSection], "warm", {
    theme: "light",
    profile: "editorial-warm",
  });
  assert.ok(svg.includes('data-theme="light"'));
  assert.ok(svg.includes("--sc-paper: #f5f5f5;"));
  assert.ok(svg.includes("--sc-tone-focal-stroke: #bf4520;"));

  const html = renderEditorialHtml(
    {
      title: "Blueprint Page",
      eyebrow: "TEST",
      subtitle: "Profile check",
      metrics: [{ label: "Nodes", value: "2" }],
      sections: [sampleSection],
      footerLeft: "L",
      footerRight: "R",
    },
    { theme: "dark", profile: "blueprint" },
  );
  assert.ok(html.includes('<html lang="en" data-theme="dark">'));
  assert.ok(html.includes("--color-paper: #081426;"));
  assert.ok(html.includes("Theme: Dark"));
});

test("Custom JSON profile loads from disk and invalid names fail loudly", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-prof-"));
  const file = path.join(dir, "brand.json");
  try {
    fs.writeFileSync(
      file,
      JSON.stringify({
        name: "acme",
        light: { paper: "#fffaf0", accent: "#9b1c1c" },
      }),
    );
    const resolved = resolveThemeProfile(file)!;
    assert.equal(resolved.name, "acme");
    const { svg } = renderEditorialSvg([sampleSection], "acme", { profile: resolved });
    assert.ok(svg.includes("--sc-paper: #fffaf0;"));
    assert.ok(svg.includes("--sc-tone-focal-stroke: #9b1c1c;"));

    assert.throws(() => resolveThemeProfile("nonexistent-profile"), /Unknown theme profile/);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("Built-in 8 profiles, 9 presets, override precedence, and density scaling work across renderers", () => {
  const expectedProfiles = [
    "default",
    "editorial-warm",
    "blueprint",
    "c4-classic",
    "paper-mono",
    "nord-frost",
    "forest-sage",
    "midnight-neon",
  ];
  for (const name of expectedProfiles) {
    assert.ok(BUILTIN_PROFILES[name], `missing profile ${name}`);
    const { svg } = renderEditorialSvg([sampleSection], `p-${name}`, { profile: name, theme: "light" });
    if (BUILTIN_PROFILES[name].light?.paper) {
      assert.ok(svg.includes(`--sc-paper: ${BUILTIN_PROFILES[name].light.paper};`), `profile ${name} paper`);
    } else {
      assert.ok(svg.includes('data-theme="light"'), `profile ${name} light theme`);
    }
  }

  const expectedPresets = [
    "c4",
    "c4-dark",
    "compact",
    "report",
    "slides",
    "print",
    "formal",
    "executive",
    "neon",
    "spec-bands",
    "spec-columns",
    "circuit",
  ];
  for (const name of expectedPresets) {
    assert.ok(BUILTIN_PRESETS[name], `missing preset ${name}`);
    assert.ok(BUILTIN_PRESETS[name].bestFor.length > 5, `missing bestFor on ${name}`);
  }

  const c4Resolved = resolveRenderOptions({ preset: "c4" });
  assert.equal(c4Resolved.theme, "light");
  assert.equal(c4Resolved.profile?.name, "c4-classic");
  assert.equal(c4Resolved.density, "compact");
  assert.equal(c4Resolved.layout, "flow");
  assert.equal(c4Resolved.edgeStyle, "rounded");

  const bandsResolved = resolveRenderOptions({ preset: "spec-bands" });
  assert.equal(bandsResolved.layout, "bands");
  assert.equal(bandsResolved.edgeStyle, "sharp");
  assert.equal(bandsResolved.theme, "light");
  assert.equal(bandsResolved.density, "compact");

  const circuitResolved = resolveRenderOptions({ preset: "circuit" });
  assert.equal(circuitResolved.profile?.name, "blueprint");
  assert.equal(circuitResolved.layout, "bands");
  assert.equal(circuitResolved.edgeStyle, "sharp");
  assert.equal(circuitResolved.theme, "dark");

  const overrideResolved = resolveRenderOptions({
    preset: "spec-bands",
    theme: "dark",
    density: "spacious",
    layout: "columns",
    edgeStyle: "curved",
  });
  assert.equal(overrideResolved.theme, "dark");
  assert.equal(overrideResolved.density, "spacious");
  assert.equal(overrideResolved.layout, "columns");
  assert.equal(overrideResolved.edgeStyle, "curved");

  assert.equal(resolveLayoutMode("BANDS"), "bands");
  assert.equal(resolveLayoutOption("AUTO"), "auto");
  assert.equal(resolvePresentationTarget("SLIDES"), "slides");
  assert.equal(resolveEdgeStyle("SHARP"), "sharp");
  const autoOpts = resolveRenderOptions({ layout: "auto", target: "doc" });
  assert.equal(autoOpts.layoutAuto, true);
  assert.equal(autoOpts.layout, "flow");
  assert.equal(autoOpts.target, "doc");
  assert.throws(() => resolveLayoutDensity("ultra-dense"), /Unsupported --density/);
  assert.throws(() => resolveLayoutMode("spiral"), /Unsupported --layout/);
  assert.throws(() => resolvePresentationTarget("billboard"), /Unsupported --target/);
  assert.throws(() => resolveEdgeStyle("zigzag"), /Unsupported --edge-style/);
  assert.throws(() => resolveRenderOptions({ preset: "does-not-exist" }), /Unknown preset/);

  const edCompact = renderEditorialSvg([sampleSection], "dc", { density: "compact" });
  const edSpacious = renderEditorialSvg([sampleSection], "ds", { density: "spacious" });
  assert.ok(edCompact.width * edCompact.height < edSpacious.width * edSpacious.height);

  const examplesDir = path.resolve(import.meta.dirname, "../examples");
  const seqParsed = parseMermaidAny(fs.readFileSync(path.join(examplesDir, "extreme/microservices-saga-sequence.mmd"), "utf8"));
  assert.equal(seqParsed.family, "sequence");
  const seqC = renderSequenceSvg(seqParsed.diagram, "sc", { density: "compact" });
  const seqS = renderSequenceSvg(seqParsed.diagram, "ss", { density: "spacious" });
  assert.ok(seqC.width * seqC.height < seqS.width * seqS.height);

  const erParsed = parseMermaidAny(fs.readFileSync(path.join(examplesDir, "extreme/enterprise-erp-er.mmd"), "utf8"));
  assert.equal(erParsed.family, "er");
  const erC = renderErSvg(erParsed.diagram, "ec", { density: "compact" });
  const erS = renderErSvg(erParsed.diagram, "es", { density: "spacious" });
  assert.ok(erC.width * erC.height < erS.width * erS.height);

  const layerDiagram = {
    kind: "layer-stack" as const,
    title: "Layers",
    layers: [
      { id: "l1", label: "Edge", items: [{ label: "CDN" }, { label: "WAF" }] },
      { id: "l2", label: "Core", items: [{ label: "API" }, { label: "Worker" }] },
    ],
  };
  const layC = renderLayerStackSvg(layerDiagram, "lc", { density: "compact" });
  const layS = renderLayerStackSvg(layerDiagram, "ls", { density: "spacious" });
  assert.ok(layC.width * layC.height < layS.width * layS.height);

  // print preset (paper-mono) keeps bus lane colors, phase cards, tones, and badges strictly monochrome
  const { svg: printSvg } = renderEditorialSvg([sampleSection], "pm", { preset: "print" });
  assert.ok(printSvg.includes("--sc-bus-0: #18181b;"), "paper-mono print must override bus tokens to monochrome ink");
  assert.ok(printSvg.includes("--sc-phase-blue-stroke: #3f3f46;"), "paper-mono print must override blue phase to monochrome");
  assert.ok(printSvg.includes("--sc-phase-pink-stroke: #18181b;"), "paper-mono print must override pink phase to monochrome");
  assert.ok(printSvg.includes("--sc-tone-warn-stroke: #18181b;"), "paper-mono print must override warn tone to monochrome");
  assert.ok(printSvg.includes("--sc-tone-closed-stroke: #3f3f46;"), "paper-mono print must override closed tone to monochrome");
});
