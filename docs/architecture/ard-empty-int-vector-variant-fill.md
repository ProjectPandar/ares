# Empty integer-vector variant fill and placeholder vector reads

## Scope

This decision covers two upstream behaviors reached by an empty integer-vector CLI operand:

1. `PrintConfig.cpp:11830-11939`: `update_values_to_printer_extruders_for_multiple_filaments` gives every empty vector option in `filament_options_with_variant` one registered default element per filament slot before gathering values through the variant index.
2. `GCode.cpp:4017-4035` and `PlaceholderParser.cpp:1046-1076,1225-1242,1505-1520`: the placeholder parser registers bed-temperature aliases even when their integer vector is empty, and reading an empty vector variable fails with `Indexing an empty vector variable`.

The empty-vector `get_at` rule is the registered config default (discriminating measurements in both lanes: `extruder_offset`, `overhang_fan_threshold`, `nozzle_temperature`, `cool_plate_temp` all matched the registered default, not a differing saved value).

## Upstream boundaries

- `PrintApply.cpp:1420-1455` gates the multiple-filament materialization on `(extruder_count > 1) || different_extruder || has_multi_variant_filament()`.
- `PrintConfig.cpp:11830-11835` builds `filament_keys` from `filament_options_with_variant` plus `filament_self_index`.
- `PrintConfig.cpp:11937-11939` resizes an empty vector option to `filament_count` using `optdef->default_value`; `Config.hpp:684-720` takes the default vector's first element for every slot.
- `GCode.cpp:4026-4037` installs `bed_temperature_initial_layer` and `first_layer_bed_temperature` as `ConfigOptionInts` copies of the bed-temperature option, including an empty copy.
- `PlaceholderParser.cpp:1046-1076` (legacy `[name]` expansion) and `:1225-1242` (brace expression vector read) check `vec->empty()` and throw `Indexing an empty vector variable` at the variable range.

## Ares boundaries

- `options/project_variants/index.rs::resolve_activation` activates filament materialization only when `extruders` or `filament_extruder_variant.len() > filament_diameter.len()`. The x1c stock fixture activates (two extruder variants); the mk4 stock fixture does not.
- `options/project_variants/filament.rs::materialize`, `filament_retract.rs::materialize`, and `filament_select.rs::select_filament` select from a non-empty source but return early when the source vector is empty, leaving the destination empty. Consequently x1c witnesses 0051 (`additional_cooling_fan_speed`), 0304 (`complete_print_exhaust_fan_speed`), 0378 (`during_print_exhaust_fan_speed`), and 1320 (`nozzle_temperature_initial_layer`) lack the registered default in the footer and placeholder values.
- `project_slice/gcode_emit/value.rs::from_block` parses only footer lines, and `insert_omitted_nullable` restores only nullable nil options. Empty non-nullable integer vectors are omitted from the footer, so `placeholders.rs::insert_bed_temperature_placeholders` cannot find the bed-temperature option and does not register its aliases.
- `expression/parser/variable.rs::variable` does not reject an empty `Value::List`; the resolved alias is missing instead, so witnesses 0322/0323 surface the unknown-variable messages (`Not a variable name` / `Variable does not exist`).

## Decisions

- Add a shared selection helper that fills an empty source vector with the registered default's first element repeated once per selected output slot. Use `ProjectSettings::default()` as the registered-default source for the filament option groups.
- Apply the helper to the filament variant materialization fields in `filament.rs` and `filament_retract.rs`, preserving the existing activation gate. Do not apply variant fill on mk4 when activation is absent; mk4 temperature witnesses 0311/1313 are handled by downstream registered-default fallback in a separate change.
- Restore all omitted vector entries (not only nullable ones) into the placeholder config as correctly typed empty lists, and make `parse_value` return an empty list for an empty vector token.
- When a placeholder expression reads an empty vector variable in either parse path, report `Indexing an empty vector variable` at the variable offset, matching the existing line/caret error plumbing.
- Preserve the existing rejection of empty `FloatsOrPercents` operands and all non-empty behavior. No test asserts that Ares refuses something Native accepts.
