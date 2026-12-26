# GCodeProcessor Pass-1 Lowercase Command Dispatch for Move Metadata

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:2862-2898, 2907-2921`: Pass-1 `m_command_processor` registers both exact all-uppercase and exact all-lowercase forms of every move-metadata command:
  - Extruder temperature: `M104`/`m104` (`process_M104`, `:6594-6600`), `VM104`/`vm104` (`process_VM104`, `:6602-6605`), `M109`/`m109` (`process_M109`, `:6671-6689`), `VM109`/`vm109` (`process_VM109`, `:6691-6693`);
  - Part-cooling fan speed: `M106`/`m106` (`process_M106`, `:6607-6650`), `M107`/`m107` (`process_M107`, `:6652-6669`);
  - Pressure advance: `M900`/`m900` (`process_M900`, `:6775-6782`), `M572`/`m572` (`process_M572`, `:6784-6791`).
- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:4222-4232`: comment lines starting with `;V` or `;v` (length `> 2`) strip the leading `;` and dispatch the resulting command through `m_command_processor` rather than `process_tags`, admitting `;VM104`, `;vm104`, `;VM109`, and `;vm109`.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/processor/moves.rs`:
  - In `MoveRecorder::line`, when a `;`-prefixed line has `comment.starts_with(['V', 'v'])` (`line.raw.len() > 2`), strip the leading `;` and dispatch the virtual command instead of returning early through `tag()`.
  - Dispatch `M104`/`VM104`, `M109`/`VM109`, `M106`, and `M107` through `is_command` (keeping `moves.rs` `<= 400` LOC).
- `crates/ares-core/src/project_slice/gcode_emit/processor/moves/dynamics.rs`:
  - In `pressure_advance`, dispatch `M900` and `M572` through `is_command`.

## Included and Deferred Behavior

- **Included**: `RecordMode::Full` move `temperature`, `fan_speed`, and `pressure_advance` metadata for lowercase and `;V`/`;v`-commented Pass-1 commands, verified directly against `ARES_PROCGCODE_BIN` and `ARES_PROCGCODE_DYNAMICS_BIN`.
- **Deferred**: Klipper `SET_PRESSURE_ADVANCE` mixed-case keyword handling (already matched via `eq_ignore_ascii_case` and `regex` parity in `adjacent_motion.rs`).
