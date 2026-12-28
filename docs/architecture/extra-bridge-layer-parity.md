# Extra bridge layer surface rewrite parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintObject.cpp:4115–4266` (`PrintObject::bridge_over_infill`, extra internal bridge layer pass for `eblApplyToAll` and `eblInternalBridgeOnly`):
  - Phase 1 (`:4132–4161`) iterates `lidx in 0..(layers.size() - 1)`, sets `cache.offset_distance` from `layer->regions().front()->flow(frSolidInfill).scaled_width()` (`Flow.hpp:64`), collects `stInternalBridge` surfaces across all regions of `layer`, keeps the last `bridge_angle` on that layer, and filters trivial bridges via two separate `ExPolygons` offsets `offset_ex(shrink_ex(cache.polys, offset), offset)`.
  - Phase 2 (`:4166–4248`) unions `cache.polys` with `union_safety_offset_ex`, then for each region of `m_layers[lidx + 1]`:
    1. Copies all surfaces whose type is neither `stInternal` nor `stInternalSolid` into `keep_surfaces` first.
    2. For each `stInternal` / `stInternalSolid` surface, intersects with `bridging_union` (`ApplySafetyOffset::Yes`) and filters with `offset_ex(shrink_ex(overlap, offset), offset)`.
    3. If `overlap` is empty, appends the original surface to `keep_surfaces`; otherwise appends retagged `stSecondInternalBridge` (later reclassified to `stInternalBridge` at `:4257–4265`) with `bridge_angle = cache.angle + PI / 2` to `next_new_surfaces`, computes `leftover = offset_ex(shrink_ex(diff_ex(s, bridging_union, ApplySafetyOffset::Yes), offset), offset)`, and when `leftover` is non-empty appends `union_safety_offset_ex(leftover)` preserving the original surface type and bridge angle to `next_new_surfaces`.
    4. Replaces `fill_surfaces` with `keep_surfaces` followed by `next_new_surfaces`.
- `src/libslic3r/PrintObject.cpp:2282–2370` (`PrintObject::detect_surfaces_type`, extra external bridge layer pass for `eblExternalBridgeOnly` and `eblApplyToAll`):
  - Computes `offset_distance` from truncated `Flow::scaled_width()` (`ext_perimeter_flow.scaled_width() + perimeter_flow.scaled_width() * max(0, wall_loops - 1)`).
  - Filters `overlap` with two-stage `offset_ex(shrink_ex(overlap, offset_distance), offset_distance)` (`:2348`).

## Ares destination boundary

- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/transaction/extra_bridge.rs`:
  - Replace `union_expolygons(&leftover, &[])` with `union_safety_offset_expolygons(&leftover)` (`PrintObject.cpp:4227`).
  - Replace `opening_ex` (`offset2_ex` single-step path handoff) with two-stage `offset_expolygons(&shrunk, delta)` (`PrintObject.cpp:4156, 4206, 4223`).
  - Match `keep_surfaces` (non-internal surfaces first, then non-overlapping internal surfaces) followed by `next_new_surfaces` (`PrintObject.cpp:4190–4246`).
  - Collect and apply per-layer caches across all regions for `layer_index in 0..(layer_count - 1)` using `input.solid_infill_flow.scaled_width(scale) as f32` from region 0 (`PrintObject.cpp:4132–4185`, `Flow.hpp:64`).
- `crates/ares-core/src/project_slice/prepare_infill/surface_type_detection/extra_bridge.rs`:
  - Replace `opening_ex` with two-stage `offset_expolygons(-offset)` then `offset_expolygons(+offset)` (`PrintObject.cpp:2348`).
  - Compute `offset` from truncated `Flow::scaled_width(scale)` (`PrintObject.cpp:2284–2285`).

## Included and deferred behavior

- Included: exact leftover safety-offset union, two-stage `ExPolygon` shrink-then-expand filtering, `keep_surfaces` + `next_new_surfaces` surface ordering, multi-region per-layer cache indexing, and truncated `scaled_width` offset distance in both extra-bridge passes.
- Deferred: distinct `stSecondInternalBridge` downstream surface role (upstream itself reclassifies `stSecondInternalBridge` back to `stInternalBridge` at `PrintObject.cpp:4257–4265`). Existing Ares single-region cache scaffolding is replaced by the per-layer multi-region loop matching `PrintObject.cpp:4132–4185`.

## Verification

Add a CLI parity test in `crates/ares-cli/tests/orca_parity/sweep_parity/` exercising a stepped mesh with `enable_extra_bridge_layer` set to both `internal_bridge_only` and `apply_to_all` so `leftover` is non-empty on the layer above an internal bridge. Verify RED before the fix and GREEN after the fix in both `official` and `seeded` lanes, plus whole-file equality on large-model cases (`internal_bridge_only` and `apply_to_all`).
