# Dynamic grouping request routing and range fallback

## OrcaSlicer v2.5.0 boundary

Source pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/libslic3r/Print.cpp:5057-5072` enables selector regrouping only for
  `enable_filament_dynamic_map`, `Auto For Flush`, more than one nozzle, and
  no used mixed slot. `ToolOrdering.cpp:3020-3060` gates the per-range plan on
  that predicate even when the static scope helper rejects the request.
- `GCode/ToolOrdering.cpp:1831-1855,1877-1880` runs the range fallback for
  single-extruder-per-head printers: the TPU split map at `:1832-1836`, the
  physical/unprintable enumeration at `:1838-1841`, and the master-extruder
  preference only in Auto For Flush (`:1846-1855`). The dynamic branch
  (`:3054-3084`) writes back the planned extruder map and keeps the layered
  nozzle result used by wipe-tower planning (`Print.cpp:3715-3740`).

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
