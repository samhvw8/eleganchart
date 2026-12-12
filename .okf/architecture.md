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
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/recommend.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/mermaid.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/json.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/formal/runner.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/lib.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-cli/src/main.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-wasm/src/lib.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/editorial/route_polish.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/editorial/emit_excalidraw.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/editorial/atlas_layout.rs
generated:
  by: manual:authoring
  at: '2026-12-11T23:00:00+07:00'
---

# Architecture

All inputs dispatch from [src/frontends/mermaid.ts](file:///Users/samhv/workspace/tools/eleganchart/src/frontends/mermaid.ts) (`parseMermaidAny`) and [src/frontends/json.ts](file:///Users/samhv/workspace/tools/eleganchart/src/frontends/json.ts) (`parseJsonInput`) into four typed IR & rendering families that share [src/core/profiles.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts) CSS tokens and the unified `renderHtmlShell` inspector in [src/core/editorial-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts).

## Core layout pipeline (Family 1: Layered Directed Graphs & Multi-Level C4)

1. **Merge & cycle-break**: Merges parallel same-direction edges (`u -> v`) before layout; runs DFS cycle breaking and longest-path rank assignment (`roots` in rank `0`, terminal sinks pulled toward downstream ranks). Note: [src/core.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core.ts) exposes the browser-pure `eleganchart/core` ESM surface with zero `node:*` imports (filesystem `.json` profile loading lives in [src/node/profile-loader.ts](file:///Users/samhv/workspace/tools/eleganchart/src/node/profile-loader.ts)), and the layered renderer is organized as an acyclic 7-module DAG under `src/core/editorial/` (`types`, `theme`, `geometry`, `emit-svg`, `banded-layout`, `flow-layout`, `html-shell`) behind the thin [editorial-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts) facade.
2. **Two-phase layout & 2D interval-packed zones**: Computes cross-axis coordinates (`y`/`cy` in `LR`, `x`/`cx` in `TD`) before bus/gutter decisions; parses `" / "`-delimited nested zone paths into a prefix tree so nested C4 containers share 2D rank-interval tracks, non-double-counted per-gutter walls expand only where frames open or close, long zone headers wrap within column bounds, unzoned nodes sit outside zoned tracks, and bottom-up bounding envelopes (`L1`/`L2`/`L3`) wrap without overlap.
3. **Multi-shape node geometry, density modes & smart port selection**: Supports 9 `EditorialNodeShape` variants (`box`, `person`, `database`, `queue`, `diamond`, `hexagon`, `subroutine`, `circle`, `external`), geometrically selects outer bus sides (`normCrossPos`) and direct vertical bus ports (including zoned nodes outside opening headers), converts steep cross-track `adjacent` transitions into 1-bend L-edges when column paths are clear, wraps `compact` gutter pills to two balanced lines without word truncation, and projects `diamond`/`hexagon` ports onto outer walls.
4. **Direct outer-face bus ports, readable highways & collision-free pills**: Assigns skip-rank arches to local-span concentric outer tracks, assigns non-colliding `--sc-bus-0..5` schematic colors when `>= 3` bus highways exist (with `paper-mono` monochrome overrides), adds origin anchor dots, directional chevrons inside long pills (`pathLen >= 480`) and along `>= 750px` legs, aligns opposing ports within `40px` to produce `0`-bend connectors, protects nested `.zone-frame` header strips (`zoneHeaderRects`), and guarantees `0` dropped edge labels and `0` hairpins.
5. **Layout modes (`bands` / `columns`), hybrid 2D stage grids & opposing-port alignment**: `buildBandedSectionSvg` partitions ranked graphs into balanced stages and assigns each stage a dynamic internal `LR` or `TD` 2D sub-rank grid (`stageGrids`) based on sub-rank fan-in/fan-out, placing parallel stages symmetrically around shared centerlines (`uniformW` for `bands`, `uniformH` for `columns`) with smart left/right intra-stage skip margins. Joint bidirectional pair snapping and single-edge opposing-port alignment convert aligned transitions into `0`-bend straight vertical/horizontal arrows, `orderGutterTracks` enforces non-overlapping corridor/gutter turns, unified physical bus stub counters (`corridorTopStubUsed`, `corridorBotStubUsed`) + target-aware 2D span-aware detour tracking prevent collinear segment overlaps, priority edge Z-order bridges semantic wires above muted links, opaque `<g class="zone-header">` chips render stage/zone labels cleanly above edges, side-attached vertical pills use foreign-edge-free connector ticks with dashed pill binding on back edges, and `formatEdgePath` shapes corners (`rounded`, `sharp`, `curved`) before delegating emission to shared `finalizeAndEmitSectionSvg`.
6. **Profiles, presets & HTML inspector**: `resolveRenderOptions` expands any `--preset` into `{theme, profile, density, layout, layoutAuto, edgeStyle, target}` before applying explicit overrides; `svgThemeStyle` and `renderHtmlShell` emit CSS custom properties supporting `@media (prefers-color-scheme: dark)`, `data-theme="light|dark"`, 8 built-in [theme profiles](file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts), interactive `focusNode` / `focusEdge` / `focusRule` path tracing, and toolbar buttons (`Theme`, `Download SVG`, `Clear focus`).
7. **Measured recommender & variant selector**: [src/core/recommend.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/recommend.ts) inspects `analyzeSectionTopology` and renders candidate variants via `renderEditorialSvg` (maintaining strict one-way DAG dependencies with zero import cycles), scores candidates deterministically by `PresentationTarget` (`auto`, `report`, `slides`, `doc`, `print`, `wide`, `dark`), powers `--layout auto` and `eleganchart recommend --json`, and renders the offline interactive picker via `renderCompareHtml`.

## Phase 2 & 3 layout families

- **Family 2 — Sequence** ([src/core/sequence-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/sequence-svg.ts)): Computes lane columns with minimum message-label span clearance, vertical lifelines, synchronous/dashed/async arrowheads, self-calls, and `loop`/`alt`/`opt` frame blocks via `renderSequenceSvg` and `renderSequenceHtml`.
- **Family 3 — ER & UML Class** ([src/core/er-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/er-svg.ts)): Draws structured multi-row entity/class cards (`PK`/`FK` badges, field types, method signatures) over grid placement and orthogonal cardinality connectors (`renderErSvg`, `renderErHtml`).
- **Family 4 — Timeline & Layer Stack** ([src/core/timeline-svg.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core/timeline-svg.ts)): Places alternating staggered milestone cards along a horizontal spine with era bands (`renderTimelineSvg`, `renderTimelineHtml`) and stacked architectural bands with grouped capability cards (`renderLayerStackSvg`, `renderLayerStackHtml`).

## Formal verification integration

- `src/formal/` hosts the TLA+ (`everystate`) and Lean 4 pipelines unified under `eleganchart tla` and `eleganchart lean`.
- `runFormalCommand` in [src/formal/runner.ts](file:///Users/samhv/workspace/tools/eleganchart/src/formal/runner.ts) validates `--theme` and `--profile` up front and threads `RenderOptions` through the TLA+ pipeline (`worker.ts`, `pipeline.ts`, `backends/html.ts`) and Lean 4 pipeline (`lean/ir.ts`, `lean/pipeline.ts`, `lean/backends/html.ts`), keeping `--profile`/`--theme` identical across verified proofs and regular diagrams.

## Native Rust & WASM Workspace (Milestone 1)

A 3-crate Cargo workspace sits alongside the TypeScript reference implementation (`src/`, kept intact until cutover in Milestone 3):

- **`eleganchart-core`** ([crates/eleganchart-core/src/lib.rs](file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/lib.rs)): Pure `wasm32`-clean core depending only on `serde` and `serde_json` with zero filesystem or process I/O and deterministic `BTreeMap`/`BTreeSet`/insertion-ordered `Vec` structures. Ports Family 1 layered layout (`editorial/{types, theme, geometry, emit_svg, emit_excalidraw, deconflict, route_polish, banded_layout, flow_layout, atlas_layout, html_shell}`), theme profiles, 15 presets (including SVG-only `--preset live`, Concept Atlas `--preset pattern` as default for `patternmap`/`mindmap`, and frameless `--preset pattern-ink`), `LayoutMode::{Atlas, Organic}`, borderless `Plain` nodes, explicit strata `rank_hint`, and Mermaid (`stateDiagram-v2`, `flowchart LR|TD` with `<-->`/`&`, `mindmap` with graph cross-links/pointer refs & YAML frontmatter, `patternmap` stratified pattern-language DSL) + JSON IR parsers (`frontends/{mermaid, mindmap, patternmap, json}`).
  - **Concept Atlas & Organic Ink (`atlas_layout.rs`)**: Routes `patternmap` (stratified `rank_hint` horizontal bands + 2D spring-relaxed semi-lattices with top-right isolated peer inset boxes) and `mindmap` (left-to-right domain-colored trees + balanced left-right tapered ink trees with curved cross-link arcs and warm-stone midpoint pills), emitting interactive SVG (`:has()` motion + `html_shell` click-to-inspect `.node`/`.edge`/`.edge-label` selectors) and Excalidraw v2 JSON via `layout_atlas_section`.
  - **Shared layout & multi-backend emission**: `layout_section` / `layout_banded_section` finalize into `FinalizedSection`, emitted either to deterministic SVG (`emit_section_svg` with optional pure-CSS `:has()` hover path highlighting & `@keyframes` dash flow via `MotionMode::{Off, Hover, Flow}` in SVG output only), interactive HTML (`render_editorial_html` with `MotionMode::Off`), or Excalidraw v2 JSON (`emit_excalidraw::emit_sections_excalidraw` with concrete hex palettes and bound text/arrow bindings).
  - **Rust geometric optimization & zero-defect pipeline**: Combines flow-aligned hierarchical zone tree ordering (`compute_zone_order_with_edges`), 2-page book-embedding bus & skip partitioning (`partition_two_page_intervals`) with strong signed direct-exit bias and short-span-inner nesting, serpentine stage orientation DP + 2D slice and cross-chunk same-rank crossing sweeps (`banded_layout.rs`), direct horizontal/vertical & Stage 0/last outer-wall bus exits (`bands`/`columns`), pairwise crossing-minimizing gutter/stub/L-edge selection and monotonic port slot permutations (`flow_layout.rs`, `banded_layout.rs`), universal mixed-kind face port-slot swaps + parallel-track swap optimization (`route_polish::polish_routes`), post-deconflict redundant-detour bend simplification (`route_polish::simplify_route_bends`), 2-tier zero-foreign-edge pill placement + clean-first fallback (`emit_svg.rs`), and universal post-routing geometric de-confliction (`deconflict::deconflict_routes`) — enforcing `0` collinear segment overlaps, `0` non-endpoint node piercings, `0` pill overlaps, and `0` dropped labels across `crates/eleganchart-core/tests/invariants.rs`.
- **`eleganchart-cli`** ([crates/eleganchart-cli/src/main.rs](file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-cli/src/main.rs)): Native CLI binary (`eleganchart`) supporting `render`, `mermaid`, `json`, `presets [--json]`, `--format <svg|html|excalidraw>`, `--motion <off|hover|flow>`, and disk `.json` `--profile` loading.
- **`eleganchart-wasm`** ([crates/eleganchart-wasm/src/lib.rs](file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-wasm/src/lib.rs)): WebAssembly `wasm-bindgen` bindings exposing `render_mermaid_svg`, `render_mermaid_html`, `render_json_svg`, `render_mermaid_excalidraw`, `render_json_excalidraw`, and `list_presets_json`.
