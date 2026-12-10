---
type: Decision
title: Decision 002 — Keep TypeScript core, add browser-pure ESM boundary and modular editorial passes
description: Captures why eleganchart stays on zero-dependency TypeScript instead of rewriting in Go or Rust, exposes browser-pure eleganchart/core, and splits editorial-svg.ts into 7 acyclic modules.
tags:
- decision
- architecture
- typescript
- wasm
- packaging
status: stable
date: '2026-12-10'
sources:
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/node/profile-loader.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/editorial-svg.ts
generated:
  by: manual:authoring
  at: '2026-12-10T18:55:00+07:00'
---

# Context

After modularizing diagram families, layout modes (`flow`, `bands`, `columns`), and presets, we evaluated whether to rewrite `eleganchart` in Go or Rust targeting a standalone CLI or WASM for broader reuse and expansion.

Measured baselines in this repository (`examples/extreme/c4-fintech-mega.mmd` with `--preset spec-bands`):
- Pure parse + SVG render averages `3.97 ms` in Node; CLI cold start is `152 ms`.
- Core + frontends + formal code totals `~22.2k` LOC (`~9.8k` LOC in `src/core/`, `~6.5k` LOC in `editorial-svg.ts`).
- `tla` and `lean` latency is dominated by external `everystate` / `lean` processes (`300 ms – 5 s`), not JS overhead.

# Decision

1. **Stay on TypeScript with strict runtime separation**: Keep the engine in zero-dependency TypeScript and split [src/core.ts](file:///Users/samhv/workspace/tools/eleganchart/src/core.ts) (`eleganchart/core` ESM entrypoint) cleanly from [src/node/profile-loader.ts](file:///Users/samhv/workspace/tools/eleganchart/src/node/profile-loader.ts), `src/cli.ts`, and `src/formal/`. Browser/editor/docs hosts import `eleganchart/core` with zero `node:*` built-ins (`parseThemeProfileJson` handles custom JSON theme strings).
2. **Modularize `editorial-svg.ts` into a 7-module DAG**: Split the 6,466-line monolith into acyclic passes under `src/core/editorial/` (`types`, `theme`, `geometry`, `emit-svg`, `banded-layout`, `flow-layout`, `html-shell`) behind a concise `editorial-svg.ts` facade (`<= 160` lines) enforced by [test/browser-purity.test.ts](file:///Users/samhv/workspace/tools/eleganchart/test/browser-purity.test.ts).
3. **Standalone binary via `bun build --compile`**: Expose `"build:bin"` in `package.json` for single-binary CLI distribution without maintaining a separate language implementation.
4. **Do not rewrite in Go; defer Rust**: Go's GC runtime makes WASM heavy (`2–4 MB`) compared to pure TypeScript ESM (`~0.37 MB` bundled unminified, zero init overhead). Revisit porting only the pure `IR -> SVG` layout core to Rust only if future requirements demand `<10 MB` native CI binaries at high throughput, non-JS FFI (`pyo3`/C ABI), or `1,000+`-node / 60fps interactive re-layout.

# Consequences

- Browsers, docs plugins, and JS runtimes reuse the exact rendering and `recommend` engine without WASM glue or Node polyfills.
- Visual heuristics iterate rapidly in one language while keeping all geometric invariants and browser-purity gates verified under `mise run check`.
