import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

const ROOT = path.resolve(import.meta.dirname, "..");
const CLI = path.join(ROOT, "bin/eleganchart");

test("CLI tla subcommand checks TrafficLight.tla live with theme & profile flags", () => {
  const spec = path.join(ROOT, "examples/formal/TrafficLight.tla");
  const cfg = path.join(ROOT, "examples/formal/TrafficLight.cfg");
  const view = path.join(ROOT, "examples/formal/traffic-view.mjs");

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-traffic-"));
  const outDir = path.join(tmp, "out");
  try {
    const res = spawnSync(
      CLI,
      [
        "tla",
        spec,
        "--config",
        cfg,
        "--view",
        view,
        "--theme",
        "light",
        "--profile",
        "editorial-warm",
        "--out",
        outDir,
      ],
      { encoding: "utf8" },
    );
    assert.equal(res.status, 0, res.stderr);
    const svg = fs.readFileSync(path.join(outDir, "chart.svg"), "utf8");
    const html = fs.readFileSync(path.join(outDir, "chart.html"), "utf8");
    assert.ok(svg.includes('data-theme="light"'));
    assert.ok(svg.includes("--sc-paper: #f5f5f5;"));
    assert.ok(svg.includes("Proceed"));
    assert.ok(html.includes("Traffic Light Controller"));
    assert.ok(html.includes("--color-paper: #f5f5f5;"));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("CLI lean subcommand elaborates Proof.lean live and generates themed lemmas.svg + proof.svg + proof.html", () => {
  const leanFile = path.join(ROOT, "examples/formal/lean-demo/Proof.lean");
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-lean-"));
  const outDir = path.join(tmp, "proof-out");
  try {
    const res = spawnSync(
      CLI,
      [
        "lean",
        leanFile,
        "EleganchartDemo.add_zero_roundtrip",
        "--profile",
        "blueprint",
        "--theme",
        "dark",
        "--out",
        outDir,
      ],
      { encoding: "utf8" },
    );
    assert.equal(res.status, 0, res.stderr);
    const lemmasSvg = fs.readFileSync(path.join(outDir, "lemmas.svg"), "utf8");
    const proofSvg = fs.readFileSync(path.join(outDir, "proof.svg"), "utf8");
    const proofHtml = fs.readFileSync(path.join(outDir, "proof.html"), "utf8");
    assert.ok(lemmasSvg.includes('data-theme="dark"'));
    assert.ok(lemmasSvg.includes("--sc-paper: #081426;"));
    assert.ok(proofSvg.includes('data-theme="dark"'));
    assert.ok(proofHtml.includes('data-theme="dark"'));
    assert.ok(fs.existsSync(path.join(outDir, "report.md")));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("CLI tla subcommand checks TwoPhaseCommit.tla with colon-containing state labels without crashing", () => {
  const spec = path.join(ROOT, "examples/formal/TwoPhaseCommit.tla");
  const cfg = path.join(ROOT, "examples/formal/TwoPhaseCommit.cfg");
  const view = path.join(ROOT, "examples/formal/tpc-view.mjs");

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-tpc-"));
  const outDir = path.join(tmp, "out");
  try {
    const res = spawnSync(
      CLI,
      [
        "tla",
        spec,
        "--config",
        cfg,
        "--view",
        view,
        "--theme",
        "light",
        "--profile",
        "editorial-warm",
        "--out",
        outDir,
      ],
      { encoding: "utf8" },
    );
    assert.equal(res.status, 0, res.stderr);
    const svg = fs.readFileSync(path.join(outDir, "chart.svg"), "utf8");
    assert.ok(svg.includes("TM:init"));
    assert.ok(svg.includes("TM:committed"));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("CLI lean subcommand elaborates multi-lemma ComplexProof.lean with branching induction proof tree", () => {
  const leanFile = path.join(ROOT, "examples/formal/lean-demo/ComplexProof.lean");
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-complex-lean-"));
  const outDir = path.join(tmp, "proof-out");
  try {
    const res = spawnSync(
      CLI,
      [
        "lean",
        leanFile,
        "EleganchartComplex.list_rev_roundtrip",
        "--tactics",
        "--profile",
        "blueprint",
        "--theme",
        "dark",
        "--out",
        outDir,
      ],
      { encoding: "utf8" },
    );
    assert.equal(res.status, 0, res.stderr);
    assert.ok(res.stdout.includes("Lemmas: 7 drawn of 7"));
    assert.ok(res.stdout.includes("Proof blocks: 7 drawn of 7"));
    assert.ok(fs.existsSync(path.join(outDir, "proof.svg")));
    assert.ok(fs.existsSync(path.join(outDir, "lemmas.svg")));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("CLI tla subcommand checks DistributedLock.tla multi-client fencing lease live with exit 0", () => {
  const spec = path.join(ROOT, "examples/formal/DistributedLock.tla");
  const cfg = path.join(ROOT, "examples/formal/DistributedLock.cfg");
  const view = path.join(ROOT, "examples/formal/lock-view.mjs");

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-lock-"));
  const outDir = path.join(tmp, "out");
  try {
    const res = spawnSync(
      CLI,
      ["tla", spec, "--config", cfg, "--view", view, "--theme", "light", "--profile", "editorial-warm", "--out", outDir],
      { encoding: "utf8" },
    );
    assert.equal(res.status, 0, res.stderr);
    assert.ok(res.stdout.includes("MutualExclusion"));
    assert.ok(fs.existsSync(path.join(outDir, "chart.svg")));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
