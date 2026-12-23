# By-object `object_bottom_z` from the object front layer

Upstream boundary: `src/libslic3r/GCode/ToolOrdering.cpp` —
`ToolOrdering::sort_and_build_data(const PrintObject&, ...)` (`:479-505`)
passes `object.layers().front()->print_z - object.layers().front()->height`
(`:491`) to `fill_wipe_tower_partitions` (`:1077-1101`, second pass
`:497-503`). The print-wide overload (`sort_and_build_data(const Print&, ...)`,
`:443-460`) instead keeps the last object's first extruding layer bottom
(`:451-458`); that is the by-layer value and stays unchanged.

## How `object_bottom_z` turns into an emitted layer

1. `fill_wipe_tower_partitions` marks every layer tools entry below it
   `lt.has_wipe_tower |= ... || (!belt_printer && lt.print_z < object_bottom_z + EPSILON)`
   (`ToolOrdering.cpp:1088-1093`).
2. Vertical continuity (`ToolOrdering.cpp:1135-1186`) marks every entry
   sandwiched between the first and last `has_wipe_tower` entries and seeds an
   empty `extruders` vector from the nearest non-empty neighbour's last (or
   following first) extruder.
3. `GCode::process_layer` returns an empty `LayerResult` before any
   layer-change output when `layer_tools.extruders.empty()`
   (`GCode.cpp:6586,6639-6641`). A marked and seeded entry is therefore
   emitted as a layer-change section even when it has no object or support
   geometry; an unmarked empty entry produces no G-code at all.
4. `GCodeProcessor` replaces the header placeholder `; total layer number`
   with `m_layer_id`, the number of emitted layers (`GCodeProcessor.cpp:
   1329-1332`), while `m_layer_count` (`GCode.cpp:3501-3532`), which feeds
   `; total layers count` (`:4950`) and progress denominators, keeps counting
   every distinct object/support Z in both print sequences.

## Ares destination

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering.rs::collect_layers`
  (`:234-255`). `OrderingScope::All` keeps the first-extruding-layer sweep over
  the last object. `OrderingScope::Object` and `OrderingScope::ObjectPrescan`
  (used by `sequential::build`, `sequential_filament_layers`, and static/dynamic
  by-object orderings) must take `physical_layers().first()`'s
  `print_z - height`.
- `partitions::fill` and `continuity` (`tool_ordering/partitions.rs`) already
  mirror `ToolOrdering.cpp:1077-1101,1135-1186`; no second rule is added.
- `layers/drive.inc` skips a chunk whose `tools_for_layer(group_z)` is empty
  (`cooling.empty_layer`), mirroring `GCode.cpp:6639-6641`.
  `processor/export_stream.rs:279` produces the header layer count from emitted
  layers; `layers/schedule.rs` raw-Z count and `object_counts::count` keep the
  footer and progress count (`GCode.cpp:3501-3532`).

### Confirmation that the same step causes the divergence

`floating-indep1.3mf` places a floating cube at z=20..30 with independent
normal support. By-object, the scoped value is currently taken from the first
extruding layer (object bottom 20.0), so `partitions::fill` marks every empty
object-grid layer below 20, `continuity` seeds them, and `drive.inc` emits them:
Ares produces 204 layer changes against Native's 106 for one object and 408
against 212 for two objects. With the scoped value taken from the front layer
(0.2 - 0.2 = 0.0), no sub-object layer is marked (prime tower is disabled and
all partition counts are zero), continuity finds no marked range, the empty
layers keep empty `extruders`, and the existing drive skip removes them. No
additional rule is needed; if a witness still differs after this change, the
cause is elsewhere and must be reported.

## Included / deferred

- Included: scoped `Object`/`ObjectPrescan` `object_bottom_z`; shared by
  static sequential and dynamic sequential plan/stitch orderings.
- Unchanged: print-wide `All` sweep (by-layer control, watertight prints, and
  wipe-tower continuity seeding); belt behavior (upstream scoped overload also
  uses the front layer); `fill_wipe_tower_partitions` marking, continuity,
  schedule counts, and header/footer placeholders.
- Deferred: none.
