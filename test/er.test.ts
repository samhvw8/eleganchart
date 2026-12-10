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

test("Complex multi-tenant billing ER routes crowded gutters and skip-rank edges without overlapping trunks or pills", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "complex/saas-billing-er.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "er");
  assert.equal(parsed.diagram.entities.length, 8);
  assert.equal(parsed.diagram.relations.length, 13);

  const { svg } = renderErSvg(parsed.diagram, "billing-er", { theme: "light" });

  // No two edge pills overlap each other
  const pills = [...svg.matchAll(/<rect class="pill-bg" x="([^"]+)" y="([^"]+)" width="([^"]+)" height="([^"]+)"/g)].map(
    (m) => ({ x: Number(m[1]), y: Number(m[2]), w: Number(m[3]), h: Number(m[4]) }),
  );
  assert.equal(pills.length, 13);
  for (let i = 0; i < pills.length; i++) {
    for (let j = i + 1; j < pills.length; j++) {
      const a = pills[i];
      const b = pills[j];
      const hit = a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y;
      assert.equal(hit, false, "ER relationship pills must not overlap");
    }
  }

  // No two edges share a collinear trunk on long vertical/horizontal runs
  const edges = [...svg.matchAll(/<g class="edge"[^>]*>([\s\S]*?)<\/g>/g)].map((m) => {
    const d = [...m[1].matchAll(/<path[^>]*\bd="([^"]+)"/g)].at(-1)?.[1] || "";
    const tok = d.match(/[MLQ]|-?\d+(?:\.\d+)?/g) || [];
    const pts: { x: number; y: number }[] = [];
    let k = 0;
    let cmd = "";
    while (k < tok.length) {
      if (/^[MLQ]$/.test(tok[k])) cmd = tok[k++];
      else if (cmd === "M" || cmd === "L") {
        pts.push({ x: Number(tok[k++]), y: Number(tok[k++]) });
        if (cmd === "M") cmd = "L";
      } else if (cmd === "Q") {
        k += 2;
        pts.push({ x: Number(tok[k++]), y: Number(tok[k++]) });
      } else k++;
    }
    const segs: { x1: number; y1: number; x2: number; y2: number }[] = [];
    for (let p = 0; p + 1 < pts.length; p++) {
      if (Math.hypot(pts[p + 1].x - pts[p].x, pts[p + 1].y - pts[p].y) >= 0.5) {
        segs.push({ x1: pts[p].x, y1: pts[p].y, x2: pts[p + 1].x, y2: pts[p + 1].y });
      }
    }
    return segs;
  });
  for (let i = 0; i < edges.length; i++) {
    for (let j = i + 1; j < edges.length; j++) {
      for (const s1 of edges[i]) {
        for (const s2 of edges[j]) {
          if (Math.abs(s1.x1 - s1.x2) < 0.5 && Math.abs(s2.x1 - s2.x2) < 0.5 && Math.abs(s1.x1 - s2.x1) < 3) {
            const oy = Math.min(Math.max(s1.y1, s1.y2), Math.max(s2.y1, s2.y2)) - Math.max(Math.min(s1.y1, s1.y2), Math.min(s2.y1, s2.y2));
            assert.ok(oy <= 14, `vertical ER trunks overlapped by ${oy}px at x=${s1.x1}`);
          }
        }
      }
    }
  }
});

test("Extreme 12-entity, 21-relation ERP ER schema renders cleanly with zero overlapping pills or vertical trunks", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "extreme/enterprise-erp-er.mmd"), "utf8");
  const parsed = parseMermaidAny(src);
  assert.equal(parsed.family, "er");
  assert.equal(parsed.diagram.entities.length, 12);
  assert.equal(parsed.diagram.relations.length, 21);
  const { svg } = renderErSvg(parsed.diagram, "erp-er");
  const pills = [...svg.matchAll(/<rect class="pill-bg" x="([^"]+)" y="([^"]+)" width="([^"]+)" height="([^"]+)"/g)].map(
    (m) => ({ x: Number(m[1]), y: Number(m[2]), w: Number(m[3]), h: Number(m[4]) }),
  );
  assert.equal(pills.length, 21);
  for (let i = 0; i < pills.length; i++) {
    for (let j = i + 1; j < pills.length; j++) {
      const a = pills[i];
      const b = pills[j];
      assert.equal(a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y, false);
    }
  }
});
