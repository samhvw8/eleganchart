---
type: Decision
title: Decision 003 — Side-by-side Rust Cargo workspace migration (CLI + WASM)
description: Supersedes Decision 002's defer-Rust conclusion; defines the 3-crate Rust workspace alongside TS, deterministic golden parity gates, and 3-milestone cutover including .mjs view bridging.
tags:
- decision
- architecture
- rust
- wasm
- cli
status: stable
date: '2026-12-10'
sources:
- resource: file:///Users/samhv/workspace/tools/eleganchart/Cargo.toml
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/Cargo.toml
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-cli/Cargo.toml
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-wasm/Cargo.toml
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-formal/Cargo.toml
generated:
  by: manual:authoring
  at: '2026-12-12T17:20:00+07:00'
---

# Context

Decision 002 established a zero-dependency browser-pure TypeScript core (`src/core.ts`) plus `bun build --compile` native packaging (`85 MB` binary, `230 KB` minified / `67.0 KB` gzipped browser bundle). Because distributing standalone single-binary CLIs (`< 5 MB`) and WASM modules reusable from Rust, Python, and browsers without Node/Bun matters for long-term expansion, we chose to migrate the full engine to Rust in a side-by-side Cargo workspace verified against the TypeScript oracle.

# Decision

1. **Side-by-side 4-crate Cargo workspace (`Cargo.toml`)**:
   - `crates/eleganchart-core`: strictly `wasm32`-clean core depending only on `serde` + `serde_json` (zero `std::fs` / `std::process`, deterministic `BTreeMap`/`BTreeSet` or indexed `Vec` ordering, total float ordering).
   - `crates/eleganchart-formal`: native TLA+ (`everystate`) + Lean 4 (`lean`/`lake`) orchestration and verification pipelines (`std::fs`/`std::process`) cleanly isolated from `wasm32`-pure `eleganchart-core`.
   - `crates/eleganchart-cli`: standalone zero-heavy-dep binary supporting filesystem `.json` profile loading and all subcommands (`render`, `mermaid`, `json`, `recommend`, `compare`, `tla`, `lean`, `presets`).
   - `crates/eleganchart-wasm`: `wasm-bindgen` cdylib exposing Mermaid, JSON, recommend, and preset APIs across all chart families.
2. **Three-milestone rollout gated on TypeScript oracle parity (All 3 Milestones Shipped)**:
   - **Milestone 1 (Shipped)**: Layered Graph engine, Concept Atlas / Mindmap / PatternMap, Excalidraw v2 export, `--motion`, CLI, WASM, golden parity, and 40 property-fuzz tests.
   - **Milestone 2 (Shipped)**: Sequence, ER/UML Class, Timeline, Architecture Layer Stack, measured `recommend` + interactive `--compare` HTML picker across CLI + WASM (`crates/eleganchart-core/src/{sequence,er,timeline,recommend}.rs`).
   - **Milestone 3 (Shipped)**: `tla` (`everystate`) and `lean` (`lean`/`lake`) orchestration in `crates/eleganchart-formal` supporting both native `.json` views and legacy `.mjs` `--view` files via a lightweight `node` JSON bridge, wired into `eleganchart-cli`.

# Consequences

- **Cutover completed**: Full CLI and WASM (`pkg/`) cut over on `main` (`src/` and `test/` deleted on `main` and permanently preserved on branch `archive/ts-oracle`).
- Every Rust engine satisfies all geometric invariants (`0` hairpins, `0` node/pill overlaps, `0` collinear overlaps, `0` node cuts), `cargo test --workspace`, and `wasm32-unknown-unknown` builds.
