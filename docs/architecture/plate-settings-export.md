# Plate Settings Preserved on Saved and Assembled 3MF Export

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4641-4694` (`_extract_model_config_from_mb_plate`): loads each `<plate>` block's own configuration into `PartPlate::config`, including `curr_bed_type` (`bed_type`), `print_sequence`, `first_layer_print_sequence`, `other_layers_print_sequence`, `other_layers_print_sequence_nums`, `spiral_mode`, `imex_parallel_mode`/`ixex_parallel_mode`, `imex_head_filament_map`, `filament_map_mode`, `filament_map` (`filament_maps`), and `filament_volume_map` (`filament_volume_maps`); `plater_name` and `locked` are stored directly on the plate.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8438-8534` (`_add_model_config_file_to_archive`): writes every plate's saved `plater_name`, `locked`, `bed_type` (`:8446-8449`), `print_sequence` (`:8451-8454`), layer sequences (`:8456-8482`), `spiral_mode` (`:8485-8487`), IMEX fields (`:8490-8505`), `filament_map_mode` (`:8507-8510`), filament maps (`:8512-8524`), and filament volume maps (`:8526-8534`) for every plate block, sliced or unsliced.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6218,8306` (`ObjectToObjectDataMap` pointer key order): native object record ordering is heap-address dependent; this ordering is outside the Ares port boundary.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8585-8601`: `--assemble` on a multi-object or multi-plate saved BBL 3MF without `--arrange 1` collapses the build items without shrinking `partplate_list` and writes garbage `object_id="32767"`; Ares keeps its typed refusal for that undefined behavior.

## Cause

`crates/ares-core/src/project/export/package.rs` stores the saved plate metadata needed by the unsliced writer, but the unsliced branch of `crates/ares-core/src/project/export/xml/plates.rs:78-115` ignores `print_sequence` (`None` in both the saved-plate loop and the empty-plate fallback). Separately, `crates/ares-core/src/project/export/assemble.rs:228-236` constructs `SavedPlate` from `collect_plate_records` using only `name` and `instances` (`SavedPlate::plain`), dropping `bed_type`, `print_sequence`, layer sequences, `spiral_mode`, `filament_map_mode`, `filament_maps`, `filament_volume_maps`, `plater_name`, `locked`, and IMEX plate options on both `--assemble` and `--assemble --arrange 1` unsliced exports. `crates/ares-core/src/project/domain/assembly/assemble.rs:93` also clears the loaded `model_settings.plates` records during assembly, so the stored plate metadata cannot reach the unsliced assemble writer. Sliced `--slice 0 --export-3mf` already preserves these fields through `EffectivePlate`.

## Destination

- `crates/ares-core/src/project/export/package.rs`: add `print_sequence` to `SavedPlate` and construct `SavedPlate` fields from plate metadata in one shared helper (`SavedPlate::from_metadata`).
- `crates/ares-core/src/project/export/saved_presets/plates.rs`: build saved-route `SavedPlate` values through the shared metadata helper instead of duplicating a subset of fields.
- `crates/ares-core/src/project/export/assemble/package.rs`: build the unsliced assemble route's `SavedPlate` records from each plate's stored metadata (preserving all plate settings and plate names/instances).
- `crates/ares-core/src/project/domain/assembly/assemble.rs`: retain the loaded plate setting records across assembly instead of clearing them, matching the preserved `PartPlate` configuration written by `bbs_3mf.cpp:8438-8534`.
- `crates/ares-core/src/project/export/assemble.rs`: use those complete saved plate records on the unsliced assemble export path.
- `crates/ares-core/src/project/export/xml/plates.rs`: pass each saved plate's `print_sequence` into the plate writer instead of `None`.
- `crates/ares-cli/tests/orca_parity/cli_assemble/plate_settings_export.rs`: dual-lane Native/Ares coverage for every plate setting on one/multiple plates, saved/arranged/assembled routes, plus Native round-trip of Ares-written plate metadata.

## Included

- Saved-project unsliced export (`--export-3mf`), arranged saved export (`--arrange 1 --export-3mf`), and unsliced assembled export (`--assemble --export-3mf`, `--assemble --arrange 1 --export-3mf`) preserving bed type, print sequence, first/other layer print sequences and counts, spiral mode, filament map mode, filament maps, filament volume maps, plate name, locked flag, and IMEX plate options.
- One-plate and multi-plate fixtures with Native round-trip verification (Native reads the Ares-written file and re-exports the same plate metadata).

## Deferred

- Native pointer-order nondeterminism in `Metadata/model_settings.config` object records (`bbs_3mf.cpp:6218,8306`), already handled by the parity comparator.
- The typed Ares refusal for `--assemble` on multi-object/multi-plate saved BBL 3MF without `--arrange 1`, which avoids upstream `bbs_3mf.cpp:8585-8601` undefined behavior.
