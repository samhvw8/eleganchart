# Agent guide: eleganchart

Programmatic editorial SVG and interactive HTML diagram engine (`Mermaid`, `JSON`, `TLA+`, and `Lean 4`) with zero runtime dependencies.

Project knowledge lives in `.okf/`. Update it in the same change as the code it describes, and run the validator.

## Layout

| Path | What it holds |
|------|---------------|
| `bin/eleganchart` | Portable CLI entrypoint (`Node >= 22.18 / 23.6+`, `Bun`, `Deno`) |
| `src/index.ts` | Public library exports (all 4 diagram families, parsers, profiles) |
| `src/cli.ts` | Unified CLI dispatcher (`render`, `mermaid`, `json`, `tla`, `lean`) |
| `src/core/editorial-svg.ts` | Deterministic Sugiyama graph layout, shared CSS theming, and `renderHtmlShell` |
| `src/core/sequence-svg.ts` | Sequence diagram layout engine (lifelines, messages, loop/alt/opt blocks) |
| `src/core/er-svg.ts` | ER & UML class card layout engine (PK/FK/methods, cardinality routing) |
| `src/core/timeline-svg.ts` | Timeline spine & architecture layer-stack layout engines |
| `src/core/profiles.ts` | Built-in profiles, 12 presets (with `bestFor`), `PresentationTarget`, and CSS tokens |
| `src/core/recommend.ts` | Measured layout recommender (`recommendGraphPresentation`, `recommendNonGraphPresentation`, `renderCompareHtml`) |
| `src/frontends/mermaid.ts` | Multi-family Mermaid parser (`stateDiagram-v2`, `flowchart`, `sequenceDiagram`, `erDiagram`, `classDiagram`, `timeline`) |
| `src/frontends/json.ts` | Typed JSON validator (`section`, `page`, `sequence`, `er`, `timeline`, `layers`) |
| `src/formal/` | TLA+ (`everystate`) and Lean 4 (`v4.34.1`) analysis & themed proof rendering |
| `examples/` | Sample `.mmd`, `.json`, and `examples/formal/` TLA+ / Lean 4 specs verified in tests |
| `test/` | Geometric invariant tests, 40-graph property fuzz suite, family renderers, live formal E2E, and CLI tests |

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
