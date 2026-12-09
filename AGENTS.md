# Agent guide: eleganchart

Programmatic editorial SVG and interactive HTML diagram engine (`Mermaid`, `JSON`, `TLA+`, and `Lean 4`) with zero runtime dependencies.

Project knowledge lives in `.okf/`. Update it in the same change as the code it describes, and run the validator.

## Layout

| Path | What it holds |
|------|---------------|
| `bin/eleganchart` | Portable CLI entrypoint (`Node >= 22.18 / 23.6+`, `Bun`, `Deno`) |
| `src/index.ts` | Public library exports (`renderEditorialSvg`, `renderEditorialHtml`, `parseMermaid`, `parseJsonInput`, profiles) |
| `src/cli.ts` | Unified CLI dispatcher (`render`, `mermaid`, `json`, `tla`, `lean`) |
| `src/core/editorial-svg.ts` | Deterministic Sugiyama layout, routing, pill placement, SVG & HTML renderer |
| `src/core/profiles.ts` | Built-in (`default`, `editorial-warm`, `blueprint`) and custom JSON CSS-variable profiles |
| `src/frontends/mermaid.ts` | Strict `stateDiagram-v2` & `flowchart LR|TD` parser + `%%` semantic directives |
| `src/frontends/json.ts` | Typed `EditorialSection` & `EditorialPage` JSON validator + legend inference |
| `src/formal/` | Adopted TLA+ (`everystate`) and Lean 4 analysis pipelines calling `src/core/editorial-svg.ts` |
| `examples/` | Sample `.mmd` and `.json` inputs verified in tests |
| `test/` | Geometric invariant tests, 40-graph property fuzz suite, parser, profile, and subprocess CLI E2E tests |

## Commands

```bash
mise run test                    # Run all unit, property fuzz, and CLI E2E tests
mise run check                   # Run tests + strict OKF validation
okf validate .okf --strict       # Validate knowledge bundle strictly
./bin/eleganchart --help         # CLI usage
```

## Rules

- Keep `src/core/` and `src/frontends/` free of third-party runtime dependencies (`erasableSyntaxOnly: true` for Node native TS execution).
- Every geometric or routing change must pass `test/editorial-svg.test.ts` (zero hairpins, zero node-pill overlaps, zero pill-to-unrelated-edge hits, 40 seeded fuzz graphs) plus Chrome visual inspection on complex outputs.
- Read `.okf/decisions/` before changing IR structure, parser scope, or formal integration boundaries.
