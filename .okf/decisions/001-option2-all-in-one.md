---
type: Decision
title: Decision 001 — All-in-one engine with strict Mermaid subset and zero runtime dependencies
description: Captures boundary choices around merging TLA+/Lean formal pipelines with JSON/Mermaid frontends under one zero-dependency TypeScript package.
tags:
- decision
- architecture
- mermaid
- tla
status: stable
date: '2026-12-09'
sources:
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/lib.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-formal/src/lib.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-cli/src/main.rs
generated:
  by: manual:authoring
  at: '2026-12-09T23:02:00+07:00'
---

# Context

The `editorial-svg.ts` renderer built inside `~/.dotfiles`'s `statechart` skill proved general enough for workflows beyond TLA+ model checking—matching needs across Mermaid diagrams and `diagram-design` schematics. Maintaining two diverging copies of the layout engine would double maintenance cost.

# Decision

1. **Extract into one tool repository (`~/workspace/tools/eleganchart`, Option 2)**: Host the core editorial SVG/HTML renderer, theme profiles, JSON/Mermaid frontends, and the TLA+/Lean formal pipelines together under one CLI (`render`, `mermaid`, `json`, `tla`, `lean`) and library entrypoint (`src/index.ts`).
2. **Zero external runtime dependencies**: Execute directly under Node `>= 22.18`/`>= 23.6`, Bun, or Deno via native TypeScript stripping (`no` Chromium, `no` Mermaid JS, `no` `elkjs`, `no` Java required for Mermaid/JSON diagrams; `everystate` or Lean 4 is only spawned when calling `tla` or `lean`).
3. **Strict Mermaid subset + explicit errors**: Parse `stateDiagram-v2` and `flowchart LR|TD` cleanly and use `%%` directives for rich metadata (`phase`, `tone`, `tag`, `badge`), failing loudly on unsupported headers (`sequenceDiagram`, `erDiagram`) until Phase 2 adds dedicated layout families for them.
4. **Deferred `~/.dotfiles` wrapper switch**: Keep the `~/.dotfiles` `statechart` skill copy untouched until `eleganchart` is pushed to GitHub or linked globally via `mise`, avoiding broken local installs during initial bootstrap.

# Consequences

- Adding a new visual layout family or theme profile benefits Mermaid, JSON, TLA+, and Lean outputs simultaneously.
- Every geometric invariant (zero hairpins, zero crossings on planar models, zero pill-to-unrelated-edge intersections, `40` seeded cyclic/acyclic fuzz graphs) stays tested in one suite (`test/*.test.ts`).
