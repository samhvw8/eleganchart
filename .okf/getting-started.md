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
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/cli.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/index.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/core/profiles.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/mermaid.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/src/frontends/json.ts
- resource: file:///Users/samhv/workspace/tools/eleganchart/package.json
generated:
  by: manual:authoring
  at: '2026-12-11T23:00:00+07:00'
---

# Getting started

`eleganchart` renders four diagram families — layered graphs/statecharts (with 9 C4/flowchart node shapes and multi-level nested boundary frames), sequence diagrams, ER/UML class cards, and timelines/layer stacks — plus formal verification artifacts (TLA+ via `everystate`, Lean 4 proof trees) into deterministic editorial SVGs and interactive HTML pages with zero runtime dependencies.

## CLI workflows

- `eleganchart presets [--json]` — Lists all 15 built-in presets (including SVG-only `live`, Concept Atlas `pattern`, and Organic Ink `pattern-ink`), 8 theme profiles, `layoutGuides` (`auto`, `flow`, `bands`, `columns`, `atlas`, `organic`), `edgeStyleGuides` (`rounded`, `sharp`, `curved`), `motionGuides` (`off`, `hover`, `flow`), and presentation targets (`auto`, `report`, `slides`, `doc`, `print`, `wide`, `dark`).
- `eleganchart recommend <file|-> [--from auto|mermaid|json] [--target auto|report|slides|doc|print|wide|dark] [--direction LR|TD] [--json]` — Measures candidate renders (`flow`, `bands`, `columns`, `curved`, `circuit`) and prints scored recommendations with dimensions, `reason`, `tradeoff`, and exact `cliFlags`.
- `eleganchart compare <file|-> [--target ...] [--title TEXT] [--out picker.html]` — Generates a self-contained HTML variant selector (`All Variants Grid`, tabs, **Download Active SVG**, **Copy CLI**, **Fit Width** toggle).
- `eleganchart mermaid <file|-> [--format svg|html|excalidraw] [--preset NAME] [--layout auto|flow|bands|columns|atlas|organic] [--edge-style rounded|sharp|curved] [--motion off|hover|flow] [--target ...] [--compare] [--theme auto|light|dark] [--profile NAME|<file.json>] [--density compact|balanced|spacious] [--direction LR|TD] [--title TEXT] [--out FILE]`
  - Supports `stateDiagram-v2`, `flowchart LR|TD` (including `<-->` bidirectional arrows and `&` fan-out groups), `mindmap` (with YAML frontmatter `colorBy: depth` and graph expansion via inline cross-links + `(id)` pointer refs), `patternmap [TD|LR]` (stratified `--- Stratum ---` DAGs and numbered `#N` / `(N)` pattern-language semi-lattices with `<->` bidirectional edges), `sequenceDiagram`, `erDiagram`, `classDiagram`, and `timeline`.
- `eleganchart json <file|-> [--format svg|html|excalidraw] [--preset NAME] [--layout auto|flow|bands|columns|atlas|organic] [--edge-style rounded|sharp|curved] [--motion off|hover|flow] [--target ...] [--compare] [--theme auto|light|dark] [--profile ...] [--density compact|balanced|spacious] [--out FILE]`
  - Supports `kind`: `section` (default), `page`, `sequence`, `er`, `timeline`, and `layers`.
- `eleganchart render <file|-> ...` *(auto-detects `.mmd` or `.json` by extension or stdin content)*
- `eleganchart tla <Spec.tla> [--config FILE] [--view FILE] [--preset NAME] [--layout ...] [--edge-style ...] [--theme auto|light|dark] [--profile ...] [--density ...] [--out DIR]`
- `eleganchart lean <File.lean> <THEOREM> [--view FILE] [--tactics] [--preset NAME] [--layout ...] [--edge-style ...] [--theme auto|light|dark] [--profile ...] [--density ...] [--out DIR]`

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

See [architecture](architecture.md) for how layout families share CSS-variable theming, [roadmap](roadmap.md) for shipped vs. Phase 4 scope, and [Decision 001](decisions/001-option2-all-in-one.md) for why frontends converge on one IR package.
