# Tower-interface contact stored ungated on Type1 toolchange results

Upstream Type1 tower toolchanges carry a contact flag: whether the new
filament's block is a contact layer at the current layer. The flag is
computed from the block (`GCode/WipeTower.cpp:5036-5042`,
`block->layers_type[layer] == WipeTowerLayerType::Contact` for the new
tool's category), passed into `tool_change_new`
(`GCode/WipeTower.cpp:3499`), and stored **ungated** on the result:
`construct_tcr(..., solid_toolchange)` at `GCode/WipeTower.cpp:3619`
sets `result.is_contact`. The `enable_tower_interface_features` setting
never gates the stored value on the Type1 path; it gates individual
consumers, listed below.

Ares classification already mirrors the block lookup
(`wipe_tower/type1/generate.rs:64-69` `has_contact_block`, passed as
`solid` at `:180-183`), but the Type1 toolchange then stores the gated
local instead of the classification: `let interface = solid &&
enable_tower_interface_features` (`type1/tool_change.rs:30-36`) and
`result.common.contact = interface` (`:120`). Every reader of the
stored flag, with its upstream gate:

| Ares reader | upstream consumer | gate |
|---|---|---|
| `type1/tool_change.rs:79` entry offset (local gated value, not the stored flag) | contact pre-extrusion offset, `GCode/WipeTower.cpp:2267` | gated (`solid && enable`) — keep |
| `type1/dynamic.rs:103` interface temperatures | `GCode.cpp:1389,1392` | gated (`enable && tcr.is_contact`) — keep |
| `type1/emit.rs:192` pre-extrusion unretract | `GCode.cpp:1564` | gated (`tcr.is_contact && enable`) — keep |
| `wipe_tower/emit.rs:110` shared-emit temperature override | Type2 site `GCode.cpp:1767` | gated (`enable && tcr.is_contact`) — keep |
| `type1/dynamic.rs:132` `is_prime_tower_interface` | `GCode.cpp:1451` | ungated (`tcr.is_contact`) — reads stored flag |
| `type1/dynamic.rs:140` cooling-before-tower zeroing | `GCode.cpp:1442` | ungated (`tcr.is_contact \|\| layer == 0`) — reads stored flag |
| `result.rs:43`, `type1/result.rs:78` merges | `GCode/WipeTower.cpp:3382`, `WipeTower2.cpp:2439` | OR of stored flags — keep |

The two ungated dynamic-config readers therefore inherit the wrongly
gated stored value. On the witness below
(`enable_tower_interface_features=0`, layer 49 toolchange into a
filament whose block is a contact layer), Native renders
`is_prime_tower_interface=true` with cooling `[0,0]`, while Ares renders
`false` with `[10,10]`; the gated temperature readers match Native at
the same render, which isolates the cause to the stored gate.

Type2 is a different upstream construction and stays untouched: its
`interface_layer` is gated at construction
(`GCode/WipeTower2.cpp:1340`, stored at `:1458`), which Ares already
mirrors (`wipe_tower/tool_change.rs:24-30,185`), and its only reader
gates again (`GCode.cpp:1767`).

Fix: store the ungated classification at `type1/tool_change.rs:120`
(`result.common.contact = solid`), keeping the gated local for the
entry offset. The gated readers keep their own gates (upstream sites
above); the ungated readers become correct through the stored value.
Deferred: the layer-dynamic hotend/nozzle-id branches — no witness
survives a Native resave (the enabling flag is erased on imported
config, `PresetBundle.cpp:6178`), so that item is closed without a
slice — and raw-id versus variant-column indexing in the remaining
dynamic scalars, masked by materialized columns on static assignments.

Witness: `tests/parity/bbl-type1-tower/support-caps-toolchange.3mf`
with three probe lines (`is_prime_tower_interface`,
`filament_cooling_before_tower[0]`, `[1]`) prepended to its stock
`change_filament_gcode` (a user-editable machine setting; the stock
lines stay so the toolchange sequence is unchanged), resaved through
official Native (`--export-3mf`) as
`tests/parity/bbl-type1-tower/support-caps-tower-interface.3mf`
(frozen by sha256, recorded in the test commit). Whole-G-code
comparison in both Native lanes: before the fix the outputs differ in
exactly those three lines at the layer-49 toolchange; after the fix
they match. The tracked source fixture (whose `change_filament_gcode`
does not reference the probes) passes throughout. The fixture has
`enable_tower_interface_features=0`; the gated consumers at that render
(interface temperatures, pre-extrusion) must stay at their non-contact
values after the fix, which the whole-file comparison checks.
