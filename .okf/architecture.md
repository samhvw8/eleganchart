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
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/mermaid.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/json.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/formal/runner.ts
generated:
  by: manual:authoring
  at: '2026-12-09T23:02:00+07:00'
---

# Architecture

All inputs normalize to two typed structures in [src/core/editorial-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts): `EditorialSection` *(nodes, edges, zones, legend)* and `EditorialPage` *(metrics, sections, filterable finding cards, ledgers)*.

## Core layout pipeline (Family 1: Layered Directed Graphs)

1. **Merge & cycle-break**: Merges parallel same-direction edges (`u -> v`) before layout; runs DFS cycle breaking and longest-path rank assignment (`roots` in rank `0`, terminal sinks pulled toward downstream ranks).
2. **Crossing minimization**: Alternates forward/backward weighted barycenter passes with adjacent-swap sifting and phase/zone grouping.
3. **Direct outer-face bus ports & spacing**: Assigns skip-rank (`|v.rank - u.rank| >= 2`) arches to local-span concentric outer tracks, attaches top/bottom bus arches directly (`2` bends) when nodes sit on outer rank positions without zone frames, widens self-loop host cards cleanly when sharing top faces, and aligns opposing ports within `40px` to produce `0`-bend straight connectors.
4. **Collision-free pills & optical styling**: Guarantees `0` dropped edge labels and `0` pill-to-unrelated-edge intersections via midpoint heuristics, perpendicular fallbacks, inline `R1`/`R2` rule chips, tinted `.phase-pill` badges, concentric bullseye terminal markers, and dashed back-edges.
5. **Theming & HTML inspector**: Emits CSS custom properties supporting `@media (prefers-color-scheme: dark)` plus `data-theme="light|dark"` and pluggable [theme profiles](file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts), plus toolbar buttons (`Theme`, `Download SVG`, `Clear focus`) and click-to-pin cards.

## Formal & future layout families

- `src/formal/` hosts the TLA+ (`everystate`) and Lean 4 pipelines (`statechart` CLI logic unified under `eleganchart tla` / `eleganchart lean`).
- Future phases extend the typed IR cleanly with Sequence, ER/Class cards, Swimlane/Timeline, and Tree/Layer stack layout families while reusing the same theme profiles and HTML inspector.
