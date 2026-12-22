# Restore object-layer state after support emission

## Upstream boundary

### Post-support object-layer state

`LayerToPrint::layer()` (`GCode.hpp:358-380`) selects the object layer when one
exists and only falls back to the support layer when the entry has no object
layer. `GCode.hpp:991,998-1002,1007-1016` derives first-layer and effective-layer
decisions from that active layer pointer, including `on_first_layer()` and
`effective_layer_index_for_point`.

`GCode::process_layer` (`GCode.cpp:6614-6631,7013`) prepares the object/support
pair, assigns `m_layer = layer_to_print.layer()` before per-instance emission
(`:7629-7632`), and enters support emission by replacing `m_layer` with
`layers[...].support_layer` and clearing `m_object_layer_over_raft`
(`:7673-7675`). Immediately after support emission (`:7705-7706`) upstream
restores both the object/support active layer pointer and the object's
over-raft flag before any object islands or per-region toolpaths run.

The per-point speed path reads that restored state: `GCode.cpp:9581` calls
`effective_layer_index_for_point(path_point_mm)`, and `:9591` uses the same
layer source for belt-band tags. The slow-down ramp at `:9606-9635` then computes
`_layer > 0 && _layer < slow_down_layers` (or the raft-relative equivalent)
from that active layer, not from a support layer.

### Wipe-before-external-loop touching boundary

When `wipe_before_external_loop` is enabled, `GCode.cpp:8603-8645` moves the
candidate seam point inward from the external loop, re-initializes it from the
unrotated point, and rotates it about the seam start. `:8649-8658` tests each
region perimeter's lines with
`LinesDistancer::all_lines_in_radius(pt, scale_(nozzle_diam))`
(`AABBTreeLines.hpp:227-243,361-364`). That query calls
`indexed_primitives_within_distance_squared_recurse` and accepts a primitive
only when `sqr_dist < squared_distance_limit`
(`AABBTreeIndirect.hpp:640-665`, strict comparison at `:650`). A perimeter
segment exactly one nozzle diameter from the point is therefore not touching.
Only `discoveredTouchingLines > 1` emits the no-extrusion move-inward seam path
(`GCode.cpp:8659-8668`).

Ares creates the same candidate point in
`motion/loop_paths.rs::append_wipe_before_external`. It counted a perimeter as
touching when a segment's distance was `<= nozzle_radius`, so a wall exactly one
nozzle diameter away supplied the second touch and triggered an extra
zero-extrusion outer-wall move that upstream does not emit.

### First-layer tree-support no-brim contours

`Brim.cpp:642-665` builds the areas that the object brim must avoid. For
`stInnerNormal`, it uses `support_fills.polygons_covered_by_spacing()`
(`:643-646`). For `stInnerTree`, it iterates
`support_layers().front()->lslices` (`:649-659`): appends the offset contour
minus holes when there is no outer brim, appends offset holes when neither
inner nor outer brim exists, and always appends the contour to the no-brim
support area. `:662-665` translates those areas per instance into the plate's
no-brim mask.

Ares `footprint/islands.rs::support_no_brim` read
`InstalledSupportLayer::support_islands` for the tree-support branch. The
classic-tree generator initializes `support_islands` empty
(`tree/non_organic/toolpaths.rs:50-63`) and records the first-layer support
footprint in `layer.slices` (`:84-87`), matching upstream `SupportLayer::lslices`.
The mask was therefore empty and the first-layer object brim was emitted over
the tree-support footprint.

## Ares destination

Ares caches the active layer identity in `motion::EmitState`:
`layer_index`, `active_layer_print_z`, `on_first_layer`,
`object_layer_over_raft`, and `belt_bands`. `layers/tool_entry.rs:219-235`
installs the object-layer values before brim emission so that the first-layer
brim and object gates see the right physical layer.

When a visit also carries support material, `layers/tool_entry.rs:246-278`
invokes `support_entry::emit` with `object_layer_over_raft = false`.
`layers/support_entry.rs:105-113` replaces the cached layer identity with the
support layer's `id`, `print_z`, first-layer predicate, spiral-vase flag, and
clears the avoid-crossing boundary/cache. `support_entry` restores only
`belt_bands` locally (`:126-138`). The remaining fields still describe the
support layer when `object_entry::emit` starts. In particular
`motion/features.rs:195-198,232-265` feeds the stale `state.layer_index` into
`slow_down_layer_ramp`, changing early-layer extrusion speeds after every
support emission.

`motion/perimeter.rs:33-68` materializes region perimeters before calling
`motion/loop_paths.rs::append_wipe_before_external` (`:184-290`), which performs
the upstream seam-point and touch-count checks. `footprint/islands.rs:207-232`
provides `support_no_brim` to `brim.rs:244-246` using the first support layer's
`inner_tree` flag and contours.

## Included

- Capture the complete object-layer-derived state before support emission and
  restore it after support emission, at the same boundary as
  `GCode.cpp:7705-7706`.
- Restore every cached field derived from the object layer: `belt_bands`,
  `layer_index`, `active_layer_print_z`, `on_first_layer`, and
  `object_layer_over_raft`. The existing support-local `belt_bands` save/restore
  and over-raft guard may be subsumed by this restoration.
- When a visit has support material but no object layer, leave the support
  layer's active state in place, matching `LayerToPrint::layer()` fallback
  semantics and `object_layer_over_raft = false`.
- Match upstream's strict AABB-tree radius comparison in the
  wipe-before-external-loop touching count.
- Feed tree-support no-brim contours from the installed support layer's
  first-layer `slices`, matching upstream `SupportLayer::lslices`.
- Keep support emission order, brim construction, the wipe point geometry, and
  object-entry traversal unchanged.

## Deferred

No change to the slow-down ramp formula, raft-relative ramp indexing, support
toolpath generation, first-layer speed selection, avoid-crossing geometry,
brim offset arithmetic, or other emission state. The specification does not
change the random-placeholder seed or tree-support diagnostics.
