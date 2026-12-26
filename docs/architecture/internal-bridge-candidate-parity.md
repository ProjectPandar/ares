# Internal bridge candidate gathering and ordering parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintObject.cpp:3134–3182` (`PrintObject::detect_overhangs_for_lift` / `prepare_infill` internal bridge candidate pass):
  - Collects the full lower-layer `fill_expolygons` (`unsupported_area`) and `lower_layer_solids` without AABB zone-clipping before `closing(..., SCALED_EPSILON)`, `shrink(..., expansion_multiplier * spacing)`, `shrink(lower_layer_solids, 1 * spacing)`, `expand(..., (1 + expansion_multiplier) * spacing)`, and `diff(...)`.
  - Under `dont_filter_internal_bridges = nofilter`, `expansion_multiplier = 1` and every `stInternalSolid` surface is emitted as a candidate (including those with empty `new_polys`).
- `src/libslic3r/PrintObject.cpp:3657–3661` (`construct_anchored_polygon`): sorts scan sections with Linux libstdc++ `std::sort`.
- `src/libslic3r/PrintObject.cpp:3764–3773` (`bridge_over_infill` candidate presort): presorts per-layer candidates by bounding-box `min` with Linux libstdc++ `std::sort` (breaking ties among empty `nofilter` candidates identically to GCC introsort).
- `src/libslic3r/PrintObject.cpp:3996` (`bridge_over_infill` postprocessing): computes the opening radius as `flow.scaled_spacing() * 0.75f` in `f32`.

## Ares destination boundary

- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/candidates.rs` and `candidates/aabb.rs`:
  - Remove the Ares-only `select_clip_zones` / `append_clipped_expolygon` pre-clipping of lower-layer polygons before `closing`/`shrink`/`expand`/`diff`, which introduced artificial zone-boundary edges and perturbed Clipper output under `dont_filter_internal_bridges = nofilter`. Keep parallel `build_unsupported` / `build_solids` evaluation and post-diff per-surface AABB filtering (`collect_local_unsupported`).
- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/candidate_ordering.rs`:
  - Replace `fixed_msvc_sort_by` with `fixed_gcc_sort_by` to match Linux `std::sort`.
- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/anchored_polygon/sections.rs`:
  - Replace `fixed_msvc_sort_by` with `fixed_gcc_sort_by` to match Linux `std::sort`.
- `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/candidate_bridge_postprocessing.rs`:
  - Compute `opening_delta` as `(sampling.spacing as f32) * 0.75_f32` to match `flow.scaled_spacing() * 0.75f`.

## Included and deferred behavior

- Included: unclipped lower-layer unsupported-area computation in `gather_layer`, GCC `std::sort` parity for candidate presort and scan-section sort, and `f32` opening delta in bridge postprocessing.
- Deferred: no change to `dense_below` `diff_expanded` fast-path (non-dense layers use `diff(unsupported_area, expand(lower_layer_solids, reach))` identically, and dense lower layers already match in the parity suite).

## Verification

Add CLI parity tests in `crates/ares-cli/tests/orca_parity/sweep_parity/internal_bridge_nofilter.rs` slicing `tests/parity/spiral-vase-narrow-layers/extruder_idler.obj` with `dont_filter_internal_bridges = nofilter` under both `crosshatch` and `grid` sparse infill patterns. Verify RED before the fix and GREEN after the fix in both `official` and `seeded` Native 2.5.0 lanes.
