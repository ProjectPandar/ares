# 3MF import: relationship admission and model loading

Upstream truth: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp`.

## Upstream behaviour

- `_handle_start_relationship` (`bbs_3mf.cpp:5153-5170`): accepts any
  relationship whose `Type` starts with
  `http://schemas.microsoft.com/3dmanufacturing/` and ends with `3dmodel`;
  relationship IDs are not checked for uniqueness. The first matching
  package relationship is the root start part; later matching relationships
  from package `_rels/.rels` and the root model's
  `3D/_rels/3dmodel.model.rels` are loaded as sub-model paths
  (`:1870-1885`).
- Other `.rels` archives are never scanned: sub-model `.rels` are not loaded
  and a `.model.rels` with no matching model is ignored.
- Missing root model relationship still fails root selection.

## Ares destination

- `crates/ares-core/src/project/relationships.rs`: recognize the Microsoft
  production relationship type by prefix + `3dmodel` suffix; drop duplicate-ID
  validation.
- `crates/ares-core/src/project/load/graph.rs`: stop rejecting orphan
  `.model.rels`; read relationships only for the root model; load additional
  package-level 3dmodel relationships as sub-models and record their literal
  namespaces for `p:path` resolution; drop relationship-ID validation.
- `crates/ares-core/src/project/load/archive.rs`: pass package relationships
  into graph loading so root selection and extra sub-model paths share the same
  type matching.

## Included / deferred

Included: duplicate relationship IDs, orphan `.model.rels`, alternate
Microsoft 3dmodel relationship URI, extra package-`.rels` sub-model path, and
ignoring sub-model `.rels` scanning; all against sliceable approved-control
derived fixtures.
Deferred: relationship edge cases outside the measured production-loader path.
