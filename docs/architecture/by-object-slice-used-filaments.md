# By-object slice-used filament lists and first-layer placeholders

Source boundary: `OrcaSlicer/src/libslic3r/Print.cpp:3670-3696`,
`ToolOrdering.cpp:506-545`, `Print.cpp:3809-3814`,
`GCodeWriter.cpp:1214`, and `GCode.cpp:3030,4046,4064,4289,4748,5538`
(all v2.5.0 `40ecc66f7`).

For by-object prints, `Print::process` builds both slice-used filament lists
from a per-object `ToolOrdering(object, -1)` constructed without custom tool
changes (`ToolOrdering.cpp:506-533`): each object's layer tools feed the sorted
unique print-wide list (`Print.cpp:3683-3695`), while the layer-0 tools of each
instance feed the sorted unique first-layer list (`Print.cpp:3690-3694`). Each
listing ordering is seeded with `initial_extruder_id = -1`, so a layer whose
filament collections are all overridable (for example with
`flush_into_objects=1`) still resolves its don't-care tool from that object's
own first-layer order (`ToolOrdering.cpp:530-545`). The same listing pass feeds
the early grouping input in `Print.cpp:3681-3715`; the per-object printing
orderings later seed from the previous object's final extruder.

The lists are published through `set_slice_used_filaments` and read by the
G-code header (`GCode.cpp:4289-4297`), physical-unprintable validation
(`GCode.cpp:3030`), `is_all_bbl_filament` (`GCode.cpp:4046-4049`),
`has_tpu_in_first_layer` and the highest-bed-temperature formula
(`GCode.cpp:4064-4066`, `GCode.cpp:5532-5541`), and wipe-tower integration
(`GCode.cpp:4748`). By layer, the lists come from the global tool ordering
(`Print.cpp:3809-3813`), including its priming order and custom tool changes.

Ares currently derives the header from the global ordering
(`header.rs:75-88`) and leaves `has_tpu_in_first_layer` and
`is_all_bbl_filament` over the entire configured palette
(`placeholders.rs:298-306`); the first-layer temperature list and archive/wipe
tower consumers also read the global ordering or full palette. The sequential
same-tool transition also uses the normal travel speed instead of the writer's
first-layer travel speed (`GCodeWriter.cpp:1214`) when the preceding
single-layer object leaves the writer's first-layer flag set.

## Included behavior

- Compute slice-used and first-layer-used lists once in the schedule stage:
  by layer from the global ordering, by object from each object's unsorted
  per-object collection without custom tool changes, sorted and deduplicated.
- Feed the early by-object grouping with each object's own listing layers so
  per-object don't-care resolution and `flush_into_objects` match Native.
- Read the published lists in the header, the first-layer placeholder checks,
  the first-layer bed-temperature calculation, wipe-tower integration, and
  archive limit masks.
- Use the writer's first-layer travel feedrate for the sequential same-tool
  origin transition (`GCodeWriter.cpp:1214`).
- Keep `is_extruder_used` on its existing tool-ordering path.

## Deferred behavior

- None. Filament-map config write-back is covered by a separate change.
