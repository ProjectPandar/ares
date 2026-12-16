# Saved selected-plate triangle limit

`--mtcpp <n> --slice N` with `N >= 1` applies the triangle limit to the
selected plate of a saved 3MF project before slicing. Omission and zero
disable the limit, and a limit after `--slice` does not apply to that
slice. Reuse the counting rule and action-ordered flag handling described
in [Direct STL plate triangle limit](cli-mtcpp.md).

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintConfig.cpp:12809–12814` declares `mtcpp` as a CLI
  integer option.
- `src/OrcaSlicer.cpp:6289,6394–6395` starts with no limit and reads the
  option in action order. `--slice` at `:6441–6445` sets the selected
  one-based plate and the precheck flag; `:6485,6524` skip plates other
  than the selected one and `:6478` sizes the count table to the project.
- `src/OrcaSlicer.cpp:6631–6642` sums model-part facets for each instance
  on the selected plate. The first running total strictly greater than a
  nonzero limit logs
  `plate <index>: triangle count <count> exceeds the limit:<limit>` at
  error level (`:6639`), records `CLI_TRIANGLE_COUNT_EXCEEDS_LIMIT` with
  the one-based plate (`:6640`), and exits before slicing (`:6641`).
  Equality passes and a zero limit is unlimited.
- `src/OrcaSlicer.cpp:229` and `src/libslic3r/Utils.hpp:80` select the
  failure message and −59 family (process status 197). The report layout
  at `:535–586` records the selected plate index, zero settings, and no
  sliced plates. The diagnostic goes to the file sink (`00000.log` by
  default) and is suppressed by `--debug 0`.

## Rust destination

`ares-cli/src/direct_stl.rs` must not reject `--mtcpp` on a saved 3MF.
`ares-cli/src/direct_project.rs` carries the action-ordered `args.mtcpp`
value in `SlicerContext::with_max_triangle_count` for the shared
saved-project context, covering the saved route and the loaded-preset
replacement route. The existing forwarding in
`ares-core/src/project_slice/archive_plate.rs` places the context value
on the sliced `ProjectSource`; `state::prepare_project_source` and
`state::apply_plate` pass it to `print_volume::check_instances`. Failure
mapping already lives in `ares-cli/src/failure/mapping.rs` and the
triangle log line in `ares-cli/src/diagnostics.rs::project_slice_error`.
Keep `--slice 0` all-plate behavior, direct STL behavior, `--mstpp`,
combined export actions, and other import formats unchanged.

## Verification

Native-resave a single-plate project and a two-plate project whose plates
have 12 facets each, plus the 696-facet stock MK4 fixture. Compare both
CLIs in both reference modes with `--mtcpp` before a selected `--slice`:

- over-limit selected plate 1 and plate 2 reject with status 197, empty
  stderr, the exact `00000.log` triangle line, and an empty output
  inventory except `result.json` with the selected `plate_index` and
  `return_code -59`;
- at-limit and zero limits succeed for both plate selections, write only
  the selected `plate_<id>.gcode`, and report one selected
  `sliced_plates` entry with its facet count;
- a limit after `--slice`, omitted-limit output, and `--debug 0` controls
  match Native, including absence of the triangle log under `--debug 0`;
- `--strict` and `--no-check` selected refusals keep Native's report
  fields and log line;
- loaded-preset replacement on a selected saved plate matches Native when
  it fits the change budget;
- whole G-code, normalized report, inventory, stdout, stderr, and log
  bytes match after existing normalization.
