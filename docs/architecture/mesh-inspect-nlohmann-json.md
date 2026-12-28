# Mesh inspect JSON follows nlohmann serialization

`MeshInspect.cpp:23-63` emits the mesh summary through
`nlohmann::json::dump(2, ' ', false, error_handler_t::replace)`. The
serializer's float conversion is `to_chars.hpp`'s Grisu2 writer, not
serde_json's shortest-exponent formatting: binary64 values that serde_json
renders with `e-6` are emitted as `e-06`.

`crates/ares-cli/src/mesh_inspect.rs` now writes the same document through
`ares_core::nlohmann_json::write_pretty`, the shared wrapper around the
existing `project::json_float::PlateJsonFormatter` Grisu2 port. The wrapper
keeps serde_json's two-space pretty layout and key order while routing every
`f32`/`f64` through the nlohmann formatter; paint-summary serialization uses
the same helper so the two CLI JSON writers cannot drift.
