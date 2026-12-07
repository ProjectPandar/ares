# Address Type2 deferred preheat by physical IMEX heater

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`GCode.cpp:11138–11147` starts heating the incoming filament before tool selection
when the blocking wait is deferred to the Type2 tower. It passes a logical
filament ID to the instance overload of `GCodeWriter::set_temperature`.
`GCodeWriter.cpp:359–372` suppresses the address for a single extruder or SEMM;
otherwise it uses `imex_physical_heater_for` (`IMEXHelpers.cpp:88–95`). That
lookup uses the effective map for an in-range IMEX ID and passes other IDs
through. The static overload (`GCodeWriter.cpp:317–356`) formats the supplied
physical address without mapping it. `WipeTower2.cpp:1828–1844` emits the
separate, unaddressed blocking wait after tool selection.

## Ares caller inventory

A logical ID names a filament slot and selects its temperature. A physical ID
names the heater that receives the command. The following are the addressed
nozzle-temperature emitters under `gcode_emit` at `a81b262778`. The shared
formatter writes the address as `T`, or as `P` for RepRapFirmware.

| Caller | ID supplied for the command |
| --- | --- |
| `machine::temperature::append_nozzle_temperatures` (startup set and startup wait) | Logical used filament; passes through the local alias of `temperature::append_logical`. |
| `machine::append_ordinary_layer_two` | Logical filament from `state.extruders.ids()`; uses `append_logical`. |
| `layers::transition::write_nozzle_temperature` (sequential object restart) | Logical filament from the print-wide tool set when addressed; uses `append_logical`. |
| `tool_transition::temperature::pre` (last-use cooldown and standby cooldown) | Logical outgoing active filament at both call sites; uses `append_logical`. |
| `tool_transition::temperature::post` (ooze-prevention restore and wait) | Logical incoming active filament; uses `append_logical`. |
| `tool_transition::temperature::preheat_for_tower` | Logical incoming filament, currently passed to `temperature::append` as though physical. |
| `machine::temperature::append_imex_layer_two` | Physical active head in parallel modes; uses `temperature::command` directly. |
| `processor::export_lines::preheat` (toolchange backtrace) | Physical heater resolved by `insert_lines`; uses `temperature::command` directly. Its distinct `M104.1` form uses the logical tool and stays unchanged. |
| `processor::pre_heating::injector::add` | Physical heater resolved from the command's logical extruder before writing `M104` directly. |
| `wipe_tower::type1::finish_block` (contact wait and temperature restore) | Physical heater from the map at both `format_line_m109` and `format_line_m104` calls. |
| `wipe_tower::type1::nozzle_change` (precool) | Physical heater from the map at `format_line_m104`. |
| `wipe_tower::type1::wipe` (initial heating) | Physical heater from the map at `format_line_m104`. |

`temperature::append_logical` converts to a physical address before passing it
into `temperature::command`. `temperature::append` passes its address through.
The SEMM toolchange without a tower passes no address to `append`. The Type2
writer's temperature commands, including the tagged wait, take no address.
Custom templates supply their own G-code and do not use this formatter.

## Included and deferred behavior

Route `preheat_for_tower` through the existing `temperature::append_logical`
using the effective printer settings. Convert exactly once, at the same boundary
as the other logical callers. Keep `temperature::command` physical-in so an
already-mapped address never goes through the map again. Keep the current wait
eligibility, target selection (including overrides and first-layer fallback),
nonblocking command, and ordering before tool selection. Preserve non-IMEX
addressing and the tagged wait as emitted today.

Defer changes to the tagged wait, Type1 and Type2 tower writers, parallel head
routing, startup, sequential restart, ooze prevention, processor-injected
heating, and custom G-code. No change to tool selection, tower placement rules,
or the physical map itself is needed.

## Parity cases

Use an authored two-colour Xplorer IDEX Primary project with complete Standard
selectors and an active, in-bounds Type2 tower. Verify the effective tower type,
enablement, map, and wait setting in the output. Compare the entire ordered
G-code from the public API and CLI against both Native lanes, normalizing only
the generator line.

- Map `1,0`, wait on: both Native lanes first emit `M104 S219 T0` at line 378,
  where Ares emits `M104 S219 T1`. All ten differences are preheat heater
  addresses. The ten tagged waits, including `M109 S219` at line 470, match.
  The address change must bring the full output into parity.
- Map `0,1`, wait on: preheat targets the same heaters and all ten tagged waits
  remain. The full output already matches in both Native lanes.
- Map `1,0`, wait off: no deferred preheat or tagged wait is emitted. The full
  output already matches in both Native lanes.
