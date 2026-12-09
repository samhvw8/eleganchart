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
- resource: file:///Users/samhv/workspace/tools/eleganchart/package.json
generated:
  by: manual:authoring
  at: '2026-12-09T23:02:00+07:00'
---

# Getting started

`eleganchart` renders directed graphs, state machines, flowcharts, and formal verification artifacts (TLA+ via `everystate`, Lean 4 proof trees) into deterministic editorial SVGs and interactive HTML pages with zero external rendering dependencies.

## CLI workflows

- `eleganchart mermaid <file|-> [--format svg|html] [--theme auto|light|dark] [--profile default|editorial-warm|blueprint|<file.json>] [--out FILE]`
- `eleganchart json <file|-> [--format svg|html] [--theme auto|light|dark] [--profile ...] [--out FILE]`
- `eleganchart render <file|-> ...` *(auto-detects `.mmd`, `.json`, `.tla`, `.lean`, or stdin content)*
- `eleganchart tla <Spec.tla> [--config FILE] [--view FILE] [--out DIR]`
- `eleganchart lean <File.lean> <THEOREM> [--view FILE] [--tactics] [--out DIR]`

## Supported Mermaid directives

Comment lines inside `stateDiagram-v2` or `flowchart LR|TD` attach styling without extending Mermaid's parser complexity:

- `%% title: Checkout Flow`
- `%% phase: idle=tan:Referral, checkout=blue:Checkout`
- `%% tone: errNode=focal, warnNode=warn`
- `%% tag: reject=GATE` and `%% badge: posted=R1|R2`
- `%% start: idle` and `%% end: settled, failed`

See [architecture](architecture.md) for how inputs map into the shared renderer and [Decision 001](decisions/001-option2-all-in-one.md) for why frontends converge on one IR.
