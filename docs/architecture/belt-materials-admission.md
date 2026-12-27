# Belt materials admission removal and painted slicing frame

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.

## Upstream boundary

- `Print.cpp:689-727,772-804` and `ToolOrdering.cpp:1799-1806,3063-3090`
  order the filament slots actually requested by each object, including two
  independent heads and mixed virtual slots. There is no belt-printer
  multi-filament refusal in `Print.cpp:2145-2161` or `Print.cpp:2304-2309`.
- `GCode.cpp:4383-4387,4464-4466,5581-5616` selects startup and tool-change
  temperatures from the resolved filament/extruder assignment.
- `GCode.cpp:8275-8298` validates the flush matrix against
  `filament_count * filament_count * flush_multiplier.size()`, not the
  nozzle count. `PrintConfig.hpp:2692-2703` slices that matrix per nozzle,
  and `ToolOrdering.cpp:2862-2890` uses the sliced table when reordering
  extruders. A short table that the official program accepts is outside the
  valid comparison set: the official code reads past its own sliced buffer;
  Ares treats missing entries as zero so it never panics.
- `PrintObjectSlice.cpp:203-206,1399-1420` applies the belt preslice
  transforms (`BeltSliceStrategy.cpp:12-80`, including rotation, remap and
  lift) before MM segmentation. `MultiMaterialSegmentation.cpp:2264-2275`
  projects painted facets with `print_object.trafo_sliced()`, which already
  contains the belt transform and centering.

## Ares destination boundary

- `crates/ares-core/src/project_slice/belt/admission.rs`
- `crates/ares-core/src/project_slice/belt/filament_admission.rs` (removed)
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/reorder.rs`
- `crates/ares-core/src/project_slice/centering.rs`
- `crates/ares-core/src/project_slice/region_slices/painted/mod.rs`
- `crates/ares-core/src/project_slice/region_slices/painted/fuzzy.rs`
- `crates/ares-core/src/project_slice/support_material/facet_projection.rs`

## Included

- Remove the `materials` admission check and `filament_admission.rs`.
- In `reorder::nozzle_matrix`, read out-of-range flush entries as `0.0` so a
  short table cannot panic; keep a native-matrix parity test (18 entries for
  3 filaments x 2 nozzles, one multiplier per nozzle) and an Ares-only
  no-panic test for the short table.
- Share the sliced object frame helper in `centering.rs` between painted MM
  segmentation, painted fuzzy skin, and painted support projection; use the
  belt `centered_transform` plus zero center on tilted belts.
- Convert the existing belt multi-filament refusal parity cases to Native
  comparisons.

## Deferred

- Byte parity for malformed short flush tables is not claimed because the
  official implementation reads beyond the per-nozzle slice.
