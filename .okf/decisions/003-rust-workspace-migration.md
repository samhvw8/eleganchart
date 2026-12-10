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
generated:
  by: manual:authoring
  at: '2026-12-10T19:45:00+07:00'
---

# Context

Decision 002 established a zero-dependency browser-pure TypeScript core (`src/core.ts`) plus `bun build --compile` native packaging (`85 MB` binary, `230 KB` minified / `67.0 KB` gzipped browser bundle). Because distributing standalone single-binary CLIs (`< 5 MB`) and WASM modules reusable from Rust, Python, and browsers without Node/Bun matters for long-term expansion, we chose to migrate the full engine to Rust in a side-by-side Cargo workspace verified against the TypeScript oracle.

# Decision

1. **Side-by-side 3-crate Cargo workspace (`Cargo.toml`)**:
   - `crates/eleganchart-core`: strictly `wasm32`-clean core depending only on `serde` + `serde_json` (zero `std::fs` / `std::process`, deterministic `BTreeMap`/`BTreeSet` or indexed `Vec` ordering, total float ordering).
   - `crates/eleganchart-cli`: standalone zero-heavy-dep binary supporting filesystem `.json` profile loading and subcommands.
   - `crates/eleganchart-wasm`: `wasm-bindgen` cdylib exposing Mermaid, JSON, and preset APIs for web/JS consumers.
2. **Three-milestone rollout gated on 1:1 TypeScript oracle parity**:
   - **Milestone 1**: Layered Graph engine (`flow`, `bands`, `columns`, `rounded`/`sharp`/`curved`, 9 node shapes, C4 nested zones, 8 profiles, 12 presets, interactive HTML shell), Mermaid (`stateDiagram-v2`, `flowchart LR|TD`) + JSON frontends, CLI, WASM, frozen golden manifest parity, and 40 seeded property-fuzz tests.
   - **Milestone 2**: Sequence, ER/UML Class, Timeline, Architecture Layer Stack, measured `recommend` + interactive `--compare` HTML picker.
   - **Milestone 3**: `tla` (`everystate`) and `lean` (`lean`/`lake`) orchestration supporting existing `.mjs` `--view` files via a lightweight Node bridge alongside declarative JSON views, followed by full CLI/skill cutover.

# Consequences

- TypeScript tests (`42/42`) stay untouched as the living reference oracle until Milestone 3 cutover.
- Every ported Rust engine must pass all geometric invariants (`0` hairpins, `0` node/pill overlaps, `0` collinear overlaps, `0` node cuts) and chrome visual parity checks.
