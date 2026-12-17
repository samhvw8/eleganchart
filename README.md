# eleganchart

**Turn Mermaid, JSON IR, D2, Graphviz DOT, and PlantUML specs into collision-free, publication-grade SVGs and interactive HTML diagrams—in your browser, terminal, Node, or Python.**

[**Open the Live Workbench →**](https://samhvw8.github.io/eleganchart/) · [Quick Start](#30-second-quick-start) · [Formats & Presets](#supported-formats--presets) · [Verification](#verified-in-rust-lean-4-and-tla)

![Alexander Pattern Language Semi-Lattice rendered with eleganchart Concept Atlas](docs/assets/concept-atlas.png)
*Figure 1 — Pattern Language Semi-Lattice (`examples/pattern-alexander.mmd`) rendered with `--preset pattern --layout atlas --theme light`.*

---

## Why Engineers Switch to eleganchart

Default diagram renderers break down as soon as a real architecture diagram grows past ten boxes: labels collide, edges stab through sibling nodes, and fixing a syntax typo mid-edit wipes out the canvas.

**eleganchart** replaces ad-hoc browser layout with a deterministic Rust + WebAssembly engine designed for systems architecture:

- **Zero-piercing orthogonal routing**: Dedicated outer-face concentric highways, color-coded schematic buses, opposing-port straight alignment, and de-conflicted edge label pills.
- **Nested C4 envelopes without double gutters**: Multi-level `L1 / L2 / L3` containers pack cleanly inside 2D rank-interval tracks instead of inflating margins exponentially.
- **Resilient live editing**: `render_resilient` recovers partial valid diagrams while flagging exact line/column diagnostics, and `IncrementalSession` caches unchanged renders inside a dedicated Web Worker.
- **Interactive workbench export**: Pan, zoom, and drag SVG nodes directly in the browser, toggle between `SVG Plate` and `HTML Standalone`, drag clean SVG/HTML chips out, or share full diagram state in the URL hash.

| Benchmark / Check | Measured Result | Verified Source |
|---|---|---|
| 300–400 node layered layout & routing | **6,984 ms → 506.2 ms** (`13.80×` speedup) | [`.okf/log.md`](.okf/log.md) |
| `wide300-bands` node piercings | **89 → 0** node piercings | [`.okf/log.md`](.okf/log.md) |
| Core geometry invariants (Lean 4) | **23 axiom-free theorems** (`0 sorry`) | [`EleganchartInvariants.lean`](formal/lean/EleganchartInvariants.lean) |
| Pipeline & spatial cache safety (TLA+) | **2 TLC-checked models** (`470` states / `1,307` steps cached) | [`formal/tla/`](formal/tla) |
| End-to-end verification matrix | **32 verified feature gates** (CLI, WASM, PNG, Formal) | [`scripts/verify.sh`](scripts/verify.sh) |

---

## Multi-Family Specimen Gallery

![C4 Levels 1, 2, and 3 E-Commerce Architecture rendered with eleganchart](docs/assets/c4-fintech.png)
*Figure 2 — Multi-section C4 System Context, Container, and Component views rendered from structured JSON IR (`--preset c4 --layout flow`).*

![Order Saga State Machine rendered with eleganchart](docs/assets/order-saga.png)
*Figure 3 — Distributed Order Saga statechart rendered with `--preset formal`, routing compensation arcs cleanly onto outer color-coded lanes.*

---

## 30-Second Quick Start

### 1. Browser Workbench (Zero Install)

Open [**samhvw8.github.io/eleganchart**](https://samhvw8.github.io/eleganchart/) to browse 43 built-in plates (`01 ATLAS` through `43 DSL`), drop `.mmd`, `.json`, `.d2`, `.dot`, `.puml`, or `.excalidraw` files onto the editor, tweak presets/layouts in real time, drag SVG nodes with live edge tracking, and export SVG, 2× PNG, or standalone HTML with Alabaster and Night drafting modes.

### 2. JavaScript / TypeScript (`npm`)

```bash
npm install eleganchart
```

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

Included Node WASM CLI:

```bash
npx eleganchart render examples/checkout.mmd --preset live --out checkout.svg
```

### 3. Python (`PyPI` via PyO3)

```bash
pip install eleganchart
```

```python
import eleganchart

svg = eleganchart.render_svg("flowchart LR\n  Client --> Gateway --> Ledger\n", preset="c4")
res = eleganchart.render_resilient("flowchart LR\n  Client --> Gateway\n  Gateway -->")
print(res.recovered, res.diagnostics)
```

### 4. Native Rust CLI & Formal Tools

```bash
mise use -g github:samhvw8/eleganchart
# or via cargo:
cargo install eleganchart-cli
cargo add eleganchart-core
```

```bash
# Auto-detect input (.mmd, .json, .d2, .dot, .puml, .excalidraw)
eleganchart render examples/extreme/c4-ecommerce-levels.json --preset c4 --format png --out c4.png
eleganchart render examples/complex/order-saga-state.mmd --preset formal --out saga.svg

# Score layout variants or generate an interactive HTML comparison picker
eleganchart recommend examples/complex/order-saga-state.mmd --target doc --json
eleganchart compare examples/extreme/c4-fintech-mega.mmd --target report --out picker.html

# TLA+ statecharts & Lean 4 proof trees
eleganchart tla examples/formal/TrafficLight.tla \
  --config examples/formal/TrafficLight.cfg \
  --view examples/formal/traffic-view.json \
  --profile editorial-warm --theme dark --out traffic-chart

eleganchart lean examples/formal/lean-demo/ComplexProof.lean \
  EleganchartComplex.list_rev_roundtrip \
  --tactics --profile blueprint --theme dark --out lean-proof
```

### 5. Agent Skill (Claude Code, Codex, AGY, omp, opencode, pi)

```bash
ccp install samhvw8/eleganchart skills/eleganchart --link .
```

---

## Supported Formats & Presets

### Inputs, Families & Outputs

| Dimension | Supported Targets |
|---|---|
| **Input Syntax (`--from`)** | Mermaid (`flowchart`, `stateDiagram-v2`, `mindmap`, `patternmap`, `sequenceDiagram`, `erDiagram`, `classDiagram`, `timeline`, `gantt`, `sankey-beta`, `quadrantChart`, `gitGraph`, `swimlane`, `packet`, `xychart`, `pie`), Typed JSON IR (`15` families), D2, Graphviz DOT, PlantUML, Excalidraw v2 |
| **Output Format (`--format`)** | `svg`, `html` (standalone inspector), `png` (native `resvg`), `excalidraw`, `drafftink` (`.drafftink` v1 JSON), `drawio` (`<mxfile>` XML), `text` / `ascii` |
| **Placement (`--layout`)** | `auto`, `flow`, `bands`, `columns`, `atlas`, `organic` |
| **Edges & Motion** | Edges: `rounded`, `sharp`, `curved` · SVG motion: `off`, `hover`, `flow` |

### Presets & Theme Profiles

- **15 Presets (`--preset`)**: `c4`, `c4-dark`, `compact`, `report`, `slides`, `print`, `formal`, `executive`, `neon`, `spec-bands`, `spec-columns`, `circuit`, `live`, `pattern`, `pattern-ink`
- **8 Theme Profiles (`--profile`)**: `default`, `editorial-warm`, `blueprint`, `c4-classic`, `paper-mono`, `nord-frost`, `forest-sage`, `midnight-neon` *(plus custom JSON profile files)*

---

## Verified in Rust, Lean 4, and TLA+

Eleganchart ships with machine-checked layout invariants and end-to-end artifact verification:

```bash
cargo test --workspace            # Rust unit, geometric invariant, formal & CLI E2E suites
node --test js/test.mjs           # npm SDK, resilient recovery, IncrementalSession & Node CLI
npm run build:wasm                # Rebuild optimized WebAssembly bundle into pkg/
npm --prefix web run dev          # Launch local web workbench on http://localhost:5173
./scripts/verify.sh               # Run all 32 feature gates, WASM smoke, Lean 4 & TLC TLA+ proofs
```

> The pre-cutover TypeScript implementation is archived on branch `archive/ts-oracle`.
> Workbench tokens and visual architecture are documented in [`DESIGN.md`](DESIGN.md) and [`PRODUCT.md`](PRODUCT.md).

---

[**Try eleganchart in the Live Workbench →**](https://samhvw8.github.io/eleganchart/) · Licensed under MIT.
