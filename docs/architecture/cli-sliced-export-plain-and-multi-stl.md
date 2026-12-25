# CLI Sliced 3MF Export: BBL Plain 3MF, Plain `source_object_id`, and Multi-STL `--slice 0`

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1767`: a Bambu/Orca-family 3MF (`is_bbl_3mf`) sets `need_arrange = false` by default, even when the archive has no saved `Metadata/model_settings.config` or `Metadata/project_settings.config`.
- `OrcaSlicer/src/OrcaSlicer.cpp:4040-4055`: positional STL inputs merge into one `Model` with one object per STL; `need_arrange` starts `true` for non-BBL inputs.
- `OrcaSlicer/src/OrcaSlicer.cpp:4699,6423,7355`: any loaded plain 3MF or merged STL model initializes plate 1, slices on `--slice 0` or `--slice 1`, and writes the sliced 3MF archive (plus loose `plate_<N>.gcode` when `--outputdir` is set).
- `OrcaSlicer/src/OrcaSlicer.cpp:5051-5066`: `--arrange 0` forces `need_arrange = false`, `--arrange 1` forces `need_arrange = true`, and omitting `--arrange` keeps the input-family default.
- `OrcaSlicer/src/OrcaSlicer.cpp:5619-5627`: `Model original_model` is constructed only when arrangement runs; when `need_arrange == false`, its two `ObjectBase` IDs (`Model` and `ModelWipeTower`) are not allocated and `<plate>` omits `<model_instance>` records.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2362-2374,8374-8387`: after loading a 3MF archive, unset `source.object_idx` and `source.volume_idx` are stamped in load order on ordinary `MODEL_PART` volumes before any subsequent arrangement reorders `model.objects`, and written verbatim as `source_object_id` during 3MF export.

## Ares Destination Boundary

- `crates/ares-cli/src/export_3mf/plain.rs` and `crates/ares-core/src/profiles/entry/cli_presets.rs`:
  - Admit unsaved BBL-family plain 3MFs (`embedded_raw().is_none() && plates().is_empty() && !is_saved_project_input(...)`) on the plain sliced export route.
  - Apply the upstream arrange default (`Force => true`, `Disable => false`, `Auto => !is_bbl_family`) for `print_object_id`, `archive.plate_instances`, and plate selection (`None` for `--slice 0`, `Some(plate)` for `--slice N`).
- `crates/ares-core/src/project/load.rs`, `crates/ares-core/src/project/domain.rs`, and `crates/ares-core/src/project/export/geometry/ground.rs`:
  - Stamp unset load-order `source_provenance.object_index` and `volume_index` on `ModelPart` volumes with empty `input_file` immediately after `normalize_volume_offsets` (`bbs_3mf.cpp:2362-2374`).
  - Read `volume.source_provenance.object_index` in `placed_plain_model` instead of overwriting `part.source_object` with the post-arrange object index.
- `crates/ares-cli/src/export_3mf/route.rs`, `crates/ares-cli/src/export_3mf/stl.rs`, `crates/ares-core/src/project_slice/cli_stl.rs`, and `crates/ares-core/src/project/export/arranged.rs`:
  - Route multi-STL `--slice 0 --export-3mf` regardless of `--arrange` (auto-arrange, `--arrange 1`, and `--arrange 0`).
  - Capture sliced archive payloads for the multi-STL export route even when `--arrange 0` (`Placement::None`) is active, while keeping non-export direct STL slicing unchanged.
  - Omit `<model_instance>` records and adjust `first_print_object_id` by `-2` (`OrcaSlicer.cpp:5619-5627`) when exporting unarranged multi-STL plates.

## Included and Deferred Behavior

- **Included**:
  - Single BBL-family plain 3MF `--slice 0|1 --export-3mf` (auto, `--arrange 0`, `--arrange 1`, and no-presets validation exit `205`).
  - Multi-object single plain 3MF `--slice 0 --export-3mf` load-order `source_object_id` preservation across arrangement.
  - Multi-STL `--slice 0|1 --export-3mf` with auto-arrange and `--arrange 0` (both on-bed success and out-of-bed failure, with and without `--outputdir`).
- **Deferred**:
  - Multi-input plain 3MF and mixed STL+3MF `--slice 0 --export-3mf` (deferred until the shared multi-input loader lands so sliced and unsliced mixed routes share one path).
  - Saved multi-plate `--slice 0 --export-3mf` (already covered by the multi-plate sliced export implementation).
