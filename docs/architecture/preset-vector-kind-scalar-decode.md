# Decode preset vector-kind scalar strings in authored raw settings

## OrcaSlicer v2.5.0 contract

`OrcaSlicer.cpp:2205–2217` loads each preset JSON through
`ConfigBase::load_from_json`. When a JSON value is a string, `load_from_json`
routes it through `set_deserialize` (`libslic3r/Config.cpp:985–987`) regardless
of the target option kind. `set_deserialize_nothrow` applies `handle_legacy`
and dispatches to the option deserializer (`Config.cpp:600–622`). JSON arrays
are joined with `parse_str_arr` and then take the same `set_deserialize`
route (`Config.cpp:1008–1058`).

Each vector option deserializer parses scalar wire text into a vector. Numeric
vectors split on commas, trim elements, keep `nil` only for nullable kinds, and
store the stream-extracted values (`Config.hpp:932–958`). Enum vectors split on
commas, trim elements, accept `nil` only for nullable kinds, and map each name
through the option's key table (`Config.hpp:2267–2289`). Other vector kinds
follow their concrete kind decoder. A scalar string such as
`"printable_area": "0x0,220x0,220x220,0x220"` therefore becomes a four-element
vector, and `"machine_max_acceleration_e": "5000,5000"` becomes a two-element
vector before any composition, slicing, or export runs. The coStrings scalar
grammar is specified separately in `preset-scalar-vector-decode.md`.

`ConfigBase::save_to_json` (`Config.cpp:1546–1602`) serializes each option by
type: scalar options use `serialize` (`:1569–1574`), while vector options use
`vserialize()` and write a JSON array (`:1576–1589`, including `:1579`).
Accordingly, `--export-settings` (`OrcaSlicer.cpp:6326–6334`) always writes
arrays for vector-kind options.

## Ares boundary and affected inputs

Typed preset composition already decodes scalar strings for every vector kind
through `options/json_deserialize.rs::decode_preset_values` and the shared
`model_config_deserialize::wire::decode` path. The parallel authored raw view
behind `project_settings_raw` retained scalar `Text`: its normalizer,
`normalize_authored_preset_vectors`, decoded scalar strings only for `Strings`,
`Ints`, and `IntsNullable`, and applied bound saturation to `PercentsNullable`
without decoding it. All other vector kinds stayed scalar text in the authored
raw map.

`normalize_authored_preset_vectors` runs after `handle_legacy` in the authored
composition paths (`profiles/catalog/compose.rs` and
`profiles/project_refresh/preset/resolved.rs`). Decode scalar `Text` for every
`is_vector(kind)` with the shared `decode` path, after `PercentsNullable`
saturation. Keep the existing `List` normalization for `Ints` and
`IntsNullable`, and leave non-vector values and lists of other vector kinds
unchanged.

The authored raw map feeds direct STL `--export-settings` file and stdout
(`profiles/entry/load_settings.rs` through `project/settings_export.rs`), 3MF
`Metadata/project_settings.config` (`project/export/project_settings.rs`),
G-code config-footer values and `different_settings_to_system` / dirty-column
state, and saved-route export (whose explicit preset path also applies
`normalize_wire_vector_shapes`). Keep the decode in the authored preset view
rather than adding per-key exceptions to export, 3MF, or saved-route writers.

Deferred: saved-project mixed scalar-string arrays (#646), array-shape changes
for vector kinds beyond the existing `Ints`/`IntsNullable` list handling, and
serializer output changes.

## Verification

Compare live Native and Ares `--export-settings` output for both file and
stdout using preset files whose scalar strings cover all 25 measured keys:
`FloatsNullable` (`bridge_speed`, `default_acceleration`, `gap_infill_speed`,
`initial_layer_acceleration`, `initial_layer_infill_speed`,
`inner_wall_acceleration`, `inner_wall_speed`, `internal_solid_infill_speed`,
`outer_wall_speed`, `sparse_infill_speed`, `support_speed`,
`top_surface_acceleration`, `top_surface_speed`, `travel_acceleration`,
`travel_speed`), `FloatsOrPercents` (`overhang_1_4_speed`,
`overhang_2_4_speed`, `overhang_3_4_speed`, `overhang_4_4_speed`),
`EnumsNullable` (`nozzle_type`), `Bools` (`retract_when_changing_layer`),
`PercentsNullable` (`retract_before_wipe`), `Floats`
(`machine_max_acceleration_e`), and `Points` (`printable_area`,
`bed_exclude_area`). Include the multi-element scalar cases
`machine_max_acceleration_e` and `printable_area`. Compare complete settings
bytes, `result.json`, exit status, stderr, stdout, artifact names, and logs in
both Native modes. Run the existing settings-export, sliced and unsliced 3MF
export, `cli_load_settings*`, and slice config-footer tests in both modes.
