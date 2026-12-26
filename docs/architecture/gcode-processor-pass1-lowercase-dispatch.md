# GCodeProcessor Pass-1 Lowercase Command Dispatch for Estimation and Warnings

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:2835-2921`: Pass-1 `m_command_processor` registers every entry in `command_handler_list` under both its exact all-uppercase spelling and its exact all-lowercase spelling (`to_lowercase`), including:
  - `G29` / `g29` (`process_G29`, `:6388-6398`), `M622` / `m622` (`process_M622`, `:6950-6959`), and `M623` / `m623` (`process_M623`, `:6961-6965`);
  - `M140` / `m140` (`process_M140`, `:6728-6733`) and `M190` / `m190` (`process_M190`, `:6735-6742`), which update `m_highest_bed_temp` used to emit slice warning `1000C001` (`BED_TEMP_TOO_HIGH_THAN_FILAMENT`, `:8258-8271`);
  - `T` / `t` (`process_T`, `:7065-7150`), `M1020` / `m1020` (`process_M1020`, `:7077-7107`), and `M702` / `m702` (`process_M702`, `:7043-7053`);
  - `M401` / `m401` (`process_M401`, `:6983-6992`) and `M402` / `m402` (`process_M402`, `:6994-7024`) on Repetier;
  - `VG1` / `vg1` (`process_VG1`, `:5744`, including `;V`/`;v` virtual-command comments at `:4222-4232`);
  - `G0`–`G3` and `G28` (`:2840-2850`).
- `OrcaSlicer/src/libslic3r/GCodeReader.hpp:85-94` and `OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:988-1006, 1845-1865`: Pass-2 `ExportLines::update` and the `M73` export loop use case-sensitive `cmd_is`/`cmd_starts_with` (`strncmp`), so Pass-2 counters remain uppercase-only.

## Ares Destination Boundary

Use the existing `is_command(command, "UPPER")` helper (`processor/motion_util.rs:98-102`), which matches only exact all-uppercase or exact all-lowercase spellings, across all remaining Pass-1 estimation, filament-change, virtual-motion, and bed-temperature-warning sites:

- `crates/ares-core/src/project_slice/gcode_emit/processor/estimate/session.rs`: `M140`, `M190`, `M622`, `M623`, `G29`.
- `crates/ares-core/src/project_slice/gcode_emit/processor/estimate/motion.rs`: `VG1`, `G28` homing flag, `G0`/`G1`/`G2`/`G3` motion-seen flag.
- `crates/ares-core/src/project_slice/gcode_emit/processor/virtual_motion.rs`: `VG1` / `;vg1` recognition.
- `crates/ares-core/src/project_slice/gcode_emit/processor/filament_change.rs`: `T`/`t` valid filament selection (`selected_filament`), `M1020`/`m1020`, and `M702`/`m702` unload detection.
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion/cached_feedrate.rs`: Repetier `M401`/`m401` and `M402`/`m402`.

Pass-2 cursor modules (`export_lines.rs`, `estimate/elapsed.rs`, `estimate/export_cache.rs`) are intentionally left uppercase-only to preserve upstream `cmd_is` parity.

## Included and Deferred Behavior

- **Included**: Pass-1 estimation, `M73` timing, filament attribution/unload tracking, Repetier cached feedrate, virtual motion, and `Metadata/slice_info.config` bed-temperature warning `1000C001` for lowercase Pass-1 commands.
- **Deferred**: Pass-1 `RecordMode::Full` move-metadata commands (`M104`/`VM104`, `M109`/`VM109`, `M106`, `M107`, `M900`, `M572`), covered in the follow-up move-metadata slice.
