# Unsliced saved export of support-painted meshes

## Upstream contract

This slice ports the painted-triangle round-trip of the BBS 3MF importer and
exporter from OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
onto the unsliced saved-project export route. The CLI loads the first 3MF
with model and configuration (`src/OrcaSlicer.cpp:1749`) and exports with
`CLI::export_project` (`src/OrcaSlicer.cpp:8081,8377`), which calls
`Slic3r::store_bbs_3mf` (`src/libslic3r/Format/bbs_3mf.cpp:9723`).

On load, both triangle handlers read the `paint_supports` attribute into the
interim geometry (`bbs_3mf.cpp:4040`, `:5916`, constants at `:355-363`), and
volume generation recreates `ModelVolume::supported_facets` from those code
strings (`bbs_3mf.cpp:5378-5401`). On store, `_add_mesh_to_object_stream`
writes each non-empty support code string back as `paint_supports`
(`bbs_3mf.cpp:7763-7771`), ahead of seam, colour and fuzzy-skin painting
(`:7772-7798`). Mesh sharing reuses a resource only when the facet
annotations are equal, supports included (`bbs_3mf.cpp:7371-7396`). The
writer makes no route distinction: every painting kind the importer loaded is
written back.

Texture-displacement painting is a separate upstream feature: the exporter
writes `paint_texture_0..7` attributes (`bbs_3mf.cpp:7800-7812`) backed by
PNG and JSON archive members (`bbs_3mf.cpp:8266-8298`, `:8409`). Ares has no
texture-displacement model, so those attributes stay refused on the unsliced
saved route rather than being dropped silently.

## Rust destination

`ares-core` already implements the whole round-trip except the unsliced
admission list. The model XML triangle carries `paint_supports`
(`project/model_xml.rs:200`), mesh preparation builds
`ProjectMesh::supported_facets` from it (`project/load/mesh_prepare.rs:65`),
the saved part carries it (`project/export/geometry/saved_part.rs:101`), the
mesh writer emits it in upstream order
(`project/export/xml/mesh_model.rs:57`), and mesh sharing keys on all four
facet annotations (`project/export/mesh_resources.rs:173`). The sliced route
already admits support painting through `SLICED_ADMITTED`
(`project/export/saved_inspection.rs:9`).

Included: `paint_supports` in the unsliced admitted kinds
(`project/export/saved_inspection.rs:8`), so support-painted saved meshes
export unsliced wherever colour, seam and fuzzy-skin painting already do.
Deferred: `paint_texture_*` (upstream `bbs_3mf.cpp:7800-7812` has no Ares
destination), and saved instance metadata/transforms
(`ModelInstance::printable` and the build matrix, `bbs_3mf.cpp:7425,7874-7875`),
which are a separate saved-route slice.

## Public regression

Parity tests beside the colour-painted saved cases
(`crates/ares-cli/tests/orca_parity/export_3mf/saved_painted.rs`) cover
Native-resaved support-painted saved projects of several shapes: a
single-object project with two painted facets, a two-object project with
twenty-four painted facets, and projects painting both supports and fuzzy
skin. Each test resaves the tracked seed with live Native at test time and
compares the Ares and Native unsliced exports member by member in archive
order, using the shared ordered comparator.
