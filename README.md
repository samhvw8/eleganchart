# eleganchart

Programmatic editorial SVG and interactive HTML diagram engine for **Mermaid**, **typed JSON**, **TLA+** (`everystate`), and **Lean 4** — with zero runtime dependencies and no browser required.

## Highlights

- **Four diagram families**:
  1. **Layered Graphs, Statecharts & Multi-Level C4**: `stateDiagram-v2`, `flowchart LR|TD`, JSON `section` / `page`, 9 node shapes, and nested L1/L2/L3 boundary envelopes packed in 2D rank-interval tracks.
  2. **Sequence Diagrams**: `sequenceDiagram`, JSON `sequence` (actors, lifelines, sync/dashed/async arrows, `loop`/`alt`/`opt` blocks).
  3. **ER & UML Class Cards**: `erDiagram`, `classDiagram`, JSON `er` (`PK`/`FK` fields, methods, cardinality edges).
  4. **Timelines & Layer Stacks**: `timeline`, JSON `timeline` & `layers` (staggered milestone spine and stacked architectural bands).
- **Space-efficient 2D layout, placement modes, smart ports & density modes**: Three orthogonal graph placement modes (`--layout flow|bands|columns` with dynamic internal `LR`/`TD` hybrid stage grids, opposing-port `0`-bend alignment, and unified non-overlapping corridor strips), three edge elbow styles (`--edge-style rounded|sharp|curved`), recursive 2D rank-interval track packing (`-61.9%` C4 mega area vs 1D; `bands` shrinks 22-node C4 width `-68.7%` to `928px`), smart 1-bend L-connectors, two-line compact gutter pills, and `--density compact|balanced|spacious` across all four engines.
- **8 theme profiles & 12 one-flag presets**: Built-in `default`, `editorial-warm`, `blueprint`, `c4-classic`, `paper-mono`, `nord-frost`, `forest-sage`, and `midnight-neon` profiles plus 12 one-flag presets (`c4`, `c4-dark`, `compact`, `report`, `slides`, `print`, `formal`, `executive`, `neon`, `spec-bands`, `spec-columns`, `circuit`) and custom JSON tokens.
- **Readable orthographic routing**: Sugiyama cycle-breaking & crossing minimization, direct 2-bend outer-face bus arches, color-coded schematic highway lanes (`>= 3` buses) with origin anchor dots and directional chevrons, opposing-port straight alignment (`0`-bend arrows), subtle dashed back-edges, and collision-free edge labels.
- **Interactive HTML inspector & variant selector**: Shared toolbar across all families to toggle theme, zoom/search, and download standalone `.svg`; `eleganchart recommend --target <report|slides|doc|print|wide|dark> --json` scores measured dimensions deterministically, `--layout auto` picks the best layout automatically, and `eleganchart compare` builds a self-contained variant-picker HTML (`All Variants Grid`, live SVG tabs, Download Active SVG, and Copy CLI).
- **First-class Formal Verification**: Run TLA+ model checking (`everystate`) and Lean 4 theorem auditing directly into the same themed SVG/HTML design system.

## Quick start

```bash
# Inspect tradeoffs & generate interactive variant picker
eleganchart recommend examples/extreme/c4-fintech-mega.mmd --target doc --json
eleganchart compare examples/extreme/c4-fintech-mega.mmd --target report --out picker.html
eleganchart render examples/extreme/c4-fintech-mega.mmd --layout auto --target doc --out auto-c4.svg

# Mermaid diagrams with one-flag presets & density control
eleganchart presets
eleganchart render examples/extreme/c4-fintech-mega.mmd --preset c4 --out c4-mega.svg
eleganchart render examples/extreme/c4-fintech-mega.mmd --preset spec-bands --out c4-bands.svg
eleganchart render examples/extreme/c4-fintech-mega.mmd --preset spec-columns --out c4-cols.svg
eleganchart render examples/extreme/c4-fintech-mega.mmd --preset circuit --out c4-circuit.svg
eleganchart mermaid examples/checkout.mmd --preset neon --out checkout-neon.svg
eleganchart mermaid examples/auth-sequence.mmd --profile editorial-warm --density compact --format html --out auth.html
eleganchart mermaid examples/commerce-er.mmd --theme light --out commerce-er.svg
eleganchart mermaid examples/release-timeline.mmd --format html --out timeline.html

# Typed JSON IR (page, section, sequence, er, timeline, layers)
eleganchart json examples/service.json --format html --preset formal --out service.html
eleganchart json examples/arch-layers.json --profile blueprint --theme dark --out arch-layers.svg
```

## Formal verification (TLA+ & Lean 4)

`eleganchart tla` and `eleganchart lean` verify real specifications and proof obligations, then render interactive themed diagrams alongside verification reports:

```bash
# TLA+ model check via everystate (TLC) -> checked statechart SVG, HTML, Mermaid & report.md
eleganchart tla examples/formal/TrafficLight.tla \
  --config examples/formal/TrafficLight.cfg \
  --view examples/formal/traffic-view.mjs \
  --profile editorial-warm \
  --theme dark \
  --out /tmp/traffic-out

# Lean 4 proof audit (tested on leanprover/lean4:v4.34.1) -> lemma graph, proof tree & report.md
eleganchart lean examples/formal/lean-demo/Proof.lean EleganchartDemo.add_zero_roundtrip \
  --tactics \
  --profile blueprint \
  --theme dark \
  --out /tmp/lean-out
```

## Library usage

```ts
// Browser / pure ESM consumers: zero node:* built-ins (`eleganchart/core` -> `./src/core.ts`)
import {
  parseMermaidAny,
  parseThemeProfileJson,
  renderEditorialSvg,
  renderSequenceSvg,
  renderErSvg,
  renderTimelineSvg,
  renderLayerStackSvg,
} from "./src/core.ts";

// Node consumers needing filesystem `.json` theme file loading use `./src/index.ts`.
const parsed = parseMermaidAny(`
  sequenceDiagram
    participant C as Client
    participant A as Auth
    C->>A: POST /token
    A-->>C: 200 JWT
`);

if (parsed.family === "sequence") {
  const { svg } = renderSequenceSvg(parsed.diagram, "auth", {
    theme: "light",
    profile: "editorial-warm",
  });
}
```

Modular layered renderer passes live under `src/core/editorial/` (`types`, `theme`, `geometry`, `emit-svg`, `banded-layout`, `flow-layout`, `html-shell`) behind `src/core/editorial-svg.ts`.

### Standalone binary

```bash
bun run build:bin   # compiles src/cli.ts -> dist/eleganchart
```

## Roadmap

| Phase | Scope | Status |
|-------|-------|--------|
| **Phase 1** | Layered Sugiyama graph engine, `stateDiagram-v2` & `flowchart`, JSON `section`/`page`, theme profiles, TLA+ & Lean 4 base pipelines | Shipped |
| **Phase 2** | Sequence diagrams (`sequenceDiagram`), ER & UML Class cards (`erDiagram`, `classDiagram`), `--theme`/`--profile` on `tla` & `lean`, runnable TLA+ & Lean 4 examples | Shipped |
| **Phase 3** | Timeline spine (`timeline`), Architecture Layer Stack (JSON `layers`), unified `renderHtmlShell` inspector across all 4 families | Shipped |
| **Phase 4** | Swimlane & Gantt, Tree/Org/Block decomposition, Architecture Delta diff ledger, TLA+ trace replay & Lean lake caching, dotfiles skill migration | Planned |

## Testing

```bash
mise run check
```
