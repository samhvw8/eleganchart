# Agent guide: eleganchart

Unified Rust + WebAssembly editorial SVG, interactive HTML, Excalidraw v2, and formal verification diagram engine (`Mermaid`, `JSON`, `TLA+`, and `Lean 4`).

Project knowledge lives in `.okf/`. Update it in the same change as the code it describes, and run the validator.

## Layout

| Path | What it holds |
|------|---------------|
| `bin/eleganchart` | Shell launcher delegating to `target/release/eleganchart` (fallback `target/debug/eleganchart`) |
| `crates/eleganchart-core/` | Pure `wasm32`-clean Rust core (`serde`/`serde_json` only): all 10 diagram families, profiles/presets, Excalidraw export, `recommend` & `--compare` |
| `crates/eleganchart-formal/` | Native TLA+ (`everystate`, `.json` & `.mjs` views) and Lean 4 (`v4.34.1`, embedded `Extract.lean`) verification runners |
| `crates/eleganchart-cli/` | Native CLI binary (`render`, `mermaid`, `json`, `recommend`, `compare`, `tla`, `lean`, `presets`) + E2E tests |
| `crates/eleganchart-wasm/` | `wasm-bindgen` cdylib compiled into `pkg/` (exported via `package.json`) |
| `pkg/` | Built WebAssembly ESM library (`eleganchart_wasm.js`, `eleganchart_wasm.d.ts`, `eleganchart_wasm_bg.wasm`) |
| `examples/` | Sample `.mmd`, `.json`, and `examples/formal/` TLA+ / Lean 4 specs & views verified in tests |

*(The pre-cutover TypeScript oracle is archived on branch `archive/ts-oracle`.)*

## Commands

```bash
mise run test                    # Run cargo test --workspace
mise run build                   # Build release native binaries
mise run build:wasm              # Rebuild pkg/ via wasm-pack --target web --release
mise run check                   # Run workspace tests, wasm32 check, and strict OKF validation
okf validate .okf --strict       # Validate knowledge bundle strictly
./bin/eleganchart --help         # CLI usage
```

## Rules

- Keep `crates/eleganchart-core` strictly `wasm32`-clean: **zero** `std::fs` or `std::process`, deterministic `BTreeMap`/`BTreeSet` iteration, and `serde`/`serde_json` only. Put host I/O or subprocesses in `crates/eleganchart-formal` or `crates/eleganchart-cli`.
- Every geometric or renderer change must pass `cargo test --workspace` (zero hairpins, zero node-pill overlaps, zero collinear/piercing defects, 40 seeded fuzz graphs, plus all 10 family suites and CLI E2E tests) and `cargo check -p eleganchart-core -p eleganchart-wasm --target wasm32-unknown-unknown`, plus Chrome PNG visual inspection on complex outputs.
- Read `.okf/decisions/` before changing IR structure, parser scope, or formal integration boundaries.
