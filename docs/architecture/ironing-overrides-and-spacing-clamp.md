# Ironing Filament Overrides, G-code Speed Index, and Minimum Spacing Clamp

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:9552-9556,5067-5081` and `Print.cpp:5042-5153`: `GCode::extrude_path` resolves `erIroning` feedrate by indexing `m_config.filament_ironing_speed` at `get_filament_config_index(m_writer.filament()->id())` (which always resolves against published nozzle assignments when present, matching static `m_layered_nozzle_group_result`), falling back to `m_config.ironing_speed.value` when that slot is `nil`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:7627-7628,7701,8097`: before emitting an instance (including `extrude_support(..., erIroning)`), `m_config` applies `print.default_region_config()`, which carries `filament_ironing_speed` from the filament presets.
- `OrcaSlicer/src/libslic3r/Config.hpp:676-680,902`: `ConfigOptionFloatsNullable::is_nil(idx)` and `get_at(idx)` clamp out-of-range indices to `values.front()`.
- `OrcaSlicer/src/libslic3r/PrintConfig.hpp:213`: `constexpr double IRONING_SPACING_MIN = 0.05`.
- `OrcaSlicer/src/libslic3r/Fill/Fill.cpp:1783-1795`: `Layer::make_ironing` resolves `filament_ironing_{spacing,inset,flow,speed}` at `extruder_idx = ironing_params.extruder - 1` (`top_surface_filament_id - 1`) and clamps `ironing_params.line_spacing` with `std::max(IRONING_SPACING_MIN, ...)`.
- `OrcaSlicer/src/libslic3r/Support/SupportParameters.hpp:76-79,336`: `SupportParameters` clamps `ironing_spacing` (`float`) with `std::max(IRONING_SPACING_MIN, object_config.support_ironing_spacing.value)`.
- `OrcaSlicer/src/libslic3r/PrintConfig.hpp:1543-1546`: all four `filament_ironing_{flow,spacing,inset,speed}` vectors live on `PrintRegionConfig`, so object/part/modifier/layer-range overrides apply to all four before `Layer::make_ironing` reads them.

## Ares Destination Boundary

1. **G-code `erIroning` feedrate**:
   - `crates/ares-core/src/project_slice/gcode_emit/motion/options/build/region.rs`
   - `crates/ares-core/src/project_slice/gcode_emit/motion/options/build.rs`
   - `crates/ares-core/src/project_slice/gcode_emit/motion/options/build/fields/assemble.rs`
   - `crates/ares-core/src/project_slice/gcode_emit/motion/state/config.rs`
   - `crates/ares-core/src/project_slice/gcode_emit/motion/tool_selection.rs`
   - Replace the static `region.map_or(default.ironing_speed.0, |v| v.filament_ironing_speed.0)` assignment with lookup at `options.filament_config_index` (front-clamped) into `region.map_or(filament_ironing_speed, |v| &v.filament_ironing_speed_source)`, falling back to `region.map_or(default.ironing_speed.0, |v| v.ironing_speed.0)`, and delegate `filament_config_index`'s static `group == None` path to `traversal.resolved.filament_config_index(filament)` alongside `nozzle_config_index`.
2. **Minimum ironing spacing clamp (`0.05` mm)**:
   - `crates/ares-core/src/project_slice/fill_entities/ironing.rs` (`span_sort_key` and `append_areas`)
   - `crates/ares-core/src/project_slice/support_material/ironing.rs` (`IroningSurface::append_paths`)
   - Clamp effective ironing spacing with `.max(0.05)` in both object and support ironing, removing the `spacing <= 0.0` early skip that dropped `0.0`-spacing passes Native emits at `0.05` mm.
3. **Region overrides for `filament_ironing_{flow,spacing,inset}`**:
   - `crates/ares-core/src/options/config_types/{vector.rs,nullable_vector.rs}`, `crates/ares-core/src/options/config_types.rs`
   - `crates/ares-core/src/options/region_options.rs`, `crates/ares-core/src/options/region_options/{metadata.rs,overrides.rs,merge.rs}`
   - Mirror the existing `filament_ironing_speed` override path for `filament_ironing_flow` (`OrcaPercentsNullable`), `filament_ironing_spacing` (`OrcaFloatsNullable`), and `filament_ironing_inset` (`OrcaFloatsNullable`) so modifier/part/object/layer-range overrides populate both the resolved scalar fields and `filament_ironing_*_source`.

## Included and Deferred Scope

- **Included**: `erIroning` speed index resolution (object + support ironing), `IRONING_SPACING_MIN` clamping for object and support ironing, and `PrintRegionConfig` override merging for all four `filament_ironing_*` vectors.
- **Deferred**: `ZigZag`/`CrossZag`/`LockedZag` consistent-pattern bounding-box handling in `fill_entities/ironing.rs` (tracked separately).
