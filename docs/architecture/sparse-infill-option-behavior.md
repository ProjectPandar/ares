# Sparse infill option behavior

The source is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
The public slice API and CLI must both match the complete Native G-code for the
two settings below. Each test edits a synthetic 10 mm cube project in memory and
checks that the option changes Native sparse extrusion geometry before comparing
both the control and the enabled setting.

| Option | Upstream behavior under `src/libslic3r/` | Existing Rust boundary under `crates/ares-core/src/` |
| --- | --- | --- |
| `sparse_infill_smooth_factor` | `Fill/Fill.cpp:1040–1044` projects the percentage for supported sparse patterns. `Fill/FillPlanePath.cpp:340–353` runs the path through the corner smoother when the factor is active. | `project_slice/group_fills/params/projection.rs` and `project_slice/fill_entities/plane_path.rs` project the factor into the Hilbert path generator. The cube uses 20% Hilbert infill with smoothing of 0% and 35%. |
| `infill_complete_top` | `Fill/Fill.cpp:960–961,1475–1476` forwards the flag to `Fill/Fill3DHoneycomb.cpp:296–322,391–398`, where the grid can add top sections between layers. | `project_slice/group_fills/params/projection.rs` and `project_slice/fill_entities/three_d_honeycomb.rs` pass the flag to the existing `fill/three_d_honeycomb/grid.rs` construction. The cube uses 20% 3D honeycomb with three shells at each end. |

This adds tests of the existing Rust rewrite. Other sparse patterns, densities,
and anchoring paths are outside this scope.

## Printer UI capabilities

- `support_cooling_filter` is defined in `src/libslic3r/PrintConfig.cpp:4627–4631`.
  It controls which accessory setting can be edited in
  `src/slic3r/GUI/Tab.cpp:6802–6806`.
- `support_fast_purge_mode` is defined in `src/libslic3r/PrintConfig.cpp:8946–8954`.
  It selects the purge dialog in `src/slic3r/GUI/Plater.cpp:3312–3321`. The
  dialog writes `prime_volume_mode`, and `src/libslic3r/GCode.cpp:8314–8318`
  excludes the capability itself from the G-code footer.

Both flags describe GUI capabilities and are outside the slicing test scope.
