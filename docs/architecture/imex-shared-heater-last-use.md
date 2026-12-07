# Keep a shared IMEX heater on until its last use

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`libslic3r/GCode.cpp:481–511`, decides whether to shut off the outgoing heater
in `OozePrevention::pre_toolchange`. A logical filament can finish before
another filament routed to the same heater. Use last extrusion layers, not
whether the incoming filament shares that heater.

Port the predicate in `GCode.cpp:486–495` in its original order:

1. Start with `is_last_use = false`. Evaluate the predicate only when print
   tool ordering is available and nonempty.
2. Resolve the outgoing logical filament's heater with `physical_heater_for`
   and the effective printer settings. Initialize `is_last_use` with
   `is_last_extrusion_layer(current_z, outgoing)`.
3. Visit `all_extruders()` in order, including the outgoing ID if present.
   While `is_last_use` is true, resolve each logical filament's heater using
   the same helper. If it matches the outgoing heater, AND in
   `is_last_extrusion_layer(current_z, filament)`. Once false, the result stays
   false without further heater lookups or last-layer checks.

Reuse the helper from [Type2 contact wait filtering](imex-type2-contact-wait.md).
It matches `IMEXHelpers.cpp:88–95`: look up an in-range logical ID in the
physical map only for IMEX, and pass the logical ID through otherwise. Do not
apply the writer's address-omission rule when comparing heater IDs.

## Ares boundary and scope

Replace the outgoing-only last-use predicate in
`crates/ares-core/src/project_slice/gcode_emit/tool_transition/temperature.rs`,
`pre`. Use its existing `Context` ordering and `print_z` with
`ToolOrdering::all_extruders` and `ToolOrdering::is_last_extrusion_layer`.
Do not change ordering construction, select a different ordering, or derive the
set of used filaments from the map.

A true result still emits a wait-free heater-off command through
`temperature::append_logical`. A false result still uses the outgoing logical
filament's idle temperature, or its operating temperature plus standby delta.
When idle and delta are both zero, emit no cooldown command. Leave the output
format, `;cooldown` marker, post-toolchange heating, and ooze-prevention enable
conditions unchanged. Defer the separate same-head caller check
(`GCode.cpp:11094–11117`), processor cooldown replacement, and tower behavior.

## Parity cases

Stage the authored Xplorer IQEX project
`tests/parity/imex-plate-routing/whole-file/iqex-multicolor-copy-standard.3mf`
in Primary, by-layer mode. Use three cubes assigned to logical filaments
0, 1, and 2, with the slot-0 cube half as tall as the other two. Disable the
prime tower, deferred tower wait, and optional preheating. Set idle temperatures
and standby delta to zero. Verify the effective mode, map and thermal settings
and that the cross-head transition and later shared-heater extrusion occur.
Compare the entire public API and CLI G-code against both Native lanes,
normalizing only the generator banner.

- Map `0,0,2,3`, ooze prevention on: at Z1.1 the change from logical 0 to 2
  moves from heater 0 to heater 2. Orca leaves heater 0 on because logical 1
  uses it at Z1.3. Ares currently inserts `M104 S0 T0` with `;cooldown` before
  the change. Remove only that premature shutdown. The later shutdown of
  heater 2 remains.
- Map `0,1,2,3`, ooze prevention on: both engines shut off heater 0 at the same
  Z1.1 transition. The whole stream remains unchanged.
- Map `0,1,0,3`, ooze prevention off: both engines emit no cooldown commands
  and the whole stream remains unchanged.
