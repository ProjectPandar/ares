# By-object printing: seeded per-object tool ordering

This slice ports the seeded branch of the per-object `ToolOrdering`
construction used by sequential (by-object) printing. It covers the
construction upstream performs for every object after the first:
`ToolOrdering(object, final_extruder_id)` at `GCode.cpp:4652-4653`,
where `final_extruder_id` is the previous object's last extruder
(`GCode.cpp:3596,4660`), followed by
`sort_and_build_data(object, final_extruder_id)`.

## Upstream boundary

Included behaviour, all in
`OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp` unless noted:

- The per-object constructor (`:506-555`). It collects the object's
  layer extruder sets, then branches on the seed: the adhesion-based
  `generate_first_layer_tool_order(object)` (`:539`, defined `:703`)
  runs only when `first_extruder == (unsigned int)-1`. With a seed, only
  `handle_dontcare_extruder(first_extruder)` (`:334-419`) runs: in the
  1-based domain it rotates the seed extruder to the front of every
  layer, resolves the `0` dontcare placeholder (a lone `0` layer takes
  the running last extruder; a leading `0` is dropped), applies the
  first-layer soluble/custom-sequence preference on layer 0, and
  reindexes to 0-based.
- `sort_and_build_data(const PrintObject&)` (`:479-504`) sets
  `reorder_first_layer = (first_extruder != (unsigned int)(-1))`
  (`:483`) and passes it to
  `reorder_extruders_for_minimum_flush_volume` (`:2858`), twice when a
  wipe tower extruder is inserted (`:485`, `:493`).
- Inside that reorder, `get_custom_seq` (`:2981-2982`) supplies a fixed
  layer-0 order only when `!reorder_first_layer` (or the cyclic
  first-layer opt-in). For a seeded object the flush forecast decides
  layer 0: `solve_extruder_order_with_forcast`
  (`ToolOrderUtils.cpp:841-843`) sorts the layer ascending before
  permuting, and keeps the first minimum-cost permutation on ties.
  `collect_extruder_statistics` (`ToolOrdering.cpp:1247-1252`) then
  records `first_extruder` as the front of the first non-empty layer.
- The handoff that consumes it: `GCode.cpp:4659` takes
  `initial_extruder_id = tool_ordering.first_extruder()`, and
  `GCode.cpp:4676` emits the flush toolchange exactly when
  `m_writer.need_toolchange(initial_extruder_id)`; otherwise it writes
  a same-tool retract. A seeded object whose flush-decided first
  extruder differs from the loaded tool therefore starts with a
  toolchange, not a retract.

Deferred: the unseeded first-object construction keeps its current
adhesion path, including the existing area pooling there;
`generate_first_layer_tool_order(const PrintObject&)` scoping over
all objects is a separate later slice. Dynamic-selector sequential
plans (`GCode.cpp:3612-3613`, `:4646-4651`) are out of scope.
Belt sequential printing uses the same per-object constructor
upstream; the belt generate special-case in the current Ares code is
superseded by the seed branch (belt brim bands already enter the
ordered layers as collected layers).

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/sequential.rs`
  builds each scoped ordering seeded with the previous object's last
  extruder — that seeding already matches upstream.
- `tool_ordering/first_layer.rs::resolve_tools` today runs the
  adhesion generate + vector `handle_dontcare` for every `Object`
  scope, then a post-decrement `handle_dontcare_seed`. The seeded arm
  (seed present) instead runs only the seed handling in the 1-based
  domain, reusing the existing `ObjectPrescan` seed arm; the
  post-decrement seed helper is removed with its last caller.
- `tool_ordering.rs::finish_layers` threads the seeded flag
  (upstream `reorder_first_layer`) into both `reorder::apply` calls;
  `reorder.rs::custom_sequences` inserts the fixed layer-0 sequence
  only when not seeded (keeping the cyclic-first-layer opt-in).
  Callers derive the flag from the sequential seed
  (`sequential.rs`) and from the scope in `tool_ordering::build`
  (`Object`/`ObjectPrescan` with a seed), mirroring the pre-scan
  construction at `GCode.cpp:3627`.
- The emission handoff already matches upstream
  (`gcode_emit/layers/transition.rs` compares the active tool with
  `tool_ordering.first_extruder`); it is not changed.
- One adjacent selection the witnesses expose: the SEMM temperature
  re-emitted after a filament change (`GCode.cpp:11399-11405`) keys on
  the global layer counter (`m_layer_index <= 0`), so a later object's
  first layer takes the ordinary temperature even though its physical
  layer id is 0. The Ares port keyed on the per-object layer index;
  it now keys on `layer_chunk_index`, the global chunk counter the
  emission state already maintains for `m_layer_index`
  (`tool_transition.rs`).

## Verification

Whole-G-code equality (banner line excluded) in both lanes on
Native-resaved inputs; a targeted edit of the per-object extruder
assignment on the Native-resaved fixture selects the seeded
assignment (first object on the support filament, second object on
filament 1), which is the configuration that exposes the branch:

- two-object wedge plate, support on, assignment swapped — the
  second object's layers are `{0,1}` then `{0}`, and the seeded
  construction decides whether the handoff toolchanges to T0;
- the same plate with support off (the second object's layers are
  `{0}` only, which the post-decrement seed helper used to rewrite
  to the seed);
- a three-filament plate where the second object's first layer
  carries outer-wall, inner-wall and support filaments and the
  adhesion order (smallest slice area first) differs from the
  ascending flush-forecast order — this separates the faithful
  branch from keeping the adhesion layer-0 order for seeded objects.

Controls that must stay byte-identical: the natural assignment
(first object on filament 1), the by-layer print of the same plate,
and the existing sequential/wiping suites.
