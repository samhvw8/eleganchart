import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { parseMermaid, renderEditorialSvg } from "../src/index.ts";

const EXAMPLES = path.resolve(import.meta.dirname, "../examples");

test("Mermaid stateDiagram-v2 parses start/terminal markers, phases, back-edges, and self-loops cleanly", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "checkout.mmd"), "utf8");
  const sec = parseMermaid(src);
  assert.equal(sec.direction, "LR");
  assert.equal(sec.title, "Checkout & Attribution State Machine");
  assert.equal(sec.nodes.length, 6);
  assert.equal(sec.edges.length, 9);

  const idle = sec.nodes.find((n) => n.id === "idle")!;
  const settled = sec.nodes.find((n) => n.id === "settled")!;
  const refunded = sec.nodes.find((n) => n.id === "refunded")!;
  assert.equal(idle.start, true);
  assert.equal(idle.phaseColor, "tan");
  assert.equal(idle.label, "No referral");
  assert.equal(settled.end, true);
  assert.equal(refunded.end, true);

  const { svg } = renderEditorialSvg([sec], "checkout");
  assert.ok(svg.includes("Initial state"));
  assert.ok(svg.includes("Terminal state"));
  assert.ok(svg.includes("Refresh quote"));
  assert.ok(svg.includes("Qualify &amp; settle"));
});

test("Mermaid flowchart LR parses subgraphs, shapes, chained arrows, dashed/thick styles, and directives", () => {
  const src = fs.readFileSync(path.join(EXAMPLES, "pipeline.mmd"), "utf8");
  const sec = parseMermaid(src);
  assert.equal(sec.direction, "LR");
  assert.equal(sec.nodes.length, 6);
  assert.equal(sec.edges.length, 7);

  const ingest = sec.nodes.find((n) => n.id === "ingest")!;
  const reject = sec.nodes.find((n) => n.id === "reject")!;
  assert.equal(ingest.zone, "Ingress");
  assert.equal(ingest.start, true);
  assert.equal(reject.zone, "Validation");
  assert.equal(reject.tag, "GATE");
  assert.equal(reject.end, true);

  const dashed = sec.edges.filter((e) => e.dashed);
  const thick = sec.edges.filter((e) => e.thick);
  assert.equal(dashed.length, 2);
  assert.equal(thick.length, 2);

  const { svg } = renderEditorialSvg([sec], "pipeline");
  assert.ok(svg.includes("INGRESS"));
  assert.ok(svg.includes("VALIDATION"));
  assert.ok(svg.includes("Dead-letter queue"));
});

test("Mermaid stateDiagram zone blocks { ... } and chained flowchart arrows parse accurately", () => {
  const src = `
flowchart TD
  A[Receive] -- validate --> B(Parse) -->|ok| C((Done))
  B -. retry .-> A
`;
  const sec = parseMermaid(src);
  assert.equal(sec.direction, "TD");
  assert.equal(sec.nodes.length, 3);
  assert.equal(sec.edges.length, 3);
  assert.equal(sec.edges[0].label, "validate");
  assert.equal(sec.edges[1].label, "ok");
  assert.equal(sec.edges[2].dashed, true);

  const stateWithZones = `
stateDiagram-v2
  state "Auth Flow" as auth {
    state "Token Check" as check
    check --> granted : valid
  }
`;
  const sec2 = parseMermaid(stateWithZones);
  assert.equal(sec2.nodes.find((n) => n.id === "check")?.zone, "Auth Flow");
  assert.equal(sec2.nodes.find((n) => n.id === "granted")?.zone, "Auth Flow");
});

test("Mermaid parser fails loudly on unsupported diagram headers or malformed syntax", () => {
  assert.throws(
    () => parseMermaid("sequenceDiagram\n  A->>B: hello"),
    /parseMermaidAny/,
  );
  assert.throws(
    () => parseMermaid("pie\n  \"A\" : 10"),
    /not yet supported/,
  );
  assert.throws(
    () => parseMermaid("stateDiagram-v2\n  A --> "),
    /Line 2: unsupported stateDiagram syntax/,
  );
  assert.throws(
    () => parseMermaid("flowchart LR\n  subgraph Unclosed\n  A --> B"),
    /Unclosed subgraph/,
  );
  assert.throws(() => parseMermaid("   \n%% comment"), /empty/);
});

test("Mermaid flowchart parses %% shape directives, bracket node shapes, {{hexagon}}, and nested C4 / paths", () => {
  const megaSrc = fs.readFileSync(path.join(EXAMPLES, "extreme/c4-fintech-mega.mmd"), "utf8");
  const mega = parseMermaid(megaSrc);
  assert.equal(mega.nodes.length, 22);
  const shapes = new Set(mega.nodes.map((n) => n.shape ?? "box"));
  for (const s of ["person", "box", "hexagon", "database", "queue", "diamond", "subroutine", "circle", "external"]) {
    assert.ok(shapes.has(s as any), `expected parsed shape "${s}"`);
  }
  assert.equal(
    mega.nodes.find((n) => n.id === "router")?.zone,
    "Enterprise Cloud VPC / L2 Payment Core System / L3 Checkout and Risk Components",
  );

  const hexSec = parseMermaid("flowchart LR\n  gw{{API Gateway}} --> db[(Primary DB)]");
  assert.equal(hexSec.nodes.find((n) => n.id === "gw")?.shape, "hexagon");
  assert.equal(hexSec.nodes.find((n) => n.id === "db")?.shape, "database");

  assert.throws(() => parseMermaid("flowchart LR\n  %% shape: a=invalidshape\n  a[A] --> b[B]"), /unknown shape/);
});
