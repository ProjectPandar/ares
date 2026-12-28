# Saved 3MF Pre-Transform Plate Membership and Rectangular `BuildVolume::volume_state_bbox`

## Upstream Source Boundary

### 1. Pre-Transform Saved Plate Membership
- `OrcaSlicer/src/OrcaSlicer.cpp:4699-4701` and `OrcaSlicer/src/slic3r/GUI/PartPlate.cpp:8537-8690`: `partplate_list.load_from_3mf_structure(plate_data_src)` rebuilds plate membership via `reload_all_objects()` (`PartPlate.cpp:7490-7544`) **before** the CLI action loop applies `--ensure-on-bed`, `--rotate`, `--rotate-x`, `--rotate-y`, `--ground-*`, `--scale`, or `--orient` (`OrcaSlicer.cpp:5067-5283`).
- Because CLI transforms do not re-run `reload_all_objects()`, instances that belonged to a saved plate before transforms remain in that plate's `<model_instance>` list when exporting without `--arrange 1`, even when a transform shifts an object's `MODEL_PART` volumes below `z = 0`.

### 2. Rectangular `BuildVolume::volume_state_bbox` Below-Bed Classification and Sunken Object Slicing
- `OrcaSlicer/src/libslic3r/BuildVolume.cpp:429-440` (`BuildVolume::volume_state_bbox`): on a `BuildVolume_Type::Rectangle` bed, `build_volume` is inflated by `SceneEpsilon`, `m_max_print_height == 0.0` raises `build_volume.max.z()` to `DBL_MAX`, `ignore_bottom` (default `true`) lowers `build_volume.min.z()` to `-DBL_MAX`, and line `:437` tests `build_volume.max.z() <= -SceneEpsilon ? ObjectState::Below : ...` (the build volume's own ceiling, **not** `volume_bbox.max.z()`).
- `OrcaSlicer/src/libslic3r/PrintObject.cpp:4467`, `Slicing.cpp:71-76`, and `PrintObjectSlice.cpp:958-960`: `PrintObject::update_slicing_parameters()` passes `model_object()->max_z()` straight through to `SlicingParameters::create_from_config` without rejecting `max_z <= 0.0`. Consequently, an instance whose `MODEL_PART` volumes lie inside the bed's XY bounds and below `z = 0` classifies as `ObjectState::Inside` -> `ModelInstancePVS_Inside` (`Model.cpp:4001-4029`), enters `Print::apply` (`PrintApply.cpp:201`), produces zero surviving layers above the bed, and fails in `PrintObject::slice` with `"No layers were detected"` (`PrintObjectSlice.cpp:958-959`, CLI return `-100` / exit `156`).

## Ares Destination Boundary

- `crates/ares-core/src/project/export/saved_presets.rs` and `crates/ares-core/src/project/export/saved_presets/orient.rs`:
  - Snapshot `plates::saved_plates(&project)` before `apply_cli_saved_transforms`, `--orient`, and `--ensure-on-bed` whenever `!arrange.0`, matching `OrcaSlicer.cpp:4701` vs `:5067-5283`, and remove the duplicate post-transform snapshot inside `orient::apply`.
- `crates/ares-core/src/project_slice/state/print_volume.rs`:
  - In `PrintVolume::volume_state_bbox`, test `z_max <= -SCENE_EPSILON` (matching `BuildVolume.cpp:437` `build_volume.max.z() <= -SceneEpsilon`, with `m_max_print_height == 0.0` preserved as `f64::MAX` per `:433-434`) instead of `bbox_max[2] <= -SCENE_EPSILON`.
- `crates/ares-core/src/project_slice/bounds.rs` and `crates/ares-core/src/project_slice/parameters.rs`:
  - Permit finite non-positive `max_z` / `object_height` (`PrintObject.cpp:4467`, `Slicing.cpp:71-76`) so sunken objects proceed to layer slicing and emit `"No layers were detected."` at `load_stages.rs:335-343` (`PrintObjectSlice.cpp:958-960`) rather than failing early with `SliceError::InvalidInput`.

## Included and Deferred Behavior

- **Included**:
  - Pre-transform saved `<plate>` membership preservation across CLI saved transforms (`--scale`, `--rotate`, `--rotate-x`, `--rotate-y`, `--ground-*`), `--orient`, and `--ensure-on-bed` when `--arrange` does not run.
  - Rectangular-bed `BuildVolume::volume_state_bbox` parity for sunken instances reaching `PrintObjectSlice.cpp:958-959` (`No layers were detected`), both on direct slicing/sliced export and on re-slicing exported 3MFs.
- **Deferred**:
  - Non-rectangular (`Circle` / `Convex`) per-vertex below-bed checks (`BuildVolume.cpp:393-410`), which already match upstream's per-vertex `object_state_templ` skip of `z <= -SceneEpsilon`.
  - AMF `--export-3mf` and mixed-format multi-file positional `--export-3mf` routes (tracked separately).
