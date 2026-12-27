# Hybrid Heads Without Nozzle Statistics

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:11679-11703` (`DynamicPrintConfig::update_values_to_printer_extruders`): per-head slot expansion reads `extruder_nozzle_stats` (`get_extruder_nozzle_stats`, `:940-973`); a `Hybrid` head expands every keyed volume in its statistics map and emits no slot when the map is empty.
- With `extruder_nozzle_stats=[]` and both H2C heads set to `Hybrid`, upstream produces an empty variant table and crashes (`SIGSEGV`, Native `rc=-11`) before slicing.

## Ares Destination Boundary

- `crates/ares-core/src/options/project_variants/nozzle_inventory.rs` (`NozzleInventory::slots`): when no slot is emitted for any head, return the existing typed settings error `SliceError::InvalidInput("invalid Orca option extruder_nozzle_stats")` through `options::project_variants::index::invalid` instead of an empty slot list that later panics in `options/config_types/vector.rs:63` (`OrcaFloatsNullable::get_at`).
- Mixed heads with available slots (for example `Standard,Hybrid` with an empty inventory) keep the existing per-head skip and succeed as before.

## Included & Deferred Behavior

- **Included:** H2C input with both `nozzle_volume_type` entries set to `Hybrid` and `extruder_nozzle_stats=[]` exits with the normal settings-error code (`1`) and a message naming `extruder_nozzle_stats`; no G-code is written and the shared core error also covers the browser route.
- **Deferred:** General nozzle-statistics repair or per-head fallback; no Native comparison is made for the invalid input because Native crashes.
