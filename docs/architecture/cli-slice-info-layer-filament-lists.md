# Sliced export slice_info layer filament lists

## Boundary

Upstream builds the `<layer_filament_lists>` block of
`Metadata/slice_info.config` from the G-code emitter's per-layer
tool sets. `ToolOrdering` (`ToolOrdering.hpp:262`,
`ToolOrdering.cpp`) holds one `LayerTools` per distinct print Z;
`collect_extruders` (`ToolOrdering.cpp:800-1045`) fills
`LayerTools::extruders` (1-based, then reindexed to 0-based by the
dontcare/flush reorder at `:253-417` and `:2858+`) with:

- object filaments: outer-wall (or per-layer override) for
  non-overridable perimeters, inner-wall when `wall_loops > 1` and
  present, fill filaments by role (`region_filament`, `:144-161`)
  when any fill is non-overridable (by-object orderings never gate);
- support filaments: `support_filament` for support
  material/transition extrusions (with the soluble/interface
  fallback at `:966-989`) and `support_interface_filament` for
  interface extrusions (`:959-992`);
- the belt brim filament on brim bands (`:1001-1033`);
- the wipe-tower filament on partitioned layers:
  `fill_wipe_tower_partitions` (`:816-919`) counts tool changes per
  layer and propagates them downward, then
  `insert_wipe_tower_extruder` (`:419-440`, called from
  `sort_and_build_data` `:443-477`) inserts
  `wipe_tower_filament - 1` into every layer with partitions when
  the prime tower is enabled, the tower filament is set, and the
  printer is not belt; a reorder follows. The tower filament is a
  set member only on partitioned layers.

`GCode::do_export` copies the layer tools into
`m_sorted_layer_filaments` — once for the plate by layer
(`GCode.cpp:4805-4808`), or once per object instance in print
order by object (`:4723-4726`, sequential mode without a wipe
tower). `GCode::export_layer_filaments` (`GCode.cpp:4964-5015`,
called from `Print::export_gcode`, `Print.cpp:4017`) sorts each
layer's set ascending and merges consecutive identical sets into
inclusive index ranges in `result->layer_filaments`, an
`unordered_map` keyed by the sorted set with the bitmask hash
`FilamentSequenceHash` (OR of `1 << f`, `GCodeProcessor.hpp:201-208`).
`PartPlateList::store_to_3mf_structure` carries the map onto
`PlateData` (`PartPlate.cpp:8477`, `bbs_3mf.hpp:131-132`); the
slice_info writer emits it only when non-empty, one
`<layer_filament_list filament_list="0 1" layer_ranges="0 45, 50 74" />`
per entry in unordered_map iteration order (`bbs_3mf.cpp:8967-8989`).

Ares computes the same sets in its ToolOrdering port
(`project_slice/gcode_emit/tool_ordering.rs` with `collect.rs`,
`first_layer.rs`, `reorder`, `partitions.rs` mirroring the lines
above, including sort+dedup and the dontcare push at
`:1036-1041`). The processor port carries no per-layer sets, as
upstream keeps them out of the processor statistics until
`export_layer_filaments`. The slice_info writer instead emits one
hardcoded entry from the slot projection over `0..layer_count-1`,
which coincides with upstream only when every layer prints with
the single slot filament and no tower is active.

## Included behaviour

- At the archive construction site, which already receives the
  emitter schedule, derive the plate entries from the ToolOrdering
  port exactly as upstream: layer sets in `tool_ordering.layers`
  order, or concatenated over the scoped per-object orderings per
  printed instance in by-object mode (objects yielding no first
  extruder skipped), each set sorted ascending, consecutive
  identical sets merged into inclusive ranges.
- Entry order is the upstream unordered_map's iteration order:
  the derivation inserts into the shared libstdc++ hashtable port
  keyed by the sorted set with the bitmask hash, and carries the
  entries in map iteration order. The int-keyed hashtable used by
  the wipe-tower depth accumulation is generalized in place to
  keyed entries with a hash trait; its accumulation and iteration
  API for integer keys is unchanged.
- The slice_info writer emits one line per carried entry
  (space-joined ids, comma-joined `first last` ranges) and no
  block when the entry list is empty. The slot projection keeps
  driving the plate totals it already drives; it no longer drives
  the layer list.

## Witnesses

Measured Native first, Native-resaved inputs, both lanes
identical; the remaining slice_info lines already match, so the
whole member is the comparison surface:

- Support-only slot (object filament 1, `support_filament=2`,
  prime tower off): Native `0` ranges `46 74` + `0 1` ranges
  `0 45`; Ares one `0` range `0 74`.
- Prime tower adding a filament (two objects on filaments 1
  and 2, three filaments loaded, `wipe_tower_filament=3`, prime
  tower on): every layer is partitioned, so the tower filament
  joins each layer set — Native writes one entry `0 1 2` ranges
  `0 9`; Ares writes `0`. The same construction with the tower
  filament equal to a filament already in the partitioned layers
  adds nothing.
- By-object two-object plate (slots 1 and 2): Native entries
  `1` ranges `10 19` then `0` ranges `0 9` (concatenated scoped
  orderings); Ares one `0` range.
- By-object three-object plate (slots 1, 2 and 3): three
  single-filament entries (`2`, then `1`, then `0`), exercising
  map iteration order beyond two keys and the per-instance
  concatenation of scoped orderings.

A two-object support plate printed by object produces three
entries on the reference slicer (`1`, `0`, then `0 1` in the
measured support geometry), but it is not a suite witness: the
reference resave used to build the input reorders the model
objects per lane, and the seeded input exposes a pre-existing
emitter divergence on that plate (prediction and per-filament
amounts differ, not only the layer lists). That divergence is
outside this member and stays for its own premise; the
three-object witness above covers the same concatenation and
ordering behaviour on a plate both lanes slice identically.
- Single-filament control: one entry `0 9` on both sides,
  byte-identical before and after.

A three-filament prime-tower plate on the single-nozzle profile
whose source export caps the loaded palette at two filaments
leaves `wipe_tower_filament` pointing past the palette and the
reference slicer faults on it; that input class is upstream
undefined behaviour and no witness is built on it. The tower
witness therefore runs on a profile admitting three filaments.

## Deferred

- `filament_sequence.json` per-layer sequences and the other
  `export_layer_filaments` outputs (`filament_change_sequence`,
  `nozzle_change_sequence`, `optimal_assignment`, change counts):
  separate premise; the layer sets derived here are their input.
- Nozzle grouping fields and mixed-filament records/resolution
  inside the layer sets: no current witness uses a mixed slot;
  upstream rewrites mixed slots to physical components before
  copying the sets (`resolve_mixed_filaments`).
