---
name: eleganchart
description: Archival chromolithograph folio and deterministic SVG specimen-plate workbench.
world: "rw-lexicon-shoulder-and-plate"
colors:
  paper: "#f5f1e8"
  paper-alt: "#ede6d6"
  paper-mat: "#e6decc"
  plate-bg: "#fcf9f2"
  ink: "#161513"
  ink-muted: "#524d44"
  rule: "#161513"
  rule-soft: "#c9c0ae"
  vermilion: "#a83222"
  vermilion-fill: "#a83222"
  vermilion-soft: "#faeae7"
  emerald: "#1b5e46"
  emerald-soft: "#e6f3ed"
  ochre: "#8a4a0b"
  ochre-soft: "#fdf4e4"
  bad: "#9e2a22"
  bad-soft: "#fceceb"
  night-paper: "#161513"
  night-paper-alt: "#1f1d1a"
  night-paper-mat: "#11100e"
  night-plate-bg: "#1b1917"
  night-ink: "#f1ede4"
  night-ink-muted: "#b8b0a2"
  night-rule: "#d6cebf"
  night-rule-soft: "#3d3830"
  night-vermilion: "#e25c49"
  night-vermilion-fill: "#b03525"
  night-vermilion-soft: "#361d19"
  night-emerald: "#48b88e"
  night-emerald-soft: "#152b23"
  night-ochre: "#e4a348"
  night-ochre-soft: "#2e2414"
  night-bad: "#f06e65"
  night-bad-soft: "#351817"
typography:
  brand-title:
    fontFamily: "Newsreader, Georgia, \"Times New Roman\", serif"
    fontSize: "1.3rem"
    fontWeight: 700
    lineHeight: 1
    letterSpacing: "-0.02em"
  pane-title:
    fontFamily: "Newsreader, Georgia, \"Times New Roman\", serif"
    fontSize: "14px"
    fontWeight: 700
    letterSpacing: "-0.01em"
  plate-caption:
    fontFamily: "Newsreader, Georgia, \"Times New Roman\", serif"
    fontSize: "13.5px"
    fontWeight: 400
  body:
    fontFamily: "IBM Plex Sans, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif"
    fontSize: "13.5px"
    fontWeight: 400
    lineHeight: 1.45
  ui-control:
    fontFamily: "IBM Plex Sans, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif"
    fontSize: "12px"
    fontWeight: 600
  ui-label:
    fontFamily: "IBM Plex Sans, -apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif"
    fontSize: "11px"
    fontWeight: 600
  code-editor:
    fontFamily: "IBM Plex Mono, ui-monospace, SFMono-Regular, Menlo, Monaco, monospace"
    fontSize: "12.5px"
    fontWeight: 400
    lineHeight: "21px"
  gutter-numeral:
    fontFamily: "IBM Plex Mono, ui-monospace, SFMono-Regular, Menlo, Monaco, monospace"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: "21px"
    fontFeature: "\"tnum\" 1"
  lexicon-index:
    fontFamily: "IBM Plex Mono, ui-monospace, SFMono-Regular, Menlo, Monaco, monospace"
    fontSize: "11px"
    fontWeight: 600
    letterSpacing: "0.1em"
    fontFeature: "\"tnum\" 1"
  colophon-meta:
    fontFamily: "IBM Plex Mono, ui-monospace, SFMono-Regular, Menlo, Monaco, monospace"
    fontSize: "11px"
    fontWeight: 500
    letterSpacing: "0.08em"
    fontFeature: "\"tnum\" 1"
rounded:
  none: "0px"
  xs: "1px"
  sm: "2px"
spacing:
  2xs: "4px"
  xs: "6px"
  sm: "8px"
  md: "12px"
  lg: "14px"
  xl: "16px"
components:
  button-vermilion:
    backgroundColor: "{colors.vermilion-fill}"
    textColor: "#ffffff"
    typography: "{typography.ui-control}"
    rounded: "{rounded.sm}"
    padding: "0 15px"
    height: "30px"
  button-vermilion-hover:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
  button-ink-outline:
    backgroundColor: "{colors.plate-bg}"
    textColor: "{colors.ink}"
    typography: "{typography.ui-control}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "30px"
  button-ink-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    typography: "{typography.ui-control}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "30px"
  button-ink-ghost-hover:
    backgroundColor: "{colors.paper-alt}"
  button-warn:
    backgroundColor: "{colors.ochre-soft}"
    textColor: "{colors.ochre}"
    typography: "{typography.ui-control}"
    rounded: "{rounded.sm}"
    padding: "0 12px"
    height: "30px"
  shoulder-rail-tab:
    backgroundColor: "transparent"
    textColor: "{colors.ink-muted}"
    typography: "{typography.lexicon-index}"
    padding: "10px 4px"
    width: "48px"
  shoulder-rail-tab-active:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
  select-control:
    backgroundColor: "{colors.plate-bg}"
    textColor: "{colors.ink}"
    typography: "{typography.ui-control}"
    rounded: "{rounded.sm}"
    padding: "3px 7px"
    height: "30px"
  segmented-control:
    backgroundColor: "{colors.paper-alt}"
    rounded: "{rounded.sm}"
    padding: "3px"
  segmented-button:
    backgroundColor: "transparent"
    textColor: "{colors.ink-muted}"
    typography: "{typography.ui-control}"
    rounded: "{rounded.xs}"
    padding: "4px 10px"
  segmented-button-active:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.paper}"
  status-pill-muted:
    backgroundColor: "{colors.plate-bg}"
    textColor: "{colors.ink-muted}"
    typography: "{typography.lexicon-index}"
    rounded: "{rounded.sm}"
    padding: "2px 8px"
  status-pill-good:
    backgroundColor: "{colors.emerald-soft}"
    textColor: "{colors.emerald}"
    typography: "{typography.lexicon-index}"
    rounded: "{rounded.sm}"
    padding: "2px 8px"
  status-pill-warn:
    backgroundColor: "{colors.ochre-soft}"
    textColor: "{colors.ochre}"
    typography: "{typography.lexicon-index}"
    rounded: "{rounded.sm}"
    padding: "2px 8px"
  status-pill-bad:
    backgroundColor: "{colors.bad-soft}"
    textColor: "{colors.bad}"
    typography: "{typography.lexicon-index}"
    rounded: "{rounded.sm}"
    padding: "2px 8px"
  plate-frame:
    backgroundColor: "{colors.paper}"
    rounded: "{rounded.none}"
    padding: "6px"
  drag-chip:
    backgroundColor: "{colors.paper-alt}"
    textColor: "{colors.ink}"
    typography: "{typography.ui-control}"
    rounded: "{rounded.sm}"
    padding: "0 10px"
    height: "30px"
  drag-chip-hover:
    backgroundColor: "{colors.plate-bg}"
---

# Design System: eleganchart

## Overview
**Creative North Star: "The Chromolithograph Specimen Folio"**

eleganchart treats the browser workbench as an engraved reference folio rather than a generic dark-IDE shell. Uncoated cream paper (`paper`), recessed stone mats (`paper-mat`), and iron-black hairline rules structure a quiet two-pane workspace where colorful mineral diagram inks belong strictly inside the framed specimen plate.

Every chrome element stays restrained so the diagram owns visual attention. Only two moments receive vermilion ink across the entire workspace: the active thumb-index category mark on the left shoulder rail and the primary `Download SVG` plate export action. In `Studio: Night`, the folio flips cleanly to warm obsidian stock while preserving the exact same rule hierarchy and ink discipline.

We explicitly reject rounded SaaS card shadows, frosted glass overlays, glowing neon accents, marketing landing scroll on the workbench route, and decorative background grids behind the SVG stage.

**Key Characteristics:**
- Uncoated alabaster paper tones (`paper`, `paper-alt`, `paper-mat`, `plate-bg`) paired with warm obsidian `Studio: Night` equivalents (`night-*`).
- Full-height (`100vh`) locked folio grid combining a vertical left thumb-index rail, a single-row guide-words head rule, and a resizable source-to-plate split workspace.
- Double-ruled specimen plate enclosure (`plate-frame` over `plate-inner`) grounded by a serif italic plate caption and monospace colophon strip.
- Zero drop shadows anywhere; depth comes solely from paper step shifts and crisp `1px` to `2px` hairline rules.
- Self-hosted `Newsreader`, `IBM Plex Sans`, and `IBM Plex Mono` fonts loaded locally with zero runtime network dependencies.

## Colors
The workbench palette pairs warm rag-paper neutrals with iron ink and restrained mineral accents reserved for focal actions and live compiler diagnostics.

### Primary
- **Vermilion Seal** (`#a83222` / Night `#e25c49`, fill `#b03525`): Focal accent restricted to the active shoulder-rail diamond and strike-through, focus outlines, text selection tint (`vermilion-soft`), drag-drop border, and the `Download SVG` button (`vermilion-fill`).

### Semantic Diagnostics
- **Verdigris Emerald** (`#1b5e46` on `#e6f3ed` / Night `#48b88e` on `#152b23`): Validated state pill (`✓ 0 issues` and live render timing badges).
- **Ochre Amber** (`#8a4a0b` on `#fdf4e4` / Night `#e4a348` on `#2e2414`): Non-fatal warnings, `Reset (N)` node-override action (`button-warn`), warning gutter lines, and the `stale-banner` fallback notice.
- **Carmine Error** (`#9e2a22` on `#fceceb` / Night `#f06e65` on `#351817`): Syntax error status pills (`✕`), error gutter line highlights, and failure alerts.

### Neutral
- **Alabaster Paper** (`#f5f1e8` / Night `#161513`): Base shell background, guide header, export bar, and active rail tab surface.
- **Stoneware Cream** (`#ede6d6` / Night `#1f1d1a`): Secondary structural bands including the shoulder rail, pane headers, diagnostics drawer, segmented well, and drag chips.
- **Recessed Specimen Mat** (`#e6decc` / Night `#11100e`): Outer framing bed surrounding the specimen plate.
- **Bright Rag Stock** (`#fcf9f2` / Night `#1b1917`): Inner SVG stage, code editor surface, and `<select>` / outline button fill.
- **Iron Ink & Warm Graphite** (`#161513` and `#524d44` / Night `#f1ede4` and `#b8b0a2`): Primary typography, structural rules (`rule`), muted labels, and colophon metadata (`ink-muted`).
- **Soft Hairline** (`#c9c0ae` / Night `#3d3830`): Hairline dividers (`rule-soft`), gutter separator, and unselected control borders.

### Named Rules
**The Single-Focal-Ink Rule.** Never introduce vermilion onto secondary buttons, decorative icons, or editor chrome; vermilion marks only the active catalog index on the shoulder rail, keyboard focus rings, and the primary `Download SVG` export action.

**The Chromatic Containment Rule.** Full-spectrum node fills, edge colors, and gradients live strictly inside the rendered SVG specimen plate, never leaking onto workbench toolbars or panels.

## Typography
**Display / Body / Monospace Fonts:** Self-hosted `Newsreader` (optical serif, weights `400`–`700`, normal and italic), `IBM Plex Sans` (`400`–`700`), and `IBM Plex Mono` (`400`, `500`, `600`).

### Hierarchy
- **Brand Title (`brand-title`)** (`Newsreader`, `700`, `1.3rem` desktop / `1.12rem` mobile, `1` line-height, `-0.02em` tracking): Anchors the `eleganchart` lowercase wordmark in the guide header.
- **Pane Title (`pane-title`)** (`Newsreader`, `700`, `14px`, `-0.01em` tracking): Titles the `Source Folio` pane header.
- **Plate Caption (`plate-caption`)** (`Newsreader` italic, `400`, `13.5px` desktop / `12px` mobile): Renders the live specimen plate title and node/edge count beneath the SVG stage.
- **Body & UI Controls (`body` / `ui-control` / `ui-label`)** (`IBM Plex Sans`, `13.5px` body at `1.45` line-height, `12px` `600` weight on buttons/selects/tabs, `11px` `600` weight on parameter labels): Keeps dense workbench controls compact and legible.
- **Code Editor & Gutter (`code-editor` / `gutter-numeral`)** (`IBM Plex Mono`, `12.5px` editor / `12px` tabular-numeral gutter, `400` weight, `21px` locked line-height): Guarantees exact line-by-line vertical alignment between gutter numbers and source lines.
- **Lexicon Index & Colophon (`lexicon-index` / `colophon-meta`)** (`IBM Plex Mono`, `11px`, uppercase tabular numerals, `600` weight with `0.1em` tracking on vertical rail tabs, `500` weight with `0.06em`–`0.08em` tracking on `#guide-words` and `#plate-colophon`): Functions as dictionary folio index typography.

## Layout
The desktop workbench locks to the viewport (`100vh`, `overflow: hidden`) as a two-column outer grid (`48px 1fr`) pairing the vertical shoulder rail with `.folio-main`. Inside `.folio-main`, `.guide-head` (`min-height: 52px`) sits atop `.workspace`, which divides the source editor and specimen plate across a `7px` interactive `.split-resizer` (`--editor-width` defaulting to `41%`, clamped between `24%` and `72%`).

All desktop vertical spacing follows a compact `4px`–`16px` cadence (`2xs` through `xl`), keeping the editor gutter at `46px`, diagnostics drawer capped at `142px`, and specimen mat padded at `16px` (`8px` below `960px`). Below `1320px`, `#guide-words` and `.canvas-tip` step aside to protect toolbar breathing room. Below `960px`, `.app-shell` collapses to a horizontal top shoulder-tab strip (`36px` min-height), toggles options behind `#mobile-params-btn`, and switches `.workspace` to a single-pane `Plate` / `Source` view within `100dvh`.

### Named Rules
**The Locked Folio Viewport Rule.** Keep the workbench strictly single-viewport (`100vh` desktop, `100dvh` mobile) with internal pane scrolling only on `#diag-list`, `#source-editor`, and `.html-source-drawer` so the specimen plate never scrolls off-screen.

## Elevation & Depth
This system uses **no drop shadows**. Spatial hierarchy comes strictly from recessed versus elevated paper tones (`paper-mat` behind `paper` and `plate-bg`), crisp `1px`–`2px` hairline borders, and engraved `inset` box-shadows.

### Shadow Vocabulary
- **`vermilion-engraved` (`inset 0 0 0 2px var(--vermilion-fill), inset 0 0 0 3px rgba(255, 255, 255, 0.36)`)**: Double-struck engraved inner border inside `.btn-vermilion`.
- **`vermilion-engraved-hover` (`inset 0 0 0 2px var(--ink), inset 0 0 0 3px rgba(245, 241, 232, 0.35)`)**: Inverted ink fill inner ring on `.btn-vermilion:hover`.
- **`outline-hover-ring` (`inset 0 0 0 1px var(--rule)`)**: Doubles the hairline border on `.btn-ink-outline:hover` without shifting layout geometry.
- **`plate-mat-hairline` (`inset 0 0 0 1px var(--rule-soft)`)**: Soft inner mat rule inside `.plate-frame` separating the outer `2px` iron border from the inner `1px` plate border.

## Shapes
All structural plates, rails, and panes use dead-square corners (`0px`) to echo cut folio sheets. Interactive micro-controls (`btn`, `select`, `pill`, `segmented`, `drag-chip`) soften only minimally (`2px` outer radius, `1px` on active `.seg-btn`) so controls read as precision machined stamps rather than soft pills.

### Named Rules
**The Double-Ruled Specimen Plate Rule.** Frame every rendered specimen diagram inside a `0px`-radius `.plate-frame` (`2px solid var(--rule)`, `6px` mat padding, soft inset hairline) wrapping a `1px solid var(--rule)` `.plate-inner` sheet.

**The Tactile Edge Grammar Rule.** Keep primary and secondary controls solid-bordered (`1px solid var(--rule)`), passive controls hairline-bordered (`rule-soft`), and draggable export chips dashed (`1px dashed var(--rule)`) so drag-out affordances read immediately at a glance.

## Components
Every component transitions color and border states smoothly (`160ms ease-out`), respects `prefers-reduced-motion: reduce` (`0.01ms`), and exposes high-contrast `2px solid var(--vermilion)` `:focus-visible` rings (`2px` offset).

- **Vermilion Plate Button (`.btn-vermilion`)**: Engraved primary CTA (`height: 30px`, `padding: 0 15px`, `2px` radius) with `vermilion-fill` ground, `#ffffff` ink, `1px solid var(--ink)` outer frame, and `vermilion-engraved` inset rule; hover inverts to `ink` ground with `paper` text.
- **Ink Outline & Ghost Buttons (`.btn-ink-outline`, `.btn-ink-ghost`, `.btn-warn`)**: Secondary architectural buttons (`height: 30px`, `padding: 0 12px`, `2px` radius; `30px x 30px` for `.btn-icon`); outline uses `plate-bg` and `rule` border, ghost uses transparent fill and `rule-soft` border, and `btn-warn` uses `ochre-soft`/`ochre` for active node overrides (`Reset (N)`), disabling at `0.48` opacity.
- **Shoulder Rail Tabs (`.rail-tab`)**: Full-height vertical thumb-index segments (`48px` rail width, `min-height: 82px` desktop) containing a `6px` rotated diamond indicator (`rail-tab-dot`) and rotated `11px` monospace label; active tabs gain `paper` background, vermilion diamond fill, and a `2px` vermilion `line-through` strike above `960px` (switching to a `2px` bottom vermilion border on mobile).
- **Parameter Selects (`.ctrl select`)**: Compact dropdowns (`height: 30px`, `padding: 3px 7px`, `2px` radius, `plate-bg` fill, `rule-soft` border darkening to `rule` on hover).
- **Segmented View Switcher (`.segmented` / `.seg-btn`)**: Framed mode toggle (`paper-alt` well, `3px` padding, `1px solid var(--rule)`) housing `1px`-radius segments that flip cleanly to `ink` background and `paper` text when `.active`.
- **Diagnostic Status Pills (`.pill-*`)**: Inline monospace badges (`2px 8px` padding, `2px` radius, `11px` tabular numerals) pairing explicit icon prefixes (`✓`, `▲`, `✕`) with `good` (emerald), `warn` (ochre), `bad` (carmine), or `muted` border/fill pairs.
- **Export Drag Chips (`.drag-chip`)**: Draggable output tokens (`height: 30px`, `padding: 0 10px`, `2px` radius, `1px dashed var(--rule)`, `paper-alt` fill) featuring an inline 6-dot grip SVG and `cursor: grab`, highlighting with `vermilion` border and `plate-bg` fill on hover.
- **Specimen Plate Frame (`.plate-frame` + `.plate-footer-strip`)**: Square-cut double-ruled frame enclosing `#svg-stage` (grab/grabbing cursor, repositioned SVG nodes marked with `stroke-dasharray: 4 2`) or `#html-stage` (`iframe` + collapsible `#html-source-code` drawer), anchored by `#plate-caption` and `#plate-colophon`.

## Do's and Don'ts
### Do:
- **Do** use CSS custom properties (`var(--paper)`, `var(--ink)`, `var(--rule)`, `var(--vermilion)`) for every workbench surface so `Studio: Alabaster` and `Studio: Night` switch atomically.
- **Do** reserve `vermilion` exclusively for the active shoulder-rail index, keyboard focus rings, drag-drop zone highlight, and `Download SVG`.
- **Do** pair every diagnostic state (`pill-good`, `pill-warn`, `pill-bad`) with both an explicit symbol (`✓`, `▲`, `✕`) and text so color is never the sole indicator.
- **Do** preserve `tabular-nums` (`font-variant-numeric: tabular-nums`) on line numbers, zoom readouts, plate counts, and guide-words.
- **Do** respect `@media (prefers-reduced-motion: reduce)` and keep standard UI transitions at `160ms ease-out`.

### Don't:
- **Don't** add drop shadows, blurred glass backdrops, or background dot/grid patterns onto `#plate-frame` or `#svg-stage`.
- **Don't** introduce external Google Fonts or icon-font CDNs; all typefaces (`Newsreader`, `IBM Plex Sans`, `IBM Plex Mono`) and SVGs are self-hosted or inlined.
- **Don't** apply radii larger than `2px` to workbench controls or any radius (`> 0px`) to `.plate-frame` and `.plate-inner`.
- **Don't** unlock full-page vertical scrolling on the desktop workbench route; keep the shell fixed at `100vh`.
