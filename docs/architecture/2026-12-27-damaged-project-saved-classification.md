# Saved Project Classification Uses Root Metadata

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4160-4187`: `m_is_bbl_3mf` / `m_is_orca_3mf` come from root model metadata: `Application` starting with `BambuStudio-` or `OrcaSlicer-`, or a valid `<metadata name="OrcaSlicer">` version tag (`OrcaSlicer.cpp:1742-1759`).

## Rust Destination

- `crates/ares-core/src/project/export_stl/geometry/saved.rs` (`is_saved_project`): classify a `.3mf` as a saved project from `is_bbl_family_3mf_input` (root metadata) instead of requiring `Metadata/model_settings.config` to exist.
- Existing empty `ModelSettings::default()` loading handles the absent member for STL and 3MF exports.

## Included Behavior

- Removing `Metadata/model_settings.config` from a Bambu/Orca saved project keeps saved export behavior on `--info`, `--export-3mf`, `--export-stl`: project settings, thumbnails, plate metadata fallback and `upward_compatible_machine` match Native.
- A Bambu/Orca-tagged plain 3MF whose geometry lives in the root model seeds `source_offset_*` from the centered mesh (`Model.cpp:2793-2808`, `bbs_3mf.cpp:8384-8386`) on unsliced export, matching Native's `tiny.3mf` output.
- `saved-sliced-painted/color.3mf` without model settings keeps its sliced result and upward list.

## Deferred Behavior

- `Metadata/plate_N.json` parsing remains untouched (W30 removes it).
