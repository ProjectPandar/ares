# First-Layer Hull With a Filtered Brim Area That Emits No Paths (`Print.cpp:3862-3872`, `Brim.cpp:725-751,963-984`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Brim.cpp:725-751,963-984`:
  - `outer_inner_brim_area` returns the filtered brim area (`islands_area`) after bed/contact filtering; `make_brim` copies that area to `islands_area` and computes per-object bounding boxes from the same filtered `brimAreaMap` entries even when `makeBrimInfill` produces no extrusion entities.
- `OrcaSlicer/src/libslic3r/Print.cpp:3862-3872`:
  - `Print::first_layer_convex_hull` unions `first_layer_islands()` with `islands_area` before adding skirt and wipe-tower corners.
- `OrcaSlicer/src/libslic3r/GCode.cpp:3925-3933`:
  - The header hull consumers (`first_layer_print_min/max/size`, `first_layer_print_convex_hull`) derive from that convex hull.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/brim/owner.rs::finalize_areas`:
  - Accumulate each non-empty filtered entry area into the plan's `area_all` even when its generated infill paths are empty; keep a `BrimPlan` whenever `area_all` is non-empty, while leaving `instances` empty for no-path entries so emission and grouping stay inert.
  - The existing `covered_hull`, `covered_bounds`, `owner_area_bounds`, `first_layer_convex_hull`, and placeholder bounds then consume the same filtered area as Native.
- Do not modify `crates/ares-core/src/project_slice/gcode_emit/brim/groups.rs`.

## Included Upstream Behavior

- First-layer header bounds, `first_layer_print_min/max/size` placeholders, first-layer hull consumers, and `plate_N.json` bounds include a filtered brim area that has no emitted infill paths.
- The SMFix header and a start-G-code placeholder probe match Native on the empty-path brim-ears project.

## Deferred Upstream Behavior

- Skirt/brim grouping ownership remains owned by the existing `brim/groups.rs` implementation.
