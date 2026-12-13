# By-object printing: per-object first-layer tool order for the unseeded object

This slice ports the unseeded branch of the per-object `ToolOrdering`
construction used by sequential (by-object) printing: the first object,
constructed with `first_extruder == (unsigned int)-1`
(`GCode.cpp:3596,4652`), derives its first-layer tool order from its own
slices only, not from the whole plate. It covers the construction
upstream performs for that object:
`ToolOrdering(object, final_extruder_id)` at `GCode.cpp:4652-4653` with
the initial `-1` seed, followed by
`sort_and_build_data(object, final_extruder_id)`.

## Upstream boundary

Included behaviour, all in
`OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp` unless noted:

- The per-object constructor (`:506-555`). With no seed, it runs
  `generate_first_layer_tool_order(const PrintObject&)` (`:539`, defined
  `:703-752`) and feeds the result to `handle_dontcare_extruder(order)`.
  That function scans only the given object's layers for the first layer
  holding a slice that survives an inward offset of
  `-0.2 * line_width` (the object's own line width), takes the minimum
  contour area per `outer_wall_filament_id` over that layer's regions,
  and orders extruders by descending minimum area. The first entry of
  the order therefore leads layer 0; `apply_first_layer_order` then
  applies any configured first-layer sequence.
- The seeded branch of the same constructor is a separate slice and is
  not changed here; this slice touches only the unseeded path, where the
  generate call above is the upstream behaviour.
- The by-layer constructor (`ToolOrdering(const Print&, ...)`, `:605`)
  uses `generate_first_layer_tool_order(const Print&)` (`:637-701`),
  which pools the same per-extruder minima over every object in the
  print. That pooling is correct for by-layer printing and is not
  changed.
- `sort_and_build_data(const PrintObject&)` (`:479-504`) keeps the
  generate-decided layer-0 order for an unseeded object: with
  `reorder_first_layer == false`, `get_custom_seq` (`:2981-2982`)
  supplies the fixed layer-0 sequence inside the flush reorder.

Deferred: the seeded-object construction (seed present) belongs to its
own slice; dynamic-selector sequential plans (`GCode.cpp:3612-3613`,
`:4646-4651`) are out of scope.

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/sequential.rs`
  builds the first scoped ordering with no seed and each later ordering
  seeded with the previous object's last extruder.
- `tool_ordering/first_layer.rs::resolve_tools`: the combined
  `All | Object` arm currently pools first-layer areas over all objects
  for every non-belt object scope (`scoped` is `None` unless the printer
  is a belt printer). The unseeded `Object` scope instead runs the
  existing per-object generate (`generate(traversal, Some(object))`,
  the form the belt arm and the `ObjectPrescan` arm already use, with
  the object's own line width). `OrderingScope::All` keeps the pooled
  generate, matching the by-layer constructor.
- `generate` itself is not changed: its `scoped` form already iterates
  only the given object's slices and returns an empty order when that
  object has no surviving first-layer slice, matching the `PrintObject`
  overload's early return.
- `tool_ordering.rs::finish_layers` and the reorder layer-0 pinning are
  not changed for the unseeded scope; the pinning already matches
  upstream for `!reorder_first_layer`.

## Verification

Whole-G-code equality (banner line excluded) in both lanes on
Native-resaved multipart plates. The first object carries two parts on
filaments 1 and 2; a later object in one filament lowers the pooled
minimum for that filament and reverses the pooled order relative to the
first object's own order, which is the configuration that exposes the
pooling domain:

- two-object plate, first-object part minima 100 and 81 mm,
  a 3 mm filament-1 object second — the first object's own order
  starts on filament 1, the pooled order on filament 2;
- the same plate with the part sizes and the small object's filament
  exchanged, so the pooled order reverses the other way;
- a three-object plate where the first two multipart objects share the
  same own order and a small object in filament 1 comes third — the
  pooled order differs from both objects' own orders, so the flip is
  attributable to the third object's minimum alone.

Controls that must stay byte-identical: the by-layer print of the same
plate (pooled order on both sides), the single multipart object (no
later object to pool), and the existing by-object and sequential suites,
including belt sequential printing, whose arm already generates
per object.
