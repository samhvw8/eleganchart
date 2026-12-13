# eleganchart

Programmatic editorial SVG, interactive HTML, and Excalidraw v2 diagram engine for **Mermaid**, **typed JSON**, **TLA+** (`everystate`), and **Lean 4** — built in Rust and compiled to a native CLI plus a standalone WebAssembly library (`pkg/`).

> The pre-cutover TypeScript oracle is preserved on branch `archive/ts-oracle`.

## Highlights

- **Ten diagram families**:
  1. **Layered Graphs, Statecharts & Multi-Level C4**: `stateDiagram-v2`, `flowchart LR|TD` (`<-->`, `&`), JSON `section` / `page`, 9 node shapes, and nested L1/L2/L3 boundary envelopes packed in 2D rank-interval tracks.
  2. **Concept Atlas, Pattern Languages & Mindmaps**: `patternmap [TD|LR]` and `mindmap` with domain-colored trees, semi-lattices (`atlas`), and Organic Ink curves (`organic`).
  3. **Sequence Diagrams**: `sequenceDiagram`, JSON `sequence` (actors, lifelines, sync/dashed/async/destroy arrows, `loop`/`alt`/`opt`/`par`/`critical`/`break` blocks, `autonumber`).
  4. **ER & UML Class Cards**: `erDiagram`, `classDiagram`, JSON `er` (`PK`/`FK`/`UK` fields, methods, crow's-foot & UML cardinality edges).
  5. **Timelines & Layer Stacks**: `timeline`, JSON `timeline` & `layers` (staggered milestone spine and stacked architectural bands).
  6. **Gantt Schedules**: `gantt`, JSON `gantt` (`done`/`active`/`crit`/`milestone` bars, ISO dates, orthogonal `after` dependency chains).
  7. **Sankey Flows**: `sankey-beta`/`sankey`, JSON `sankey` (topological stages, weighted crossing reduction, smooth Bezier flow ribbons with `:hover` highlighting).
  8. **Quadrant Matrices**: `quadrantChart`, JSON `quadrant` (crosshair axes, tinted quadrant panes, collision-free label placement).
  9. **GitGraph**: `gitGraph`, JSON `gitgraph` (colored branch rails, `NORMAL`/`HIGHLIGHT`/`REVERSE` commits, merges, `cherry-pick` arcs, tags).
  10. **Formal Verification**: TLA+ (`everystate`) state graphs and Lean 4 (`v4.34.1`) theorem proof trees & lemma dependency graphs.
- **3 output formats**: `--format svg` (with `--motion off|hover|flow`), `--format html` (self-contained inspector + `compare`), and `--format excalidraw` (editable Excalidraw v2 JSON).
- **Placement modes, edge styles & presets**: `--layout auto|flow|bands|columns|atlas|organic`, `--edge-style rounded|sharp|curved`, `--density compact|balanced|spacious`, **8** theme profiles, and **15** one-flag presets (`c4`, `c4-dark`, `compact`, `report`, `slides`, `print`, `formal`, `executive`, `neon`, `spec-bands`, `spec-columns`, `circuit`, `live`, `pattern`, `pattern-ink`).
- **Measured selector**: `eleganchart recommend --target <report|slides|doc|print|wide|dark> --json` and `eleganchart compare` / `--compare`.

## Quick start

```bash
# Build native release CLI (and WASM package)
cargo build --release --workspace
mise run build:wasm

# Inspect tradeoffs & generate interactive variant picker
eleganchart recommend examples/extreme/c4-fintech-mega.mmd --target doc --json
eleganchart compare examples/extreme/c4-fintech-mega.mmd --target report --out picker.html
eleganchart render examples/extreme/c4-fintech-mega.mmd --layout auto --target doc --out auto-c4.svg

# Render across families & presets
eleganchart presets
eleganchart render examples/extreme/c4-fintech-mega.mmd --preset circuit --out c4-circuit.svg
eleganchart render examples/complex/order-saga-state.mmd --preset live --out order-live.svg
eleganchart render examples/complex/order-saga-state.mmd --format excalidraw --out order.excalidraw
eleganchart mermaid examples/extreme/microservices-saga-sequence.mmd --preset c4 --out saga.svg
eleganchart mermaid examples/extreme/enterprise-erp-er.mmd --preset c4 --out erp.svg
eleganchart mermaid examples/complex/release-gantt.mmd --preset executive --out gantt.svg
eleganchart mermaid examples/complex/traffic-funnel-sankey.mmd --preset c4 --out sankey.svg
eleganchart mermaid examples/complex/architecture-quadrant.mmd --preset report --out quadrant.svg
eleganchart mermaid examples/complex/release-gitgraph.mmd --preset neon --out gitgraph.svg
eleganchart json examples/complex/cloud-platform-layers.json --preset neon --out layers.svg
```

## Formal verification (TLA+ & Lean 4)

```bash
# TLA+ model check via everystate -> checked statechart SVG, HTML, Mermaid & report.md
eleganchart tla examples/formal/TrafficLight.tla \
  --config examples/formal/TrafficLight.cfg \
  --view examples/formal/traffic-view.json \
  --profile editorial-warm --theme dark --out traffic-chart

# Lean 4 proof audit -> lemma graph, proof tree, HTML & report.md
eleganchart lean examples/formal/lean-demo/ComplexProof.lean \
  EleganchartComplex.list_rev_roundtrip \
  --tactics --profile blueprint --theme dark --out lean-proof
```

## WebAssembly library (`pkg/`)

```js
import init, {
  render_mermaid_svg,
  render_mermaid_html,
  render_mermaid_excalidraw,
  render_json_svg,
  recommend_mermaid_json,
  render_compare_mermaid_html,
  list_presets_json,
} from "eleganchart";

await init();
const svg = render_mermaid_svg(source, JSON.stringify({ preset: "c4" }));
```

## Testing

```bash
mise run check   # cargo test --workspace + wasm32 check + okf validate .okf --strict
```
