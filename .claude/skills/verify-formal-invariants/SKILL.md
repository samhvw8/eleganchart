---
name: verify-formal-invariants
description: "Run and maintain the Lean 4 and TLA+ formal checks covering eleganchart's layout geometry, orthogonal strip index, two-page crossing deltas, rendering pipeline stages, and spatial epoch cache coherence. Use whenever editing crates/eleganchart-core/src/editorial/{mod.rs,geometry.rs,banded_layout.rs,flow_layout.rs,route_polish.rs,deconflict.rs} or crates/eleganchart-core/src/lib.rs, or when running /maintain-formal-verification-skill."
---

# Verify Formal Invariants (`eleganchart`)

This project verifies critical layout geometry, spatial-cache invalidation, and stage-ordering promises with **Lean 4** (`EleganchartInvariants.lean`, unbounded algebraic/geometric proofs with zero axioms) and **TLA+** checked via **`everystate`** (`RenderPipeline.tla` and `SpatialCacheCoherence.tla`, exhaustive state-space checks).

## Sync Record

- **Last verified commit (`HEAD`):** `570a57f3be3881ed359b3f500d94b794e8976772` (`feat(core): complete Rust diagram engine, importers, exports, and 12.48x scaling optimizations`, synced 2026-12-13).
- **One-command full gate:** `mise run verify` (runs `--doctor`, static syntax/WASM checks, Lean 4 axiom-free proof check + SVG/HTML export, both TLA+ checks + statecharts, Node ESM WASM smoke test, and geometric invariants).
- **Maintenance:** After edits that bypassed this skill, run `/maintain-formal-verification-skill`. Move the sync commit forward **only** after confirming the model/proof matches the edited Rust code and re-running the broken-variant check.

## Coverage Map

### 1. Lean 4 Core & Scaling Proofs (`formal/lean/EleganchartInvariants.lean`)

- **Tool:** `lean` (`4.34.1`, toolchain in `formal/lean/lean-toolchain`).
- **Command:**
  ```bash
  lean formal/lean/EleganchartInvariants.lean
  ./target/release/eleganchart lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_core_invariants --tactics --out dev/out/verify/lean-proof
  ./target/release/eleganchart lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_scaling_invariants --tactics --out dev/out/verify/lean-scaling
  ./target/release/eleganchart lean formal/lean/EleganchartInvariants.lean EleganchartInvariants.eleganchart_extended_invariants --tactics --out dev/out/verify/lean-extended
  ```
- **Properties proved (0 axioms, 0 `sorry` across all 13 `#print axioms` checks):**
  1. `chain_all_suffix_disjoint`: horizontal gap separation entails suffix-wide bounding-box disjointness (`DisjointX`).
  2. `rank_monotonic_along_path` / `dag_rank_acyclic`: strict topological rank progress rules out cycles.
  3. `route_all_points_in_canvas` / `route_append_orthogonal`: orthogonal route containment and join closure.
  4. `port_offset_strictly_mono` / `port_offset_injective` / `port_fits_side`: positive port padding guarantees strictly ordered, distinct port coordinates within side length.
  5. `ortho_strip_hit_soundness`: 1D `OrthoSeg` strip index bucket bounds (`s0..s1`, `r0..r1`) never skip an intersecting horizontal/vertical segment pair.
  6. `two_page_1opt_delta_exact` & `two_page_2opt_opp_adj_delta_exact`: incremental 1-opt (`deg - 2 * same`) and adjacent opposite-side 2-opt (`dc_i + dc_j - 2`) crossing balances match brute-force re-evaluation.
  7. `swap_pair_unrelated_unchanged`: swapping `(i, j)` leaves every index outside `{i, j}` unchanged, justifying delta-only crossing updates.
  8. `halo_overlap_soundness`: monotone bounding-box padding preserves every overlapping interval pair.
  9. `partition_prefix_disjoint_and_bounded`: contiguous gap-separated layout blocks remain disjoint and bounded (`swimlane`, `sequence`, `packet`, `timeline`).
  10. `prefix_sum_conservation`: accumulated prefix-sum spans stay contiguous and bounded (`sankey`, `xychart`/`pie`).
- **Covered Rust code:**
  - `crates/eleganchart-core/src/editorial/mod.rs` (`SegGrid`, `OrthoSeg`, `h_strips`, `v_strips`, `seg_overlaps_any`, `epoch_bounds`, `invalidate_valid_near`)
  - `crates/eleganchart-core/src/editorial/geometry.rs` (`partition_two_page_intervals`, `assign_ranks`)
  - `crates/eleganchart-core/src/editorial/banded_layout.rs` (`swap_pair_improves`, `local_swap_cost`)
  - `crates/eleganchart-core/src/editorial/flow_layout.rs` (`optimize_bus_slots`, `BusStub`)
  - `crates/eleganchart-core/src/{swimlane.rs,sequence.rs,packet.rs,timeline.rs,sankey.rs,xychart.rs}` partition and prefix-sum bounds
- **Bounds & assumptions:** Integer grid coordinates (`Nat`) for geometric proofs; non-negative weights and degrees (`Nat`). IEEE-754 `f64` rounding/epsilons (`0.01`, `1e-6`) and font-width text measurement stay outside Lean's exact integer model and are covered separately by the 200-seed differential test `incremental_partition_matches_brute_force_oracle` and `crates/eleganchart-core/tests/invariants.rs`.

### 2. TLA+ Rendering Pipeline (`formal/tla/RenderPipeline.tla` + `.cfg` + `.view.json`)

- **Tool:** `everystate` (install via `mise use -g github:mattzcarey/everystate` if missing); inspect violations or passing graphs with `/statechart`.
- **Command:**
  ```bash
  everystate -config formal/tla/RenderPipeline.cfg formal/tla/RenderPipeline.tla
  ./target/release/eleganchart tla formal/tla/RenderPipeline.tla --config formal/tla/RenderPipeline.cfg --view formal/tla/RenderPipeline.view.json --out dev/out/verify/tla-pipeline
  ```
- **Properties:** `TypeOK`, `RenderRequiresLayout` (`Layered`/`Routed` require `layoutDone`; `Rendered` with `outputMode = "geometric"` requires `layoutDone /\ boundsPositive /\ inputFormat # "none" /\ family # "none"`; `Rendered` with `outputMode = "text"` allows direct text/ASCII export from `Parsed` once `inputFormat` and `family` are resolved), and `BoundsPositive` (`Layered`/`Routed`/geometric `Rendered` stages have positive bounds).
- **Covered Rust code:** `crates/eleganchart-core/src/lib.rs`, `crates/eleganchart-core/src/document.rs` (`parse_from_format`, `DiagramDocument`, `DiagramDocument::render` lines 356–415), and `crates/eleganchart-core/src/editorial/mod.rs` top-level dispatch.
- **Bounds:** `Formats == {"mermaid", "json", "dot", "d2", "puml", "excalidraw"}`, `Families == {"graph", "structured", "formal"}`, `outputMode \in {"none", "geometric", "text"}` (`115` distinct reachable states, `186` steps).

### 3. TLA+ Spatial Cache & Epoch Invalidation (`formal/tla/SpatialCacheCoherence.tla` + `.cfg` + `.view.json`)

- **Tool:** `everystate` (`everystate -config ...`); read any invariant violation counterexample using the `/statechart` skill (use `/statechart` for shortest-path diagnosis and graph rendering).
- **Command:**
  ```bash
  everystate -config formal/tla/SpatialCacheCoherence.cfg formal/tla/SpatialCacheCoherence.tla
  ./target/release/eleganchart tla formal/tla/SpatialCacheCoherence.tla --config formal/tla/SpatialCacheCoherence.cfg --view formal/tla/SpatialCacheCoherence.view.json --out dev/out/verify/tla-spatial-cache
  ```
- **Properties:** `TypeOK`, `EpochMonotonic` (`cell_vers[c] <= cur_epoch`), `ValidEpochMatchesGrid` (every route marked `route_epoch_valid[r] = TRUE` holds the current grid epoch of its cell), `CleanFlagMatchesGrid` (every route marked `route_clean_valid[r] = TRUE` matches `cell_vers[route_cell[r]]`, covering `cross_valid` and `route_no_ov`), `PairFailTupleBounded` (`last_fail_v1 <= route_ver[1] /\ last_fail_v2 <= route_ver[2] /\ last_fail_ep <= cur_epoch`).
- **Covered Rust code:**
  - `crates/eleganchart-core/src/editorial/mod.rs` (`SegGrid::cur_epoch`, `cell_vers`, `max_cell_ver`, `invalidate_valid_near`, `mark_routes_near_segs`)
  - `crates/eleganchart-core/src/editorial/route_polish.rs` (`route_ver`, `route_epoch`, `route_epoch_valid`, `cross_valid`, `failed_pairs`)
  - `crates/eleganchart-core/src/editorial/deconflict.rs` (`route_ver`, `route_epoch`, `route_epoch_valid`, `route_no_ov`, `last_fail`)
- **Bounds & assumptions:** `Routes == {1, 2}`, `Cells == {1, 2}`, `MaxEpoch == 2` (`470` distinct reachable states, `1,388` generated states). Models `MoveRoute` atomically bumping `cur_epoch`, `cell_vers`, `route_ver`, `invalidate_valid_near`, and `mark_routes_near_segs`.

## Judging Failures: Bug vs Drift

1. **Bug in product code:** Any `ValidEpochMatchesGrid` counterexample where `MoveRoute` mutates grid cells without invalidating neighbor `route_epoch_valid[q]`, or a `two_page_2opt` change without compensating for shared opposite-side edges. Inspect the real Rust diff before touching the model.
2. **Model/proof drift:** Intentionally changing pipeline stages (e.g., adding a new `Format`/`Family` or splitting `invalidate_valid_near` into two explicit phases). Update `.tla`/`.lean` directly from the edited Rust code, confirm a broken variant still fails, then move the sync commit forward.
