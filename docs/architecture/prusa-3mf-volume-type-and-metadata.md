# PrusaSlicer `.3mf` Volume Types, Model Config Lookup, and Unnamed Volume Naming (`Format/3mf.cpp`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/3mf.cpp:396-415` (`type_from_string`):
  - Maps PrusaSlicer `volume_type` strings: `"1"` -> `PARAMETER_MODIFIER`, `"ModelPart"` -> `MODEL_PART`, `"NegativeVolume"` -> `NEGATIVE_VOLUME`, `"ParameterModifier"` -> `PARAMETER_MODIFIER`, `"SupportEnforcer"` -> `SUPPORT_ENFORCER`, `"SupportBlocker"` -> `SUPPORT_BLOCKER`, and `"precise_seam_{center,left,right,enforced,blocked,neutral}"` -> corresponding `PRECISE_SEAM_*` modifier types.
  - Falls back to `MODEL_PART` for unrecognized values instead of failing archive load.
- `OrcaSlicer/src/libslic3r/Format/3mf.cpp:842` (`_3MF_Importer::_load_model_from_file`): matches `Metadata/Slic3r_PE_model.config` case-insensitively via `boost::algorithm::iequals`.
- `OrcaSlicer/src/libslic3r/Format/3mf.cpp:2233-2270` (`_3MF_Importer::_generate_volumes`): iterates volume metadata in XML order, honoring `modifier="1"` -> `PARAMETER_MODIFIER`, `volume_type` -> `type_from_string`, and deferred `precise_seam_type` when the resolved base type is an ordinary modifier.
- `OrcaSlicer/src/libslic3r/Format/3mf.cpp:2284-2289`: assigns unnamed (missing or empty `name`) volumes `object.name`, `object.name_2`, `object.name_3`, ... tracked per object via `renamed_volumes_count`.
- `OrcaSlicer/src/libslic3r/Format/3mf.cpp:2204-2205`: negative signed-volume mesh winding flip is already handled by `mesh_prepare::prepare` (`crates/ares-core/src/project/load/mesh_prepare.rs:34`).

## Ares Destination Boundary

- `crates/ares-core/src/project/load/assemble/prusa.rs`:
  - Case-insensitive lookup for `Metadata/Slic3r_PE_model.config` in `prusa_domain`.
  - Per-object `renamed_volumes_count` passed into `make_volume`, using `ProjectVolume::default_name` for missing/empty volume names.
  - Apply resolved `(ProjectVolumeType, Option<PreciseSeamType>)` from `config::resolve_volume_type` via `ProjectVolume::set_precise_seam`.
- `crates/ares-core/src/project/load/assemble/prusa/config.rs`:
  - `resolve_volume_type(metadata)` implementing `type_from_string` (`3mf.cpp:396-415`) and ordered `modifier="1"` / `volume_type` / `precise_seam_type` resolution (`3mf.cpp:2233-2270`).

## Included Upstream Behavior

- Case-insensitive `Metadata/Slic3r_PE_model.config` archive entry matching.
- Upstream CamelCase `volume_type` values, legacy `"1"`, `modifier="1"`, inline `precise_seam_*` values, deferred `precise_seam_type`, and non-fatal `ModelPart` fallback for unrecognized strings.
- Per-object sequential naming (`<object>`, `<object>_2`, `<object>_3`, ...) for unnamed or empty-named volumes.

## Deferred Upstream Behavior

- `source_*` provenance metadata fields and `precise_seam_config:*` dormant overrides inside Prusa `Metadata/Slic3r_PE_model.config`.
- Painted facet attribute restoration (`slic3rpe:mmu_segmentation`, `slic3rpe:custom_supports`, `slic3rpe:seam_painting`, `slic3rpe:fuzzy_skin`) inside `prusa_domain`.
