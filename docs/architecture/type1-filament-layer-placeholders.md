# Type1 filament start/end layer placeholders

The Type1 tower renders `filament_end_gcode` and `filament_start_gcode`
from `append_tcr` dynamic configs. Upstream inserts the layer keys in
both renders:

- filament_end: `filament_extruder_id`, `current_filament_id`,
  `current_nozzle_id`, `nozzle_diameter_at_nozzle_id`,
  `nozzle_volume_types`, `layer_num` (`m_layer_index`), `layer_z`
  (`tcr.print_z`), `max_layer_z` (`m_max_layer_z`)
  (`GCode.cpp:1189-1196`, rendered at `:1202`).
- filament_start: `filament_extruder_id`, `current_filament_id`,
  `current_nozzle_id`, `nozzle_diameter_at_nozzle_id`,
  `nozzle_volume_types`, `layer_num`, `layer_z` (`tcr.print_z`),
  `max_layer_z` (`GCode.cpp:1597-1604`, rendered at `:1605`).

The per-template key lists in `PrintConfig.cpp:13589-13636` name the
same keys for `machine_end_gcode` (`:13589`) and `filament_end_gcode`
(`:13632`).

## Ares boundary

`wipe_tower/type1/templates.rs` mirrors these renders:

- `end()` (`:63-93`) inserts `layer_num`
  (`context.layer.index`, `:76`), `layer_z` (`print_z` parameter,
  `:77`) and `filament_extruder_id` (`:78`). The remaining keys arrive
  through the shared refresh (`current_*`, nozzle vectors). It does
  not insert `max_layer_z` anywhere, and it leaves
  `current_filament_id` to the refresh instead of inserting the
  outgoing filament explicitly as upstream does (`:1190`).
- `start()` (`:96-130`) inserts only the filament identity keys
  (`current_extruder`, `filament_extruder_id`, `current_filament_id`,
  `current_extruder_id`, `:115-123`). It inserts none of
  `layer_num`/`layer_z`/`max_layer_z`, and its signature does not
  receive the toolchange print z. The caller in
  `wipe_tower/type1/emit.rs` already passes `result.print_z` to
  `end()` (`:75`) and has the same value in scope at the `start()`
  call (`:203`).

A custom `filament_end_gcode` referencing `{max_layer_z}`, or a custom
`filament_start_gcode` referencing any of the three layer keys,
therefore fails the whole slice on a Type1 tower while the same
template renders through the non-tower `set_extruder` path and at
print end: both of those sites already insert `max_layer_z`.

## The max_layer_z quantity

Upstream `m_max_layer_z` is the running maximum of printed layer z
(raw print z, no offset), updated once per layer before the layer's
toolchanges render; it is not the current layer's z. The distinction
is observable at priming renders, where `layer_z` is the tower print
z while the running maximum is still the last printed object layer
(for example `layer_z=3` with `max_layer_z=0` on the priming
filament-start render of the witness fixture).

The Ares source for the same quantity already feeds the sibling
renders:

- `EmitState::max_layer_z` (`motion/state.rs:169-173`) is the running
  float-domain maximum of raw print z. It is updated per layer at
  `layers/boundary.rs:124` (`state.max_layer_z.max(layer_z)`),
  mirroring the upstream per-layer update.
- That value is carried into every per-layer template context as
  `TimelapseLayer::max_z` (`layers/boundary.rs:148`,
  `f64::from(state.max_layer_z)`).
- The non-tower filament-end render consumes it as
  `Context::max_z` (`tool_transition.rs` `append_filament`, inserted
  as `max_layer_z`), where the context is built from the same
  `TimelapseLayer::max_z` (`tool_transition.rs` `emit`/`tower`).
- The print-end render consumes the same running maximum returned
  from the layer loop (`layers.rs:97-292`, `orchestration.rs:231`)
  as its `max_layer_z` argument (`finish.rs:19,63`).

The Type1 template renders receive the identical
`timelapse::Context`, so `context.layer.max_z` is the same quantity
by construction: one running-maximum field, one per-layer update,
three consumer sites. This slice adds the Type1 site to that list
rather than introducing a separate layer-z source.

## Fix

- `end()`: insert `max_layer_z` from `context.layer.max_z` beside the
  existing `layer_num`/`layer_z` inserts (`templates.rs:76-77`), and
  `current_filament_id` from the outgoing tool, mirroring
  `GCode.cpp:1190`.
- `start()`: receive the toolchange print z from its existing caller
  (the same `result.print_z` already passed to `end()`) and insert
  `layer_num` (`context.layer.index`), `layer_z` (that print z) and
  `max_layer_z` (`context.layer.max_z`).
- The BBL startup filament-start render (`layer_gcode/startup.rs`)
  inserts the same three layer keys upstream
  (`GCode.cpp:4428-4430`: `layer_num` is `m_layer_index` = -1 before
  the first layer, `layer_z` is the writer z minus offset,
  `max_layer_z` is the running maximum). Ares currently inserts
  `layer_z`/`max_layer_z` there only for non-BBL printers; insert
  them unconditionally with the existing expressions.

No other keys and no other sites change: the non-tower and print-end
renders already insert `max_layer_z`, and the remaining
`append_tcr` filament-end/start keys already arrive through the
shared refresh.

## Persistent ids at the initial filament-end render

Upstream seeds `current_extruder`, `current_filament_id`,
`current_extruder_id`, `current_nozzle_id` and `current_hotend` from the
initial filament at print start (`GCode.cpp:3760-3764`). BBL
`init_extruder` selects the non-support filament without updating those
persistent names (`GCode.cpp:4418`); they are refreshed only when the
first `set_extruder` completes (`GCode.cpp:4516-4520`, `:11003-11004`,
`:11408-11410`). Therefore every `filament_end_gcode` rendered before
that first `set_extruder` reads the initial filament's persistent ids,
even though the writer is already on the non-support filament.

Ares models the window with `EmitState::bbl_init_pending`
(`motion/state.rs`) and publishes the persistent names through
`motion/writer_state.rs::refresh_writer_state`. While `bbl_init_pending`
is set, `refresh_writer_state` publishes the seeded initial filament's
`current_extruder`, `current_filament_id`, `current_extruder_id`,
`current_nozzle_id` and `current_hotend` instead of the writer's active
ids. The BBL startup `filament_start_gcode` render keeps its
dynamic overrides for `filament_extruder_id`, `current_filament_id`,
`current_extruder_id` and `current_nozzle_id` (non-support filament),
while its `current_extruder` remains the persistent initial filament
(`GCode.cpp:4423-4424`). The first `set_extruder` clears
`bbl_init_pending` after the refresh, matching `GCode.cpp:11408-11410`.

Included: all persistent-id reads during the `bbl_init_pending` window,
including the first `filament_end_gcode` render on the Type1 tower and
non-tower paths. At the `set_extruder` end render the dynamic config sets
only `layer_num`, `layer_z`, `max_layer_z` and `filament_extruder_id`
(`GCode.cpp:11077-11088`), so `current_nozzle_id` remains the persistent
initial value; only the start render overrides `current_nozzle_id`.
The Type1 `append_tcr` end render explicitly sets the old filament's
`current_filament_id` and `current_nozzle_id` (`GCode.cpp:1189-1191`).
Deferred: none for these names.

## Witnesses

Probe lines for the per-template key lists (`PrintConfig.cpp:13589-13636`)
are prepended to the stock templates of Native-resaved fixtures, so
the stock toolchange sequence is unchanged. `current_extruder` is
not probed in either fixture and `current_filament_id` is not probed
in the filament-end fixtures (see Deferred below):

- `support-caps-toolchange` (X1C, Type1) with filament-end probes:
  Native renders every probe; before the fix the slice fails at
  `{max_layer_z}` (line 3 of the template).
- `h2c-0.8-right-tpu` with support-first `filament_is_support=[1,0]` and
  filament-end probes (tower on and off): the initial support filament and
  first non-support filament are on different extruders, so the first
  end render distinguishes persistent `current_nozzle_id` (initial) from
  `filament_extruder_id` (outgoing).
- The same fixtures with filament-start probes: Native renders every
  probe; before the fix the slice fails at `{layer_z}` (line 2).
- `direct` (H2C, two heads, `filament_map=[1,2]`) with filament-end
  probes: same failure before the fix.
- The unmodified `support-caps-toolchange` fixture (stock templates
  reference none of the probed start/end layer keys) passes before
  and after.

Whole-G-code comparison in both Native lanes.

## Deferred

- Layer-change accumulated mass: `curr_accumulated_mass` includes
  pre-first-layer extrusion in Ares (`layer_gcode.rs`
  `insert_layer_mass`) where upstream reports the mass accumulated
  since the previous layer change (`GCode.cpp:6128-6138`); all other
  layer-change keys match.
- Templates that reference keys upstream does not supply in that
  context (for example `filament_extruder_id` in
  `change_filament_gcode`, or the timelapse position keys in
  `machine_end_gcode`): the shared writer refresh currently supplies
  some of them in Ares. Removing those inserts needs a per-call-site
  audit against the upstream dynamic/persistent split.
