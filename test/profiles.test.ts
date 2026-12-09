import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  BUILTIN_PROFILES,
  renderEditorialHtml,
  renderEditorialSvg,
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
