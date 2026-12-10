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

test("Complex nested sequence diagram preserves outer-to-inner Z-order, condition backdrops, and unclipped rightmost self-calls", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "complex/payment-3ds-sequence.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "sequence");
  assert.equal(parsed.diagram.participants.length, 6);

  const { svg, width } = renderSequenceSvg(parsed.diagram, "payment-3ds", {
    theme: "light",
    profile: "editorial-warm",
  });

  // Outer ALT block appears before inner LOOP block in document order
  const blockRects = [...svg.matchAll(/<g class="seq-block"><rect x="([^"]+)" y="([^"]+)" width="([^"]+)" height="([^"]+)"/g)].map(
    (m) => ({ x: Number(m[1]), y: Number(m[2]), w: Number(m[3]), h: Number(m[4]) }),
  );
  assert.equal(blockRects.length, 3);
  for (let i = 0; i < blockRects.length; i++) {
    for (let j = i + 1; j < blockRects.length; j++) {
      const a = blockRects[i];
      const b = blockRects[j];
      const outerAfterInner = b.x <= a.x && b.y <= a.y && b.x + b.w >= a.x + a.w && b.y + b.h >= a.y + a.h;
      assert.equal(outerAfterInner, false, "outer block must render before nested inner block");
    }
  }

  // Condition labels sit inside .seq-block-labels AFTER all vertical lifelines with backdrop rects
  const verticalLifelinePos = [...svg.matchAll(/<line x1="([^"]+)" y1="[^"]+" x2="([^"]+)" y2="[^"]+" stroke="var\(--sc-paper-border\)" stroke-width="1\.5" stroke-dasharray="5,4"\/>/g)]
    .map((m) => (m.index ?? 0) + m[0].length);
  const lastLifeline = Math.max(...verticalLifelinePos);
  const firstBlockLabel = svg.indexOf('<g class="seq-block-labels">');
  assert.ok(firstBlockLabel > lastLifeline, "block condition labels must paint above vertical lifelines");
  assert.ok(svg.includes("[Step-up frictionless or challenge]"));
  assert.ok(svg.includes("[Soft decline recovery]"));

  // Every message pill and note fits inside viewBox width with margin
  for (const pm of svg.matchAll(/<rect class="pill-bg" x="([^"]+)" y="[^"]+" width="([^"]+)"/g)) {
    const x = Number(pm[1]);
    const w = Number(pm[2]);
    assert.ok(x >= 4 && x + w <= width - 4, `pill clipped at x=${x}, w=${w}, width=${width}`);
  }
});

test("Extreme 8-actor, 3-level nested sequence saga renders outer-to-inner blocks with zero clipping", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "extreme/microservices-saga-sequence.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "sequence");
  assert.equal(parsed.diagram.participants.length, 8);
  const { svg, width } = renderSequenceSvg(parsed.diagram, "extreme-seq");
  assert.equal([...svg.matchAll(/<g class="seq-block">/g)].length, 5);
  for (const pm of svg.matchAll(/<rect class="pill-bg" x="([^"]+)" y="[^"]+" width="([^"]+)"/g)) {
    const x = Number(pm[1]);
    const w = Number(pm[2]);
    assert.ok(x >= 4 && x + w <= width - 4);
  }
});
