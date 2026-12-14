# Plain `--export-3mf`: triangle face properties

## Boundary and upstream behavior

The importer parses per-triangle face-property strings into the
geometry (`_generate_volumes_new` recreates them at
`bbs_3mf.cpp:5328-5333`), but the unsliced exporter does not write
them back on this route: measured Native output for a face-property
input carries no `face_property` attributes in the split mesh (both
lanes, premise census). Ares' loader retains the strings on the
loaded mesh; the plain conversion writes triangles by index only.

Rust destination: the advanced-admission guard in
`crates/ares-core/src/project/export/geometry/load.rs`.

## Current Ares gap

`geometry::plain` refuses triangles with a non-empty `face_property`,
although geometry and export are otherwise unaffected and the writer
never emits the attribute on this route.

## Contract

Triangles carrying `face_property` are admitted; the exported split
mesh carries no face-property attributes, matching Native.

## Included and deferred behavior

Included: one triangle with `face_property="x"`. Deferred: none
beyond this guard term (no other guard terms remain in this family).

## Verification

Public-API parity case over the generated input, both binaries,
plain `--export-3mf` argv, both lanes, strict member compare.
