import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

const ROOT = path.resolve(import.meta.dirname, "..");
const CLI = path.join(ROOT, "bin/eleganchart");
const EXAMPLES = path.join(ROOT, "examples");

test("CLI renders Mermaid file to SVG stdout and HTML file with profile & theme", () => {
  const svgRes = spawnSync(CLI, ["mermaid", path.join(EXAMPLES, "checkout.mmd")], {
    encoding: "utf8",
  });
  assert.equal(svgRes.status, 0, svgRes.stderr);
  assert.ok(svgRes.stdout.startsWith("<?xml version=\"1.0\""));
  assert.ok(svgRes.stdout.includes("Checkout &amp; Attribution State Machine") || svgRes.stdout.includes("No referral"));

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-cli-"));
  try {
    const outHtml = path.join(tmp, "checkout.html");
    const htmlRes = spawnSync(
      CLI,
      [
        "render",
        path.join(EXAMPLES, "pipeline.mmd"),
        "--format",
        "html",
        "--theme",
        "dark",
        "--profile",
        "editorial-warm",
        "--out",
        outHtml,
      ],
      { encoding: "utf8" },
    );
    assert.equal(htmlRes.status, 0, htmlRes.stderr);
    const html = fs.readFileSync(outHtml, "utf8");
    assert.ok(html.includes('<html lang="en" data-theme="dark">'));
    assert.ok(html.includes("--color-paper: #14151a;"));
    assert.ok(html.includes("Download SVG"));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("CLI renders JSON page and stdin pipe cleanly, and rejects invalid input with non-zero exit", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-json-"));
  try {
    const outHtml = path.join(tmp, "service.html");
    const res = spawnSync(
      CLI,
      ["json", path.join(EXAMPLES, "service.json"), "--format", "html", "--out", outHtml],
      { encoding: "utf8" },
    );
    assert.equal(res.status, 0, res.stderr);
    const html = fs.readFileSync(outHtml, "utf8");
    assert.ok(html.includes('data-rule="DisputeHold"'));
    assert.ok(html.includes('data-rule="IdempotentLock"'));

    const pipeRes = spawnSync(CLI, ["mermaid", "-"], {
      input: "flowchart LR\n  A[Start] --> B[End]",
      encoding: "utf8",
    });
    assert.equal(pipeRes.status, 0, pipeRes.stderr);
    assert.ok(pipeRes.stdout.includes("<svg "));

    const badRes = spawnSync(CLI, ["mermaid", "-"], {
      input: "pie\n  \"A\" : 10",
      encoding: "utf8",
    });
    assert.notEqual(badRes.status, 0);
    assert.match(badRes.stderr, /not yet supported/);

    for (const sample of ["auth-sequence.mmd", "commerce-er.mmd", "shapes-class.mmd", "release-timeline.mmd", "arch-layers.json"]) {
      const r = spawnSync(CLI, ["render", path.join(EXAMPLES, sample), "--format", "svg"], {
        encoding: "utf8",
      });
      assert.equal(r.status, 0, `${sample}: ${r.stderr}`);
      assert.ok(r.stdout.includes("<svg "), `${sample}: expected SVG`);
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("CLI tla subcommand checks Affiliate.tla via everystate and writes chart.svg + chart.html", () => {
  const spec = "/Users/samhv/workspace/work/growtrics/research/261209-affiliate-attribution/statechart/Affiliate.tla";
  const cfg = "/Users/samhv/workspace/work/growtrics/research/261209-affiliate-attribution/statechart/Affiliate.cfg";
  const view = "/Users/samhv/workspace/work/growtrics/research/261209-affiliate-attribution/statechart/affiliate-view.mjs";
  if (!fs.existsSync(spec)) return;

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "eleganchart-tla-"));
  const outDir = path.join(tmp, "affiliate-out");
  try {
    const res = spawnSync(CLI, ["tla", spec, "--config", cfg, "--view", view, "--out", outDir], {
      encoding: "utf8",
    });
    assert.equal(res.status, 0, res.stderr);
    assert.ok(fs.existsSync(path.join(outDir, "chart.svg")));
    assert.ok(fs.existsSync(path.join(outDir, "chart.html")));
    assert.ok(fs.existsSync(path.join(outDir, "report.md")));
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("CLI presets command and --preset / --layout / --edge-style / --density rendering work cleanly", () => {
  const listRes = spawnSync(CLI, ["presets", "--json"], { encoding: "utf8" });
  assert.equal(listRes.status, 0, listRes.stderr);
  const parsed = JSON.parse(listRes.stdout) as {
    presets: Array<{ name: string; layout: string; edgeStyle: string; bestFor: string }>;
    profiles: string[];
    layouts: string[];
    edgeStyles: string[];
    targets: string[];
    layoutGuides: Record<string, unknown>;
    edgeStyleGuides: Record<string, unknown>;
  };
  assert.equal(parsed.presets.length, 12);
  assert.ok(parsed.presets.every((p) => Boolean(p.bestFor)));
  assert.equal(parsed.profiles.length, 8);
  assert.deepEqual(parsed.layouts, ["auto", "flow", "bands", "columns"]);
  assert.deepEqual(parsed.edgeStyles, ["rounded", "sharp", "curved"]);
  assert.deepEqual(parsed.targets, ["auto", "report", "slides", "doc", "print", "wide", "dark"]);
  assert.ok(parsed.layoutGuides.bands && parsed.edgeStyleGuides.sharp);

  const textRes = spawnSync(CLI, ["presets"], { encoding: "utf8" });
  assert.equal(textRes.status, 0, textRes.stderr);
  assert.match(textRes.stdout, /c4-dark/);
  assert.match(textRes.stdout, /spec-bands/);
  assert.match(textRes.stdout, /spec-columns/);
  assert.match(textRes.stdout, /circuit/);
  assert.match(textRes.stdout, /midnight-neon/);

  const c4Res = spawnSync(
    CLI,
    ["render", path.join(EXAMPLES, "extreme/c4-fintech-mega.mmd"), "--preset", "c4", "--format", "svg"],
    { encoding: "utf8" },
  );
  assert.equal(c4Res.status, 0, c4Res.stderr);
  assert.ok(c4Res.stdout.includes('data-theme="light"'));
  assert.ok(c4Res.stdout.includes("--sc-tone-focal-stroke: #b45309;"));

  const bandsRes = spawnSync(
    CLI,
    ["render", path.join(EXAMPLES, "extreme/c4-fintech-mega.mmd"), "--preset", "spec-bands", "--format", "svg"],
    { encoding: "utf8" },
  );
  assert.equal(bandsRes.status, 0, bandsRes.stderr);
  assert.ok(bandsRes.stdout.includes('data-theme="light"'));
  assert.ok(bandsRes.stdout.includes("STAGE 1"));

  const colsCurvedRes = spawnSync(
    CLI,
    ["render", path.join(EXAMPLES, "checkout.mmd"), "--layout", "columns", "--edge-style", "curved"],
    { encoding: "utf8" },
  );
  assert.equal(colsCurvedRes.status, 0, colsCurvedRes.stderr);
  assert.ok(colsCurvedRes.stdout.includes("STAGE 1"));

  const darkRes = spawnSync(
    CLI,
    ["render", path.join(EXAMPLES, "checkout.mmd"), "--preset", "neon", "--density", "compact"],
    { encoding: "utf8" },
  );
  assert.equal(darkRes.status, 0, darkRes.stderr);
  assert.ok(darkRes.stdout.includes('data-theme="dark"'));
  assert.ok(darkRes.stdout.includes("--sc-paper: #09090f;"));
});
