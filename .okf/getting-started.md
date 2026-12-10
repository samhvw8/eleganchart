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
  at: '2026-12-10T10:14:00+07:00'
---

# Getting started

`eleganchart` renders four diagram families — layered graphs/statecharts (with 9 C4/flowchart node shapes and multi-level nested boundary frames), sequence diagrams, ER/UML class cards, and timelines/layer stacks — plus formal verification artifacts (TLA+ via `everystate`, Lean 4 proof trees) into deterministic editorial SVGs and interactive HTML pages with zero runtime dependencies.

## CLI workflows

- `eleganchart mermaid <file|-> [--format svg|html] [--theme auto|light|dark] [--profile default|editorial-warm|blueprint|<file.json>] [--direction LR|TD] [--title TEXT] [--out FILE]`
  - Supports `stateDiagram-v2`, `flowchart LR|TD`, `sequenceDiagram`, `erDiagram`, `classDiagram`, and `timeline`.
- `eleganchart json <file|-> [--format svg|html] [--theme auto|light|dark] [--profile ...] [--out FILE]`
  - Supports `kind`: `section` (default), `page`, `sequence`, `er`, `timeline`, and `layers`.
- `eleganchart render <file|-> ...` *(auto-detects `.mmd` or `.json` by extension or stdin content)*
- `eleganchart tla <Spec.tla> [--config FILE] [--view FILE] [--theme auto|light|dark] [--profile ...] [--out DIR]`
- `eleganchart lean <File.lean> <THEOREM> [--view FILE] [--tactics] [--theme auto|light|dark] [--profile ...] [--out DIR]`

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
