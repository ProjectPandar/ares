# Multi-Extruder Nozzle Count Dialog Index Bounds

## Upstream Boundary

- `OrcaSlicer/src/slic3r/GUI/Widgets/MultiNozzleSync.cpp:251-260,340-341` (`getExtruderNozzleCountTotal`, `manuallySetNozzleCount`): when `nozzle_volume_type->values.size() > 1`, `manuallySetNozzleCount` computes `getExtruderNozzleCountTotal(preset_bundle, 1 - extruder_id) == 0` using signed `int`, where negative indices (`extruder_id >= 2`) return `0` without trapping.

## Destination Boundary

- `crates/ares-core/src/plater/nozzle_stats.rs` (`PlaterSession::nozzle_count_dialog`): replace unchecked `1 - extruder` (`usize` subtraction, which panics on `extruder >= 2`) with `1usize.checked_sub(extruder).is_none_or(|other| stats.total(other) == 0)`.

## Included vs Deferred

- Included: bounds-safe peer extruder lookup in `PlaterSession::nozzle_count_dialog` for 3+-extruder multi-nozzle printers.
- Deferred: none.
