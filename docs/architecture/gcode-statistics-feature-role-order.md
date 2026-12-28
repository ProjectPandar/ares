# GCodeStatistics Feature Key Ordering by `ExtrusionRole`

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/GCodeStatistics.cpp:27` (`using json = nlohmann::ordered_json;`)
- `OrcaSlicer/src/libslic3r/GCode/GCodeStatistics.cpp:59-65` (`features_json`)
- `OrcaSlicer/src/libslic3r/GCode/GCodeStatistics.cpp:78-81` (`std::map<ExtrusionRole, Usage> features`)
- `OrcaSlicer/src/libslic3r/ExtrusionEntity.hpp:26-49` (`enum ExtrusionRole : uint8_t`)

Upstream `gcode_statistics_json` accumulates per-feature usage for both the top-level `summary.features` and each `layers[*].features` in `std::map<ExtrusionRole, Usage>`, then writes entries into `nlohmann::ordered_json` in `ExtrusionRole` discriminant order (`Inner wall`, `Outer wall`, `Overhang wall`, `Sparse infill`, `Internal solid infill`, `Top surface`, `Bottom surface`, `Ironing`, `Bridge`, `Internal Bridge`, `Gap infill`, `Skirt`, `Brim`, `Support`, `Support interface`, `Support transition`, `Prime tower`, `Custom`, `Multiple`).

## Rust Destination Boundary

- `crates/ares-core/src/gcode_processor/statistics.rs`
  - Replace `type Features = BTreeMap<&'static str, Usage>` (which sorted keys alphabetically by display name) with a newtype `struct Features(BTreeMap<ExtrusionRole, Usage>)` whose `Serialize` implementation emits entries in `ExtrusionRole` enum order (`crates/ares-core/src/extrusion_entity.rs:1-23`) using `role_name(role)` for each map key.
- `crates/ares-cli/tests/orca_parity/export_statistics.rs`
  - Assert that the raw JSON key order of `summary.features` and every `layers[*].features` matches Native OrcaSlicer 2.5.0 in addition to deep JSON value equality.

## Included and Deferred Behavior

- **Included:** Exact `ExtrusionRole` enum key ordering for `summary.features` and every `layers[*].features` entry in `plate_N.statistics.json` (both loose sidecar and 3MF-embedded statistics).
- **Deferred:** The top-level `"generator"` identity string remains `"Ares <version>"` vs `"OrcaSlicer 2.5.0"` by design.

## Existing Scaffolding

`crates/ares-core/src/gcode_processor/statistics.rs` already computes all statistics fields and maps `ExtrusionRole` variants via `role_name`, and `crates/ares-core/src/extrusion_entity.rs::ExtrusionRole` already derives `Ord` in upstream `ExtrusionEntity.hpp:26-49` discriminant order. Only the `Features` container key type and serialization order are replaced to match upstream `GCodeStatistics.cpp:27,59-65,78-81`.
