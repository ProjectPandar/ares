# Saved 3MF Export: Exhaustive Volume-Type Serialization

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8343-8344`: `_add_model_config_file_to_archive` writes each volume's own `ModelVolumeType` (`MODEL_PART`, `NEGATIVE_VOLUME`, `PARAMETER_MODIFIER`, `SUPPORT_ENFORCER`, `SUPPORT_BLOCKER`, mapping `is_precise_seam()` to `PARAMETER_MODIFIER`).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8374-8387`: explicit source provenance metadata is serialized for every volume type.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7763-7797`: `_add_model_file_to_archive` serializes all four face-painting attributes (`paint_supports`, `paint_seam`, `paint_color`, `paint_fuzzy_skin`) per volume.

## Ares Destination Boundary

- `crates/ares-core/src/project/export/geometry/saved_part.rs`:
  - Replace the dead `expected ordinary model parts` deferred branch with an exhaustive `match volume.volume_type()` across all five `ProjectVolumeType` variants.
  - Remove the redundant `paint_color`, `paint_seam`, and `paint_fuzzy_skin` clones in `saved_part` that `model_part` already initializes.

## Included and Deferred Behavior

- **Included**: Compiler-enforced exhaustive volume-type handling in `saved_part` for `ModelPart`, `NegativeVolume`, `ParameterModifier`, `SupportEnforcer`, and `SupportBlocker`.
- **Deferred**: None within `ProjectVolumeType`; any newly introduced volume variant will trigger an exhaustive-match compile check.
