# Damaged Project XML Attributes Use the Official Parsers

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:519-566`: `bbs_get_attribute_value_string` returns missing as empty; `bbs_get_attribute_value_float` uses `fast_float::from_chars` prefix parsing (value defaults 0.0, no leading space or `+`); `bbs_get_attribute_value_int` uses `boost::spirit::qi::int_` prefix parsing (sign allowed, no whitespace skipper, default 0); `bbs_get_attribute_value_bool` is `atoi != 0` with missing true.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:637-663`: `bbs_get_transform_from_3mf_specs_string` returns identity for empty or non-12 token strings; splits on single spaces with repeated spaces compressed, so a leading or trailing space yields 13 parts and identity; each token is `atof`.
- Property-tree readers use stream `get<T>` rules (skip surrounding whitespace, require full consumption, fail on missing/invalid, unsigned accepts signed wrap): cut information (`:2718-2775`), layer config ranges (`:3053-3108`), custom G-code layers (`:3414-3475`).

## Rust Destination

- New `crates/ares-core/src/project/official_attributes.rs`: one module with the five literal functions plus property-tree stream parsers (`ptree_string`, `ptree_i32`, `ptree_i64`, `ptree_u64`, `ptree_f32`, `ptree_f64`); reuse `project/numeric.rs` `atoi`/`atof`.
- `crates/ares-core/src/project/model_xml.rs`, `transform.rs`, `model_xml/build_transform.rs`: use the official attribute functions for vertex floats, triangle/object ids, component/build ids, build booleans, and transforms; delete strict serde primitive parsing.
- `crates/ares-core/src/project/model_settings.rs`: use the official attribute functions for object/part/plate/mesh-stat ids, booleans, missing metadata values, and transform/offset tokens.
- `crates/ares-core/src/project/cut_information.rs`, `layer_config_ranges.rs`, `plate_custom_gcodes.rs`: use the property-tree stream parsers; skip zero-byte layer ranges; trim stream whitespace for bounds and values.
- Map malformed `Metadata/model_settings.config` XML to the Native model-load failure path (`SliceError::ModelRead`) so empty/truncated configs return Native's 250/`Loading of a model file failed.`.

## Included Behavior

- Model numeric prefixes (`1,5` -> 1, `abc` -> 0, leading space -> 0), missing/negative/huge ints, malformed transforms (wrong count or comma token), and missing/duplicate metadata attributes load/export like Native.
- Cut info negative unsigned values, empty layer_config_ranges, whitespace-padded layer bounds, and property-tree custom G-code attributes follow Native stream rules.

## Deferred Behavior

- Model vertex non-finite values keep the model vertex validation error path.
- Reader-specific malformed-attribute error strings outside the model-settings load failure stay on their current parser wording (listed separately for follow-up).
