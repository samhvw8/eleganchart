# Update Log

## 2026-12-17
* 23:01 **Update**: Redesign README.md with v0.2.1 specimen gallery, badges, and full 29-family catalog
* 19:50 **Update**: Switch crates.io publish to OIDC Trusted Publishing, upgrade GitHub Actions to Node 24 majors, document mise/ccp install in README, clean up v0.2.0
* 16:34 **Update**: Fix CLI --version to read CARGO_PKG_VERSION and release v0.2.1
* 16:11 **Update**: Release v0.2.0 across GitHub Releases, npm (OIDC), PyPI (OIDC), and crates.io; bundle skills/eleganchart

## 2026-12-15
* 22:48 **Update**: Configure release.yml npm job for Node 24 OIDC Trusted Publishing
* 10:00 **Update**: Fix SVG previewer node dragging so edge-origin dots, mid-highway chevrons, straight edge lines, and off-center labels track moved nodes cleanly
* 08:43 **Update**: Round 2 UI & perf pass: cut 28-format SVG size to 228KB via u64 CLASS_CSS factoring and zero-alloc FmtNum/Cow esc_xml + single-buffer packet/systems/process emitters, shrink WASM binary and sweep latency, and polish Web Playground with dedicated swatch ribbon, single-row header/export bar, and 0/+- canvas shortcuts

## 2026-12-14
* 23:59 **Update**: Delusional UI & perf pass: eliminate all 64/64 theme defects across Track A skins, shrink 28-format SVG output 65.79% (685KB -> 234KB) & WASM 28-format sweep 13.0ms -> 4.8ms via deferred base-theme variables and short IDs, speed up CLI PNG raster via 2D X-column tiling & targeted font/DEFLATE paths (mega 137.7ms -> 94.9ms, 28-sweep 776.9ms -> 457.1ms), and upgrade Web Playground with Cmd+K Plate Index, preset swatches, and 2x PNG export
* 21:38 **Update**: Fix unitGrid editorial-focus series colors, heatmap mid-blue text contrast, funnel lower-stage label visibility, and kanban duplicate Release prefix
* 19:55 **Update**: Add 14 diagram-design families, terminal/graphite/editorial-cool/editorial-focus profiles and presets, WCAG contrast gate, CLI/WASM/Web examples
* 17:59 **Update**: Add eleganchart formats subcommand and expand CLI/JS help and skill format docs
* 15:37 **Update**: Redesign web workbench in Chromolithograph Lexicon (DESIGN.md, self-hosted fonts), add CLI PNG proof plates, and rewrite README

## 2026-12-13
* 23:02 **Update**: Add resilient parser/IncrementalSession, publish-ready crates/npm/PyPI packages, Mermaid-Live-style web playground, and GitHub Actions CI/Pages/Release workflows
* 22:18 **Update**: Phase 2+1 visual & lossless perf: eliminate wide300-bands node piercings (89->0) and complex-chart foreign-pill piercings; optimize parallel track span cancellation, GridIndex 1D node strips, and SegGrid pill hit checks (559.8ms -> 506.2ms median, 13.80x vs Rung 0)
* 17:56 **Update**: Close formal verification gaps: extend SpatialCacheCoherence.tla with route_ver, route_clean_valid, and 3-tuple failed_pairs (470 states, 1307 steps); add Lean 4 Theorems 8-10 (halo_overlap_soundness, partition_prefix_disjoint_and_bounded, prefix_sum_conservation; 13/13 axiom-free); wire into scripts/verify.sh (32/32) and generate formal verification report
* 17:51 **Update**: Maintain formal verification: sync RenderPipeline.tla with document.rs (6 input formats, 3 family tiers, direct text/ASCII render path) and re-verify all 31 verify.sh rows
* 17:42 **Update**: Extend Lean 4 formal proofs (9 axiom-free theorems incl. 1D OrthoSeg strip soundness, two-page 1-opt/2-opt crossing deltas, and swap locality), add TLA+ SpatialCacheCoherence model (42 states, 78 steps), wire both into scripts/verify.sh (31/31 feature rows), and create project-local verify-formal-invariants skill
* 16:30 **Update**: Speed up large-graph layered layout and routing 12.48x (6984ms -> 560ms composite across 300-400 node benchmarks) via O(N log N + E) incremental two-page interval partitioning, O(M^2) bus slot optimization, shared spatial route-polish state, CSR cross-slice swap scoring, and orientation-split 1D OrthoSeg strip SegGrid
* 12:58 **Update**: Subtract redundant JSON/SVG/Excalidraw round-trips, duplicated parsers, CSS var builders, and formal crate boilerplate across crates (-1,545 net LOC, CLI 6.6M -> 6.1M, WASM 2.2M -> 2.1M, 0 warnings, 149/149 tests)
* 10:21 **Update**: Detach Drafft.ink container_id on all shapes and group fixed-width labels so rectangles and pills center cleanly

## 2026-12-12
* 23:22 **Update**: Fixed Drafft.ink ID prefixes, z-order preservation, ER card headers, vertical centering, badge spacing, and light-space palette
* 22:42 **Update**: Added native Drafft.ink (.drafftink v1 JSON) output format across all 15 diagram families, CLI, and WASM
* 22:24 **Update**: Expanded full HTML gallery to 58 showcases (15 families, 4 importers, 6 outputs) and executed 5-rung be-delusional performance optimization (3.34x speedup)
* 21:34 **Update**: Ship Directions A (DOT/D2/PlantUML/Excalidraw importers), B (Delta/Swimlane/Packet/XYChart/Pie families), and C (Draw.io XML, Unicode/ASCII text, and resvg native PNG export); extend WASM render_diagram and 28-row verify harness
* 21:06 **Update**: Subtract 5,037 net lines across core and formal crates: remove Scene2D, ParsedMermaidDiagram, ParsedJsonInput, and 8 duplicated HTML/JSON parsers via render_single_diagram_html and Deserialize structs; keep verify, fuzz, and Lean 4/TLA+ proofs green
* 20:44 **Update**: Unify DiagramDocument and ExcalidrawDoc/Scene2D, eliminate all 409 json!() macros, optimize layout/routing with GridIndex/SegGrid spatial indices, split tla/view/, prune old reports and .mjs views, and tune release/wasm-release profiles
* 18:47 **Update**: Expand TLA+ --view with v2 expressions, zero-config/auto-discovery, and plugin protocol; add formal Lean 4 + TLA+ engine proofs and create-verify harness
* 18:04 **Update**: Cut over main to 100% Rust + WASM (backed up TS oracle on archive/ts-oracle, moved Extract.lean, rebuilt pkg/, expanded CLI E2E, removed src/ and test/)
* 17:21 **Update**: Completed Milestones 2-3 Rust unification (Sequence, ER/Class, Timeline/Layers, Recommend/Compare, TLA+/Lean 4 in eleganchart-formal) and added Gantt, Sankey, Quadrant, and GitGraph natively in Rust
* 12:37 **Update**: Speed up atlas_layout 5x-34x via spatial AABB curve pre-filtering and single-buffer SVG emission, plus elevate Concept Atlas visuals and tight auto-crop
* 10:20 **Update**: Implement Concept Atlas (default for pattern/mindmap) and Organic Ink (pattern-ink) Rust layout engine with parser apostrophe and default-layout fixes

## 2026-12-11
* 23:17 **Update**: Add Mermaid mindmap with graph expansion, patternmap DSL, Plain shape, stratified rank_hint, flowchart <->/& support, and pattern preset
* 22:59 **Update**: Add Excalidraw v2 JSON export (--format excalidraw) and SVG-only hover/flow animation (--motion, --preset live)

## 2026-12-10
* 22:52 **Update**: Add route_polish post-routing port/track swaps and bend simplification, direct-exit bus-side bias, cross-chunk swaps, and 2-tier pill search
* 22:24 **Update**: Cut Rust layout edge crossings by 50.2% and enforce 0 collinear/piercing/pill defects across 412 graphs
* 20:34 **Update**: Completed Milestone 1 of Rust + WASM migration: implemented 3-crate Cargo workspace (eleganchart-core, eleganchart-cli, eleganchart-wasm) with full Family 1 layered Sugiyama/bands/columns layout, 9 shapes, 8 profiles, 12 presets, Mermaid/JSON frontends, CLI, and wasm-bindgen build; verified 12/12 TS golden oracle parity cases, 40 seeded property fuzz graphs, CLI E2E, and Chrome PNG visual parity.
* 18:52 **Update**: Separated browser-pure eleganchart/core ESM entrypoint from Node profile loader, modularized editorial-svg into 7 acyclic passes under src/core/editorial/, added ADR 002, standalone binary build script, and browser-purity tests.
* 16:40 **Update**: Added opaque stage/zone header chips above edges, target-aware 2D detours, smart left/right column skip margins, bidirectional opposing-port alignment, priority Z-order, and side-attached pills with foreign-edge-free ticks.
* 15:33 **Update**: Upgraded bands/columns with dynamic 2D hybrid LR+TD stage grids, unified bus corridor stub counters, 0-bend opposing-port alignment, and collinear overlap tests.
* 15:07 **Update**: Added measured presentation selector (recommend, compare, --layout auto, --target, --compare, bestFor metadata) with zero import cycles.
* 14:39 **Update**: Added --layout (flow|bands|columns), --edge-style (rounded|sharp|curved), and spec-bands/spec-columns/circuit presets; updated getting-started.md and architecture.md.
* 14:05 **Update**: Made paper-mono (--preset print) 100% monochrome across all phase, tone, badge, and bus tokens; separated Section 3/4 in readable-long-edges report
* 12:16 **Update**: Added color-coded schematic bus lanes (--sc-bus-0..5), monochrome print overrides, origin anchor dots, pill & mid-highway chevrons, and HTML focusEdge path tracing
* 11:51 **Update**: Implemented two-phase cross-axis placement, smart 1-bend L-connectors, zoned direct bus ports, 2-line compact pills, and wrapped zone titles (-21.1% vs 836f5fd, -61.9% vs 1D)
* 11:16 **Update**: Added 2D hierarchical interval packing, per-gutter wall sizing, compact/balanced/spacious density modes, 8 theme profiles, and 9 presets (--preset/--density)
* 10:14 **Update**: Added 9 C4/flowchart node shapes, nested ' / ' C4 boundary tree-DFS auto-layout with bottom-up L1-L3 envelopes, 36px ER riser margin, 6 extreme C4/ERP/Sequence/TLA+ benchmarks, 34 passing tests, and offline before/after report
* 07:48 **Update**: Complex diagram stress test: fixed colon-ID TLA+ crash in editorial-svg, nested sequence Z-order/backdrops/self-call clip, ER zoned gutter/card routing, timeline section overflow, and layer-stack wrapping/clipPaths; added 29 tests and before/after report

## 2026-12-09
* 23:16 **Update**: Completed Phases 2-3: added Sequence, ER/Class, Timeline, Layer Stack engines, TLA+/Lean 4 formal theme/profile support with live examples, and expanded roadmap
* 23:00 **Update**: Authored getting-started, architecture, and Decision 001; verified 16/16 test suites and Chrome visual renders
* **Creation**: Scaffolded the Eleganchart bundle with `okf init` — see [getting started](getting-started.md).
