# eleganchart

Programmatic editorial SVG, interactive HTML, Excalidraw, Draw.io, Drafft.ink, and formal verification (`TLA+` / `Lean 4`) diagram engine written in Rust, with native CLI binaries, Python (`PyO3`) bindings, an ergonomic npm/WebAssembly SDK, and an incremental browser workbench.

- **Web Playground:** <https://samhvw8.github.io/eleganchart/>
- **Repository:** <https://github.com/samhvw8/eleganchart>
- **License:** MIT

> The pre-cutover TypeScript oracle is preserved on branch `archive/ts-oracle`.

## Highlights

- **15 diagram families**:
  1. **Layered Graphs, Statecharts & Multi-Level C4**: `stateDiagram-v2`, `flowchart LR|TD` (`<-->`, `&`), JSON `section` / `page`, 9 node shapes, and nested L1/L2/L3 boundary envelopes packed in 2D rank-interval tracks.
  2. **Concept Atlas, Pattern Languages & Mindmaps**: `patternmap [TD|LR]` and `mindmap` with domain-colored trees, semi-lattices (`atlas`), and Organic Ink curves (`organic`).
  3. **Sequence, ER & UML Class Diagrams**: `sequenceDiagram`, `erDiagram`, `classDiagram`, and typed JSON variants.
  4. **Timelines, Layer Stacks & Gantt Schedules**: staggered milestone spines, stratified architectural bands, and orthogonal `after` dependency chains.
  5. **Sankey, Quadrant, GitGraph, Delta, Swimlane, Packet & XY/Pie**: proportional Bezier flows, collision-free quadrants, branch rails, architecture diff badges, swimlanes, bit-fields, bar/line/pie charts.
  6. **Additional Importers & Emitters**: Graphviz `DOT`, `D2`, `PlantUML`, `Excalidraw v2` import/export, `Drafft.ink v1`, `Draw.io` XML, Unicode/ASCII text, and native `resvg` PNG.
  7. **Formal Verification**: TLA+ (`everystate`) model-checked statecharts and Lean 4 (`v4.34.1`) theorem proof trees & lemma graphs.
- **Resilient Live Editing & Incremental Caching**: `render_resilient` recovers partial diagrams from mid-typing incomplete lines (reporting exact line/column diagnostics) and `IncrementalSession` caches parsed documents and SVG/HTML outputs across unchanged edits and format toggles.
- **Interactive Web Playground (`web/`)**: Vite + TypeScript + Web Worker WASM studio supporting file drag-and-drop import, direct SVG node drag-and-drop repositioning with non-destructive overrides, live HTML iframe preview, draggable SVG/HTML export chips, URL hash state sharing, and Paper/Dark studio themes.

## Install

### Rust CLI & Crates

```bash
cargo install eleganchart-cli
cargo add eleganchart-core
```

### JavaScript / TypeScript (`npm`)

```bash
npm install eleganchart
```

```js
import { createIncrementalRenderer, renderHtml, renderResilient, renderSvg } from "eleganchart";

const svg = await renderSvg("flowchart LR\n  Client --> Gateway --> Ledger\n", {
  preset: "c4",
  edgeStyle: "rounded",
});

const html = await renderHtml("flowchart LR\n  Client --> Gateway\n", { motion: "hover" });

const session = await createIncrementalRenderer();
const first = await session.render("flowchart LR\n  A --> B\n  B -->", { format: "svg" });
// first.recovered === true, first.diagnostics contains line 3 warning
session.dispose();
```

Included Node WASM CLI:

```bash
npx eleganchart render examples/checkout.mmd --preset live --out checkout.svg
```

### Python (`PyPI` via PyO3)

```bash
pip install eleganchart
```

```python
import eleganchart

svg = eleganchart.render_svg("flowchart LR\n  Client --> Gateway --> Ledger\n", preset="c4")
res = eleganchart.render_resilient("flowchart LR\n  Client --> Gateway\n  Gateway -->")
print(res.recovered, res.diagnostics)
```

## Quick start (CLI & Formal)

```bash
# Render across families & presets
eleganchart presets
eleganchart render examples/extreme/c4-fintech-mega.mmd --preset circuit --out c4-circuit.svg
eleganchart render examples/complex/order-saga-state.mmd --preset live --out order-live.svg
eleganchart recommend examples/extreme/c4-fintech-mega.mmd --target doc --json
eleganchart compare examples/extreme/c4-fintech-mega.mmd --target report --out picker.html

# TLA+ and Lean 4 formal pipelines
eleganchart tla examples/formal/TrafficLight.tla \
  --config examples/formal/TrafficLight.cfg \
  --view examples/formal/traffic-view.json \
  --profile editorial-warm --theme dark --out traffic-chart

eleganchart lean examples/formal/lean-demo/ComplexProof.lean \
  EleganchartComplex.list_rev_roundtrip \
  --tactics --profile blueprint --theme dark --out lean-proof
```

## Development & Verification

```bash
cargo test --workspace            # Rust unit, geometric invariant, formal & CLI E2E suites
npm run build:wasm                # Build optimized WebAssembly into pkg/
node --test js/test.mjs           # Test npm SDK, resilient recovery, IncrementalSession & Node CLI
npm --prefix web run dev          # Start Mermaid-Live-style playground on http://localhost:4173
mise run verify                   # Standardized 32-feature verification harness + Lean 4 + TLA+
```
