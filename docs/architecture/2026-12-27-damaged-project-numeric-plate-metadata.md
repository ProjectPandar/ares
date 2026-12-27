# Damaged Project Numeric Parsing and Plate Instance Metadata

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:519-566,637-663`: `bbs_get_attribute_value_int` is Boost.Spirit `int_` prefix (overflow keeps the prefix read before the overflowing digit, sign included); `bbs_get_attribute_value_float` reads directly into `f32` via fast_float; `bbs_get_attribute_value_bool` uses `atoi != 0`; transform/offset parsing uses one token helper with 12/3 parts.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4738-4750,5002-5026`: plate instance metadata `object_id`, `instance_id`, `identify_id` use `atoi` into `i32`; missing keys keep defaults -1/-1/0; an instance with object or instance -1 is skipped instead of failing the load.
- `bbs_3mf.cpp` mesh statistics attributes are signed (`degenerate_facets` etc.), and saved export writes the loaded signed values back.

## Rust Destination

- `crates/ares-core/src/project/numeric.rs`: glibc `atoi` (`strtol` to 64-bit, truncated to 32-bit).
- `crates/ares-core/src/project/official_attributes.rs`: Spirit signed-prefix integer overflow, direct `f32` prefix parsing, and shared `parse_specs_tokens::<N>` helper for transform/offset.
- `crates/ares-core/src/project/model_settings.rs`: signed `MeshStatistics` fields; `project/export/saved.rs` retains the loaded `mesh_stat` on unsliced export.
- `crates/ares-core/src/project/load/metadata.rs`: `metadata_atoi` defaults and -1 skip for plate model instances.

## Included Behavior

- Numeric prefix/overflow, negative mesh statistics, direct f32 rounding and plate metadata missing/`abc`/negative cases match Native's exit codes and outputs across info/export/slice.

## Deferred Behavior

- None beyond the existing malformed-file residuals listed in the expat/property-tree notes.
