# 3MF `model_settings.config` Top-Level Element Ordering (`bbs_3mf.cpp:4488-5040`)

## Upstream Source Boundary
- **File**: `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp`
- **Functions**: `_BBS_3MF_Importer::_handle_start_config_object()` (`:4488-4510`), `_handle_start_plate()`, and `_handle_start_assemble()` (`:5008-5040`)
- **Behavior**: The streaming expat parser accepts `<object>`, `<plate>`, and `<assemble>` child elements of `<config>` in any order, including non-contiguous `<object>` elements interleaved with `<plate>` or `<assemble>`, and merges `<assemble_item>` entries across any `<assemble>` blocks.

## Ares Destination Boundary
- `crates/ares-core/src/project/model_settings.rs` (`ModelSettings` XML deserialization)

## Root Cause & Replacement
`ModelSettings` previously derived `serde::Deserialize` directly with flat `#[serde(rename = "object", default)]`, `#[serde(rename = "plate", default)]`, and `#[serde(rename = "assemble")]` struct fields. Because `quick-xml` only merges contiguous repeated sibling tags for struct fields, placing `<object>` after `<plate>` or `<assemble>` failed with `duplicate field 'object'` (exit 1) where Native slices cleanly (exit 0).

Mirror the `$value` child-enum deserializer already used by `ObjectSettings` and `PlateSettings` (`ModelSettingsWire` + `ConfigChild`), collecting `<object>`, `<plate>`, and `<assemble>` children in any order and merging `<assemble_item>` entries across multiple `<assemble>` elements.

## Scope
- **Included**: Non-contiguous `<object>` / `<plate>` / `<assemble>` top-level element ordering in `Metadata/model_settings.config`. (Note: out-of-range positive `<object id>` ordinals in `Metadata/layer_config_ranges.xml` are already handled on this base by `layer_config_ranges.rs:272-277`.)
- **Deferred**: Other `bbs_3mf.cpp` XML diagnostics remain untouched.
