# Plain `--export-3mf`: painted facets

## Boundary and upstream behavior

Facet painting travels through the load: the importer recreates
supported/seam/MMU-segmentation/fuzzy-skin annotations per volume
(`_generate_volumes_new`, `bbs_3mf.cpp:5378-5420`), and the writer
emits them back as per-triangle `paint_supports`/`paint_seam`/
`paint_color`/`paint_fuzzy_skin` codes (`:7772-7797`). Ares' loader
already parses the triangle codes into the volume mesh annotations
(`project/load/mesh_prepare.rs`); the saved route carries them into
the export mesh (`geometry/saved_part.rs:54-61`).

Rust destination: the advanced-admission guard and the mesh
construction in `crates/ares-core/src/project/export/geometry/load.rs`
(the plain conversion currently writes empty annotations).

## Current Ares gap

`geometry::plain` refuses inputs whose triangles carry
`paint_supports`/`paint_color`/`paint_fuzzy_skin` codes, and drops
`paint_seam` silently (it was never guarded), although the loaded
volume already holds every annotation.

## Contract

Painted triangles are admitted; the exported mesh carries the loaded
volume's four facet annotations (MMU segmentation as `paint_color`,
supported, seam, and fuzzy-skin facets), mirroring the saved route.
Face-property strings stay refused here (separate slice).

## Included and deferred behavior

Included: one cube triangle each with `paint_color`, `paint_supports`,
`paint_seam`, and `paint_fuzzy_skin` leaf codes. Deferred: face
properties (dropped upstream on this route).

## Verification

Public-API parity case over the generated input, both binaries,
plain `--export-3mf` argv, both lanes, strict member compare.
