import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { parseMermaidAny, renderSequenceHtml, renderSequenceSvg } from "../src/index.ts";

const EXAMPLES = path.resolve(import.meta.dirname, "../examples");

test("Sequence diagram parses actors, participants, alt/else blocks, notes, self-messages, and phase badges", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "auth-sequence.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "sequence");
  assert.equal(parsed.diagram.participants.length, 3);
  assert.equal(parsed.diagram.participants[0].kind, "actor");
  assert.equal(parsed.diagram.participants[0].phaseColor, "tan");
  assert.equal(parsed.diagram.participants[1].phaseColor, "blue");

  const { svg, width, height } = renderSequenceSvg(parsed.diagram, "auth", { theme: "light" });
  assert.ok(width >= 720 && height >= 300);
  assert.ok(svg.includes("Browser Client"));
  assert.ok(svg.includes("ALT"));
  assert.ok(svg.includes("[code valid]"));
  assert.ok(svg.includes("[code expired]"));
  assert.ok(svg.includes("Verify JWT signature"));

  const html = renderSequenceHtml(parsed.diagram, { theme: "dark", profile: "blueprint" });
  assert.ok(html.includes("<svg "));
  assert.ok(html.includes("Full message trace"));
  assert.ok(html.includes("--color-paper: #081426;"));
});
