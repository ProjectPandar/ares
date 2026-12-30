# Signed filament_map slot indices

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/libslic3r/`.

- `filament_map` values are 1-based physical head numbers; slot readers subtract
  one in signed arithmetic (`Print.cpp:4691-4708`, `Print.cpp:5014-5020`,
  `Extruder.cpp:39-46`, `GCodeProcessor.cpp:3270-3271`).
- Out-of-range vector reads fall back to the first element
  (`Config.hpp:676-682`, `get_at`). In particular the applied
  `filament_map_2` written into the G-code config block keeps the signed
  fallback (`GCode.cpp:8300-8304`), so a map entry `0` produces `-1`, not an
  unsigned wraparound.
- The flush matrix slice is indexed by the signed new-extruder id
  (`GCode.cpp:11150-11200`, `PrintConfig.hpp:2692-2699`); a non-positive map
  value is guarded in the wipe-tower filament parameters
  (`GCode/WipeTower.cpp:2117-2123`).
- CLI manual admission's `unprintable_filament_ids[filament_extruder - 1]`
  check (`OrcaSlicer.cpp:6870-6912`) reads outside the array for slot
  `0`, producing Native exit 188, SIGSEGV (-11), or a timeout depending on
  the project. That path is undefined upstream: Ares does not port the
  out-of-bounds read; invalid maps either take the first-entry fallback or
  cleanly refuse, and never panic.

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
