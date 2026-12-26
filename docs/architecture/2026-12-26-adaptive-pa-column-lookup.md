# AdaptivePAProcessor Enablement and Lazy Column Lookup

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/GCode/AdaptivePAProcessor.cpp:52-68` (`AdaptivePAProcessor::AdaptivePAProcessor`, `AdaptivePAProcessor::getInterpolator`)
- `OrcaSlicer/src/libslic3r/GCode.cpp:9788-9790` (`pa_config_index = get_filament_config_index(m_writer.filament()->id())`)

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/adaptive_pa.rs`
- `crates/ares-core/src/project_slice/gcode_emit/orchestration/state.rs`

## Included Behavior
- `adaptive_pa::any_enabled` checks all column indices `0..max(adaptive_pressure_advance.len(), enable_pressure_advance.len())` (`AdaptivePAProcessor.cpp:52-55`) instead of restricting to `used_filaments` via an `active_columns` heuristic.
- `Processor::interpolator(config_index)` lazily builds and caches `Model::parse(adaptive_pressure_advance_model.get_at(config_index))` on first encounter of each `; PA_CHANGE:T{config_index}` marker (`AdaptivePAProcessor.cpp:60-68`), matching upstream when `filament_self_index` maps a used filament to a non-identical column index (preventing skipped post-processing / leaked `; PA_CHANGE:` markers and preventing fallback to static `pressure_advance`).

## Deferred Behavior
- None within `AdaptivePAProcessor.cpp:52-68`.
