# ARD-0139: CLI refusal order, transform order and logs

## Upstream boundary

Citations are OrcaSlicer v2.5.0 with the v2.5.5 line range in parentheses.

- `OrcaSlicer.cpp:2972-3005` (`v2.5.5:3010-3039`): printer/process
  compatibility is checked before the upward machine list is filled at
  `:3005` (`v2.5.5:3039`).
- `OrcaSlicer.cpp:4228-4242` (`v2.5.5:4283-4292`): mixed-filament orphan slots
  are rejected after the upward list is committed and before config value
  validation.
- `OrcaSlicer.cpp:4272-4284` (`v2.5.5:4324-4336`): `validate(true)` rejects
  invalid project values before the downward check and transforms.
- `OrcaSlicer.cpp:4723-4959` (`v2.5.5:4786-5023`): downward target loading and
  checking run before the transform loop; the downward target list comes from
  the project's saved printer identity.
- `OrcaSlicer.cpp:4938-4960` (`v2.5.5:5001-5023`): inside the transform loop,
  `--repetitions` with count <= 1 is skipped; with all plates it refuses
  `Invalid params: can not set repetitions when slice all.`; above the plate
  count it refuses `Invalid params:invalid plate %1% to slice, total %2%`.
- `OrcaSlicer.cpp:5142-5148` (`v2.5.5:5206-5212`): `--scale` is checked in
  the same transform loop at its command-line position and refuses
  `Invalid params:invalid scale ratio %1%`.
- `OrcaSlicer.cpp:5291-5299` (`v2.5.5:5354-5362`): the selected plate number
  is checked after the transform loop and refuses `invalid plate id %1%,
  total %2%`.
- `OrcaSlicer.cpp:3231,3270` (`v2.5.5:3269,3308`): refresh and preset
  lookup emit the variant-miss `operator():3062` lines and
  `find_preset_vendor` vendor-miss line before the transform loop.
- `OrcaSlicer.cpp:3344` (`v2.5.5:3382`): CLI::run unconditionally creates
  `print_compatible_printers` on the applied config, so a non-BBL saved
  project writes an empty `; print_compatible_printers = ` line in G-code and
  exported settings.
- `OrcaSlicer.cpp:4229-4240` (`v2.5.5:4283-4292`): a mixed slot without its
  own filament logs `mixed filament slot %1% has no filament of its own, only
  %2% filaments are loaded; load one filament per slot, including each mixed
  one`; the upward list committed at `:3005` (`v2.5.5:3039`) remains in the
  error report.
- `OrcaSlicer.cpp:7530,7574` (`v2.5.5:7596,7640`): the headless thumbnail
  renderer logs the GLFW/OpenGL unavailable lines before `_save_model_to_file`
  fails to open its destination; `Format/bbs_3mf.cpp:6418,6451`
  (`v2.5.5:6427,6460`) logs the two save failure lines.

## Ares destination boundary

- `crates/ares-core/src/project/domain/plate_selection/repetitions.rs`,
  `project/domain/cli_transform.rs`, `slice_error.rs`,
  `slice_error/display.rs` and `project_slice/source/load.rs` own the single
  core repetition admission and typed refusals.
- `crates/ares-core/src/project_slice/{profile_entry.rs,state.rs,cli_plates.rs,
  cli_plates/archive.rs,inspect_project.rs}` and
  `crates/ares-core/src/project/export/{saved_presets.rs,stl/geometry/saved.rs}`
  own config/downward/admission order on slice, inspect and export routes.
- `crates/ares-cli/src/{cli_info.rs,inspect_load.rs,slice_plates.rs,
  direct_project.rs,direct_project/presets.rs,export_3mf.rs,export_3mf/saved.rs,
  export_stl/routes.rs,export_stl/saved.rs}` own route setup, deferred
  downward-target errors and diagnostics.
- `crates/ares-cli/src/args/saved_transform.rs` keeps `--repetitions` and
  `--scale` in command-line transform order.

## Decision

1. The core owns one repetition admission; CLI early `repetitions::admit` and
   early `validate_scale` calls are removed. Every route reaches config
   compatibility, mixed-slot checks, config validation and downward checks
   before the transform loop.
2. `--repetitions` is an ordered transform entry; it is admitted at its
   command-line position, so a preceding invalid `--scale` is reported first
   and a preceding `--repetitions` refusal wins over `--scale`.
3. `RepetitionsOfAllPlates` and `RepetitionsPlateOutOfRange` are typed
   `SliceError` variants; the latter displays `Invalid params:invalid plate
   <selection> to slice, total <total>`. The plate-number refusal keeps
   `InvalidPlateSelection`.
4. A missing downward target is deferred behind config validation: the core
   stops after validating the loaded config and the CLI returns the stored
   downward failure, preserving the upward list for the error report.
5. Mixed-slot, repetition, plate-number and scale refusals log their exact
   display line; the export-3mf save failure logs the headless GLFW/OpenGL
   lines before the two save failure lines.
6. The comparison harness normalizes the installation folder in stderr on
   both sides; the `|down|` path difference is not product behavior.
7. Native's out-of-bounds or post-merge undefined behaviour remains an
   accepted difference; no hard-coded output of a native run is stored.
8. Mixed-slot load errors carry the 1-based slot and loaded filament count so
   every route logs the exact upstream line while keeping the generic -69
   result string; the upward machine list is committed before the mixed-slot
   check even when profile loading fails.
9. Refresh/preset routes emit the variant-miss and vendor-miss lines before
   refusal; non-BBL saved CLI projects keep an empty
   `print_compatible_printers` key through slicing, G-code and settings export.
