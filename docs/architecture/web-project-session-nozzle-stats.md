# Web project session nozzle stats seed

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

On every printer load the GUI seeds the session-only `extruder_nozzle_stats`
config from the edited printer's `extruder_max_nozzle_count` and the selected
`nozzle_volume_type` when the edited printer preset carries no stats
(`TabPrinter::on_preset_loaded`, `src/slic3r/GUI/Tab.cpp:6512-6520`;
`seedExtruderNozzleStats`, `src/slic3r/GUI/Widgets/MultiNozzleSync.cpp:283-305`).
The full plater config then carries those stats into `ToolOrdering`'s nozzle
inventory (`PrintConfig.cpp:11575-11595`, `ToolOrdering.cpp:1506-1526`).

The Ares project session route builds its full config from the selected
profiles and seeds no stats until the web app calls `seedNozzleStats`; a direct
core session load (and any app path before the seed) therefore slices with an
empty inventory. H2C projects then lose their physical nozzles:
`machine_start_gcode` sees an empty `nozzle_diameter_at_nozzle_id`, and
`print_machine_envelope` finds no envelope for any used extruder.

| Upstream | Behavior |
| --- | --- |
| `Tab.cpp:6512-6520` | Missing or empty edited-printer `extruder_nozzle_stats` is re-baselined on printer load. |
| `MultiNozzleSync.cpp:283-305` | Each extruder gets `extruder_max_nozzle_count` nozzles of its selected volume type (Hybrid seeded as Standard); zero-count types stay absent. |
| `PrintConfig.cpp:11575-11595` | The inventory cache reads this config. |
| `ToolOrdering.cpp:1506-1526` | Tool ordering expands the physical nozzle list from the inventory. |

## Ares destination

`PlaterSession::from_import_with_presets`
(`crates/ares-core/src/plater/session/import.rs`) seeds `nozzle_stats` with the
existing `PlaterSession::seed_nozzle_stats(None, &nozzle_volume_type)` after
selecting the opened project's presets and before returning the session. It
uses the same `NozzleCountPrinter::from_raw` / `NozzleStats::seeded` path as
the web app's `seedNozzleStats`, so the core session route and the app share
one seed. Project `nozzle_volume_type` (preserved by full-config composition)
selects Standard vs Hybrid; the refreshed printer raw supplies the maximum
counts.

## Included and deferred

Included: saved-project session open with selected presets, H2C single-head
and hybrid nozzle inventories, and the resulting custom-G-code/envelope
outputs. Deferred: live device nozzle-rack sync and manual nozzle-count edits
(already exposed through `PlaterSession::set_nozzle_counts` and the app's
`seedNozzleStats`).
