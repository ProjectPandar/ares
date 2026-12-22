# Flow-rate calibration top-infill special order

`calib_flowrate_topinfill_special_order` is a per-object boolean option in
OrcaSlicer v2.5.0 (`PrintConfig.cpp:5159`, `PrintConfig.hpp:1441`,
`Preset.cpp:1512`). Native CLI has no calibration switch, but the GUI
flow-rate calibration workflow sets the option on the calibration object
(`src/slic3r/GUI/Plater.cpp:17299`). A saved project therefore carries it in
`Metadata/model_settings.config` as object metadata, and Native CLI can load
and slice that project. The option is the entire reachable calibration state
for this behavior; `CalibMode` and `Calib_Params` remain unreachable from the
CLI.

## Upstream boundary

- `src/libslic3r/Fill/Fill.cpp:1468-1485` builds the surface fill parameters
  and sets `params.can_reverse = false` for Grid (`:1479`).
- `src/libslic3r/Fill/Fill.cpp:1007-1015` assigns
  `top_surface_fill_order` / `bottom_surface_fill_order` for the
  center-based patterns.
- `src/libslic3r/Fill/FillBase.cpp:191-225`
  (`Fill::fill_surface_extrusion`):
  - `:195` initializes `eec->no_sort` from the pattern's `no_sort()`.
  - `:197-198` computes `is_flow_calib` as
    `params.extrusion_role == erTopSolidInfill` and the print object config's
    `calib_flowrate_topinfill_special_order` being true.
  - `:200` computes `keep_fill_order` as `params.fill_order != Default`;
    `:203-205` forces `eec->no_sort = true` when either condition is true.
  - `:214-215` runs `join_close_ends` only for `erInternalInfill` when the
    collection is sortable, passing `params.can_reverse`.
  - `:221-223` calls `set_reverse()` on every newly appended path when
    `!params.can_reverse`, `is_flow_calib`, or `keep_fill_order` is true.
  - `:228` runs `_create_gap_fill` after the collection state is fixed.
  - `:388-391` uses `out->no_sort` to choose fixed-order gap interleaving
    (`insert_gap_fill`) over plain variable-width gap appends.
- `src/libslic3r/ExtrusionEntity.hpp:321-326` implements `set_reverse()` by
  clearing an extrusion path's `can_reverse`; `:126` defaults it to true and
  `:392` makes `ExtrusionPathOriented` non-reversible.
- `src/libslic3r/ExtrusionEntityCollection.hpp:86-90`: a `no_sort`
  collection cannot itself be reversed, and
  `src/libslic3r/GCode.cpp:8990-9000` skips child chaining when `no_sort` is
  set.
- `src/libslic3r/Fill/FillPlanePath.cpp:145-203` separately handles
  plane-path order: `:156-194` applies the flow-calibration center-spiral
  order only to Archimedean chords under the default fill order; a forced
  fill order restores source-path order (`:179-192`) and, for inward, reverses
  the fragment list and each fragment. `FillBase.cpp:197-223` still applies
  to the resulting collection.

## Ares boundary at base

- `crates/ares-core/src/project_slice/group_fills/params/projection.rs`
  projects `fill_order` but not the object flow-calibration option into
  `SurfaceFillParams`.
- `crates/ares-core/src/project_slice/fill_entities/generate.rs` enforces
  `keep_fill_order` on generated collections, but does not compute
  `is_flow_calib`, force `no_sort` for it, or mark the generated paths
  non-reversible.
- `crates/ares-core/src/project_slice/fill_entities/plane_path.rs` forwards
  the object option into `PlanePathFillParams::calibration_order` and already
  implements the Archimedean default-order special order and forced-order
  restoration.
- `crates/ares-core/src/project_slice/fill_entities/gap_residual.rs` receives
  a pattern-local `no_sort` flag from each adapter, rather than the
  effective collection `no_sort` including flow-calibration and forced-order
  state.

## Port

- Carry `flowrate_special_order` (true only for `TopSolidInfill` when the
  object option is enabled) in `SurfaceFillParams`, initialized in projection
  and included in fill-parameter coalescing.
- In `fill_entities/generate.rs`, after a surface's adapters append its
  collections, set `no_sort` and clear reverse permission on every generated
  entity when `flowrate_special_order` or `keep_fill_order` is active. Path
  entities become non-reversible (`Oriented`), matching upstream
  `set_reverse`; variable-width entities clear every contained path's
  `can_reverse`.
- Thread the effective `no_sort` into residual gap handling so full-density
  gap fills use fixed-order interleaving whenever the collection is
  non-sortable, including the flow-calibration and forced-order cases.
- Preserve the existing plane-path special ordering and forced-order
  restoration; their collection is non-sortable and its paths are
  non-reversible under the same rule.

## Included and deferred

**Included:**
- Object metadata `calib_flowrate_topinfill_special_order` parsed through
  `ObjectOptions` and applied to every top-solid-infill pattern.
- Collection `no_sort`, per-path non-reversal, and gap-fill interleaving
  matching `FillBase.cpp:195-228,388-391`.
- Plane-path Archimedean calibration ordering and explicit fill-order
  restoration continue to match Native, including their interaction with the
  special-order flag and collection state.

**Deferred:**
- `CalibMode`, `Calib_Params`, and all GUI calibration generators and
  `GCode.cpp` calibration hooks: no CLI option or 3MF field can request them.
- Calibration towers, pressure-advance patterns, flow-rate test models, and
  any `Plater::calib_*` construction workflows are GUI-only.
- The option has no behavior outside the `TopSolidInfill` role, matching the
  role guard at `FillBase.cpp:197`.
