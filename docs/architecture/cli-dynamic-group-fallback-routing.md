# Dynamic grouping request routing and range fallback

## OrcaSlicer v2.5.5 boundary

Source pin: `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`.

- `src/libslic3r/Print.cpp:5141-5156` enables selector regrouping only for
  `enable_filament_dynamic_map`, `Auto For Flush`, more than one nozzle, and
  no used mixed slot. `ToolOrdering.cpp:3098-3138` gates the per-range plan on
  that predicate even when the static scope helper rejects the request.
- `GCode/ToolOrdering.cpp:1909-1933,1955-1958` runs the range fallback for
  single-extruder-per-head printers: the TPU split map at `:1910-1914`, the
  physical/unprintable enumeration at `:1916-1919`, and the master-extruder
  preference only in Auto For Flush (`:1924-1933`). The dynamic branch
  (`:3132-3162`) writes back the planned extruder map and keeps the layered
  nozzle result used by wipe-tower planning (`Print.cpp:3798-3823`).

## Rust boundary

`crates/ares-core/src/project_slice/gcode_emit/tool_ordering/recommend/group_pass.rs`
used only the static scope helper, so a dynamic request rejected by that helper
never ran the dynamic route. `filament_group/dynamic/mod.rs` also accepted used
mixed slots and did not select the TPU split map for single-head automatic
ranges; the wipe-tower planner treated an empty planned nozzle list as no
layer-group result instead of publishing the empty group.

Route dynamic requests through `is_dynamic_requested` when the static scope is
false, suppress dynamic regrouping for used mixed slots, implement the TPU /
enumeration / Auto For Flush master-preference fallback for single-head ranges,
and publish the empty layered group for tower planning.

## Verification

Use Native and Ares on `nozzle-reader-clearance/mixed-short-matrix.3mf` and
`filament-group-flush-restriction-pairs/x2d_pla_both_heads_reach_models.3mf`
with the multi-object dynamic CLI vectors. Compare process status, output files,
normalized result reports, map headers and full G-code.
