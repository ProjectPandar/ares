# Belt brim orphan toolchange and empty plans

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.

## Upstream boundary

- `PrintObject.cpp:1369-1393` defines `has_belt_brim()` from the tilted-belt
  configuration (purge prism excluded, `brim_type` and width tests, no raft).
  `PrintObject.cpp:1395-1408` returns the lowest positive
  `outer_wall_filament_id` over `num_printing_regions()` (`Print.hpp:500-501`,
  the shared `all_regions` table), defaulting to 1.
- `BeltBrim.cpp:507-581` builds `by_layer` with one
  `ExtrusionEntityCollection` per object layer; a layer whose clipped pieces are
  empty keeps an empty entry in the vector. `BeltBrim.cpp:583-606` does the same
  for prologue bands. `make_belt_brim()` returns early without storing the
  vectors when the footprint or brim region is empty, while `has_belt_brim()`
  stays true.
- `GCode/ToolOrdering.cpp:1005-1033` pushes the brim filament on the tool list
  only for prologue bands with non-empty `fills` and layers with non-empty
  `by_layer[i]`. That registration is already mirrored by
  `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/initialize.rs`.
- `GCode.cpp:8134-8162` is the orphan sweep after the per-tool passes of every
  processed layer. When `print.has_belt_brim()` (`Print.cpp:870-873`, any
  object has a belt brim) it walks each `LayerToPrint` with an `object_layer`
  whose object has a belt brim, records the layer as emitted, selects the brim
  filament when the active filament differs, and then calls
  `generate_object_brim()`. `GCode.cpp:6020-6052` returns empty G-code when the
  layer index is outside `by_layer` or the entry is empty, so the tool change
  remains even though no brim extrusion follows. An object with an empty brim
  region and an empty `by_layer` vector therefore still gets that no-op tool
  change on layers where its brim-filament pass was not visited.
- `GCode.cpp:7586-7619` marks the layer emitted during the matching filament
  pass even when `generate_object_brim()` returns empty for an empty band.

## Ares destination boundary

- `crates/ares-core/src/project_slice/belt/brim/mod.rs` (`BeltBrimPlan`,
  `BeltBrimPlan::generate`, `brim_filament`)
- `crates/ares-core/src/project_slice/gcode_emit/layers/belt_brim.rs` (`Chunk`,
  `take_coincident`, `sweep`)

## Included behaviour

- Keep a `BeltBrimPlan` for every object whose `has_belt_brim()` is true, even
  when `generate()` cannot build a footprint or brim region. Its `by_layer`
  vector has one empty band per physical layer, its prologue is empty, and its
  filament is still the lowest positive outer-wall filament over the shared
  printing regions.
- `Chunk::new` records every scheduled object layer of a belt-brim object,
  including layers with an empty band. A matching brim-filament visit consumes
  the entry without emitting; an unconsumed entry selects the brim filament in
  the sweep even when the band is empty, and emits the band only when paths are
  present. The projected-origin restore stays behind the emitted-band flag, so
  empty sweeps leave the wipe path untouched on every non-belt layer.
- Tool-ordering registration (`ToolOrdering.cpp:1005-1033`), layer collection
  (`belt_object_layer_prints_something`), and prologue emission stay on the
  non-empty band conditions already matching upstream.

## Deferred

- No changes to belt-brim geometry, line clipping, obstacle handling, or tool
  ordering push conditions.
- Wipe-tower placement, purge-prism handling, and non-belt brim emission are
  unchanged.

## Failure modes

- Returning `None` for an object with `has_belt_brim()` but an empty region
  drops the orphan sweep tool change on the remaining object layers.
- Filtering empty bands out of `Chunk::new` suppresses the sweep tool change
  even though Native only checks the band inside `generate_object_brim()`.
- Marking only non-empty bands consumed lets a visited brim pass re-emit a
  duplicate tool change in the sweep.
- Using a per-object printing-region subset that omits shared painted or
  modifier regions selects the wrong brim filament.
