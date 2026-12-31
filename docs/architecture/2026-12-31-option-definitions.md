# Compiled option definitions comparison (2026-12-31)

The compiled 2.5.5 `Slic3r::print_config_def.options` probe
(`tools/chain-probe/config-def.nix`, `config-def.cpp`) prints one JSON row per
entry in key order. The parity test
`crates/ares-cli/tests/orca_parity/runner/config_definitions.rs` compares all
28 fields of all 882 options with `ares_core::print_config_def_json()` and
with `option_metadata_table()` (`options/registry/definitions/metadata.rs`).

Probe fields: key, type, nullable, default (serialized via
`create_default_option()`), label, full_label, category, tooltip, sidetext,
ratio_over, enum_values, enum_labels, enum_keys_map, min, max, max_literal,
mode, gui_type, gui_flags, multiline, full_width, is_code, readonly, height,
width, aliases, shortcut, printer_technology.

Comparison notes: unset strings compare equal to null; float bounds compare as
f32; `min = -FLT_MAX`, `max = FLT_MAX`, `max_literal = 1`, `height = -1` and
`width = -1` compare equal to null; the probe's serialized default is compared
semantically by type with Ares' deserialize-compatible `default_value`
(booleans, percent suffix, quoted/escaped strings, comma vs `x` points, `nil`);
enum keys are compared for the values in `enum_values` (Ares aligns
`enum_keys` to `enum_values`).

## Red list before repair

Test result: **88 differences** (882 probe options; 806 Ares options).

| Kind | Count | Options |
| --- | --- | --- |
| Missing option (`key`) | 76 | all `init_sla_params` options listed below |
| Missing lower bound (`min` and `metadata.min`) | 8 lines / 4 options | `retract_lift_above`, `retract_lift_below`, `filament_retract_lift_above`, `filament_retract_lift_below` (original 0, Ares null/None) |
| `nullable` and `metadata.nullable` | 2 lines / 1 option | `small_support_perimeter_speed` (original false, Ares true) |
| `default` | 2 options | `head_wrap_detect_zone`, `wrapping_exclude_area` (original empty string, Ares `0x0`) |

### Missing options (76)

- `absolute_correction`
- `area_fill`
- `bottle_cost`
- `bottle_volume`
- `bottle_weight`
- `default_sla_material_profile`
- `default_sla_print_profile`
- `display_height`
- `display_mirror_x`
- `display_mirror_y`
- `display_orientation`
- `display_pixels_x`
- `display_pixels_y`
- `display_width`
- `elefant_foot_min_width`
- `exposure_time`
- `faded_layers`
- `fast_tilt_time`
- `gamma_correction`
- `hollowing_closing_distance`
- `hollowing_enable`
- `hollowing_min_thickness`
- `hollowing_quality`
- `initial_exposure_time`
- `initial_layer_height`
- `material_colour`
- `material_correction`
- `material_correction_x`
- `material_correction_y`
- `material_correction_z`
- `material_density`
- `material_print_speed`
- `material_type`
- `material_vendor`
- `max_exposure_time`
- `max_initial_exposure_time`
- `min_exposure_time`
- `min_initial_exposure_time`
- `pad_around_object`
- `pad_around_object_everywhere`
- `pad_brim_size`
- `pad_enable`
- `pad_max_merge_distance`
- `pad_object_connector_penetration`
- `pad_object_connector_stride`
- `pad_object_connector_width`
- `pad_object_gap`
- `pad_wall_height`
- `pad_wall_slope`
- `pad_wall_thickness`
- `relative_correction`
- `relative_correction_x`
- `relative_correction_y`
- `relative_correction_z`
- `sla_material_settings_id`
- `sla_print_settings_id`
- `slow_tilt_time`
- `support_base_diameter`
- `support_base_height`
- `support_base_safety_distance`
- `support_buildplate_only`
- `support_critical_angle`
- `support_head_front_diameter`
- `support_head_penetration`
- `support_head_width`
- `support_max_bridge_length`
- `support_max_bridges_on_pillar`
- `support_max_pillar_link_distance`
- `support_object_elevation`
- `support_pillar_connection_mode`
- `support_pillar_diameter`
- `support_pillar_widening_factor`
- `support_points_density_relative`
- `support_points_minimal_distance`
- `support_small_pillar_diameter_percent`
- `supports_enable`

### Exact failure lines

```text
absolute_correction.key: original=present ares=missing
area_fill.key: original=present ares=missing
bottle_cost.key: original=present ares=missing
bottle_volume.key: original=present ares=missing
bottle_weight.key: original=present ares=missing
default_sla_material_profile.key: original=present ares=missing
default_sla_print_profile.key: original=present ares=missing
display_height.key: original=present ares=missing
display_mirror_x.key: original=present ares=missing
display_mirror_y.key: original=present ares=missing
display_orientation.key: original=present ares=missing
display_pixels_x.key: original=present ares=missing
display_pixels_y.key: original=present ares=missing
display_width.key: original=present ares=missing
elefant_foot_min_width.key: original=present ares=missing
exposure_time.key: original=present ares=missing
faded_layers.key: original=present ares=missing
fast_tilt_time.key: original=present ares=missing
filament_retract_lift_above.min: original=0 ares=null
filament_retract_lift_above.metadata.min: original=Some(0.0) ares=None
filament_retract_lift_below.min: original=0 ares=null
filament_retract_lift_below.metadata.min: original=Some(0.0) ares=None
gamma_correction.key: original=present ares=missing
head_wrap_detect_zone.default: original= ares=0x0
hollowing_closing_distance.key: original=present ares=missing
hollowing_enable.key: original=present ares=missing
hollowing_min_thickness.key: original=present ares=missing
hollowing_quality.key: original=present ares=missing
initial_exposure_time.key: original=present ares=missing
initial_layer_height.key: original=present ares=missing
material_colour.key: original=present ares=missing
material_correction.key: original=present ares=missing
material_correction_x.key: original=present ares=missing
material_correction_y.key: original=present ares=missing
material_correction_z.key: original=present ares=missing
material_density.key: original=present ares=missing
material_print_speed.key: original=present ares=missing
material_type.key: original=present ares=missing
material_vendor.key: original=present ares=missing
max_exposure_time.key: original=present ares=missing
max_initial_exposure_time.key: original=present ares=missing
min_exposure_time.key: original=present ares=missing
min_initial_exposure_time.key: original=present ares=missing
pad_around_object.key: original=present ares=missing
pad_around_object_everywhere.key: original=present ares=missing
pad_brim_size.key: original=present ares=missing
pad_enable.key: original=present ares=missing
pad_max_merge_distance.key: original=present ares=missing
pad_object_connector_penetration.key: original=present ares=missing
pad_object_connector_stride.key: original=present ares=missing
pad_object_connector_width.key: original=present ares=missing
pad_object_gap.key: original=present ares=missing
pad_wall_height.key: original=present ares=missing
pad_wall_slope.key: original=present ares=missing
pad_wall_thickness.key: original=present ares=missing
relative_correction.key: original=present ares=missing
relative_correction_x.key: original=present ares=missing
relative_correction_y.key: original=present ares=missing
relative_correction_z.key: original=present ares=missing
retract_lift_above.min: original=0 ares=null
retract_lift_above.metadata.min: original=Some(0.0) ares=None
retract_lift_below.min: original=0 ares=null
retract_lift_below.metadata.min: original=Some(0.0) ares=None
sla_material_settings_id.key: original=present ares=missing
sla_print_settings_id.key: original=present ares=missing
slow_tilt_time.key: original=present ares=missing
small_support_perimeter_speed.nullable: original=false ares=true
small_support_perimeter_speed.metadata.nullable: original=false ares=true
support_base_diameter.key: original=present ares=missing
support_base_height.key: original=present ares=missing
support_base_safety_distance.key: original=present ares=missing
support_buildplate_only.key: original=present ares=missing
support_critical_angle.key: original=present ares=missing
support_head_front_diameter.key: original=present ares=missing
support_head_penetration.key: original=present ares=missing
support_head_width.key: original=present ares=missing
support_max_bridge_length.key: original=present ares=missing
support_max_bridges_on_pillar.key: original=present ares=missing
support_max_pillar_link_distance.key: original=present ares=missing
support_object_elevation.key: original=present ares=missing
support_pillar_connection_mode.key: original=present ares=missing
support_pillar_diameter.key: original=present ares=missing
support_pillar_widening_factor.key: original=present ares=missing
support_points_density_relative.key: original=present ares=missing
support_points_minimal_distance.key: original=present ares=missing
support_small_pillar_diameter_percent.key: original=present ares=missing
supports_enable.key: original=present ares=missing
wrapping_exclude_area.default: original= ares=0x0
```


## Repair (green)

All 88 differences were removed by fixing the generator, not by editing generated files by hand:

- `scripts/gen-configdef/parser.mjs`: a repeated `this->add`/`add_nullable` now continues the existing definition (preserving fields the later definition does not set, matching `ConfigDef::add`, `Config.cpp:363-372`); `init_sla_params` is parsed after `init_fff_params` with unknown technology tagged `sla`, adding the 76 SLA options (882 total). This restores `min = 0` on `retract_lift_above`/`retract_lift_below` and the copied filament variants.
- `scripts/gen-configdef/output.mjs`: `nullable` now follows the compiled `ConfigOptionDef::nullable` field instead of folding in `ConfigOptionFloatsOrPercentsNullable` from the default constructor (`small_support_perimeter_speed` is false, matching the original). Runtime nil acceptance for `FloatsOrPercents` stays as before through `option_accepts_nil` in `crates/ares-core/src/options/registry.rs`.
- `crates/ares-core/src/options/registry/definitions/table/`: stale canonical defaults corrected to match the compiled definitions: `head_wrap_detect_zone` and `wrapping_exclude_area` are empty points (`""`, not `"0x0"`), `material_correction` is `"1,1,1"` and `relative_correction` is `"1,1"`.
- `node scripts/gen-configdef.mjs` regenerated `metadata.rs`, `cli_spellings.rs` and `print_config_def.json.deflate`; `node scripts/gen-configdef.mjs --check` reports up to date.

After the repair the parity test compares 882 options and 28 fields each (24,696 field values; plus the metadata table ranges) and reports **0 differences**.

## Range changes and command-line proof

The only existing options whose range changed are the four `retract_lift_*` definitions; all now carry `min = 0` from the first definition (`PrintConfig.cpp:6238-6252`, `:6278-6290`):

- `retract_lift_above`: min `None` -> `Some(0.0)`
- `retract_lift_below`: min `None` -> `Some(0.0)`
- `filament_retract_lift_above`: min `None` -> `Some(0.0)` (nullable copy of the same definition)
- `filament_retract_lift_below`: min `None` -> `Some(0.0)` (nullable copy of the same definition)

Command-line proof (`crates/ares-cli/tests/orca_parity/cli_definition_ranges.rs`, both lanes official and seeded): for `retract_lift_below -1` and `retract_lift_above -1`, each as a command-line option on `cube10.stl` and as an embedded `Metadata/project_settings.config` value in `floor.3mf`, Ares and the original produce the same exit code and identical stdout/stderr text. The CLI form exits 254 with `Params in command line error: retract_lift_below: -1 not in range [0, 3.40282e+38]` / `setup params error` (same for above); the embedded form exits 238 with `Param values in 3mf/config error: retract_lift_below: -1 not in range [0, 3.40282e+38]` (same for above).

Other duplicate-add keys in `PrintConfig.cpp`: `preset_names` is re-added inside `PrintConfigDef` (first definition keeps its default, later label/tooltip/mode assignments apply; no remaining difference); `filament_extruder_id` and `scale` are defined in sibling `ConfigDef` objects (`GCodeConfigDef`, `ObjectsInfoConfigDef`), not in `print_config_def.options`, so they are outside this probe.

## Verification notes

- `scripts/verify-configdef.mjs` independently re-extracts 25 fields for 806 FFF keys from the C++ text and reconciles add counts. It still assumes last `add` wins and folds the nullable `FloatsOrPercents` default constructor (so it now reports 5 mismatches: the four `retract_lift_*` minima and `small_support_perimeter_speed.nullable`), and excludes `init_sla_params` (76 keys) and `default` values; it does not check any field or option the new compiled parity test does not. Proposal: retire it or rewrite its region scan to the repeated-add and SLA rules.
- `crates/ares-cli/tests/configdef_context_metadata.rs` and `crates/ares-cli/tests/enum_metadata.rs` compare the generator's `--dump` output with `print_config_def_json()` for 16 context fields and 12 enum keys. They only add a generator-to-export consistency check (cache/dump artifacts), not a field or option absent from the new test, and share the generator's assumptions, so they could not catch the repeated-add/SLA/table differences; both pass (28/28 tests). Proposal: keep one small generator-vs-export consistency test and retire the per-key duplicate lists.
