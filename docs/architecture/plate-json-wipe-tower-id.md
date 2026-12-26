# `Metadata/plate_N.json` Wipe Tower ID Parity

## Upstream Source Boundary

- `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:6003` (`PartPlateList::init`):
  - Initializes the active `PartPlateList` selection to plate `0` (`select_plate(0)`).
- `OrcaSlicer/src/OrcaSlicer.cpp:5409` (`--assemble`) and `OrcaSlicer/src/OrcaSlicer.cpp:5817` (`--arrange` with `plate_to_slice > 0`):
  - The only CLI paths that call `partplate_list.select_plate(...)` before slicing; unarranged `--slice 0` / `--slice N` and `--arrange 1 --slice 0` leave `partplate_list.get_curr_plate()` at plate `0`.
- `OrcaSlicer/src/OrcaSlicer.cpp:8038` (`CLI::run` `PlateBBoxData` export):
  - Assigns `data.id = partplate_list.get_curr_plate()->get_index() + 1000;` for the `"wipe_tower"` entry in `Metadata/plate_N.json`, producing `1000` on Plate 2+ unless `--arrange` (with `plate_to_slice > 0`) or `--assemble` updated `partplate_list`'s current plate index.

## Ares Destination Boundary

- `crates/ares-core/src/project/domain.rs`, `crates/ares-core/src/project/domain/plate_selection.rs`, and `crates/ares-core/src/project/domain/import_slice.rs`:
  - Track `partplate_curr_index: u32` (default `0`, preserved across `plate_view` and `copy_for_slice`).
- `crates/ares-core/src/plater/arrange_job/cli/saved_plate.rs` and `crates/ares-core/src/plater/arrange_job/cli/assembly_list.rs`:
  - Update `partplate_curr_index` when CLI selected-plate arrange (`OrcaSlicer.cpp:5817`) or assembly-list arrange (`OrcaSlicer.cpp:5409`) selects a plate.
- `crates/ares-core/src/project_slice/gcode_emit/archive.rs`:
  - Compute the wipe-tower JSON object ID as `1000 + traversal.project.partplate_curr_index()` (`OrcaSlicer.cpp:8038`).

## Included and Deferred Behavior

- **Included**: Matching deterministic `Metadata/plate_N.json` `wipe_tower.id` (`1000` without `--arrange` / on `--arrange 1 --slice 0`, and `1000 + plate_index` under `--arrange 1 --slice N` or `--assemble`).
- **Deferred**: Uninitialized `BBoxData::area` and `BBoxData::layer_height` reads in upstream `OrcaSlicer.cpp:8028` remain excluded per ARD 0123; Ares keeps `0.0`.
