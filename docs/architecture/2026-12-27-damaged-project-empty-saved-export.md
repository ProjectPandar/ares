# Damaged Geometry-Less Saved Projects Still Export

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:1866-1880`: a missing or unparseable sub-model relationships file leaves the root model with no loaded component geometry and does not fail the archive by itself.
- `OrcaSlicer/src/OrcaSlicer.cpp:6398-6411,8332-8370`: `--export-stl` / `--export-stls` write one binary STL per model object even when the object has no volume mesh (`TriangleMesh.cpp:1793-1799` writes the 80-byte header and zero facet count).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7425-7468`: saved 3MF export writes geometry-less objects with their saved instance metadata.

## Rust Destination

- `crates/ares-core/src/project/export_stl/geometry/saved.rs`: remove the `empty saved STL export mesh` rejections from per-object meshes and arranged meshes; emit an empty mesh/84-byte STL for geometry-less objects.
- `crates/ares-core/src/project/export/saved/transform.rs`: allow saved instances with zero volumes and zero parts to use their stored transform instead of deferring.

## Included Behavior

- Removing `3D/_rels/3dmodel.model.rels`, removing the root component, or corrupting an object model root id still exports an empty STL/3MF matching Native's file inventory and bytes.
- `saved-many-plates/two-objects.3mf` with sub-relationships removed exports a 3MF like Native.

## Deferred Behavior

- Empty saved projects with zero objects keep the existing `supplied file couldn't be read because it's empty` rejection.
