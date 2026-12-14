# Plain `--export-3mf`: build-item path seen through the shared model parse

## Boundary and upstream behavior

This change ports the build-item `p:path` handling of the unsliced
`--export-3mf` route from OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`): upstream reads the
production-extension path attribute with the literal name `p:path`
(`_BBS_3MF_Importer::_handle_start_item`, `bbs_3mf.cpp:4118-4134`;
`PPATH_ATTR` at `:327`) and looks the item up by `{path, object_id}` in
`_create_object_instance` (`:4361`), so a root-model item carrying
`p:path="/3D/3dmodel.model"` finds no current object and the load fails
(census measured: Native rc 250, `Loading of a model file failed`, both
lanes, writing no output).

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(the plain route's admission parse) via the shared model parse
`crate::project::xml::deserialize_xml` with `XmlRole::Model` — the parse
the project loader's graph already applies to the root model
(`project/load/graph.rs:157`), including its `literal_view` translation
of `p:path` to the serde-visible `xml:path` name
(`project/xml/attribute.rs:21-30`). Geometry already comes from
`crate::load_project`; this slice only moves the admission checks onto
that same parse. Removing the admission parse entirely would need a
loader seam exposing the parsed graph document (required extensions,
raw facet attributes, item paths are not in the loaded domain); that
bigger seam is deferred.

## Current Ares gap

`geometry::plain` parses the model with bare `quick_xml::de`, bypassing
`literal_view`, so a standard `p:path` build item reads as `path: None`,
the `item.path.is_some()` admission guard never fires, and Ares accepts
an export Native refuses (measured at base `7771b56c09`: Ares rc 0,
Native rc 250 both lanes).

## Contract

1. The plain admission document is parsed with the shared model parse;
   a build item with a `p:path` attribute is therefore seen and refused
   by the existing advanced-metadata guard, matching Native's refusal.
2. Every other plain shape keeps its current admission outcome; the
   shared parse is the same parse `load_project` applies to the root
   model, so no input that passes the loader loses admission here.

## Included and deferred behavior

Included: the `p:path` build-item shape (single generated witness).
Deferred: external sub-model parts reachable through a valid item or
component path (archive-member admission still refuses the extra model
part; separate slice), and eliminating the second parse behind the
loaded graph document.

## Verification

Public-API parity case: generate the `p:path` input in-test, run both
binaries with the plain `--export-3mf` argv in both lanes, and compare
exit status only (Native writes no output to compare) — both must fail.
