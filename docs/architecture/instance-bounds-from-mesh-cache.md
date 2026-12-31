# Instance bounding boxes from cached mesh bounds

Upstream boundary: `ModelObject::instance_bounding_box(const ModelInstance&,
bool)` (`Model.cpp:1778-1796`) transforms every model-part vertex through
`inst_matrix * v->get_matrix()` in `double` and merges the min/max; the
per-vertex transform is `TriangleMesh::transformed_bounding_box`
(`TriangleMesh.cpp:456-462`). Part plate membership (`PartPlate::intersect_instance`,
`PartPlateList::reload_all_objects`, `notify_instance_update`) queries this box
for each instance; a project with 100 copies of a 1.4 M-triangle object
currently transforms 140 M vertices in `plater/selection.rs::instance_bounding_box`.

Destination boundary:
- `MeshGeometry` caches its local f64 vertex min/max in a `OnceLock<Option<...>>`
  computed with the same `f64::min`/`f64::max` fold as `merge` over all vertices.
  The cache is reset on fresh geometry (`new`, `with_triangles`), `vertices_mut`
  and `scale`, where vertices change.
- `plater::selection::instance_bounding_box` checks whether every output row of
  the combined `instance_transform.then(volume.transform())` linear part has at
  most one non-zero entry. When it does (translation, scale, mirror, signed axis
  permutation, singular axis maps), each output axis is a monotone function of
  one input axis; transforming the eight corners of the cached local min/max
  through `Transform3d::transform_point` (f64) gives the exact same bit-for-bit
  f64 min/max as scanning every vertex.
- Otherwise (general rotation with two or more non-zero coefficients in a row)
  the original vertex loop runs unchanged, so the result is exact for every
  transform and equals `ModelObject::instance_bounding_box`. Empty vertices
  contribute nothing; the empty-volume sentinel `([f64::MIN;3],[f64::MAX;3])`
  is preserved.

Included: exact f64 instance box for every transform, cached local bounds fast
path for copies with axis-aligned combined matrices, cache reset at mesh edits.
Deferred: caching per-instance boxes, changing `selection_bounding_box` or
convex-hull-2D computations.
