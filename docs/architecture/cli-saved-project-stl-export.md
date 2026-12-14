# Export STL from a saved project: one file per object

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) loads a first-file
saved `.3mf` with full configuration (`src/OrcaSlicer.cpp:1749`, `:1758`:
`LoadModel | LoadConfig | AddDefaultInstances | LoadAuxiliary` into
`Model::read_from_file`), which dispatches `.3mf` to `load_bbs_3mf`
(`src/libslic3r/Model.cpp:472`). The BBS importer
(`src/libslic3r/Format/bbs_3mf.cpp:9569`, `:1482`, `:1794`) reads the model XML
plus `Metadata/project_settings.config` (`:230`), `Metadata/model_settings.config`
(`:231`), and `Metadata/cut_information.xml` (`:250`) by member name, creates
objects in build-item order (`_handle_start_item` `:4118-4133`,
`_create_object_instance` `:4361-4448`), and generates volumes from the
components and part metadata (`_generate_volumes_new` `:5212`, volume type from
`ModelVolume::type_from_string`, `Model.cpp:2910-2938`). A saved Bambu/Orca
project disarms arrangement by default (`OrcaSlicer.cpp:1768`).

The `--export-stl` and `--export-stls` actions (`OrcaSlicer.cpp:6398`, `:6405`)
run in the actions loop (`:6297`) after every transform, and both call
`CLI::export_models(IO::STL[ , dir])` (`:6401`, `:6409`). `export_models`
(`:8332`) writes one file per model object in object order (`:8351`) via
`Slic3r::store_stl(path, model_object, true)` (`:8358`), named
`obj_<index>_<object name>.stl` (`output_filepath`, `:8440-8468`; the two
actions differ only in the output directory, `:8471-8480`).
`store_stl(ModelObject*)` (`src/libslic3r/Format/STL.cpp:53-56`) exports
`model_object->mesh()` (`Model.cpp:1675-1685`): the sum of model-part volumes
only (`raw_mesh`, `Model.cpp:1690-1702`; `is_model_part`, `Model.hpp:1025`),
each under its volume matrix, merged once per instance under the instance
matrix (`ModelInstance::transform_mesh`, `Model.cpp:3184`). The binary writer
(`TriangleMesh::write_binary`, `TriangleMesh.cpp:241`; `its_write_stl_binary`
`:1793-1825`) emits an 80-byte zero header, the facet count, and 50-byte
facets in index order, and `store_stl` cannot refuse on mesh state
(`STL.cpp:43-50`).

## Rust destination

A saved-input branch of the existing STL export in
`crates/ares-core/src/project/export_stl.rs`, beside the plain-3MF loader in
`export_stl/geometry.rs` (`plain()`, `:129`, which today refuses every archive
carrying saved-project members). The branch consumes the already-ported saved
project loader, `load_project` (`crates/ares-core/src/project/load.rs:71`):
object order is build-item first-encounter order
(`project/load/assemble.rs:30`, `:61`, `:95`), volumes are collected over
components with accumulated transforms (`project/load/assemble/volumes.rs:12`),
meshes are unit-scaled, winding-flipped when negative, and bbox-centred with
the shift carried in the volume transform (`project/load/mesh_prepare.rs:14`,
`:34`, `:96`), shared meshes are materialised (`domain/shared_mesh.rs:39`),
and single-volume offsets are normalised (`domain/volume_offsets.rs:5`,
mirroring `bbs_3mf.cpp:2337`). The unsliced-3MF re-writer adapter
(`project/export/saved.rs:52`) is not reused: its painted-mesh, extra-member,
and single-nozzle refusals have no counterpart on the upstream STL route.
No new archive or model reader is introduced.

The branch builds its mesh from the loaded `ProjectVolume` vertices without
the plain-import recentring/grounding (`export_stl/geometry/mesh.rs`
`Mesh::imported`), composes volume-then-instance transforms with a float32
round between them (the `oriented_vertices` pattern, `geometry/mesh.rs:75`),
and writes with the existing `write_binary`
(`export_stl/helpers.rs:67`). CLI routing in
`crates/ares-cli/src/export_stl.rs` sends saved inputs to this raw branch
instead of the arranged route, mirroring the upstream arrangement default
for saved projects (`OrcaSlicer.cpp:1768`).

## Included behaviour

A saved `.3mf` input (archive carries `Metadata/model_settings.config`) with
exactly this loaded shape exports on the plain `--export-stl` and
`--export-stls` routes (no `--orient`, `--arrange`, `--repair`, or
`--convert-unit`):

- one or more project objects, each with one or more volumes and one or
  more instances, where every volume that merges is a plain model part
  (`ProjectVolumeType::ModelPart` with no precise-seam marker); volumes
  that are not model parts (negative, parameter modifier, support
  enforcer/blocker, and precise-seam volumes) may also be present and are
  dropped, matching `is_model_part` (`Model.hpp:1025`) in `raw_mesh`
  (`Model.cpp:1690-1702`, filter at `:1694` — precise-seam volumes carry
  their own `PRECISE_SEAM_*` types upstream, `Model.cpp:2924-2935`,
  assigned by the loader at `bbs_3mf.cpp:5464-5465`, so they are not
  model parts either and drop the same way);
- every instance and volume transform may be a general affine (rotation,
  scaling, shear, or mirroring in its linear part, not only translation);
  transforms apply without winding correction (`fix_left_handed` defaults
  to false, `TriangleMesh.hpp:121-122`; both the volume transform in
  `raw_mesh` and `transform_mesh` use that default, `Model.cpp:3184`), so
  a mirrored placement keeps its facet order;
- no cut connector, no unsupported cut information on the project.
  Objects spread over any number of plates are included: plates are
  ignored at export (`CLI::export_models` iterates every object,
  `OrcaSlicer.cpp:8351-8358`; plate filtering at load applies only when a
  specific plate was requested, `bbs_3mf.cpp:2203-2223`, which the plain
  STL routes do not do), so every plate's objects emit files in the
  loader's build order across plates.

Painted facets may be present on the volume (support, seam, colour, or
fuzzy-skin painting). The loader recreates them as facet annotations on the
volume (`_generate_volumes_new`, `bbs_3mf.cpp:5212` ff.), but the merge the
STL writer performs copies vertices and indices only (`TriangleMesh::merge`
→ `its_merge`, `TriangleMesh.cpp:422`), so paint never reaches the emitted
file and the bytes match the same volume unpainted.

One file is emitted per object, in the loaded project's object order — the
loader's build-item creation order (`bbs_3mf.cpp:4361-4448`; Ares
`project/load/assemble.rs` preserves first-encounter build order), never
sorted by name or grouped by plate, and never merged into a whole-model
mesh (the `Model::mesh()` overload, `Model.cpp:872`, is not this route).
Within an object, its model-part volumes merge in `volumes` order, each
under its own volume matrix, into the one per-object mesh
(`ModelObject::raw_mesh`, `Model.cpp:1690-1702`), and that merged mesh is
then copied once per instance in instance order, each copy under its
instance matrix, all copies merged into the same per-object file
(`ModelObject::mesh`, `Model.cpp:1675-1685`). Parts with different
translation offsets therefore land at their own placements in every copy,
and shared-mesh volumes repeat their shared geometry under each volume's
transform in each copy.
Each file is named `obj_<index>_<object name>.stl` (`.stl` appended
unless the name already ends with it), with the one-based index in that
order, matching `output_filepath` above; two objects sharing a name are
distinguished by their indexes alone. Object names come from the loaded
project: `model_settings.config` supplies the name for saved objects (the
root model XML objects are unnamed), and when no saved metadata entry
exists for an object the loader's fallback applies at load
(`bbs_3mf.cpp:2301-2304`: the XML name, else `Object_<index+1>` in build
order; `project/load/assemble.rs` object metadata), so a later object can
legitimately fall back to e.g. `Object_2`. Export uses each loaded name
directly; it assigns no fallback of its own.

## Deferred behaviour

Everything outside the included shape stays refused by name on the STL route,
each with its upstream reason:

- saved inputs without `model_settings.config` (fallback volume generation
  and the non-BBL multi-instance object split, `bbs_3mf.cpp:2140-2190`);
- objects with no model-part volume at all (the merged mesh would be
  empty; upstream still writes it via `store_stl(model_object)`
  (`OrcaSlicer.cpp:8358`, `STL.cpp:53-56`), which cannot refuse on mesh
  state (`STL.cpp:43-50`), and the Ares route refuses the empty mesh
  instead. No counted corpus input has such an object, verified over the
  saved-project census inputs.);
- objects spread over multiple plates with a `--plate` selection (plate
  filtering at load, `bbs_3mf.cpp:2203-2223`, is a separate route);
- cut-information inputs
  (`Metadata/cut_information.xml`, `bbs_3mf.cpp:250`, applied `:2321-2334`);
- a saved object whose `model_settings.config` name is present but empty:
  upstream assigns it verbatim with no fallback in that branch
  (`bbs_3mf.cpp:2272-2275`; the `Object_<n>` fallback at `:2301-2304` covers
  only the no-metadata-entry branch), leaving the name empty so
  `output_filepath` falls back to the input file path
  (`OrcaSlicer.cpp:8463`), which the binary writer cannot open — measured
  Native behaviour is exit 0 with no file written. The Ares route refuses
  such an object by name instead of reproducing the silent no-write.
- `--orient`, `--arrange`, `--repair`, and `--convert-unit` combined with a
  saved input: upstream applies them before the STL action
  (`OrcaSlicer.cpp:4973-5066`, `:5246-5283`, `:5345`, actions at `:6297`), so
  each is a separate later slice, as are the unsliced `--export-3mf`
  orient/arrange routes.

Existing plain-3MF and STL-input behaviour (arranged, oriented, repair, and
unit-conversion routes) is unchanged.

## Verification

Public-API E2E parity cases under the existing `export_stl` test module,
using committed saved-project inputs already in the corpus (no generated
Native outputs). The witnesses cover the included shape's variation: a
non-zero instance translation, a non-zero component (volume) translation, an
object name ending in `.stl` from `model_settings.config`, a name that
falls back to the saved settings / loader fallback with `.stl` appended,
each painted facet kind (support, seam, colour, fuzzy-skin) on the
included shape, several objects with distinct and with duplicated names,
build order differing from name order, object counts from two to many,
a later object whose name falls back at load (`Object_2`), and several
model-part volumes in one object across part counts, including parts with
different translation offsets and shared-mesh parts, and non-model-part
volumes (modifier, negative, support blocker/enforcer, precise-seam, and
mixed) dropped from the merge, and several instances of one object merged
(instance copies in instance order, alone and combined with several
volumes, painted parts, and further objects), objects spread over
multiple plates emitted in build order across plates, and general affine
transforms from the build item, component, and part matrix, including
mirroring (negative determinant).
For each witness and each of `--export-stl` / `--export-stls`, the whole
emitted `.stl` file (name and bytes) is compared against live Native output
in both the official and seeded parity lanes. Native output on this route
is deterministic (verified by repeated runs byte-compared before this
slice), so a whole-file comparison is a stable oracle.
