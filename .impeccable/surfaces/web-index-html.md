---
version: 1
slug: "web-index-html"
primary_target: "web/index.html"
related_targets: ["web/src/styles.css","web/src/main.ts"]
---

# Surface Brief — eleganchart Live Workbench

- **Target:** `web/index.html`
- **Related Targets:** `web/src/styles.css`, `web/src/main.ts`
- **Mode:** `operate` (pure `100vh` live full-viewport tool workbench; zero marketing scroll)
- **Audience:** Software and systems engineers who want crisp, publication-grade SVG and standalone HTML diagrams directly from diagram DSLs without cramped or overlapping Mermaid layouts.
- **Core Job:** Write or import diagram source (`.mmd`, `.json`, `.excalidraw`, `.d2`, `.dot`, `.puml`), switch examples across 27 catalog entries and 6 categories, tweak layout/preset/edge/motion/theme in real time via an incremental WASM worker, pan/zoom and non-destructively drag SVG nodes, inspect diagnostics, and export/copy/drag clean SVG or standalone HTML.
- **Technical Constraints:**
  - Preserve every functional capability and interactive ID wired in `web/src/main.ts` and `web/src/canvas/interactiveSvg.ts`.
  - Color contrast `>= 4.5:1` for body text and UI controls; color is never the sole diagnostic indicator (`✓`, `▲`, `✕` + text).
  - Standard semantic HTML controls (`<button>`, `<select>`, `<aside>` tab rail, keyboard focus rings, zero terminal/ledger costume).
  - Responsive layout collapse under `<= 960px` with zero horizontal overflow on desktop (`1440x900`) and mobile (`390x844`).
  - Self-hosted typefaces (`Newsreader`, `IBM Plex Sans`, `IBM Plex Mono`), no external runtime CDN dependencies.

## Direction contract

- **THESIS:** An archival diagram specimen plate (`#plate-frame`) on warm uncoated cream stock (`#F5F1E8` / `#F7F3EA`), framed in crisp iron-black double hairline rules where full-spectrum mineral inks live strictly inside the diagram plate and all workbench chrome stays restrained stoneware and ink (`#161513`) with a single vermilion focal action (`#A83222` Download SVG + active shoulder-rail index strike).
- **OWN-WORLD:** *Chromolithograph Lexicon* (`rw-lexicon-shoulder-and-plate` from `seed:ca91c3f0562b7d3f`) — inspired by dictionary thumb-index folios and chromolithographic specimen plates: a `48px` vertical thumb-index shoulder rail on the left (`01 ATLAS`, `05 C4`, `10 SAGA`, `14 SEQ`, `17 DATA`, `25 DSL`), dynamic alphabetical/categorical guide-words in the top head rule (`#guide-words`), clean split workbench separating raw text input from the double-ruled specimen plate (`#plate-frame`) with a live plate caption (`#plate-caption`), plus an opt-in dark obsidian drafting studio mode (`Studio: Night`).
- **STORY:** Engineers arrive to turn brittle text specs into publication-grade figures. The shoulder rail anchors them in the 27-plate catalog (`01` to `27`); clicking a category or choosing an example updates the guide-words header and streams instant incremental WASM rendering onto the specimen plate; dragging nodes or adjusting layout/edge controls refines the composition before hitting the vermilion `Download SVG` button or dragging an export chip out.
- **FIRST VIEWPORT:** Full `100vh` two-column workbench framed by the left `48px` shoulder rail and top guide-words toolbar (`<= 68px`), with the source editor (`gutter` + monospace textarea + compact diagnostics strip) on the left and the framed SVG specimen plate (`#plate-frame`) + pan/zoom/node-reset header + `#plate-caption` + bottom export bar (`Download SVG`, `Download HTML`, `Copy`, `Drag SVG`, `Drag HTML`) on the right — zero page scroll on desktop.
- **FORM:** Committed to `rw-lexicon-shoulder-and-plate` (`optionId: "bolder-lexicon"`, `seed:ca91c3f0562b7d3f`). Warm parchment palette (`--paper: #F5F1E8`, `--paper-alt: #EDE6D6`, `--plate-bg: #FCF9F2`, `--ink: #161513`, `--ink-muted: #524D44`, `--rule: #161513`, `--rule-soft: #C9C0AE`, `--vermilion: #A83222`, `--emerald: #1F6B50`, `--ochre: #9A5512`); double hairline plate borders (`2px` outer + `6px` mat + `1px` inner rule); tabular numerals in line gutter and zoom/plate counts; `150ms–200ms` ease-out UI transitions and `@media (prefers-reduced-motion: reduce)` respect.
- **FINISH:** Zero console errors, all `27` starter examples render cleanly, shoulder-rail category switching and URL `#state=` sync work, broken syntax preserves last valid SVG with warning banner + clickable diagnostic line jump, node dragging updates `Reset (N)`, Night studio toggle preserves `>= 4.5:1` contrast, `desktop.png` (`1440x900`) and `mobile.png` (`390x844`) visually verified with `first-viewport`, `impeccable detect --json --changed` clean, `impeccable-finish-reviewer` verdict `ship`.
