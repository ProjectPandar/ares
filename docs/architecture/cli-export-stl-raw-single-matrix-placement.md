# Raw-route `--export-stl` placement: one matrix per plain object

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Format/bbs_3mf.cpp:4464-4472` `_apply_transform` sets the
  build item matrix on the instance. The single-volume fold at `:2337-2358`
  then moves the volume's centering offset (`Model.cpp:2793-2810`,
  `center_geometry_after_creation`) into the instance: the volume ends at
  identity and the instance at `item * translate(center)`.
- `src/OrcaSlicer.cpp:1978` calls `ModelObject::ensure_on_bed` on the loaded
  model with `allow_negative_z = false`. `Model.cpp` `update_min_max_z`
  computes `min_z` in double as the minimum over the volume's f32 vertices of
  `row_z(M) · p`, plus `M`'s Z translation. `translate_instances` adds
  `-min_z` to the instance's Z offset.
- `--export-stl`/`--export-stls` with `--arrange 0` run `CLI::export_models`
  (`OrcaSlicer.cpp:6398-6413`), which writes `ModelObject::mesh()`
  (`Format/STL.cpp:43-57`, `Model.cpp:1675-1703`). `raw_mesh` applies each
  volume matrix and `ModelInstance::transform_mesh` (`Model.cpp:3184`) applies
  the instance matrix. Each is `its_transform` (`deps_src/admesh/stl.h:362-366`):
  the whole matrix in double, then one f32 cast per vertex.

For a plain 3MF object the volume matrix is the identity, so each exported
vertex is `f32(M · p)` with `M = item * translate(center)`, grounded as above.
That covers rotated, mirrored and scaled items too. `TriangleMesh::transform`
runs with `fix_left_handed = false`, so a mirror keeps the face order.

For an STL object the volume matrix is `translate(center)` and the instance
carries only the grounding. That gives two f32 casts: `f32(f32(p + c) + offset)`.

## Ares today

`crates/ares-core/src/project/export_stl/geometry/mesh.rs::place_vertex`
applies the STL two-cast formula to every mesh. It keeps the centre and the
build-item translation apart, and it refuses with "STL export placement
requires exact volume restoration" whenever `f32(p + c) != p + c` on an axis
with a non-zero offset. The Z grounding makes that offset non-zero for almost
every input whose bottom is not at `z = 0`.
`crates/ares-core/src/project/export_stl/geometry.rs::plain` refuses any build
item whose linear part is not the identity.

Both refusals are wrong against live Native, measured in both lanes:

- **Raw plain 3MF:** 52 inputs (36 the plain loader admits, 5 earlier
  non-translation refusals, 11 crafted). Base: 29 equal, 23 refused, 0
  different. The one-matrix placement makes all 52 equal.
- **Raw STL:** 4 crafted inputs whose centred vertices do not restore exactly.
  Base refuses 2. The same two-cast formula without the guard makes all 4
  equal.

## Ares destination

- **`Mesh` (`export_stl/geometry/mesh.rs`):**
  - `from_plain_3mf: bool` becomes `plain_item: Option<Transform3d>`, the
    parsed build item matrix of a plain 3MF object. The routes that only
    asked whether the mesh is plain test `is_some()`.
  - `placed_vertices` gives an unconverted plain mesh one matrix
    (`item * translate(center)`) and grounds it as `ensure_on_bed` does.
    Other meshes keep the two-cast formula.
  - The exact-restoration refusal goes.
- **The plain loader (`export_stl/geometry.rs::plain`):** stops refusing
  non-translation items. It still refuses non-printable and
  non-`auto_drop` items and non-model objects. A unit-converted plain object
  with a non-translation item stays refused (deferred below).
- **The routes that use the split `center`/`offset` fields keep refusing
  non-translation plain items:**
  - the orient route (`export_models` with `--orient`);
  - the default arranged route (`export_stls_arranged_inner`).

  Their message is unchanged.

The existing `center`/`offset` fields stay as they are; no loader moves.

## Included behaviour

Raw route only (`--arrange 0 --export-stl`, `--export-stls`):

- plain 3MF objects with any build item matrix whose linear part has full rank:
  translation, rotation, mirror and scale;
- plain 3MF and STL objects whose centred vertices do not restore exactly in f32.

## Deferred behaviour

- **Unit-converted plain meshes** (`--convert-unit`) keep the current
  two-cast path (`Model.cpp:1675-1703` with `scale_mesh_after_creation`),
  which is Native-equal on the existing cases. A unit-converted object with a
  non-translation item stays refused; porting it belongs with a
  unit-conversion slice.
- **Non-translation plain items on the orient and default arranged routes**
  stay refused. They are deferred to the slice that moves those routes onto
  the project loader.
- **Two known arranged-route gaps**, each with its own slice: a Z grounding
  residue of `-8.9e-16` where Native writes `0.0`, and a refusal by
  object-name match.

## Witnesses

Each witness is compared byte for byte against live Native in both lanes,
with `--arrange 0`. Every one is refused on the base.

1. **Multi-object plain:** a tetrahedron at `0.1 0.2 0.3` and a 20 mm cube.
   The tetrahedron's restoration is inexact.
2. **Inexact box, Z translation:** box `0.1..100.3 × 0.2..50.7 × 0.3..20.9`
   with build translation `(0, 0, 5.25)`. Only the grounding offset is
   non-zero.
3. **Cylinder, fractional translation:** a 64-segment cylinder with build
   translation `(33.333, 66.667, 1.111)`.
4. **Rotated about X:** the inexact box rotated 30° about X. It is grounded
   through `row_z`.
5. **Mirrored in X:** the inexact box mirrored in X.
6. **Rotated about Z:** a tetrahedron with item
   `0 1 0 -1 0 0 0 0 1 60 70 7`.
7. **STL:** the inexact box as STL.

Inputs are built in the test; no fixture files and no Native outputs are
committed.
