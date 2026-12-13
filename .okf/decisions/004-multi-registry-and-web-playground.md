---
type: Decision
title: Decision 004 — Multi-registry distribution, resilient parsing, and Web Playground
description: Defines public packaging across crates.io, npm (WASM SDK + Node CLI), and PyPI (PyO3 wheel), resilient partial recovery, and the Vite Web Worker playground architecture.
tags:
- decision
- packaging
- wasm
- python
- web
status: stable
date: '2026-12-13'
sources:
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/resilient.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-wasm/src/lib.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/js/index.mjs
- resource: file:///Users/samhv/workspace/tools/eleganchart/python/pyproject.toml
- resource: file:///Users/samhv/workspace/tools/eleganchart/web/src/main.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/.github/workflows/release.yml
generated:
  by: manual:authoring
  at: '2026-12-13T23:05:00+07:00'
---

# Context

Decision 003 completed the Rust + WASM migration with a native CLI and browser-pure core. Distributing `eleganchart` across Rust (`crates.io`), JavaScript/TypeScript (`npm`), Python (`PyPI`), and a hosted Mermaid-Live-style playground requires:

1. Interactive error tolerance (never blanking or crashing the live editor on mid-typing incomplete lines).
2. Incremental state reuse across unchanged edits or SVG/HTML preview toggles.
3. Clean packaging boundaries so Python `pyo3` dependencies do not pollute `wasm32` checks or `cargo test --workspace`, while npm packs `pkg/` even though `wasm-pack` emits `pkg/.gitignore`.

# Decision

1. **Resilient recovery & `IncrementalSession` in Rust/WASM** ([resilient.rs](file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/resilient.rs), [eleganchart-wasm/src/lib.rs](file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-wasm/src/lib.rs)):
   - `render_resilient_with_doc` extracts line/column locations from parse errors, strips trailing JSON commas when recoverable, and skips up to 8 incomplete lines on text syntaxes (Mermaid/DOT/D2/PlantUML) to keep live previews responsive.
   - `IncrementalSession` caches the last parsed `DiagramDocument` and formatted outputs keyed by `(input, from, options_json)`, cutting repeated renders and SVG<->HTML switches to sub-millisecond lookups.
2. **Zero-dependency npm wrapper + Node WASM CLI** ([js/index.mjs](file:///Users/samhv/workspace/tools/eleganchart/js/index.mjs), [package.json](file:///Users/samhv/workspace/tools/eleganchart/package.json)):
   - Auto-initializes WASM from `node:fs/promises` in Node.js and `fetch`/URL in browsers/workers, exporting `renderSvg`, `renderHtml`, `renderResilient`, `createIncrementalRenderer`, `recommend`, `compareHtml`, `listPresets`, and `js/cli.mjs`.
   - `pkg/.npmignore` overrides `wasm-pack`'s `*` `.gitignore` so `npm pack` includes `pkg/*.wasm` while git keeps `pkg/` untracked.
3. **Standalone PyO3 crate for PyPI** ([python/Cargo.toml](file:///Users/samhv/workspace/tools/eleganchart/python/Cargo.toml), [python/pyproject.toml](file:///Users/samhv/workspace/tools/eleganchart/python/pyproject.toml)):
   - Kept in `exclude = ["python"]` in root `Cargo.toml` so workspace builds stay `wasm32`-fast and independent of local Python headers, while `maturin` builds `abi3-py39` wheels against `eleganchart-core`.
4. **Mermaid-Live-style Vite Web Playground (`web/`)**:
   - Runs `IncrementalSession` inside a dedicated ES Web Worker (`web/src/worker/render.worker.ts`), preserves last-good output on fatal syntax errors, supports file drag-and-drop import, interactive SVG node drag repositioning with export baking (`web/src/canvas/interactiveSvg.ts`), and draggable SVG/HTML output chips.
5. **Automated CI, Pages & Tag Release Pipelines**:
   - `.github/workflows/{ci,pages,release}.yml` automate testing, GitHub Pages deployment, GitHub Release CLI tarballs, `crates.io` (`cargo publish`), `npm` (`--provenance`), and `PyPI` (`maturin-action` + Trusted Publishing).

# Consequences

- All four targets (`cargo`, `npm`, `pip`, static Web UI) share one deterministic `eleganchart-core` layout engine.
- `crates.io`, `npm`, and `PyPI` publishing runs automatically on `v*` tag pushes once repository Trusted Publishers / registry tokens are linked once by the owner.
