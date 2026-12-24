# Smooth timelapse in the CLI arrangement and plate recentring

## Upstream boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:4303-4306` (`CLI::run`): `is_smooth_timelapse` is true
  only when `--enable-timelapse` is given and `timelapse_type` is `tlSmooth`. The option
  alone does not set it.
- `:4539-4597` (`check_plate_wipe_tower`): a plate with one filament gains the prime tower's
  footprint only when `is_smooth_timelapse`. `translate_models` then moves each plate by the
  resulting bounds, also when only `bed_exclude_area` changed.
- `:5736-5812`: the arrangement of all plates reserves towers under the same flag.
- `:5855-5952`: the arrangement of one plate does too.

`Print` reads `timelapse_type` itself, so the G-code still has the tower when the flag is
missing. Only the placement ignores it.

## Rust boundary

- Destination: `Project::cli_enable_timelapse`, set when a CLI route has its settings, and
  read by `plater/arrange_job/wipe_tower.rs` (`cli_project_wipe_towers`) and
  `plater/arrange_job/cli.rs` (`saved_plate_tower`). `plater/slice_tower_fit.rs`
  (`cli_recenter_bounds`, `cli_shrink_tower_bounds`) and
  `project/domain/profile_input/recenter.rs` take the flag as an argument.
- Included: saved projects, 3MF files from other applications, STL and 3MF lists, refreshed
  projects (`--uptodate`), and the 3MF and STL exports without the flag. After a changed
  `bed_exclude_area`, a project with several plates is recentred with its tower bounds.
- Deferred: the exports refuse `--enable-timelapse`.
- Unchanged: the plater's own arrangement (`needs_wipe_tower`, `shown_towers`) reads
  `timelapse_type`, as `ArrangeJob.cpp` does.
