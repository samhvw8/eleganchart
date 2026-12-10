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
  at: '2026-12-10T10:14:00+07:00'
---

# Architecture

All inputs dispatch from [src/frontends/mermaid.ts](file:///Users/samhv/workspace/tools/eleganchart/src/frontends/mermaid.ts) (`parseMermaidAny`) and [src/frontends/json.ts](file:///Users/samhv/workspace/tools/eleganchart/src/frontends/json.ts) (`parseJsonInput`) into four typed IR & rendering families that share [src/core/profiles.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts) CSS tokens and the unified `renderHtmlShell` inspector in [src/core/editorial-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts).

## Core layout pipeline (Family 1: Layered Directed Graphs & Multi-Level C4)

1. **Merge & cycle-break**: Merges parallel same-direction edges (`u -> v`) before layout; runs DFS cycle breaking and longest-path rank assignment (`roots` in rank `0`, terminal sinks pulled toward downstream ranks).
2. **Hierarchical tree-DFS crossing minimization & 2D interval-packed zones**: Parses `" / "`-delimited nested zone paths into a prefix tree so nested C4 containers stay contiguous across every rank; when multi-zone or nested boundaries appear, recursive 2D rank-interval track packing shares parallel tracks among disjoint rank spans, per-gutter wall counting adds boundary wall clearances only to gutters where frames close or open, unzoned nodes inside active zone rank spans sit cleanly outside zoned tracks, and bottom-up bounding envelopes (`L1`/`L2`/`L3`) wrap without overlap.
3. **Multi-shape node geometry, density modes & sloped-perimeter ports**: Supports 9 `EditorialNodeShape` variants (`box`, `person`, `database`, `queue`, `diamond`, `hexagon`, `subroutine`, `circle`, `external`) with shape-specific sizing (`data-shape` attribute), scales wrapping, margins, gutters, and track spacing across `density = compact | balanced | spacious`, and projects `diamond` / `hexagon` port coordinates onto their exact outer perimeter walls.
4. **Direct outer-face bus ports & collision-free pills**: Assigns skip-rank arches to local-span concentric outer tracks, aligns opposing ports within `40px` to produce `0`-bend connectors, protects nested `.zone-frame` header strips (`zoneHeaderRects`), and guarantees `0` dropped edge labels and `0` hairpins.
5. **Profiles, presets & HTML inspector**: `resolveRenderOptions` expands any `--preset` into `{theme, profile, density}` before applying explicit overrides; `svgThemeStyle` and `renderHtmlShell` emit CSS custom properties supporting `@media (prefers-color-scheme: dark)`, `data-theme="light|dark"`, 8 built-in [theme profiles](file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts), and toolbar buttons (`Theme`, `Download SVG`, `Clear focus`).

## Phase 2 & 3 layout families

- **Family 2 — Sequence** ([src/core/sequence-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/sequence-svg.ts)): Computes lane columns with minimum message-label span clearance, vertical lifelines, synchronous/dashed/async arrowheads, self-calls, and `loop`/`alt`/`opt` frame blocks via `renderSequenceSvg` and `renderSequenceHtml`.
- **Family 3 — ER & UML Class** ([src/core/er-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/er-svg.ts)): Draws structured multi-row entity/class cards (`PK`/`FK` badges, field types, method signatures) over grid placement and orthogonal cardinality connectors (`renderErSvg`, `renderErHtml`).
- **Family 4 — Timeline & Layer Stack** ([src/core/timeline-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/timeline-svg.ts)): Places alternating staggered milestone cards along a horizontal spine with era bands (`renderTimelineSvg`, `renderTimelineHtml`) and stacked architectural bands with grouped capability cards (`renderLayerStackSvg`, `renderLayerStackHtml`).

## Formal verification integration

- `src/formal/` hosts the TLA+ (`everystate`) and Lean 4 pipelines unified under `eleganchart tla` and `eleganchart lean`.
- `runFormalCommand` in [src/formal/runner.ts](file:///Users/samhv/workspace/tools/eleganchart/src/formal/runner.ts) validates `--theme` and `--profile` up front and threads `RenderOptions` through the TLA+ pipeline (`worker.ts`, `pipeline.ts`, `backends/html.ts`) and Lean 4 pipeline (`lean/ir.ts`, `lean/pipeline.ts`, `lean/backends/html.ts`), keeping `--profile`/`--theme` identical across verified proofs and regular diagrams.
