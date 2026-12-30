# Signed filament_map slot indices

## Source boundary

OrcaSlicer 3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a. Paths are relative to `src/libslic3r/`.

- `filament_map` values are 1-based physical head numbers; slot readers subtract
  one in signed arithmetic (`Print.cpp:4775-4792`, `Print.cpp:5098-5104`,
  `Extruder.cpp:39-46`, `GCodeProcessor.cpp:3325-3326`).
- Out-of-range vector reads fall back to the first element
  (`Config.hpp:676-682`, `get_at`). In particular the applied
  `filament_map_2` written into the G-code config block keeps the signed
  fallback (`GCode.cpp:8344-8348`), so a map entry `0` produces `-1`, not an
  unsigned wraparound.
- The flush matrix slice is indexed by the signed new-extruder id
  (`GCode.cpp:11205-11255`, `PrintConfig.hpp:2707-2714`); a non-positive map
  value is guarded in the wipe-tower filament parameters
  (`GCode/WipeTower.cpp:2117-2123`).
- CLI manual admission now clamps every `filament_maps` entry outside
  `1..new_extruder_count` to nozzle 1 before the per-nozzle checks
  (`OrcaSlicer.cpp:6874-6877`), and treats a filament omitted from the map as
  nozzle 1 (`:6957-6960`). The old 2.5.0 `unprintable_filament_ids[filament_extruder - 1]`
  read at `:6947` therefore receives an in-range value instead of reading
  outside the array. Ares `project_slice/state/manual_filament/mod.rs`
  follows the 2.5.5 clamp and missing-entry fallback.

## Ares boundary

- `options/config_export/full_config.rs` (`applied_filament_maps`) formats
  `filament_map_2` from signed `id - 1`, uses the first `extruder_type` and
  `nozzle_volume_type` entry for negative/past-the-end slots, and falls back
  to the signed physical id when the variant lookup misses.
- `project_slice/gcode_emit/value/parse.rs` parses config-block ints without
  `unwrap`; malformed project-file values become the existing untyped fallback.
- `options/project_variants.rs` (`mapped_extruder_id`),
  `tool_ordering.rs` (`most_used_extruder`), `tool_ordering/reorder.rs`,
  `tool_ordering/statistics.rs`, `gcode_emit/brim/bed_area.rs` and
  `gcode_emit/tool_transition/change/dynamic/flush.rs` use signed/checked
  slot arithmetic with first-entry fallback for list reads.
- `gcode_emit/motion/options/helpers.rs` uses checked stride-2 indexing for
  machine limits; `motion/extruder_registry.rs` keeps the raw physical id for
  machine-limit lookup but indexes shared/loaded arrays through a safe head
  slot.
- `gcode_emit/processor/filament_change.rs` keeps the signed physical id for
  `extruder_id()` and uses a 0..64 guarded array slot; non-positive or
  past-the-end ids fall back to slot zero.
- Template placeholder ids (`current_extruder_id`, `filament_extruder_id`,
  `initial_nozzle_id`) are `Value::Integer(i64)` and carry signed values.

## Verification

The parity test `filament_map_signed_slots` mutates
`Metadata/project_settings.config` `filament_map` and `filament_map_mode`
and runs `--slice 0` against Native in both lanes. It covers the 14 A rows
(G-code must match where Native exits 0; for `imex-copy` Manual `1,0`,
where the local Native crash is tolerated, Ares must exit 0), plus
representative out-of-range cases that must never exit 101. The full
28-project, 7-value matrix is run as a manual sweep; no Ares exit 101 is
allowed.
