# Placeholder option values, full-config source, runtime names, and filename context

This architecture note records the upstream boundaries for the custom G-code
placeholder value rewrite. The destinations are
`crates/ares-core/src/project_slice/gcode_emit/value.rs`,
`value/parse.rs` (replaced by typed option conversion), `value/ratio.rs`,
`expression/parser/variable.rs`, `template/legacy.rs`,
`placeholders.rs`, `placeholders/*`, and `filename.rs`.

## Slice 1 — option types and text forms

Upstream boundaries: `PlaceholderParser.cpp:1037-1077`
(`legacy_variable_expansion` / `legacy_variable_expansion2`),
`scalar_variable_to_expr` (`:1170-1232`), and `vector_element_to_expr`
(`:1233-1370`). A bracket variable `[name]` uses scalar `serialize()` or
vector `vserialize()[idx]`; a brace variable `{name}` / `{name[i]}` uses the
typed value. Included: `Percent`, `FloatOrPercent`, `Point`, `Points`,
`PointsGroups`, enum vectors (`Enums`/`EnumsNullable`), nullable elements,
and the existing numeric/string/bool kinds. The conversion is driven by
`OptionValueKind` and the typed value, not by option-name tables. Scalar strings use
`ConfigOptionString::serialize` escaping in legacy form and the raw value in
brace form; string-vector elements stay raw in legacy form.

Deferred: regular-expression engine differences already documented in
`placeholder-regex-engine-differences.md`; output-variable assignment rules
outside the option-value mapping.

## Slice 2 — applied typed `full_print_config()`

Upstream boundaries: `PrintBase.hpp:393`, `PlaceholderParser.cpp:995-1001`,
and `GCode.cpp:8244-8378`. The parser's external config is the applied
`full_print_config()` (`DynamicPrintConfig`), not the serialized config-block
text. Included: all full-config members including the 20 keys omitted from the
config block, `compatible_printers`, `extruder_colour`, the full-config
`filament_map_2` value (the per-slot derivation stays a print-config diagnostic),
unscaled `flush_volumes_matrix`, project filament maps sized to the saved
filament count, and the `wipe_tower_x/y` values moved with the applied
configuration. In CLI slices the private print-host fields (`print_host`,
`printhost_*`) stay in the full config used by placeholders when present;
project export and browser/plater sessions remove them (`full_config_secure`). The base configuration stays shared and cached per slice.
`insert_omitted_nullable` and the config-block text parse path are removed.

Deferred: none beyond Slice 1; Native's config-block diagnostic text is
unchanged and still uses `options/config_export`.

## Slice 3 — runtime placeholders

Upstream boundaries: `GCode.cpp:4025-4033` (`bbl_bed_temperature_gcode`,
`bed_temperature_initial_layer_vector`, `enable_high_low_temp_mix`),
`:3501-3555,3796` (`total_layer_count`), `:3771`
(`nozzle_diameter_at_nozzle_id`), `:3737-3752,3833-3881`
(`first_tools`, `first_filaments`, `first_non_support_*`,
`is_extruder_used`), `:3922-3930` (`first_layer_print_convex_hull`,
`first_layer_print_min/max`), `Print.cpp:4548-4558`
(`translate_to_print_space`), and `PrintBase.cpp:37-76`
(`input_filename`/`input_filename_base`). `is_extruder_used` depends only on
the tool ordering's per-layer used-extruder sets, as upstream does, so it can
be composed with the layer-set work in the separate tool-ordering change.

Included: the listed runtime names, their vector lengths/slot values, the
print-space origin, convex-hull legacy point form, and filename bases.
Deferred: `print_time*` estimator differences (cause recorded separately,
not fixed here).

## Slice 4 — `filename_format` context

Upstream boundaries: `Print.cpp:5651-5680` and `PrintBase.cpp:81-103`.
The filename renderer has its own parser context containing the full print
config plus print-statistics, plate, model and filament overrides; it must not
see G-code runtime-only names. Included: the same accepted/refused/form-error
surface as Native (781/249/16) with the original messages and carets.
Deferred: actual filename output path behavior outside the placeholder
context.

## Non-goals

`timestamp`, `year`, `month`, `day`, `hour`, `minute`, `second` stay at epoch
zero per `ard-0095-reproducible-generation-inputs.md`. `user` is added with
Native's `unknown` fallback without reading the environment; ARD-0095 records
that exception. The two `print_time*` rows are investigated for cause only.
