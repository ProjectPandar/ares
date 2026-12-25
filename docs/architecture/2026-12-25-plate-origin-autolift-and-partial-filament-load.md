# Plate-Origin Auto-Lift Shift & Partial `--load-filaments` Defaults

## Scope & Upstream Rewrite Boundaries

This note records two source-cited `libslic3r` / `OrcaSlicer` parity slices against upstream `v2.5.0`:

### 1. Plate-Origin Frame in Auto-Lift Overhang Queries (TODO 431)

- **Upstream boundary:**
  - `OrcaSlicer/src/libslic3r/GCode.cpp:10735,10742,10755,10790` (`GCode::needs_retraction` / `is_through_overhang`): translates the clipped travel segment into plate-local coordinates (`m_origin - m_writer.get_xy_offset()`), then queries `m_curr_print->layers_sorted_for_object(...)` for per-instance overhang shifts.
  - `OrcaSlicer/src/libslic3r/Print.cpp:876-893` (`Print::layers_sorted_for_object`), `PrintObject.cpp:4650-4658` (`PrintObject::get_instances_shift_without_plate_offset`), and `Print.cpp:7135-7140` (`PrintInstance::shift_without_plate_offset`): subtracts `Point(scaled(plate_offset.x()), scaled(plate_offset.y()))` from each world `PrintInstance::shift`, placing overhang polygons and the clipped travel in the same plate-local frame.
- **Ares destination boundary:**
  - `crates/ares-core/src/project_slice/gcode_emit/motion/auto_lift.rs` (`Object::prepare` / `AutoLift::crosses_overhang`).
  - `AutoLift::crosses_overhang` already translates `start`/`end` by `state.origin - state.xy_offset_f32()`, matching `GCode.cpp:10790`. `Object::prepare` subtracts `Point(checked_scale(plate_origin.0), checked_scale(plate_origin.1))` from `footprint::instance_shift(...)` so `self.shifts` matches `PrintInstance::shift_without_plate_offset()` on any non-zero plate origin (e.g. plate 2 of a multi-plate project or assembly list).
- **Included:** plate-origin subtraction in `AutoLift` instance shifts for all multi-plate / non-zero-origin slices.
- **Deferred:** other `footprint::instance_shift` callers (brim, skirt, layer instances, mass, tool ordering) remain unchanged because they operate consistently in world coordinates.

### 2. Partial `--load-filaments` Default Materialization & Variant Normalization (TODO 432)

- **Upstream boundary:**
  - `OrcaSlicer/src/OrcaSlicer.cpp:3562-3570`: before per-slot filament merging, materializes every `filament_options_with_variant` key present in any `load_filaments_config` via `m_print_config.option(opt_key, true)` (creating the `PrintConfigDef` default value, not the default filament preset's nullable `nil` override) and runs `normalize_filament_values_to_variants(m_print_config)`.
  - `OrcaSlicer/src/libslic3r/PrintConfig.cpp:11402-11428` (`normalize_filament_values_to_variants`): when `filament_count > 0 && filament_count < self_index.size()`, expands 1-entry or `filament_count`-entry per-variant vectors across all `filament_self_index` slots before per-slot `set_with_restore_2` (`OrcaSlicer.cpp:3755-3766`, `Config.hpp:542-581,698-717`).
  - `OrcaSlicer/src/OrcaSlicer.cpp:3742,3769` + `Config.hpp:451-469`: non-variant filament keys absent from `m_print_config` materialize `PrintConfigDef` defaults before `set_at` front-copy growth.
- **Ares destination boundary:**
  - `crates/ares-core/src/profiles/project_refresh/keys.rs` & `project_refresh.rs`: expose existing `definition_default` (`PrintConfigDef::default_value`) inside `ares-core`.
  - `crates/ares-core/src/project/domain/profile_input/overlay/variant.rs` (`SparseVariants::values`): initialize absent non-`filament_extruder_variant` keys from `definition_default(key)` and run `PrintConfig.cpp:11402-11428` expansion across the initial `filament_self_index` layout before per-slot splicing.
  - `crates/ares-core/src/project/domain/profile_input/overlay/filament_slot.rs` (`filament_slot`) & `overlay.rs`: seed unloaded slots of absent non-variant filament keys from `definition_default(key)` element 0 instead of `RawConfigValue::Null`.
- **Included:** dense slot-0 and sparse (`;filament.json`) partial `--load-filaments` overlays on multi-filament saved 3MFs for both `filament_options_with_variant` and non-variant filament vector keys (preventing cross-slot default pollution and spurious `M104`/`M400` pre-cooling moves).
- **Deferred (not ported here):**
  1. Uninitialized `NozzleVolumeType` UB in Native's `flush_volumes_matrix` rebuild on `head-filament-map.3mf` (upstream reads garbage enum value `21840`).
  2. Non-BBL multi-filament `current_extruder_count` flush-matrix rebuild (`is_bbl_3mf == false` with `--load-settings` on a multi-extruder 3MF).
