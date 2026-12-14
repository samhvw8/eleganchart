---
type: Reference
title: Getting started — Eleganchart
description: CLI commands, input formats, built-in theme profiles, and library usage for eleganchart.
tags:
- getting-started
- cli
- library
status: stable
sources:
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-cli/src/main.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/lib.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/profiles.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/frontends/mermaid.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-core/src/frontends/json.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/crates/eleganchart-wasm/src/lib.rs
- resource: file:///Users/samhv/workspace/tools/eleganchart/scripts/verify.sh
- resource: file:///Users/samhv/workspace/tools/eleganchart/package.json
generated:
  by: manual:authoring
  at: '2026-12-12T21:35:00+07:00'
---

# Getting started

`eleganchart` renders 29 diagram families — layered graphs/statecharts/C4, Concept Atlas/Mindmaps, sequence diagrams, ER/UML class cards, timelines/layer stacks, Gantt schedules, Sankey flows, Quadrant matrices, Git graphs, Architecture Delta diffs, Swimlane flows, Packet bit-fields, XY/Pie charts, Systems & Strategy (Wardley Map, Event Modeling, Deployment Topology, PERT Network, Service Blueprint), Process & Governance (Fishbone, Traceability, Security Matrix, Kanban, Loop/Flywheel), Analytical Data Charts (Waterfall, Radar, Heatmap, Unit Grid, Treemap, Funnel/Pyramid), and formal verification artifacts (TLA+ via `everystate`, Lean 4 proof trees) — from Mermaid, typed JSON IR, Graphviz DOT, D2, PlantUML, and Excalidraw v2 JSON into deterministic editorial SVG, interactive HTML, Excalidraw v2 JSON, Drafft.ink v1 JSON (`.drafftink`), Draw.io XML, Unicode/ASCII terminal text, and native `resvg` PNG.

## CLI workflows

- `eleganchart presets [--json]` — Lists all 19 built-in presets (including SVG-only `live`, Concept Atlas `pattern`, Organic Ink `pattern-ink`, `terminal`, `graphite`, `editorial-cool`, and 1-focal-accent `editorial-focus`), 11 theme profiles, densities (`compact`, `balanced`, `spacious`), layouts (`auto`, `flow`, `bands`, `columns`, `atlas`, `organic`), edge styles (`rounded`, `sharp`, `curved`), motions (`off`, `hover`, `flow`), and presentation targets (`auto`, `report`, `slides`, `doc`, `print`, `wide`, `dark`).
- `eleganchart formats [name] [--json]` — Lists all 7 inputs, 29 families, 8 outputs, and 28 copy-paste starter example keys (or prints the raw starter source for `<name>` to stdout).
- `eleganchart recommend <file|-> [--from auto|mermaid|json|dot|d2|puml|excalidraw] [--target auto|report|slides|doc|print|wide|dark] [--direction LR|TD] [--json]` — Measures candidate renders (`flow`, `bands`, `columns`, `curved`, `circuit`) and prints scored recommendations with dimensions, structured `reason`/`tradeoff` tags, and exact `cliFlags`.
- `eleganchart compare <file|-> [--target ...] [--title TEXT] [--out picker.html]` — Generates a self-contained HTML variant selector (`All Variants Grid`, tabs, **Download Active SVG**, **Copy CLI**, **Fit Width** toggle).
- `eleganchart mermaid <file|-> [--format svg|html|excalidraw|drafftink|drawio|text|ascii|png] [--preset NAME] [--layout auto|flow|bands|columns|atlas|organic] [--edge-style rounded|sharp|curved] [--motion off|hover|flow] [--target ...] [--compare] [--theme auto|light|dark] [--profile NAME|<file.json>] [--density compact|balanced|spacious] [--direction LR|TD] [--title TEXT] [--out FILE]`
  - Supports `stateDiagram-v2`, `flowchart LR|TD` (`<-->`, `&`, `%% diff:`), `mindmap`, `patternmap [TD|LR]`, `sequenceDiagram`, `erDiagram`, `classDiagram`, `timeline`, `gantt`, `sankey-beta`/`sankey`, `quadrantChart`, `gitGraph`, `deltaDiagram`, `swimlane [LR|TD]`, `packet-beta`/`packet`, `xychart-beta`/`xychart`, `pie [showData]`, `wardleyMap`/`wardley`, `eventModel`, `deployment`, `pert`, `serviceBlueprint`, `ishikawa`/`fishbone`, `traceability`, `securityMatrix`, `kanban`, `flywheel`/`loopDiagram`, `waterfall`, `radarChart`, `heatmap`, `unitGrid`/`waffle`, `treemap`, and `funnel`/`pyramid`.
- `eleganchart json <file|-> ...`
  - Supports `kind`: `section` (default), `page`, `sequence`, `er`, `class`, `timeline`, `layers`, `gantt`, `sankey`, `quadrant`, `gitgraph`, `delta`, `swimlane`, `packet`, `xychart`, `pie`, `wardley`, `eventmodel`, `deployment`, `pert`, `blueprint`, `fishbone`, `traceability`, `matrix`, `kanban`, `loop`, `waterfall`, `radar`, `heatmap`, `unitgrid`, `treemap`, `funnel`, `pyramid`, and Excalidraw v2 JSON (`type: "excalidraw"`).
- `eleganchart render <file|-> [--from auto|mermaid|json|dot|d2|puml|excalidraw] [--format svg|html|excalidraw|drafftink|drawio|text|ascii|png] ...` *(auto-detects `.mmd`, `.json`, `.dot`/`.gv`, `.d2`, `.puml`, `.excalidraw`, or stdin syntax, and infers `drafftink` output when `-o *.drafftink` is given)*
- `eleganchart tla <Spec.tla> [--config FILE] [--view FILE] [--preset NAME] [--layout ...] [--edge-style ...] [--theme auto|light|dark] [--profile ...] [--density ...] [--out DIR]` *(evaluates `.view.json` v1/v2 expressions natively, auto-discovers `<Spec>.view.*` or infers groups/colors with zero config, invokes executable stdin/stdout JSON plugins, and falls back `node`/`bun`/`deno` for `.mjs`/`.js`)*
- `eleganchart lean <File.lean> <THEOREM> [--tactics] [--preset NAME] [--layout ...] [--edge-style ...] [--theme auto|light|dark] [--profile ...] [--density ...] [--out DIR]`
- `mise run verify [-- --list | --doctor | --fuzz]` *(standardized verification harness in [verify.sh](file:///Users/samhv/workspace/tools/eleganchart/scripts/verify.sh) checking all 10 chart families, `recommend`, `compare`, WASM Node ESM smoke checks, Lean 4 invariants in [EleganchartInvariants.lean](file:///Users/samhv/workspace/tools/eleganchart/formal/lean/EleganchartInvariants.lean), TLA+ [RenderPipeline.tla](file:///Users/samhv/workspace/tools/eleganchart/formal/tla/RenderPipeline.tla), and geometric invariants)*
- **Web Playground (`web/`)** — Interactive 43-plate studio featuring `Index ⌘K` fuzzy plate search modal, quick 3-dot preset swatch strip, Alabaster/Night studio toggle, live SVG drag/zoom, and client-side SVG / 2x Retina PNG / HTML export.

Note: `--preset` sets a coordinated `(profile, theme, density, layout, edgeStyle, motion)` tuple (with `--preset live` enabling SVG-only hover path trace + ambient dash flow), `--layout auto --target <audience>` runs the measured recommender, and explicit flags override individual fields.

## Supported Mermaid directives & C4 syntax

Comment lines inside `stateDiagram-v2` or `flowchart LR|TD` attach styling without extending Mermaid's parser complexity:

- `%% title: Checkout Flow`
- `%% phase: idle=tan:Referral, checkout=blue:Checkout`
- `%% shape: user=person, gw=hexagon, rail=external` *(supports `box`, `person`, `database`, `queue`, `diamond`, `hexagon`, `subroutine`, `circle`, `external`)*
- Bracket shorthands in `flowchart`: `[(db)]` (`database`), `([queue])` (`queue`), `{decision}` (`diamond`), `{{gw}}` (`hexagon`), `[[svc]]` (`subroutine`), `((fsm))` (`circle`).
- Nested `subgraph parent [L1] ... subgraph child [L2] ... end end` blocks automatically emit `" / "`-delimited hierarchical zone paths rendered as nested `L1`/`L2`/`L3` C4 boundary envelopes.
- `%% tone: errNode=focal, warnNode=warn`
- `%% tag: reject=GATE` and `%% badge: posted=R1|R2`
- `%% start: idle` and `%% end: settled, failed`

See [architecture](architecture.md) for how layout families share CSS-variable theming, [roadmap](roadmap.md) for shipped vs. Phase 4 scope, [Decision 001](decisions/001-option2-all-in-one.md) for why frontends converge on one IR package, and [Decision 004](decisions/004-multi-registry-and-web-playground.md) for crates.io, npm, PyPI, and `web/` playground distribution.
