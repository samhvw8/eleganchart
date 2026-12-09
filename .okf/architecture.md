---
type: Architecture
title: Architecture — Eleganchart Renderer & Frontends
description: Layered Sugiyama layout engine, frontend parsers, CSS-variable themes, and formal adapter layout.
tags:
- architecture
- layout
- mermaid
- svg
status: stable
sources:
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/sequence-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/er-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/timeline-svg.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/mermaid.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/json.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/formal/runner.ts
generated:
  by: manual:authoring
  at: '2026-12-09T23:18:00+07:00'
---

# Architecture

All inputs dispatch from [src/frontends/mermaid.ts](file:///Users/samhv/workspace/tools/eleganchart/src/frontends/mermaid.ts) (`parseMermaidAny`) and [src/frontends/json.ts](file:///Users/samhv/workspace/tools/eleganchart/src/frontends/json.ts) (`parseJsonInput`) into four typed IR & rendering families that share [src/core/profiles.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts) CSS tokens and the unified `renderHtmlShell` inspector in [src/core/editorial-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts).

## Core layout pipeline (Family 1: Layered Directed Graphs)

1. **Merge & cycle-break**: Merges parallel same-direction edges (`u -> v`) before layout; runs DFS cycle breaking and longest-path rank assignment (`roots` in rank `0`, terminal sinks pulled toward downstream ranks).
2. **Crossing minimization**: Alternates forward/backward weighted barycenter passes with adjacent-swap sifting and phase/zone grouping.
3. **Direct outer-face bus ports & spacing**: Assigns skip-rank (`|v.rank - u.rank| >= 2`) arches to local-span concentric outer tracks, attaches top/bottom bus arches directly (`2` bends) when nodes sit on outer rank positions without zone frames, widens self-loop host cards cleanly when sharing top faces, and aligns opposing ports within `40px` to produce `0`-bend straight connectors.
4. **Collision-free pills & optical styling**: Guarantees `0` dropped edge labels and `0` pill-to-unrelated-edge intersections via midpoint heuristics, perpendicular fallbacks, inline `R1`/`R2` rule chips, tinted `.phase-pill` badges, concentric bullseye terminal markers, and dashed back-edges.
5. **Theming & HTML inspector**: `svgThemeStyle` and `renderHtmlShell` emit CSS custom properties supporting `@media (prefers-color-scheme: dark)` plus `data-theme="light|dark"` and pluggable [theme profiles](file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts), plus toolbar buttons (`Theme`, `Download SVG`, `Clear focus`) and interactive controls.

## Phase 2 & 3 layout families

- **Family 2 — Sequence** ([src/core/sequence-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/sequence-svg.ts)): Computes lane columns with minimum message-label span clearance, vertical lifelines, synchronous/dashed/async arrowheads, self-calls, and `loop`/`alt`/`opt` frame blocks via `renderSequenceSvg` and `renderSequenceHtml`.
- **Family 3 — ER & UML Class** ([src/core/er-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/er-svg.ts)): Draws structured multi-row entity/class cards (`PK`/`FK` badges, field types, method signatures) over grid placement and orthogonal cardinality connectors (`renderErSvg`, `renderErHtml`).
- **Family 4 — Timeline & Layer Stack** ([src/core/timeline-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/timeline-svg.ts)): Places alternating staggered milestone cards along a horizontal spine with era bands (`renderTimelineSvg`, `renderTimelineHtml`) and stacked architectural bands with grouped capability cards (`renderLayerStackSvg`, `renderLayerStackHtml`).

## Formal verification integration

- `src/formal/` hosts the TLA+ (`everystate`) and Lean 4 pipelines unified under `eleganchart tla` and `eleganchart lean`.
- `runFormalCommand` in [src/formal/runner.ts](file:///Users/samhv/workspace/tools/eleganchart/src/formal/runner.ts) validates `--theme` and `--profile` up front and threads `RenderOptions` through the TLA+ pipeline (`worker.ts`, `pipeline.ts`, `backends/html.ts`) and Lean 4 pipeline (`lean/ir.ts`, `lean/pipeline.ts`, `lean/backends/html.ts`), keeping `--profile`/`--theme` identical across verified proofs and regular diagrams.
