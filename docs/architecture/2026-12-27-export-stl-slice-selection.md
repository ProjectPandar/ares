# Saved 3MF Plate Selection for STL Export

## Upstream Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1758`: passes `plate_to_slice` into `Model::read_from_file`.
- `OrcaSlicer/src/libslic3r/Model.cpp:472`: forwards `plate_id` to `load_bbs_3mf`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2202-2222`: skips objects not listed on the selected plate; `:2497-2515` deletes objects that built no volume.
- `OrcaSlicer/src/OrcaSlicer.cpp:2042-2045`: resets a positive `plate_to_slice` to 0 for non-BBL 3MFs.
- `OrcaSlicer/src/OrcaSlicer.cpp:5291-5299`: validates `plate_to_slice` before the action loop at `:6297`, so an invalid selection finishes with no side effects.
- `OrcaSlicer/src/OrcaSlicer.cpp:6398-6411,8332-8370`: `--export-stl` / `--export-stls` write the selected model's objects.

## Rust Destination

- `crates/ares-cli/src/dispatch.rs` (`export_stl_action`): preserve the parsed `selection` on the export action, matching `export_3mf_action`.
- `crates/ares-cli/src/export_stl/validate.rs` (`ExportRequest`), `crates/ares-cli/src/export_stl/routes.rs`, and `crates/ares-cli/src/export_stl.rs`: carry `selection` into the export request.
- `crates/ares-core/src/profiles/entry/cli_presets.rs` (`CliPresetProject::prepare_import_scope`): expose the existing `Project::prepare_import_scope` for CLI saved-project loading.
- `crates/ares-cli/src/export_stl/saved.rs`: validate the signed plate selector, emit `invalid plate id` diagnostics, and scope a BBL-family saved project to the selected plate before export (`import_scope.rs:61-87`); non-BBL inputs keep all objects.

## Included Behavior

- Two-plate saved 3MF with `--slice 1` / `--slice 2` and `--export-stl` / `--export-stls` exports only the selected plate's object, in either action order.
- Invalid `--slice 9` with `--export-stl --slice 9` or `--slice 9 --export-stl` exits 254 and writes no STL artifacts.

## Deferred Behavior

- Slice selection for other export routes remains on their existing paths.
- Plain 3MF inputs without saved plate metadata continue to reset positive `--slice` per `OrcaSlicer.cpp:2042-2045`.
