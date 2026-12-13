# Decisions

* [001 — Option 2 all-in-one packaging and strict Mermaid subset](001-option2-all-in-one.md) — why Mermaid, JSON, TLA+, and Lean 4 share one repository and renderer.
* [002 — Keep TypeScript core, browser-pure ESM boundary, and modular passes](002-typescript-core-and-modular-passes.md) — why elemenchart stays on TypeScript with `eleganchart/core`, acyclic `editorial/` passes, and concrete triggers for Rust.
* [003 — Side-by-side Rust Cargo workspace migration (CLI + WASM)](003-rust-workspace-migration.md) — supersedes defer-Rust in ADR 002; defines `eleganchart-core`/`cli`/`wasm`, deterministic golden oracle gates, and 3-milestone rollout.
* [004 — Multi-registry distribution, resilient parsing, and Web Playground](004-multi-registry-and-web-playground.md) — defines public packaging (`crates.io`, `npm`, `PyPI`), `render_resilient` / `IncrementalSession`, and `web/` interactive playground.
