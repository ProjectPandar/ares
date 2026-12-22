# 3MF import: XML attribute defaults and colour groups

Upstream truth: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp` and `Format/3mf.cpp`.

## Upstream behaviour

- `_handle_start_color_group` (`bbs_3mf.cpp:3931-3934`) reads `@id` with
  `bbs_get_attribute_value_int`, defaulting to `0` when the attribute is absent.
- `_handle_start_color` (`bbs_3mf.cpp:3943-3947`) reads `@color` with
  `bbs_get_attribute_value_string`, defaulting to the empty string; each
  `<color>` updates the group-id map, last wins.
- `_handle_start_metadata` (`bbs_3mf.cpp:4142-4158`) keeps the previous
  `m_curr_metadata_name` when `@name` is missing or empty; `_handle_end_metadata`
  stores non-empty names and overwrites a repeated key (`:4255-4258`).
- `_handle_start_object` (`bbs_3mf.cpp:3787-3822`) reads `@id` with default `0`
  and accepts empty `@type` as `model` (`bbs_is_valid_object_type:707-720`);
  missing/empty `@name` defaults to empty.
- Triangle material attributes `pid`/`p1`/`p2`/`p3` are read but ignored by the
  loaders (`bbs_3mf.cpp:4023-4052`, `3mf.cpp:1776-1794`); object `pid` maps to a
  colour group id and then an extruder.

## Ares destination

- `crates/ares-core/src/project/model_xml.rs`: serde defaults for
  `ModelMetadata.name`, `MaterialColorGroup.id`, `MaterialColor.color`,
  `ModelObject.id`, and empty `ModelObjectType` accepted as `Model`.
- `crates/ares-core/src/project/load/graph.rs`: inherit the previous metadata
  name for metadata elements with missing/empty `@name` per document before
  consumers (`model_info`, archive identity) read metadata.
- `crates/ares-core/src/project/load/colors.rs`: existing object `pid` ->
  colour-group -> extruder mapping is retained and exercised by parity controls.

## Included / deferred

Included: missing/empty metadata name, missing metadata name after a named item,
empty metadata name value, missing colorgroup `@id`, missing color `@color`,
missing object `@id`, empty object `@type`, triangle `pid`/`p1`/`p2`/`p3`
acceptance, and colour-group object `pid` -> extruder mapping (slice parity).
Deferred: metadata elements nested inside unknown/ignored wrappers or resources
(upstream uses flat tag dispatch); `--export-3mf` resave parity for these
malformed defaults (slice parity exercises the import path).
