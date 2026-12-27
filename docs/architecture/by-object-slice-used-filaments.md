# By-object slice-used filament lists and origin travel

Source boundary: `OrcaSlicer/src/libslic3r/Print.cpp:3670-3696`,
`ToolOrdering.cpp:506-545`, `Print.cpp:3809-3814`,
`GCodeWriter.cpp:873-896,980-1140,1214`, and
`GCode.cpp:3030,4046,4064,4289,4748,5538` (all v2.5.0 `40ecc66f7`).

For by-object prints, `Print::process` collects the per-instance tool orderings
once in model order (`Print.cpp:3683-3696`): the same collection feeds the
early grouping input and both sorted unique filament lists (the print-wide list
and the layer-0 list). Each per-object ordering is constructed without custom
tool changes (`ToolOrdering.cpp:506-533`) and seeded with
`initial_extruder_id = -1`, so a layer whose filament collections are all
overridable (for example with `flush_into_objects=1`) still resolves its
don't-care tool from that object's own first-layer order
(`ToolOrdering.cpp:530-545`). The belt-brim bands are included in this same
per-object collection.

The lists are published through `set_slice_used_filaments` and read by the
G-code header (`GCode.cpp:4289-4297`), physical-unprintable validation
(`GCode.cpp:3030`), `is_all_bbl_filament` (`GCode.cpp:4046-4049`),
`has_tpu_in_first_layer` and the highest-bed-temperature formula
(`GCode.cpp:4064-4066`, `GCode.cpp:5532-5541`), and wipe-tower integration
(`GCode.cpp:4748`). By layer, the lists come from the global tool ordering
(`Print.cpp:3809-3813`), including its priming order and custom tool changes.

The sequential origin travel follows `GCodeWriter.cpp:873-896,980-1140`: the
initial-layer travel speed applies when the move takes a lift or has no Z
movement, and for every further point of a routed path; only a Z move without
a lift uses the plain travel speed. Tool identity does not select the speed.
The origin `motion/origin.rs` implementation follows the same lift/Z-move
branch selection used by the origin-travel fix.

## Included behavior

- Collect the per-object listing once in model order with instances and belt
  brim; use it for the early grouping input and both published filament lists.
- Read the published lists in the header, first-layer placeholder checks,
  first-layer bed-temperature calculation, wipe-tower integration, and archive
  limit masks.
- Select origin travel speed by the writer's lift/Z-move state and pointwise
  path rule rather than tool-change branch.
- Keep `is_extruder_used` on its existing tool-ordering path.

## Deferred behavior

- None. Filament-map config write-back and published grouping maps are covered
  by a separate document.
