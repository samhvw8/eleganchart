<div align="center">

<h1>eleganchart</h1>

<p>
  <strong>Render Mermaid, JSON IR, D2, Graphviz DOT, PlantUML, Excalidraw, TLA+, and Lean 4 into collision-free SVG, PNG, and interactive HTML across browser, terminal, Node, Python, and Rust.</strong>
</p>

<p>
  <a href="https://github.com/samhvw8/eleganchart/releases"><img src="https://img.shields.io/github/v/release/samhvw8/eleganchart?style=flat-square&label=release&color=1f2937" alt="GitHub Release" /></a>
  <a href="https://www.npmjs.com/package/eleganchart"><img src="https://img.shields.io/npm/v/eleganchart?style=flat-square&label=npm&color=cb3837" alt="npm version" /></a>
  <a href="https://pypi.org/project/eleganchart/"><img src="https://img.shields.io/pypi/v/eleganchart?style=flat-square&label=PyPI&color=3775a9" alt="PyPI version" /></a>
  <a href="https://crates.io/crates/eleganchart-cli"><img src="https://img.shields.io/crates/v/eleganchart-cli?style=flat-square&label=crates.io&color=d97706" alt="crates.io version" /></a>
  <a href="https://github.com/samhvw8/eleganchart/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/samhvw8/eleganchart/ci.yml?branch=main&style=flat-square&label=CI" alt="CI Status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-4b5563?style=flat-square" alt="MIT License" /></a>
</p>

<p>
  <strong><a href="https://samhvw8.github.io/eleganchart/">Open the Live Workbench &rarr;</a></strong>
  &nbsp;&middot;&nbsp;
  <a href="#specimen-gallery">Specimen Gallery</a>
  &nbsp;&middot;&nbsp;
  <a href="#30-second-quick-start">Quick Start</a>
  &nbsp;&middot;&nbsp;
  <a href="#format-and-style-catalog">Formats &amp; Presets</a>
  &nbsp;&middot;&nbsp;
  <a href="#verification-and-development">Verification</a>
</p>

<br />

<img src="https://raw.githubusercontent.com/samhvw8/eleganchart/main/docs/assets/c4-fintech.png" alt="C4 Levels 1, 2, and 3 E-Commerce Architecture rendered with eleganchart" width="100%" />

<p><em>C4 System Context, Container, and Component views rendered from JSON IR (<code>eleganchart render examples/extreme/c4-ecommerce-levels.json --preset c4 --layout flow</code>).</em></p>

</div>

---

## Specimen Gallery

From dark engineering blueprints to strategy maps and financial bridges, one engine switches layout and theme presets without hand-tuning coordinates.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="https://raw.githubusercontent.com/samhvw8/eleganchart/main/docs/assets/wardley-focus.png" alt="Cloud Platform Wardley Value-Chain Map in editorial-focus preset" width="100%" />
      <p><strong>Wardley Value-Chain Map</strong> (<code>editorial-focus</code>)<br /><code>eleganchart formats wardley | eleganchart render - --preset editorial-focus --out wardley.svg</code></p>
    </td>
    <td width="50%" valign="top">
      <img src="https://raw.githubusercontent.com/samhvw8/eleganchart/main/docs/assets/waterfall-cool.png" alt="Annual Recurring Revenue Waterfall Bridge in editorial-cool preset" width="100%" />
      <p><strong>ARR Waterfall Bridge</strong> (<code>editorial-cool</code>)<br /><code>eleganchart formats waterfall | eleganchart render - --preset editorial-cool --out waterfall.svg</code></p>
    </td>
  </tr>
</table>

<p align="center">
  <img src="https://raw.githubusercontent.com/samhvw8/eleganchart/main/docs/assets/deployment-terminal.png" alt="Deployment topology with AWS VPC, Edge Cluster, replicas, ports, and Postgres tier in terminal preset" width="100%" /><br />
  <em>Deployment Topology (<code>terminal</code>) &nbsp;|&nbsp; <code>eleganchart formats deployment | eleganchart render - --preset terminal --out deploy.svg</code></em>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/samhvw8/eleganchart/main/docs/assets/order-saga.png" alt="Distributed Order Saga statechart with color-coded outer compensation lanes" width="100%" /><br />
  <em>Distributed Order Saga Statechart (<code>formal</code>) &nbsp;|&nbsp; <code>eleganchart render examples/complex/order-saga-state.mmd --preset formal --out saga.svg</code></em>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/samhvw8/eleganchart/main/docs/assets/concept-atlas.png" alt="Alexander Pattern Language Semi-Lattice rendered with Concept Atlas preset" width="840" /><br />
  <em>Alexander Pattern Language Semi-Lattice (<code>pattern</code> + <code>atlas</code>) &nbsp;|&nbsp; <code>eleganchart render examples/pattern-alexander.mmd --preset pattern --layout atlas --theme light --out atlas.svg</code></em>
</p>

---

## Why Engineers Switch to eleganchart

Default diagram tools break down once a real specification grows past ten boxes: edge labels collide, connectors stab through sibling containers, and a syntax typo mid-edit blanks the canvas.

**eleganchart** replaces ad-hoc browser layout with a deterministic Rust + WebAssembly engine built for systems work:

- **Zero-piercing orthogonal routing**: Outer-face concentric highways, color-coded schematic buses, opposing-port alignment, and de-conflicted edge label pills keep dense graphs readable.
- **Nested C4 envelopes without double gutters**: Multi-level `L1 / L2 / L3` boundaries pack inside 2D rank-interval tracks instead of inflating margins at each nesting layer.
- **Resilient live editing**: `render_resilient` recovers partial valid diagrams alongside exact line/column diagnostics, while `IncrementalSession` caches unchanged frames in a dedicated Web Worker.
- **Interactive workbench and portable exports**: Drag SVG nodes with live connector tracking, switch between `SVG Plate` and `HTML Standalone`, drag clean SVG or HTML chips out, or share full state in the URL hash.

| Benchmark or Proof | Measured Result | Verified Source |
|---|---|---|
| 300-400 node layered layout & routing | **6,984 ms &rarr; 506.2 ms** (`13.80x` speedup) | [`.okf/log.md`](.okf/log.md) |
| `wide300-bands` node piercings | **89 &rarr; 0** node piercings | [`.okf/log.md`](.okf/log.md) |
| Core geometry invariants (Lean 4) | **23 axiom-free theorems** (`0 sorry`) | [`EleganchartInvariants.lean`](formal/lean/EleganchartInvariants.lean) |
| Pipeline & spatial cache safety (TLA+) | **2 TLC-checked models** (`470` states / `1,307` steps cached) | [`formal/tla/`](formal/tla) |
| End-to-end verification matrix | **32 verified feature gates** (CLI, WASM, PNG, Formal) | [`scripts/verify.sh`](scripts/verify.sh) |

---

## 30-Second Quick Start

Pick the runtime that fits your workflow:

| Channel | Install or Open | Best For |
|---|---|---|
| **Browser Workbench** | [samhvw8.github.io/eleganchart](https://samhvw8.github.io/eleganchart/) | Zero install, `43` built-in plates, node dragging, SVG/PNG/HTML export |
| **mise (recommended CLI)** | `mise use -g github:samhvw8/eleganchart` | Fast native binary + `tla` / `lean` formal tools |
| **Node / TypeScript (`npm`)** | `npm install eleganchart` | WASM SDK (`renderSvg`, `IncrementalSession`) + `npx eleganchart` |
| **Python (`PyPI`)** | `pip install eleganchart` | Native PyO3 bindings (`render_svg`, `render_resilient`) |
| **Rust (`crates.io`)** | `cargo install eleganchart-cli` / `cargo add eleganchart-core` | Native CLI binary or embedding the Rust layout engine |
| **Agent Skill (`ccp`)** | `ccp install samhvw8/eleganchart skills/eleganchart --link .` | Diagram generation inside Claude Code, Codex, AGY, omp, opencode, and pi |

### JavaScript / TypeScript (`npm`)

```js
import { createIncrementalRenderer, renderHtml, renderSvg } from "eleganchart";

const svg = await renderSvg("flowchart LR\n  Client --> Gateway --> Ledger\n", {
  preset: "c4",
  layout: "flow",
  edgeStyle: "rounded",
});

const html = await renderHtml("flowchart LR\n  Client --> Gateway\n", { motion: "hover" });

const session = await createIncrementalRenderer();
const partial = await session.render("flowchart LR\n  A --> B\n  B -->", { format: "svg" });
// partial.recovered === true, partial.diagnostics pinpoints the incomplete line
session.dispose();
```

Run the bundled Node WASM CLI directly:

```bash
npx eleganchart render examples/checkout.mmd --preset live --out checkout.svg
```

### Python (`PyPI`)

```python
import eleganchart

svg = eleganchart.render_svg("flowchart LR\n  Client --> Gateway --> Ledger\n", preset="c4")
res = eleganchart.render_resilient("flowchart LR\n  Client --> Gateway\n  Gateway -->")
print(res.recovered, res.diagnostics)
```

### Native CLI & Formal Pipelines

```bash
# Print any starter template and pipe straight into render
eleganchart formats
eleganchart formats delta | eleganchart render - --out delta.svg
eleganchart formats deployment | eleganchart render - --preset terminal --format png --out deploy.png

# Auto-detect input (.mmd, .json, .d2, .dot, .puml, .excalidraw)
eleganchart render examples/extreme/c4-ecommerce-levels.json --preset c4 --format png --out c4.png
eleganchart render examples/complex/order-saga-state.mmd --preset formal --out saga.svg

# Score layout candidates or emit an interactive HTML variant picker
eleganchart recommend examples/complex/order-saga-state.mmd --target doc --json
eleganchart compare examples/extreme/c4-fintech-mega.mmd --target report --out picker.html

# Check TLA+ specs into statecharts & render Lean 4 proof trees
eleganchart tla examples/formal/TrafficLight.tla \
  --config examples/formal/TrafficLight.cfg \
  --view examples/formal/traffic-view.json \
  --profile editorial-warm --theme dark --out traffic-chart

eleganchart lean examples/formal/lean-demo/ComplexProof.lean \
  EleganchartComplex.list_rev_roundtrip \
  --tactics --profile blueprint --theme dark --out lean-proof
```

---

## Format and Style Catalog

### Inputs, Families, and Outputs (`v0.2.1`)

| Dimension | Supported Values |
|---|---|
| **7 Inputs (`--from`)** | `auto`, `mermaid`, `json`, `dot`, `d2`, `puml`, `excalidraw` *(plus `tla` and `lean` formal subcommands)* |
| **8 Outputs (`--format`)** | `svg`, `html` *(standalone inspector)*, `png` *(native `resvg`)*, `excalidraw`, `drafftink` *(`.drafftink` v1 JSON)*, `drawio` *(`<mxfile>` XML)*, `text`, `ascii` |
| **Graph / C4 / State** | `flowchart`, `stateDiagram-v2`, `patternmap`, `mindmap` *(+ JSON `section`, `page`)* |
| **Systems & Architecture** | `wardleyMap`, `eventModel`, `deployment`, `pert`, `serviceBlueprint` |
| **Specs & Process** | `sequenceDiagram`, `erDiagram`, `classDiagram`, `swimlane`, `deltaDiagram` / `%% diff:`, `fishbone`, `traceability`, `securityMatrix`, `kanban` / `storyMap`, `loop` / `flywheel` |
| **Planning & Charts** | `timeline`, `layers` *(JSON)*, `gantt`, `sankey-beta`, `quadrantChart`, `gitGraph`, `packet-beta`, `xychart-beta`, `pie`, `waterfall`, `radarChart`, `heatmap`, `unitGrid`, `treemap`, `funnel` / `pyramid` |
| **Placement, Edges & Motion** | `--layout`: `auto`, `flow`, `bands`, `columns`, `atlas`, `organic` &middot; `--edge-style`: `rounded`, `sharp`, `curved` &middot; `--motion`: `off`, `hover`, `flow` |

<details>
<summary><strong>All 19 presets, 11 theme profiles, and 28 starter keys</strong> (expand for exact flags)</summary>

- **19 Presets (`--preset`)**: `c4`, `c4-dark`, `compact`, `report`, `slides`, `print`, `formal`, `executive`, `neon`, `spec-bands`, `spec-columns`, `circuit`, `live`, `pattern`, `pattern-ink`, `terminal`, `graphite`, `editorial-cool`, `editorial-focus`
- **11 Built-in Theme Profiles (`--profile`)**: `default`, `editorial-warm`, `blueprint`, `c4-classic`, `paper-mono`, `nord-frost`, `forest-sage`, `midnight-neon`, `terminal`, `graphite`, `editorial-cool` *(also accepts a path to a custom JSON profile file)*
- **28 Copy-Paste Starter Keys (`eleganchart formats <key>`)**: `patternmap`, `delta`, `delta-diff`, `delta-json`, `swimlane`, `packet`, `xychart`, `pie`, `mindmap`, `d2`, `dot`, `puml`, `wardley`, `eventmodel`, `deployment`, `pert`, `blueprint`, `fishbone`, `traceability`, `matrix`, `kanban`, `loop`, `waterfall`, `radar`, `heatmap`, `unitgrid`, `treemap`, `funnel`

</details>

---

## Verification and Development

```bash
cargo test --workspace            # Rust unit, geometric invariant, formal & CLI E2E suites
node --test js/test.mjs           # npm SDK, resilient recovery, IncrementalSession & Node CLI
npm run build:wasm                # Rebuild optimized WebAssembly bundle into pkg/
npm --prefix web run dev          # Launch local web workbench on http://localhost:5173
./scripts/verify.sh               # Run all 32 feature gates, WASM smoke, Lean 4 & TLC TLA+ proofs
```

> The pre-cutover TypeScript implementation lives on branch `archive/ts-oracle`.
> Workbench tokens and architecture notes live in [`DESIGN.md`](DESIGN.md) and [`PRODUCT.md`](PRODUCT.md).

---

<div align="center">
  <p><strong><a href="https://samhvw8.github.io/eleganchart/">Try eleganchart in the Live Workbench &rarr;</a></strong></p>
  <p>Licensed under the <a href="LICENSE">MIT License</a>.</p>
</div>
