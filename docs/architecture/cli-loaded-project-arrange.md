# Arranging loaded projects and their plate data on the command line

## Upstream boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:5617-5727` (`CLI::run`): `--arrange 1` with `--slice 0`
  packs all objects over the plates, for an OrcaSlicer or Bambu Studio project as well. It
  does not matter whether the presets come from the project or from `--load-settings`.
- `:1757`: each 3MF of the input list replaces `plate_data_src`. After a saved project, a
  last 3MF without plates leaves none, so `:4699` creates no plates from the first file and
  the arrangement counts no filaments per plate (`:5729-5735`).
- `slic3r/GUI/PartPlate.cpp:6644-6647` (`PartPlateList::create_plate`): only the plater sets
  a default tower position for a new plate. The plates that the CLI arrangement adds leave
  `wipe_tower_x` and `wipe_tower_y` unchanged.

## Rust boundary

- `project_slice/profile_entry.rs` (`load_profile_slice`) calls `arrange_cli_saved_project`
  for a saved project with loaded presets, as `state/placement.rs` does for its own presets.
- `project/domain/multipart/cli_saved.rs` (`merge_saved_project`) takes the plate count and
  the plate data flag from the last 3MF, as `cli_stl.rs` does without a saved project.
- `plater/arrange_job.rs` places towers on new plates for `ArrangeOrigin::Gui` only.
- Deferred: plate settings (sequence, bed type) of a later 3MF.
