---
type: Reference
title: Eleganchart Roadmap — Phases 1 to 4
description: Shipped capabilities across graph, sequence, ER/class, timeline, layer stack, and formal verification, plus Phase 4 planned families.
tags:
- roadmap
- phases
- formal-verification
status: stable
sources:
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/cli.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/index.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/sequence-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/er-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/timeline-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/formal/runner.ts
generated:
  by: manual:authoring
  at: '2026-12-09T23:18:00+07:00'
---

# Eleganchart Roadmap

## Phase 1 (Shipped) — Layered Graph & Formal Base

- Editorial SVG layered graph engine (`src/core/editorial-svg.ts`) with Sugiyama layering, barycenter crossing minimization, orthogonal lane routing, semantic tone pills, and interactive HTML inspection.
- Theme & profile engine (`src/core/profiles.ts`) supporting `auto|light|dark` themes and built-in `default`, `editorial-warm`, and `blueprint` profiles plus custom JSON profile files.
- Mermaid `stateDiagram-v2` and `flowchart LR|TD` parser (`src/frontends/mermaid.ts`) and typed JSON IR (`section`, `page`) frontend (`src/frontends/json.ts`).
- Foundational TLA+ (`everystate`) and Lean 4 (`v4.34.1`) theorem/lemma formal pipelines (`src/formal/`).

## Phase 2 (Shipped) — Sequence, ER/Class & Formal Verification First-Class

- **Sequence diagrams** (`src/core/sequence-svg.ts`): actors, lifelines, synchronous/dashed/async messages, and loop/alt/opt blocks via Mermaid `sequenceDiagram` and JSON `kind: "sequence"`.
- **ER & UML class diagrams** (`src/core/er-svg.ts`): entity/class cards with primary/foreign keys, types, methods, and crow's-foot / UML cardinality edges via Mermaid `erDiagram` & `classDiagram` and JSON `kind: "er"`.
- **First-class TLA+ & Lean 4 CLI themes & profiles**: `--theme` and `--profile` plumbed through `eleganchart tla` and `eleganchart lean` HTML/SVG outputs (`src/formal/runner.ts`, `src/formal/worker.ts`, `src/formal/pipeline.ts`, `src/formal/lean/ir.ts`, `src/formal/lean/pipeline.ts`).
- **Runnable formal verification fixtures**: `examples/formal/TrafficLight.tla` (TLC via `everystate`) and `examples/formal/lean-demo/Proof.lean` (Lean `v4.34.1`, `EleganchartDemo.add_zero_roundtrip`).

## Phase 3 (Shipped) — Timeline & Architecture Layer Stack

- **Timeline diagrams** (`src/core/timeline-svg.ts`): alternating milestone stems, phase grouping bands, and era ticks via Mermaid `timeline` and JSON `kind: "timeline"`.
- **Architecture layer stacks** (`src/core/timeline-svg.ts`): stacked horizontal bands with component cards and cross-layer badges via JSON `kind: "layers"`.
- **Unified HTML inspector**: shared `renderHtmlShell` (`src/core/editorial-svg.ts`) providing zoom/pan, search/highlight, PNG export, and theme switching across all four diagram families.

## Phase 4 (Planned) — Remaining Diagram-Design Families & Ecosystem Integrations

- **Swimlane & Gantt scheduling**: actor/role lanes and milestone dependency bars for multi-team workflows and delivery schedules.
- **Tree, Org Chart & Traceable Block Decomposition**: hierarchical node placement with expandable branches and requirement-to-block traceability links.
- **Architecture Delta (Before/After diff ledger)**: side-by-side and overlay comparison highlighting added, removed, and modified nodes and transitions.
- **Formal TLA+ liveness/trace replay & Lean 4 caching**: counterexample trace stepping on sequence/state charts and persistent `lake` build caching for faster Lean theorem inspection.
- **Skills migration**: migrate `~/.dotfiles` `statechart` and `diagram-design` skills to invoke `eleganchart` directly as the shared rendering backend.
