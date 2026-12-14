# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Software and systems engineers authoring architecture, state-machine, sequence, entity-relationship, and systems diagrams in plain text who want deterministic, publication-grade SVG and standalone HTML instead of cramped, overlapping auto-laid-out Mermaid outputs. Secondary users include developers and technical authors integrating `eleganchart` via CLI, npm WASM SDK, or Python PyO3 bindings.

## Product Purpose

Provide a pure full-viewport live browser workbench at `https://samhvw8.github.io/eleganchart/` (paired with native CLI, Rust crates, npm WASM SDK, and PyPI Python bindings) for writing, debugging, fine-tuning, and exporting deterministic editorial SVG and standalone HTML diagrams directly from plain text—with zero marketing scroll on the workbench surface.

## Positioning

A deterministic Rust + WebAssembly layout and zero-overlap deconfliction engine (`13.73x` measured composite speedup vs Rung 0 baseline, `462 -> 0` node piercings on `wide300-bands`, `13` axiom-free Lean 4 theorems and `2` TLA+ specs) running identically in an offline browser Web Worker (`IncrementalSession`), native CLI, npm, and Python, with mid-typing partial error recovery (`render_resilient`) and non-destructive interactive SVG node drag overrides that export into clean SVG and HTML.

## Operating Context

Engineers open the browser workbench at a desktop or laptop monitor (and narrower split-screen panes alongside an IDE or RFC draft) to paste or drop `.mmd`, `.json`, `.d2`, `.dot`, `.puml`, or `.excalidraw` files, test presets and layout engines, catch line/column syntax errors without blanking the preview, manually nudge individual nodes on the SVG canvas, inspect standalone HTML output, and download, copy, drag out, or share via URL hash.

## Capabilities and Constraints

- Static Vite + TypeScript + Web Worker WASM application in `web/` hosted at `https://samhvw8.github.io/eleganchart/` (`base: './'`, zero runtime server, zero network calls).
- Must preserve all working capabilities: `27` categorized examples across `6` groups (`15` diagram families + `D2`/`DOT`/`PlantUML` importers), incremental Web Worker rendering (`IncrementalSession`), resilient line-skip recovery with clickable line/column diagnostics and last-valid diagram fallback, interactive pan/zoom, non-destructive SVG node drag overrides (`Reset (N)`), window/canvas drag-and-drop file import, SVG vs HTML preview tabs (`iframe` + source drawer), URL `#state=` sharing, Download/Copy/Drag-out SVG & HTML chips, and Studio light/dark switch.
- Workbench route is strictly Operate mode (`100vh` tool workspace, zero marketing landing scroll below).
- Root `README.md` serves as the companion developer gateway using Attention Architecture for clarity and adoption.

## Brand Commitments

- Name: `eleganchart` (lowercase).
- Open-source MIT project hosted at `https://github.com/samhvw8/eleganchart`.

## Evidence on Hand

- `examples/`: `27` verified fixtures spanning `15` diagram families plus `D2`, `DOT`, and `PlantUML`, including `examples/pattern-concept-atlas.mmd`, `examples/pattern-alexander.mmd`, `examples/extreme/c4-fintech-mega.mmd`, and `examples/complex/order-saga-state.mmd`.
- `formal/lean/EleganchartInvariants.lean`: `13` axiom-free Lean 4 theorems; `formal/tla/RenderPipeline.tla` and `formal/tla/SpatialCacheCoherence.tla`.
- `scripts/verify.sh`: `32` verified feature rows across CLI, WASM, importers, exporters, and geometric invariants.
- `reports/261213-phase-3-2-1/index.html`: measured `508.76 ms` 5-run composite median across 300–400 node graphs vs `6984.02 ms` Rung 0 (`13.73x`), `wide300-bands` node piercings `462 -> 0`, `wide300-bands` foreign pill hits `28 -> 6`, `holdout400-bands` foreign pill hits `76 -> 6` (`1` residual node piercing in `holdout400-bands`).
- Absences not to fabricate: no user testimonials, no enterprise customer logos, no paid tiers or SaaS pricing.

## Product Principles

- Diagram first: the rendered artifact owns the viewport and never disappears during mid-typing syntax errors.
- Deterministic precision over decorative chrome: controls stay quiet, legible, and fast so engineers stay in flow.
- Non-destructive control: text remains the source of truth while manual node nudges survive incremental edits and export cleanly.
- Zero lock-in portability: every diagram exports cleanly as self-contained SVG or offline HTML.
