# Change-filament filament extruder placeholder input

`filament_extruder_id` is a dynamic-config key, not a persistent
parser variable and not a print config option. Upstream never calls
`placeholder_parser().set("filament_extruder_id", ...)`; the print
config definition is commented out (`PrintConfig.cpp:6426-6430`,
also `:10165`), so the placeholder parser can resolve the name only
from a dynamic config that inserts it. The per-template key lists
agree (`PrintConfig.cpp:13587-13638`): the key appears only for
`machine_end_gcode` (`:13589`), `filament_start_gcode` (`:13626`) and
`filament_end_gcode` (`:13632`), and not for `change_filament_gcode`
(`:13602-13618`). `current_extruder` next to it in the same Ares
inserts is different: it is a persistent parser variable upstream
(`GCode.cpp:1576,3760,11001,11408`) and stays available in every
template.

## Upstream insert sites

Live `config.set_key_value("filament_extruder_id", ...)` sites in
`GCode.cpp` (the `:4460` site is inside a commented-out block):

| Line | Render | Template |
|---|---|---|
| `:1189` | `append_tcr` filament end (`:1202`) | `filament_end_gcode` |
| `:1597` | `append_tcr` filament start (`:1605`) | `filament_start_gcode` |
| `:4422` | `_do_export` initial filament start (`:4431`) | `filament_start_gcode` |
| `:4863` | `_do_export` final filament end, SEMM (`:4867`) | `filament_end_gcode` |
| `:4871` | `_do_export` final filament end, per slot (`:4875`) | `filament_end_gcode` |
| `:11025` | `set_extruder` single-extruder start (`:11033`) | `filament_start_gcode` |
| `:11082` | `set_extruder` filament end (`:11088`) | `filament_end_gcode` |
| `:11432` | `set_extruder` filament start (`:11453`) | `filament_start_gcode` |

`machine_end_gcode` (`:4878`) renders with the same config the final
filament-end loop just filled, so it retains the last slot's value
(the `CustomGcodeSpecificConfigDef` tooltip states this:
`PrintConfig.cpp:13663-13667`). The change dynamic configs never
insert the key: `append_tcr` (`GCode.cpp:1276-1470`, rendered at
`:1470`) and `set_extruder` (`GCode.cpp:11218-11355`, rendered at
`:11355`). The `tcr_rotated_gcode` renders (`:1630` with the config
at `:1626-1629`; `:1950` with the config at `:1941-1949`) insert only
generated-code strings and layer keys, not this key.

## Ares render-site audit

Every template render that today builds on the shared base config
(`placeholders.rs`) plus `refresh_writer_state`
(`motion/writer_state.rs`), checked against the upstream dynamic
config for that template:

| Ares site | Template | Upstream dyn has key | Ares explicit insert | Verdict |
|---|---|---|---|---|
| `wipe_tower/type1/emit.rs` via `type1/templates.rs` `config` | `change_filament_gcode` | No (`:1470`) | none | base+refresh supply removed |
| `tool_transition/change.rs:59` | `change_filament_gcode` | No (`:11355`) | none | base+refresh supply removed |
| `wipe_tower/type1/templates.rs:83` | `filament_end_gcode` | Yes (`:1189`) | yes | keep |
| `wipe_tower/type1/templates.rs:127` | `filament_start_gcode` | Yes (`:1597`) | yes | keep |
| `tool_transition.rs:335` | `filament_start_gcode` / `filament_end_gcode` | Yes (`:11025/:11082/:11432`) | yes | keep |
| `layer_gcode/startup.rs:93` | `filament_start_gcode` (initial) | Yes (`:4422`) | yes | keep |
| `finish.rs:268` | `filament_end_gcode` slots + `machine_end_gcode` retained | Yes (`:4863/:4871`, `:4878`) | yes | keep |
| `machine/first_filaments.rs:157` (`insert_machine`), via `machine/start_config.rs` | `machine_start_gcode` (`:4381`, no dyn config), `imex_mode_gcode` (`:4227`, no dyn config) | No | yes | remove this insert; keep `current_extruder` |
| `file_start.rs` | `file_start_gcode` (`:4231`, no dyn config) | No | none | base+refresh supply removed |
| `layer_gcode.rs` (before-layer-change and layer-change) | `before_layer_change_gcode`, `layer_change_gcode` | No | none | base+refresh supply removed |
| `layers/custom_gcode.rs` | `machine_pause_gcode`, `template_custom_gcode` | No | none | base+refresh supply removed |
| `layers/transition.rs` | `printing_by_object_gcode` | No | none | base+refresh supply removed |
| `layers/wrapping.rs` | `wrapping_detection_gcode` | No | none | base+refresh supply removed |
| `timelapse.rs` | `time_lapse_gcode` (`:6565-6576`) | No | none | base+refresh supply removed |
| `motion/path/role_change.rs` | `change_extrusion_role_gcode`, `filament_change_extrusion_role_gcode`, `process_change_extrusion_role_gcode` | No | none | base+refresh supply removed |
| `wipe_tower/emit.rs` | `tcr_rotated_gcode` (`:1630`, `:1950`) | No | none | base+refresh supply removed |

At the base, the key reaches every row above from two shared
sources: the base config inserts `filament_extruder_id=0`
(`placeholders.rs:96`) and `refresh_writer_state` overwrites it
with the active filament id for every render while an extruder is
selected (`motion/writer_state.rs:54-56`). A custom
`change_filament_gcode` naming the key therefore renders in Ares
where upstream rejects the slice with exit 156
(`change_filament_gcode Parsing error at line 2: Not a variable
name`), in both the Type1 and tower-off paths, while the
`{next_extruder}` control renders identically.

Stock profiles do not rely on the shared supply outside the legit
sites: in the pinned upstream resources, `filament_extruder_id`
occurs only inside `filament_start_gcode` templates.

## Scope

- Delete the base-config insert at `placeholders.rs:96`.
- `refresh_writer_state` inserts only `current_extruder` from the
  active id; the `filament_extruder_id` half of the loop is deleted.
  `current_extruder` stays (persistent parser variable, above).
- `insert_machine` (`machine/first_filaments.rs:157`) inserts only
  `current_extruder`; its `filament_extruder_id` insert is deleted
  because the machine-start and imex-mode renders have no upstream
  dynamic config for the key.
- Keep every legitimate explicit insert: `startup.rs:93`,
  `tool_transition.rs:335`, `type1/templates.rs:83,127` and
  `finish.rs:268`. The print-end machine-end render keeps the key
  from the same explicit insert, matching upstream's retained
  last-slot value (`GCode.cpp:4878`).

After the change, `{filament_extruder_id}` in `change_filament_gcode`
is an unknown variable in both change paths and fails with the same
exit code and parser error line upstream raises; at the legitimate
start/end/machine-end sites it renders the inserted value exactly
as before.

## Deferred

- Initial-render current-id seeding for the tower-off
  filament-start render (`GCode.cpp:11001-11004` persistent ids).
- Layer-change accumulated mass (`curr_accumulated_mass` timing).
