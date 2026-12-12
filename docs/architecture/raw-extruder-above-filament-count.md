# Raw extruder above the filament count: clip at apply time, do not reject

A raw `extruder` selector above the filament count reaches the slicer in two ways. A height range keeps it
through a 3MF load. An undo puts an object's selector back after a Delete removed its slot. Upstream slices
both cases: it clips the selector per region config, and it still counts the raw id as a used filament. Ares
rejects the value before the clip. This slice removes that rejection.

## Source boundary

OrcaSlicer v2.5.0 `40ecc66f7`. Paths are relative to `src/`.

- **What a load keeps.**
  - `_BBS_3MF_Importer::_load_model_from_file` (`libslic3r/Format/bbs_3mf.cpp:2376-2384`) sets an object
    `extruder` that is `0` or above the size of `filament_settings_id` to `1`.
  - The volumes follow at `:2386-2399`.
  - Height-range options are read as stored, with no reset (`:3083-3102`).
- **What an undo puts back.** `UndoRedo::StackImpl::load_snapshot` (`slic3r/Utils/UndoRedo.cpp:1009-1022`)
  restores the `ModelObject` config as the snapshot held it. Nothing applies the load reset.
- **The clip.**
  - `Print::apply` reads the count as `num_extruders = filament_diameter.size()` (`libslic3r/PrintApply.cpp:1650`).
  - `clamp_exturder_to_default` (`libslic3r/PrintObject.cpp:4276-4280`) turns a selector above the count into `1`.
  - `clamp_feature_filament_to_valid` (`:4283-4287`) does the same for a feature filament that is `0` or above the
    count.
  - The object's support filaments are clamped at `:4289-4301`.
  - `apply_to_print_region_config` (`:4323-4392`) passes the base `extruder` to the six feature ids.
  - `region_config_from_model_volume` (`:4394-4440`) clamps them at `:4424-4430`.
  - The callers are at `PrintApply.cpp:806, 866-875, 1122, 1164, 1185, 1305-1311`.
- **The raw id is still a used filament.**
  - `append_model_object_extruders` (`libslic3r/Print.cpp:705-726`), reached through `Print::object_extruders`
    (`:689-703`), adds a volume's raw `get_extruders` and every height-range `extruder` above `0`.
  - `PrintObject::object_extruders` (`libslic3r/PrintObject.cpp:4565-4583`) also adds the raw volume ids.
  - The used count drives `normalize_fdm_2` (`PrintApply.cpp:1350, 1369`, checked again at `:2209-2210`;
    `libslic3r/PrintConfig.cpp:10478-10518`).
- **Reads of a used id.** Upstream reads per-filament vectors with `get_at`, which falls back to the first
  value when the index is past the end (`libslic3r/Config.hpp:676-680`).

No upstream site rejects the value.

## Ares mismatch

`validate_raw_extruder` (`crates/ares-core/src/project/effective_config/selector_validation.rs`) rejects a
selector below `0` or above `logical_filament_count` with `invalid Orca option extruder`. It runs on the object,
every volume and every height range, before the region options are built. So the clamps Ares already ports
never see the value:

- the object support clamp in `options/object_options.rs`;
- the feature clamp in `options/region_options/normalization.rs`, called from `region_options/merge.rs`.

| Case | Native | Ares |
| --- | --- | --- |
| Height range 4-8 mm on `extruder` 3, two filaments, CLI `--slice 1` | Exit 0. The body equals the same range on filament 1. The header keeps `enable_prime_tower = 1` and `independent_support_layer_height = 0`, because the raw 3 is a second used filament. | Exit 1, `invalid Orca option extruder` |
| Cube assigned 3, then 2; slot 3 deleted; undo; slice in a live session | Slices on filament 1 | Rejected in the session slice |
| The same session saved and reopened | Load reset to 1; slices | Load reset ported (`project/load/assemble.rs`); slices |

The third row needs no change.

## Decision

- Drop the `> logical_filament_count` arm from `validate_raw_extruder`. The ported clamps then apply, and the raw
  id keeps feeding the used set and `normalize_fdm_2`, as upstream does.
- Keep the `< 0` arm. A negative selector is deferred and has not been measured.
- Add no clamps that upstream lacks. Each consumer of a raw id must follow `get_at` front fallback or the clamp,
  and none may panic.

### Raw-id consumers

All paths are under `crates/ares-core/src/`.

| Ares consumer | Reads the raw id as | Upstream |
| --- | --- | --- |
| `project/effective_config/usage.rs` (used and supported-used sets) | collection | `Print.cpp:705-726` |
| `project_slice/extruders.rs` `collect_project_object_extruders` | collection, raw volume selector | `PrintObject.cpp:4565-4583` |
| `project_slice/parameters.rs` `get_at` (layer-height bounds) | `get_at` | `Config.hpp:676-680` |
| `project_slice/gcode_emit/layer_gcode.rs` `max_additional_fan` | `get().or_else(first)` | `get_at` |
| `project_slice/gcode_emit/placeholders.rs` `is_extruder_used` | membership | `GCode.cpp:3833-3835` |
| `project_slice/gcode_emit/machine/temperature.rs` `filament_int` | `get().or_else(first)` | `get_at` |
| `project_slice/gcode_emit/skirt/generate.rs` (skirt length) | `get().unwrap_or(first)` | `Print.cpp:4100-4108`, `Extruder` reads with `get_at` |
| `project_slice/gcode_emit/tool_ordering/custom_gcodes.rs` `object_extruder_count` | count | `GCode/ToolOrdering.cpp:590` |
| `project_slice/gcode_emit/tool_ordering/recommend/geometry.rs` | collection per head | `Print::object_extruders` |
| `project_slice/gcode_emit/layers/support_entry.rs` (nozzle average) | `get().unwrap_or(first)` | `get_at` |
| `project/effective_config/shrinkage.rs` `pair` | `get().unwrap_or(first)` | `Print.cpp:706-726` |
| `gcode_thumbnails/render.rs` `color` | `get(slot).or_else(first)` | `3DScene.cpp:1830-1832` |
| `plater/plate_list/extruders.rs` | collection | `PartPlate::get_extruders` |
| `print/validate/bed_filament.rs` | `get().unwrap_or(first)` | `Print.cpp:2779-2806` |
| `print/validate/mixed_temperature.rs` | `get_at` | `get_at` |
| `print/validate/imex.rs` | `get`, filtered | — |
| `print/validate/estimated_tower.rs` | collection | `Print.cpp:705-726` |
| `project_slice/state/manual_filament.rs` | filtered to `slot < count` | `OrcaSlicer.cpp:6891-6907` |
| `project_slice/belt.rs` | Ares belt admission refuses a used slot past the count | belt subset, out of scope |
| `print/validate/extrusion_width.rs` `nozzle_bounds` | **direct index; returns `invalid filament_map`** | `Print.cpp:2565-2571`, `get_at` |
| `project_slice/gcode_emit/tool_ordering/collect.rs` `next_support_extruder` | **direct index into the flush matrix** | `ToolOrdering.cpp:978-983`, `operator[]` (UB) |

Two consumers change in the code commit:

- `nozzle_bounds` reads `filament_map` with the `get_at` front fallback that `Print.cpp:2565-2571` uses.
- `next_support_extruder` skips a candidate id at or past the matrix width. Upstream reads out of range
  there. This is recorded in the [UB ARD](2026-10-30-tower-return-travel-uninitialized-read.md#addendum-support-next-extruder-past-the-filament-count).

The [saved object extruder export spec](saved-object-extruder-export.md) describes the rejection of a saved `3`
from before the load reset was ported. That load now turns the `3` into `1` first, so the rejection does not
fire there.

## Tests

- **RED 1, CLI parity, both lanes.** `orca_parity` loads a Native `--export-3mf` resave of the two-filament X1C
  cube. A 4-8 mm height range sets `extruder` 3 and `layer_height` 0.2. The test slices `--slice 1` live in
  Native and Ares and compares the whole G-code, header included. The resave keeps the range's `extruder` 3.
- **RED 2, web, both lanes.** The browser opens the three-colour X1C project and does the following:
  1. assigns the cube to 3, then to 2;
  2. deletes slot 3;
  3. undoes;
  4. slices the plate and exports the G-code.

  The oracle is a source probe, `tools/chain-probe/extruder-clip`. It loads the browser's save after the undo
  and sets each object's `extruder` back to 3, the state undo restores, because a load resets it to 1. It
  slices with `Print::apply`, `validate`, `process` and `export_gcode` at the pinned source, and the test
  compares the normalized G-code. The probe is built in CI in the official and seeded variants.

  The committed Native GUI save of the same steps is only a cross-check: the browser save must carry the same
  object `extruder` (3) as the GUI save. The GUI save cannot be the probe's input, for two reasons:
  - **Label ids.** The GUI labels objects by runtime `ObjectID` counters: `ModelInstance::get_labeled_id`
    (`libslic3r/Model.hpp:1433-1441`) returns the loaded id only when `use_loaded_id_for_label` is set, and the
    GUI never sets it. Those ids depend on the GUI session's history, which no web session can reproduce. The
    probe follows the CLI rule instead: `OrcaSlicer.cpp:6583` sets `use_loaded_id_for_label` on every
    instance.
  - **GUI-composed keys.** The Native GUI composes `extruder_ams_count`, `extruder_nozzle_stats` and the
    object's `identify_id` when it saves. These keys are outside this slice. The probe adds the per-nozzle
    `extruder_ams_count` default only when there is more than one nozzle, as the CLI does
    (`OrcaSlicer.cpp:6932-6969`).

## Deferred

- A negative raw selector.
- A volume `extruder` or painted state above the count after an undo. The same clamps cover them, but no witness
  exists yet.
- The height-range case through the web UI.
- The plate tool changes that the session slice remaps twice (a separate slice).
