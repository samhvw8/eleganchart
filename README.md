# eleganchart

Programmatic editorial SVG and interactive HTML diagram engine for **Mermaid** (`stateDiagram-v2`, `flowchart`), **JSON**, **TLA+** (`everystate`), and **Lean 4** — with zero runtime dependencies and no browser required.

## Highlights

- **Readable orthographic routing**: Sugiyama cycle-breaking & crossing minimization, direct 2-bend top/bottom outer-face bus arches, opposing-port straight alignment (`0`-bend arrows), and subtle dashed back-edges.
- **Zero dropped labels & zero label collisions**: Collision-free edge pill placement keeps every transition label centered cleanly without crossing unrelated lines.
- **Rich visual semantics**: Tinted phase pills, crimson inline rule chips (`R1`, `R2`), terminal bullseye markers, zone frames, and wrapped legends.
- **Pluggable light/dark themes**: Built-in `default`, `editorial-warm`, and `blueprint` profiles plus custom JSON token overrides, responding to `prefers-color-scheme` or explicit `--theme light|dark`.
- **Interactive HTML inspector**: Toolbar to toggle Auto/Light/Dark, download clean standalone `.svg`, and click-to-pin states or rule cards.

## Quick start

```bash
# Mermaid state machine -> standalone light SVG
./bin/eleganchart mermaid examples/checkout.mmd --theme light --out checkout.svg

# Mermaid flowchart + subgraph zones -> warm editorial profile
./bin/eleganchart mermaid examples/pipeline.mmd --profile editorial-warm --out pipeline.svg

# Typed JSON IR page -> interactive dark HTML report
./bin/eleganchart json examples/service.json --format html --theme dark --out service.html

# TLA+ model check -> verified SVG + HTML + report
./bin/eleganchart tla path/to/Spec.tla --config path/to/Spec.cfg --out out-dir
```

## Library usage

```ts
import { parseMermaid, renderEditorialSvg, renderEditorialHtml } from "./src/index.ts";

const section = parseMermaid(`
  stateDiagram-v2
    [*] --> Idle
    Idle --> Active : Start
    Active --> [*]
`);

const { svg } = renderEditorialSvg([section], "workflow", {
  theme: "auto",
  profile: "editorial-warm",
});
```

## Testing

```bash
mise run check
```
