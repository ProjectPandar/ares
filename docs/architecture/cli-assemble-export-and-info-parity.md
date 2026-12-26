# CLI `--assemble` Export, Preset Refresh, Orientation, and Info Parity

## Upstream Source Boundaries

- **Empty sliced plate list on out-of-range `--slice` (`OrcaSlicer/src/OrcaSlicer.cpp:6426,6510-6515,7340-7405`, `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8650-8710`):** When `--slice N` selects a plate index beyond `plate_count` alongside `--assemble --export-3mf`, zero plates are sliced and `Metadata/slice_info.config` emits only its `<header>` block without panicking.
- **Preserved plate metadata and volume source provenance (`OrcaSlicer/src/OrcaSlicer.cpp:4911-4935,4250-4259`, `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8373-8385`):** `--assemble` replaces `m_models[0]` without clearing plate metadata (preserving plate 1's `bed_type` during slicing and export); 3MF export emits `source_file` / `source_object_id` / `source_volume_id` / `source_offset_*` only when `volume->source.input_file` is non-empty (leaving modifier and negative volumes without fabricated source entries), and expands multi-filament defaults on exported `project_settings.config`.
- **Multi-filament `--load-filament-ids` flush matrix and arrangement (`OrcaSlicer/src/OrcaSlicer.cpp:2475-2526,4250-4259,5619-5627`):** Multi-filament presets expand `filament_colour` and `flush_volumes_matrix` via `PreparationContext` before wipe-tower arrangement and export the post-slice `project_settings.config`.
- **Orientation stdout diagnostics (`OrcaSlicer/src/OrcaSlicer.cpp:5018-5035`, `OrcaSlicer/src/libslic3r/Orient.cpp:64`):** `--orient 1` emits the orientation candidate table to stdout during `--assemble --export-3mf` just as on `--info` and `--slice`.
- **`--uptodate` preset refresh (`OrcaSlicer/src/OrcaSlicer.cpp:3205-3220,3344-3381`):** `--assemble --uptodate --export-3mf` refreshes saved Bambu/Orca project presets against installed/datadir presets before assembly and export.
- **Multi-AMF `--assemble --info` and `--assemble --export-3mf` (`OrcaSlicer/src/OrcaSlicer.cpp:1735-1775,4911-4935,6294-6315`):** `.amf` inputs participate in assembled `--info` inspection and `--assemble --export-3mf` model loading alongside `.stl`, `.obj`, and `.3mf`.

## Ares Destination Boundaries

- `crates/ares-core/src/project/export/xml.rs`: Return `slice_info_header()` from `slice_info_many` when `members.is_empty()`.
- `crates/ares-core/src/project/domain/assembly/assemble.rs`: Preserve plate metadata (`bed_type`) when assembling loaded archives instead of clearing `model_settings.plates`.
- `crates/ares-core/src/project/export/assemble/package.rs`: Emit volume `source_*` metadata only when `source_provenance.input_file` is non-empty (and keep real 3MF source filenames), complete filament defaults in `unsliced_settings`, and dispatch `.amf` in `load_cli_models`.
- `crates/ares-core/src/project/export/assemble.rs` & `crates/ares-core/src/profiles/entry/load_settings/compose.rs`: Carry `PreparationContext` into prepared wipe-tower arrangement, export post-slice `plate_settings_bytes`, wire the orientation diagnostic callback, and apply `NativeRefreshPresets` when `uptodate` is set.
- `crates/ares-cli/src/export_3mf/assemble.rs`: Wire `crate::orientation::emit_diagnostic` and `crate::native_refresh::load_for_project` on `--uptodate`.
- `crates/ares-cli/src/cli_info.rs`: Include `"amf"` in the assembled `merge_inspect` extension check.

## Included, Deferred, and Native UB Exclusions

- **Included:** All 7 `--assemble` parity slices listed above across unsliced/sliced 3MF export, loose G-code slicing, and `--info`.
- **Excluded (Native UB):** `OrcaSlicer/src/libslic3r/GCode/ThumbnailData.hpp:49-58` leaves `BBoxData::area` and `BBoxData::layer_height` uninitialized, and `OrcaSlicer/src/OrcaSlicer.cpp:8027-8040` never assigns them for `wipe_tower` in `Metadata/plate_1.json` (reading stale stack values from the preceding loop iteration). Ares retains deterministic `0.0` in `crates/ares-core/src/project/export/xml/plate.rs:45-51`.
- **Deferred:** Unknown CLI option usage banners (`--scale-to-fit`, `--align-xy`, `--cut`, `--split` are rejected with `rc=254` by both engines).

## Compatibility Shell

`export_cli_assemble_3mf` and `cli_info` wrap Ares's project assembly and export helpers around the upstream `OrcaSlicer.cpp` transform/action loop; aligning each boundary removes assembly-specific drift without introducing Ares-owned pipeline abstractions.
