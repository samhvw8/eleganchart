import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  analyzeSectionTopology,
  parseMermaid,
  parseMermaidAny,
  recommendGraphPresentation,
  recommendNonGraphPresentation,
  renderCompareHtml,
} from "../src/index.ts";

const ROOT = path.resolve(import.meta.dirname, "..");
const CLI = path.join(ROOT, "bin/eleganchart");
const EXAMPLES = path.join(ROOT, "examples");

test("recommendGraphPresentation scores layouts deterministically by target & graph shape", () => {
  const megaSec = parseMermaid(fs.readFileSync(path.join(EXAMPLES, "extreme/c4-fintech-mega.mmd"), "utf8"));
  const ckSec = parseMermaid(fs.readFileSync(path.join(EXAMPLES, "checkout.mmd"), "utf8"));

  const megaTopo = analyzeSectionTopology(megaSec);
  assert.equal(megaTopo.nodeCount, 22);
  assert.ok(megaTopo.maxZoneDepth >= 3);

  // Narrow doc & HTML report prefer bands on ultra-wide multi-stage architectures
  const megaDoc = recommendGraphPresentation(megaSec, "doc");
  assert.equal(megaDoc.recommended.layout, "bands");
  assert.equal(megaDoc.recommended.edgeStyle, "sharp");
  assert.ok(megaDoc.recommended.width <= 1400);

  const megaReport = recommendGraphPresentation(megaSec, "report");
  assert.equal(megaReport.recommended.layout, "bands");

  // Auto preserves nested L1/L2/L3 C4 boundaries on nested graphs while listing bands as #2
  const megaAuto = recommendGraphPresentation(megaSec, "auto");
  assert.equal(megaAuto.recommended.layout, "flow");
  assert.ok(megaAuto.candidates.some((c) => c.layout === "bands"));
  assert.ok(megaAuto.candidates.some((c) => c.layout === "columns"));

  // Print uses monochrome paper-mono
  const megaPrint = recommendGraphPresentation(megaSec, "print");
  assert.equal(megaPrint.recommended.profile, "paper-mono");
  assert.equal(megaPrint.recommended.theme, "light");

  // Wide prefers full flow poster
  const megaWide = recommendGraphPresentation(megaSec, "wide");
  assert.equal(megaWide.recommended.layout, "flow");

  // Dark / slides pick dark theme
  const megaDark = recommendGraphPresentation(megaSec, "dark");
  assert.equal(megaDark.recommended.theme, "dark");

  // Compact checkout graph stays in natural flow across auto/report/doc and offers curved/bands/columns
  const ckAuto = recommendGraphPresentation(ckSec, "auto");
  assert.equal(ckAuto.recommended.layout, "flow");
  assert.ok(ckAuto.candidates.some((c) => c.layout === "bands"));
  assert.ok(ckAuto.candidates.some((c) => c.layout === "columns"));
  assert.ok(ckAuto.candidates.some((c) => c.edgeStyle === "curved"));

  // Variant picker HTML renders self-contained tabs, grid view, and actions without network links
  const pickerHtml = renderCompareHtml(megaAuto, "FinTech C4", "c4-fintech-mega.mmd");
  assert.ok(pickerHtml.includes("All Variants Grid"));
  assert.ok(pickerHtml.includes("Download Active SVG"));
  assert.ok(pickerHtml.includes("Copy CLI"));
  assert.ok(!pickerHtml.includes("https://fonts."));
});

test("recommendNonGraphPresentation recommends compact/balanced cleanly on sequence & ER", () => {
  const seq = parseMermaidAny(fs.readFileSync(path.join(EXAMPLES, "auth-sequence.mmd"), "utf8"));
  assert.equal(seq.family, "sequence");
  const seqRec = recommendNonGraphPresentation("sequence", seq.diagram, "slides");
  assert.equal(seqRec.recommended.theme, "dark");
  assert.equal(seqRec.candidates.length, 2);

  const er = parseMermaidAny(fs.readFileSync(path.join(EXAMPLES, "commerce-er.mmd"), "utf8"));
  assert.equal(er.family, "er");
  const erRec = recommendNonGraphPresentation("er", er.diagram, "print");
  assert.equal(erRec.recommended.profile, "paper-mono");
});

test("CLI recommend, compare, --layout auto, and --compare work end-to-end", () => {
  const c4File = path.join(EXAMPLES, "extreme/c4-fintech-mega.mmd");

  const recJsonRes = spawnSync(CLI, ["recommend", c4File, "--target", "doc", "--json"], {
    encoding: "utf8",
  });
  assert.equal(recJsonRes.status, 0, recJsonRes.stderr);
  const parsed = JSON.parse(recJsonRes.stdout) as {
    family: string;
    target: string;
    recommended: { layout: string; width: number; cliFlags: string; svg?: string };
    candidates: Array<{ id: string; svg?: string }>;
  };
  assert.equal(parsed.family, "graph");
  assert.equal(parsed.target, "doc");
  assert.equal(parsed.recommended.layout, "bands");
  assert.ok(parsed.recommended.width <= 1400);
  assert.equal(parsed.recommended.svg, undefined, "recommend --json must omit raw SVG blobs");
  assert.ok(parsed.candidates.length >= 4);

  const recTextRes = spawnSync(CLI, ["recommend", c4File, "--target", "slides"], {
    encoding: "utf8",
  });
  assert.equal(recTextRes.status, 0, recTextRes.stderr);
  assert.match(recTextRes.stdout, /Target: slides/);

  const autoSvgRes = spawnSync(
    CLI,
    ["render", c4File, "--layout", "auto", "--target", "doc"],
    { encoding: "utf8" },
  );
  assert.equal(autoSvgRes.status, 0, autoSvgRes.stderr);
  assert.ok(autoSvgRes.stdout.includes("STAGE 1"));

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-compare-"));
  try {
    const outHtml = path.join(tmpDir, "picker.html");
    const cmpRes = spawnSync(
      CLI,
      ["compare", c4File, "--target", "report", "--out", outHtml],
      { encoding: "utf8" },
    );
    assert.equal(cmpRes.status, 0, cmpRes.stderr);
    const html = fs.readFileSync(outHtml, "utf8");
    assert.ok(html.includes("Eleganchart &middot; Variant Selector"));
    assert.ok(html.includes("All Variants Grid"));

    const cmpFlagRes = spawnSync(
      CLI,
      ["render", path.join(EXAMPLES, "checkout.mmd"), "--compare", "--target", "auto"],
      { encoding: "utf8" },
    );
    assert.equal(cmpFlagRes.status, 0, cmpFlagRes.stderr);
    assert.ok(cmpFlagRes.stdout.includes("Download Active SVG"));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});
