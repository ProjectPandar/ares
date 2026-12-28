# Repaired STL Export Mesh Origin

## Upstream Source Boundary

- `libslic3r/Model.cpp:3029-3048` (`ModelVolume::repair`): repairs a copy of the volume's current mesh; when repair changes geometry, `set_mesh` replaces the volume mesh in volume coordinates and keeps the volume transform/offset.
- `libslic3r/MeshRepair.cpp:1185-1212` (`repair_mesh`): only a modified repair constructs a new `TriangleMesh` from the repaired centered vertices.
- `libslic3r/Model.cpp:1675-1685` (`ModelObject::mesh`), `libslic3r/Model.cpp:3184-3187` (`ModelInstance::transform_mesh`) and `deps_src/admesh/stl.h:362-366` (`its_transform`): export applies the volume matrix and then the instance matrix, casting to float after each transform.
- `OrcaSlicer.cpp:6398-6412`: CLI STL export writes the object meshes after the repair action.

## Rust Destination Boundary

- `crates/ares-core/src/project/export_stl/arranged.rs::loaded_arranged_input`: repair the admitted `ImportedStl` volume directly with `repair_volume()` instead of round-tripping its centered vertices through `geometry::load_imported_stl`/`Mesh::imported` and replacing the volume mesh with a differently re-centered mesh.
- `crates/ares-core/src/project/export_stl/geometry/mesh.rs::place_vertex`: keep the existing `float(float(vertex + volume offset) + instance offset)` arithmetic for the output writer.

## Included Behavior

- `--repair --export-stl` for two-shell STL inputs writes the same bytes as Native; without `--repair` and in the `--repair --export-3mf` path the mesh and placement stay unchanged.

## Deferred Adjacent Behavior

- `bytes_arranged_input` and the `--orient` STL branch keep their existing mesh paths.
