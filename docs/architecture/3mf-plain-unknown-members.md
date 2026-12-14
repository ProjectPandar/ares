# Plain `--export-3mf`: unknown archive members

## Boundary and upstream behavior

The upstream archive-member loop has no admission list: members with
no live branch are skipped (`bbs_3mf.cpp:2132-2134` final else;
`Metadata/project_settings.config` is read at `:2042`, the
`Slic3r_PE*` branches are commented out at `:2038-2041`). Sub-model
parts are loaded separately through relationships as component/item
targets (`:1892`, `:1947`), not through this loop.

Rust destination: the archive-member admission in
`crates/ares-core/src/project/export/geometry/load.rs`.

## Current Ares gap

`geometry::plain` refuses any member outside
`{3D/3dmodel.model, Metadata/project_settings.config,
Metadata/Slic3r_PE.config, Metadata/Slic3r_PE_model.config,
_rels/.rels, [Content_Types].xml}`, although the loader ignores
unreferenced members exactly like upstream.

## Contract

Unknown archive members are admitted and ignored on the plain route,
except sub-model parts: any other member under `3D/` ending in
`.model` stays refused (production-extension parts are the deferred
external-components family, reached via component/item paths).

## Included and deferred behavior

Included: an unreferenced `Metadata/foo.txt` member. Deferred:
production sub-model parts and their relationships members'
semantics (their `.rels` parts are inert here because the parts
themselves stay refused).

## Verification

Public-API parity case over the generated input with the extra
member, both binaries, plain `--export-3mf` argv, both lanes, strict
member compare.
