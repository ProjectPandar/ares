# Selected-Plate Import Scope Before Membership Rebuild

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1758`: Passes `plate_to_slice` as the `plate_id` argument to `Model::read_from_file` when loading a saved 3MF.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2202-2222`: `_BBS_3MF_Importer::_generate_volumes` filters objects to the selected plate's `PlateData::obj_inst_map` when `plate_id > 0`, building no volumes for objects listed only on another plate; `bbs_3mf.cpp:2503-2519` then removes those empty objects from the model.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4130,4397,4429`: The build item's `printable` attribute sets `ModelInstance::printable` independently of selected-plate membership.
- `OrcaSlicer/src/OrcaSlicer.cpp:5815-5850`: Selected-plate arrange classifies only the instances of the already plate-filtered model into `selected`/`unselected`/`unprintable`.

## Rust Destination Boundary

- `crates/ares-core/src/project/domain/import_scope.rs:22-31,61-87`: `Project::selected_import_objects` and `Project::prepare_import_scope` implement the importer's selected-plate object filter, object-id accounting, and `ImportScope::Plate` state.
- `crates/ares-core/src/plater/initial_plate.rs:46-51,70-98`: `reload_slice_plate_membership` / `reload_membership` replaces every plate's stored instance list from geometry.
- `crates/ares-core/src/plater/arrange_job/cli.rs:244-255`: `arrange_cli_project_plate` must apply `prepare_import_scope(Some(plate))` before `reload_slice_plate_membership`, while keeping the assembled branch's `initialize_slice_plates` ordering unchanged.

## Included Behavior

- Direct saved-3MF CLI runs with `--arrange 1 --slice N` scope the model to the saved plate record before geometry rebuilds the plate membership.
- Objects recorded only on another plate no longer participate in selected-plate arrange, repetitions duplication, or skip-object matching; the profile-loader path that already scopes in `project/domain/profile_input/three_mf.rs` keeps its behavior.
- Assembled CLI projects continue to use `initialize_slice_plates` followed by the existing scope call.

## Deferred Adjacent Behavior

- Empty-selected arrange provenance and its error text remain in `saved-plate-empty-arrange.md`.
- `--arrange 0 --slice N` keeps its existing plate-view filter and slice-path semantics.
