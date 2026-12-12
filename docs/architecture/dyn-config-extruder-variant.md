# Extruder variant placeholders in the change-filament dynamic config

Both upstream dynamic-config builders that render
`change_filament_gcode` insert `old_extruder_variant` and
`new_extruder_variant`:

- the non-tower toolchange in `GCode::set_extruder`
  (`GCode.cpp:11232-11237`), consumed rendering
  `change_filament_gcode` at `GCode.cpp:11355`;
- the tower toolchange in `WipeTowerIntegration::append_tcr`
  (`GCode.cpp:1297-1302`).

The value rule is identical at both sites: the string is
`printer_extruder_variant[extruder_id]` of the old (resp. new)
filament's mapped extruder, or the empty string when that extruder
index is out of range, including the no-old-filament case where the
old extruder id is -1. A BBL printer always takes the Type1 tower
path (`Print.hpp:1347`), so on BBL profiles the tower renders come
from `append_tcr`'s config and the initial filament-start render
from `set_extruder`'s.

Ares inserts neither key. The shared dynamic insert
(`tool_transition/change/dynamic/mod.rs` `insert`, reached by the
non-tower render at `tool_transition/change.rs:50` and by both tower
renders — Type1 via `type1_config` at `change.rs:128-145`, Type2 via
`tool_transition::tower` into `set_extruder`) adds the other
`set_extruder` dynamic fields but never the variant pair, and no
other Ares site inserts them. A `change_filament_gcode` template
referencing either name therefore fails to render in Ares while
Native renders it. On the witness below Native renders
`Direct Drive Standard` for both keys at every toolchange (both
filaments map to extruder 0, whose `printer_extruder_variant` entry
is that string); Ares exits with a template parsing error and
produces no G-code.

Fix: one helper computes the value from the mapped extruder index
and the `printer_extruder_variant` vector with the upstream bounds
rule, and the shared `insert` publishes both keys for the render —
old keyed on the old filament's extruder (empty when there is no old
filament), new keyed on the new filament's extruder. Because both
tower renders flow through the same `insert` (the Type1 tower
dynamic insert overwrites other fields afterwards but not these),
this one site covers both upstream builders. Included behaviour is
exactly the helper and the two inserts. Deferred: the layer-49
tower-interface render (`is_prime_tower_interface` /
`filament_cooling_before_tower` contact handling in `append_tcr`),
the layer-dynamic hotend/nozzle-id branches, and raw-id versus
variant-column indexing in the remaining dynamic scalars, all of
which match Native on the static-assignment witness.

Witness: `tests/parity/bbl-type1-tower/support-caps-toolchange.3mf`
with probe lines printing `old_extruder_variant` and
`new_extruder_variant` prepended to its `change_filament_gcode` (a
user-editable machine setting; the stock H2D change template
references these names, and the stock lines stay so the toolchange
sequence is unchanged), resaved through official Native
(`--export-3mf`) as
`tests/parity/bbl-type1-tower/support-caps-extruder-variant.3mf`
(frozen by sha256
`42deddd71d5cf6ceaa487621cf42047040ea0939331bf8172649a21ae0ef3a3b`).
Whole-G-code comparison in both Native lanes: before the fix Ares
produces no output (template error at the first probe line, whose
render is the initial `set_extruder` toolchange); after the fix the
outputs match, including the tower renders that exercise
`append_tcr`'s config. The tracked source fixture (whose
`change_filament_gcode` does not reference the variant keys) passes
throughout.
