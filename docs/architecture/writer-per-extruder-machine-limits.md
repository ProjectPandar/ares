# Per-Extruder Machine Limits in `GCodeWriter`

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintApply.cpp:1426`: collapses every `printer_options_with_variant_2` array (`machine_max_acceleration_{x,y,z,e,extruding,retracting,travel}`, `machine_max_speed_{x,y,z,e}`, `machine_max_jerk_{x,y,z,e}`, `machine_max_junction_deviation`) into normal/silent pairs per physical extruder slot (`[slot * 2 + mode]`).
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:113-179` (`GCodeWriter::apply_print_config`): extracts a per-extruder normal-mode vector (`offset = 0, stride = 2`) for:
  - `m_max_acceleration` from `machine_max_acceleration_extruding`, clamped element-wise against positive `machine_max_acceleration_x` and `machine_max_acceleration_y` on `gcfKlipper` (`:148-157`), gated on `use_mach_limits` (`MarlinLegacy`, `MarlinFirmware`, `Klipper`, `RepRapFirmware`), rounded to `unsigned int`.
  - `m_max_travel_acceleration` from `machine_max_acceleration_travel`, gated on `use_mach_limits && supports_separate_travel_acceleration(flavor)`, rounded to `unsigned int`.
  - `m_max_jerk_x`, `m_max_jerk_y` (gated on `use_mach_limits`, rounded) and `m_max_jerk_z`, `m_max_jerk_e` (always loaded, unrounded).
  - `m_max_junction_deviation` (gated on `use_mach_limits`, unrounded).
- `OrcaSlicer/src/libslic3r/GCodeWriter.cpp:423-425` (`EXTRUDER_LIMIT(OPT)`): when an extruder is active (`filament() != nullptr`), returns `(OPT).size() <= filament()->extruder_id() ? 0 : (OPT)[filament()->extruder_id()]`; when `filament() == nullptr` (during `print_machine_envelope`), returns the maximum across all entries.
- Consumers: `GCodeWriter::set_acceleration_internal` (`:431-434`), `GCodeWriter::set_jerk_xy` (`:493-527`, including the BBL `Z`/`E` tail at `:527`), `GCodeWriter::set_accel_and_jerk` (`:543-550`), and `GCodeWriter::set_junction_deviation` (`:581-596`, called at `GCode.cpp:6869` on the first layer).

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/options/helpers.rs`: replace slot-0 `first_float` lookups with `extruder_limit_float(values, extruder_id)` (`values.0.get(extruder_id * 2).map_or(0.0, |v| v.0)`), and pass `heads.live` (the active physical `Extruder::extruder_id()`) into `machine_acceleration_limit(full, heads.live)`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/options/build/fields/assemble.rs`: populate `max_acceleration`, `max_travel_acceleration`, `max_jerk_{x,y,z,e}`, and `max_junction_deviation` using `heads.live` instead of slot `0`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/options.rs`: store `max_junction_deviation: f64` alongside `default_junction_deviation` on `MotionOptions`.
- `crates/ares-core/src/project_slice/gcode_emit/layers/boundary.rs`: pass `state.options.max_junction_deviation` to `junction_deviation_command` instead of indexing `machine_max_junction_deviation.0[0].0`.

## Included and Deferred Behavior

- **Included:** Normal-mode (`offset = 0`) per-extruder lookup with out-of-bounds → `0` semantics across BBL Marlin, Marlin 2, Klipper (including per-extruder X/Y acceleration clamp), RepRapFirmware, and Repetier (`use_mach_limits = false`), covering print acceleration, travel acceleration, XY/ZE jerk, and first-layer junction deviation (`M205 J`).
- **Deferred / Unchanged:** Silent-mode (`offset = 1`) selection remains unused upstream (`GCodeWriter.cpp:117`). `machine/envelope.rs` (`GCode.cpp:5508`) already emits `MAX_LIMIT` while `filament() == nullptr` and stays unchanged.
- **Compatibility shell note:** Existing single-slot `first_float` lookups in `helpers.rs`/`assemble.rs` and `.0[0]` in `boundary.rs` were temporary single-extruder approximations and are replaced directly by the upstream per-extruder indexing boundary.
