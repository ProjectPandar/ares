# Effective project settings in sliced 3MF export

## Status

Architecture specification, revised after review of commit `b0ae2f0d573a83d096bc0fb0bc871b5fcc2ad8b2`. The implementation and public parity tests are intentionally deferred until a separate GO.

## Problem

A sliced saved-project export currently writes `Metadata/project_settings.config` from the embedded raw settings map. That map is useful source/archive state, but it is not the configuration after the complete `DynamicPrintConfig::normalize_fdm` pass that Native saves and uses for export.

A four-key overlay is insufficient. In spiral mode, Native also rewrites wall and infill settings, clamps resolution, and can apply the prime-tower part of `normalize_fdm`. A raw project whose values already happen to match the four-key witness would still diverge on those other keys.

## Upstream contract

The pinned OrcaSlicer source is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/OrcaSlicer.cpp:4226` runs `m_print_config.normalize_fdm()` after the imported project configuration has been assembled.
- `src/OrcaSlicer.cpp:8393` passes that normalized configuration into the sliced `store_bbs_3mf` route.
- `src/libslic3r/Format/bbs_3mf.cpp:8199-8204` implements `_add_project_config_file_to_archive`; it calls `config.save_to_json(temp_file, "project_settings", "project", SLIC3R_VERSION)` and archives the result as `Metadata/project_settings.config`.
- `src/libslic3r/PrintConfig.hpp:933` gives `normalize_fdm` a default `used_filaments = 0`. The no-argument call at `OrcaSlicer.cpp:4226` therefore does not enter the `used_filaments > 0` prime-tower block, although that block remains part of the complete function contract and must be represented in the shared rule.
- `src/libslic3r/PrintConfig.cpp:10348-10422` is the complete `DynamicPrintConfig::normalize_fdm` implementation that the saved project-settings serialization must mirror.

`save_to_json` is the reference for both the normalized values and the output key set. The Rust export must apply the complete normalization to the map it serializes; it must not special-case only the original four-key witness.

## Every key changed by `normalize_fdm`

The raw-map serializer must cover every mutation in `PrintConfig.cpp:10348-10422`. Predicate-only inputs such as `spiral_mode`, `print_sequence`, and `timelapse_type` are read but are not themselves rewritten.

| Upstream lines | Mutated output keys | Rule |
| --- | --- | --- |
| `PrintConfig.cpp:10350-10376` | `extruder` (removed); `sparse_infill_filament_id`, `outer_wall_filament_id`, `inner_wall_filament_id`, `internal_solid_filament_id`, `top_surface_filament_id`, `bottom_surface_filament_id` | Remove `extruder`. When its value is nonzero, fill each listed feature-filament key from it only when that key is absent or currently zero. `support_filament` and `support_interface_filament` are explicitly commented out upstream and are not covered. |
| `PrintConfig.cpp:10377-10400` | `retract_when_changing_layer`, `filament_retract_when_changing_layer`, `wall_loops`, `alternate_extra_wall`, `top_shell_layers`, `sparse_infill_density` | When `spiral_mode` is true, set both retraction vectors false for their existing slot count, then set wall loops to `1`, alternate extra wall to `0`, top shell layers to `0`, and sparse infill density to `0%`. |
| `PrintConfig.cpp:10402-10404` | `resolution` | If present, clamp the numeric value to at least `0.001`. |
| `PrintConfig.cpp:10406-10422` | `enable_prime_tower`, `independent_support_layer_height` | Only when `used_filaments > 0`: disable prime tower for non-smooth-timelapse single-filament or by-object conditions; when prime tower remains enabled, disable independent support layer height. The export call at `OrcaSlicer.cpp:4226` uses the default `used_filaments=0`, so this block is a no-op for that exact pre-export call. The effective Ares pipeline already has its later `normalize_fdm_2` seam; the serializer must not invent a different used-filament count. |

The `adaptive_layer_height`, `support_filament`, and `support_interface_filament` assignments visible as comments in the upstream block are not mutations and are not part of the key list.

## Rust seam and normalization strategy

The implementation seam remains the sliced archive path:

- `crates/ares-core/src/project_slice/gcode_emit/archive.rs::sliced_archive` currently produces `facts.project_settings` and calls `write_project_settings_raw`.
- `crates/ares-core/src/project/export/project_settings.rs::write_raw` is the final project-settings map-to-JSON writer.
- `crates/ares-core/src/project/settings_export.rs::normalize_fdm` already contains a raw-map implementation of part of this upstream normalization. It is the existing shared seam to extend, not a reason to add a second four-key helper in `project/export`.
- That helper is used by `export_loaded_settings`, the Ares `--export-settings` route. The route corresponds to the same Native post-import normalization call at `OrcaSlicer.cpp:4226`, so extending the helper with the `extruder` block changes both `--export-settings` output and sliced project-settings output. The shared helper must therefore be tested through both routes.
- `crates/ares-core/src/options/project_fdm_normalization/stage1.rs` and `project/effective_config/phases.rs` are the typed runtime normalization path. They already port the spiral/retraction and resolution behavior needed by slicing; the export writer must not duplicate that logic in a new local overlay.

### Chosen design: normalize the serialized raw map completely

Do **not** project only selected fields from `ProjectSettings` into the raw map. Do **not** switch wholesale to a second typed-config serializer. Instead, normalize the exact raw map that the sliced writer will serialize:

1. Clone the saved `ProjectSettingsRaw` before serialization. Keep the source map as the base so unrelated project values, legacy handling, and deterministic key ordering remain unchanged.
2. Complete the clone with the same `full_config` default key set that the existing project-settings exporter uses: walk `option_definitions()` and insert each missing `full_config_default` value before normalization. Keep the existing sliced exclusion for device-connection fields.
3. Move or promote the existing raw-map `settings_export::normalize_fdm` helper to a shared project/raw-settings seam, expand it to implement every mutation in the table above, and call that shared helper from both `settings_export.rs` and `project/export/project_settings.rs`. The project export writer must not contain a second copy of the normalization rules.
4. Pass the export normalization context from `archive.rs` to the writer. For the Native-equivalent pre-export pass, use `used_filaments=0`, matching the no-argument `m_print_config.normalize_fdm()` call at `OrcaSlicer.cpp:4226`. Do not use the later runtime filament count to activate the prime-tower block during this serializer pass.
5. Normalize the raw clone, then serialize it through the existing definition-driven `write_raw` loop. The existing loop remains responsible for scalar/vector wire conversion, connection-field exclusion, metadata fields, and the full-config key set.
6. Run the same shared raw-map helper from the standalone project-settings export path so the two Ares project-settings writers do not drift. The raw helper is the serialization adapter for the Native export contract. The typed slice path must also apply the legacy extruder rule at the imported-config boundary described below.
7. Keep one shared normalization policy for the overlapping spiral and resolution rules. If the raw helper is moved, make `normalize_fdm_1` and the raw serializer consume that shared rule seam rather than maintaining independent constants or condition branches. The raw and typed adapters may differ in representation, but they must not diverge in which keys are changed or what values are applied.

This strategy matches `OrcaSlicer.cpp:4226`/`:8393` more directly than a four-key overlay: the map is transformed by the full normalization pass before the equivalent of `save_to_json` emits it. It also preserves the existing raw writer rather than reimplementing every typed option serializer.

### Legacy extruder in the applied slice config

`OrcaSlicer.cpp:4226` normalizes the imported global config before plain-slice wipe-tower fitting (`:6484–6508`) and `Print::apply`. Ares calls `normalize_fdm_1` in `project/effective_config/phases.rs:65`; its typed implementation only handles spiral and resolution (`options/project_fdm_normalization/stage1.rs:4–24`). The plain-slice fit runs before that phase (`project_slice/cli_plates.rs:211–219`, `project_slice/state.rs:150–152`) and reads `project.settings()` (`plater/slice_tower_fit.rs:21–25`). Applying the rule only inside `normalize_fdm_1` would be too late.

Apply the typed legacy extruder rule once when publishing the composed imported settings for slicing: after preset composition, overrides, and slot edits, but before placement and slicing. `project_slice/state.rs::load_project_source` and `project_slice/profile_entry.rs::load_with_profile_preparation` are the unprofiled and profiled callers of that single publication operation. The typed settings it produces feed the existing tower fit and effective views; `normalize_fdm_1` does not run the extruder rule again. Keep the saved raw document unchanged.

Use one implementation of `PrintConfig.cpp:10350–10376` for typed publication and both raw serializers. Each adapter supplies the consumable scalar `extruder` and the six selectors. The shared rule consumes the scalar, fills only absent or zero selectors from a nonzero value, and never changes support selections. A second pass on the normalized config is a no-op. The G-code footer projects the applied config: `options/config_export/full_config.rs:129–154` must not reintroduce the consumed `extruder` from the raw document after emitting the normalized typed selectors.

The saved-project CLI slice and direct Rust/WASM project-slice APIs enter this boundary for imported 3MF settings, with or without profile composition. The web plater's `slice_plater_plate` and `slice_plater_with_profiles` also enter it when slicing imported 3MF settings. The plater's import/edit/save state and its `full_fff_config` construction are not normalized at construction; those paths and Orca GUI `PresetBundle::full_config` are deferred. API calls which only load a `Project` or inspect its raw settings are likewise deferred. Fresh settings constructed for STL, STEP, or a geometry-only import are not imported project settings for this rule.

### Full-config key set and nullable columns

`save_to_json` receives a full configuration. In Ares, the corresponding key-set adapter is the existing `option_definitions()` loop plus its `full_config_default` completion. Sliced output continues to exclude device-connection fields, while ordinary full-config defaults are inserted before serialization.

The nil-slot rule must be derived from the complete upstream filament override list, not from the two cut fields that exposed the first witness. `src/libslic3r/PrintConfig.cpp:97-139` names these 19 nullable filament-extruder override keys:

```text
filament_retraction_length
filament_z_hop
filament_z_hop_types
filament_retract_lift_above
filament_retract_lift_below
filament_retract_lift_enforce
filament_retraction_speed
filament_deretraction_speed
filament_retract_restart_extra
filament_retraction_minimum_travel
filament_retract_length_toolchange
filament_retract_restart_extra_toolchange
filament_wipe_distance
filament_retract_when_changing_layer
filament_wipe
filament_retract_before_wipe
filament_retract_after_wipe
filament_long_retractions_when_cut
filament_retraction_distances_when_cut
```

`PrintConfig.cpp:8796-8810` creates these as nullable variants of the corresponding full-config options. Therefore, for sliced full-config output, every one of the 19 keys must have a vector of explicit `"nil"` slots when no filament layer supplies a value. The slot count must follow the existing full-config filament-column cardinality; it must not be hard-coded to one. A present value remains present, and `Nullable::Nil` must serialize as the literal string `"nil"` in its column.

Current Ares coverage before this change:

- All 19 keys are already known to the option registry and typed `FilamentRetractOverrideOptions` model.
- Only these six receive an unconditional nil fallback today through `saved_unset_retraction` in `project/export/project_settings.rs`: `filament_retract_after_wipe`, `filament_retract_length_toolchange`, `filament_retract_lift_above`, `filament_retract_lift_below`, `filament_retract_lift_enforce`, and `filament_retract_restart_extra_toolchange`.
- These 13 are not guaranteed to be emitted when absent from the raw saved map: `filament_retraction_length`, `filament_z_hop`, `filament_z_hop_types`, `filament_retraction_speed`, `filament_deretraction_speed`, `filament_retract_restart_extra`, `filament_retraction_minimum_travel`, `filament_wipe_distance`, `filament_retract_when_changing_layer`, `filament_wipe`, `filament_retract_before_wipe`, `filament_long_retractions_when_cut`, and `filament_retraction_distances_when_cut`.

The implementation must use the full 19-key list. The six-key `saved_unset_retraction` exception is therefore subsumed by the generic all-19 nil-slot rule for sliced output. Remove the narrow helper after the generic rule is in place; its six behaviors must remain byte-for-byte equivalent, while the other 13 gain the missing nil slots. Unsliced project export behavior remains unchanged.

## Witnesses and recorded Native values

### Stock K1 spiral witness

Use the existing stock single-nozzle K1 project in both official and seeded lanes:

- machine: `Creality K1 (0.4 nozzle)`;
- process: `0.20mm Standard @Creality K1 (0.4 nozzle)`;
- filament: `Generic PLA HF @Creality`;
- `spiral_mode="1"`.

Native currently emits:

```text
retract_when_changing_layer=["0"]
filament_retract_when_changing_layer=["0"]
filament_long_retractions_when_cut=["nil"]
filament_retraction_distances_when_cut=["nil"]
```

### Second spiral normalization witness

Before revising this spec, a foreground pinned Native run was performed first. The future public test fixture will be a committed synthetic project containing the stock K1 spiral project settings with raw `wall_loops=3`, `alternate_extra_wall=1`, `top_shell_layers=4`, `sparse_infill_density=25%`, and `resolution=0.0001`. The sliced Native command exited successfully.

The raw project deliberately had `spiral_mode="1"` while setting `wall_loops="3"`, `alternate_extra_wall="1"`, `top_shell_layers="4"`, `sparse_infill_density="25%"`, and `resolution="0.0001"`. Native output was:

| key | raw input | Native output |
| --- | --- | --- |
| `wall_loops` | `"3"` | `"1"` |
| `alternate_extra_wall` | `"1"` | `"0"` |
| `top_shell_layers` | `"4"` | `"0"` |
| `sparse_infill_density` | `"25%"` | `"0%"` |
| `resolution` | `"0.0001"` | `"0.001"` |
| `retract_when_changing_layer` | `["1"]` | `["0"]` |
| `filament_retract_when_changing_layer` | `["nil"]` | `["0"]` |
| `filament_long_retractions_when_cut` | missing | `["nil"]` |
| `filament_retraction_distances_when_cut` | missing | `["nil"]` |
| `enable_prime_tower` | `"1"` | `"1"` |
| `independent_support_layer_height` | `"1"` | `"1"` |

The unchanged prime-tower values are expected: the pre-export call uses `used_filaments=0`, so the conditional block at `PrintConfig.cpp:10406-10422` does not run.

### Extruder normalization witness

Because the shared raw helper is also used by `export_loaded_settings`, the public test set must include a second committed synthetic fixture for the upstream `extruder` mutation. Its content is a stock K1 single-nozzle project with:

```text
extruder="2"
sparse_infill_filament_id="0"
outer_wall_filament_id="0"
inner_wall_filament_id="0"
internal_solid_filament_id="0"
top_surface_filament_id="0"
bottom_surface_filament_id="0"
```

A foreground pinned Native run was performed first through both `--export-settings` and `--slice 1 --export-3mf`; both routes exited successfully and produced the same normalized values:

```text
extruder: missing
sparse_infill_filament_id: "2"
outer_wall_filament_id: "2"
inner_wall_filament_id: "2"
internal_solid_filament_id: "2"
top_surface_filament_id: "2"
bottom_surface_filament_id: "2"
```

The committed synthetic fixture must assert those values in Native `settings.json` and in sliced `Metadata/project_settings.config`, then compare Ares against both results. Supply the nullable override slots explicitly on this input to isolate the legacy rule; the stock spiral case checks missing slots and the non-spiral control checks explicit slots.

Both Native runs emitted the same motion and filament assignment as the stock spiral input: one `T0` and one used filament, with no added tool change. The G-code config block changed: the six selectors became `2`, the legacy key disappeared, and `wipe_tower_y` changed because the fit used the normalized selectors. A diagnostic slice with the legacy key removed and only the six selectors filled to `2` made Ares's whole-file generator-normalized G-code match the original Native legacy run. The test must use the unnormalized legacy input and retain the strict whole-file comparison, including the fitted coordinates in the config block.

### Non-spiral control

Keep a flattened single-nozzle control preset with:

```text
spiral_mode="0"
retract_when_changing_layer=["0"]
filament_retract_when_changing_layer=["nil"]
filament_long_retractions_when_cut=["nil"]
filament_retraction_distances_when_cut=["nil"]
enable_long_retraction_when_cut="0"
```

The control starts with the target values already in the expected shape. It verifies that full normalization and generic nil-slot completion preserve already-matching values rather than only fixing spiral projects.

The later public parity test should exercise the stock witness, second spiral witness, extruder witness, and control in both official and seeded lanes. It should compare parsed JSON key values, retain standard G-code normalization, and inspect the complete 19-key filament override presence/value rule rather than raw member hashes alone. The extruder witness must cover both the `--export-settings` route and the sliced project-settings route because they share `settings_export.rs::normalize_fdm`.

## Deferred GUI path

The GUI project export path is out of scope for this change. Upstream GUI export uses `PresetBundle::full_config`; it is not assumed to share the headless sliced archive writer. Ares `project/export/scene.rs` and its `write_secure` path are likewise not changed by this spec unless code inspection proves that they call the same effective project-settings writer. A separate GUI parity investigation is required before extending the shared normalization seam.

## Non-goals

- Do not change saved multi-part admission (`saved_presets.rs:74`).
- Do not change painted facet mesh import/export or mesh-resource sharing.
- Do not change motion, retraction, preset composition, object/volume selectors, filament/tool remapping, the tower-fitting algorithm, or `normalize_fdm_2`. The effective-config change is limited to publishing the upstream global legacy extruder rule before the existing consumers.
- Do not broaden this change into wholesale typed `DynamicPrintConfig` serialization; normalize the raw serialization map and retain the existing wire writer.

## Acceptance criteria for the implementation phase

1. The stock K1 spiral sliced export matches Native for all `normalize_fdm`-affected keys in official and seeded lanes.
2. The second spiral witness changes every deliberately non-spiral raw value to the recorded Native output, including wall/infill settings and resolution.
3. The non-spiral control remains equal for the full 19-key nullable filament list and all normalization keys in both lanes.
4. The output contains the same full-config key set as the Native project-settings contract, excluding connection fields as the existing sliced writer does.
5. All 19 filament override keys are present in sliced full-config output with explicit nil slots when unset; the six old exception behaviors remain unchanged through the generic rule.
6. Existing normalized G-code parity remains unchanged; the legacy input also matches the entire Native G-code after generator normalization, including the config footer.
7. The implementation is limited to the shared normalization rule, its imported-config and export adapters, and the footer projection of the consumed key. GUI config construction, saved multi-part admission, and painted-mesh behavior remain unchanged.
