# Indexed STL scene loading

## Upstream boundary

`Format/STL.cpp:18-40` (`load_stl`) reads an STL file into a `TriangleMesh`
(`mesh.ReadSTLFile`), rejects an empty mesh, and transfers the indexed mesh
into the model with `Model::add_object` (`Model.cpp:315,613-645`). The repaired
mesh keeps shared `its.vertices` and `its.indices`; the viewer draws those
indexed buffers directly (GLVolume mesh buffers). The triangle-soup
representation is not part of the upstream STL load path.

## Ares boundary

`crates/ares-core/src/stl.rs` already ports the admesh repair into
`Repaired { vertices, triangles, volume }`, and `LoadedStl` already carries the
indexed vertices and triangles. Two things still expand the mesh:

- `LoadedStl` also builds `Model` (three `Point3` corners per triangle) even
  for callers that only need the indexed mesh (`stl_volume`,
  `export/geometry/load`, `export_stl/geometry`).
- `ares-wasm/src/scene.rs::model_scene` reads that triangle soup and emits
  three positions per triangle plus sequential indices (`3 * triangles`
  positions; `ball.stl`: 50.3 MB positions, 16.8 MB indices).

## Slice

- `LoadedStl` owns only the indexed repaired mesh and volume; `into_model()`
  converts it to `Model` only for the public `load_model` API, preserving the
  same triangle order and vertex values.
- Add `load_indexed_stl()` returning `IndexedStl { vertices, triangles,
  splittable }`; `splittable` is the same `mesh_slicer::has_second_patch`
  topology check as `Model::is_splittable()` on the welded soup.
- `scene_from_bytes` for STL/unknown input packs `vertices` as positions and
  `triangles` as indices directly; `vertexCount` and `indexCount` describe the
  indexed buffers. Object/volume ids, names, matrices, instance metadata,
  format and `splittable` stay unchanged. STEP and 3MF scene paths are
  unchanged.

Included: indexed STL scene positions/indices and removal of the throw-away
`Model` construction for all non-`load_model` STL loads. Deferred: hull
caching/deferral (slice B) and 3MF/STEP scene packing changes.
