# Skip cooldown when an IMEX toolchange keeps the same heater

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`libslic3r/GCode.cpp:11094–11117`, skips the entire
`OozePrevention::pre_toolchange` call when both logical filaments use the same
physical heater. Changing the filament does not require putting that heater
into standby.

Port the `same_physical_extruder` predicate from `GCode.cpp:11107–11114`.
Return true only when all of the following hold:

- The effective printer configuration has `is_imex` set.
- Its `physical_extruder_map` is nonempty.
- Both outgoing and incoming logical filament IDs are in range for that map.
- The two raw map entries compare equal.

Compare the entries directly. Do not use `physical_heater_for` or a clamped
lookup: an unmapped ID cannot match, including when both lookups miss or a
pass-through logical ID happens to equal the other filament's mapped heater.
The predicate compares the map entries themselves, without applying the
temperature writer's address-omission rules.

## Ares boundary and scope

At `crates/ares-core/src/project_slice/gcode_emit/tool_transition.rs:207`,
the toolchange path calls `temperature::pre` after the outgoing filament's
end template. Use the outgoing `active_id()` and the incoming logical
`filament` to decide whether to skip that call. Preserve the end template,
its result, and the existing selection and ooze checks. Do not suppress
`temperature::post`, which can heat the incoming filament, or the separate
deferred tower preheat.

Leave `pre` itself unchanged. For a cross-heater transition it still sets
idle/standby temperature or turns the outgoing heater off at its
[last use](imex-shared-heater-last-use.md). Non-IMEX and map misses also keep
the existing path. Temperature addressing, tower generation, and cooldown
replacement in the processor are out of scope.

## Parity cases

Reuse the authored Xplorer IQEX three-cube setup from shared-heater last use.
Use Primary, by-layer printing with idle temperatures `150,160,170,180`,
standby delta `0`, and `preheat_time = 0` to disable the cooldown backtrace.
Disable the tower, deferred tower wait and optional preheating. Verify those
effective settings and that the logical tool changes exercise the expected
heater pairs. Compare the entire public API and CLI G-code against both
Native lanes, normalizing only the generator banner.

- Map `0,1,0,3`, ooze prevention on: the four logical swaps between 0 and 2
  stay on heater 0. Orca emits no cooldown for these swaps. Ares emits extra
  `M104 S170 T0` or `M104 S150 T0` commands with `;cooldown`. Omit only those
  commands and preserve all eleven cross-heater cooldowns, including the
  final-use shutdown.
- Map `0,1,2,3`, ooze prevention on: all changes cross heaters. Both engines
  emit the same fifteen cooldown commands, including two final-use shutdowns.
- Map `0,1,0,3`, ooze prevention off: both engines match and emit no cooldowns.

An authored empty IMEX map becomes an identity map during configuration
materialization (`PrintApply.cpp:1468–1494`, Ares `options/project_variants.rs`).
The three-filament setup also cannot produce an out-of-range logical ID with
its four-entry effective map. Do not treat an empty authored map as an
empty effective-map control or change map normalization for this slice.
