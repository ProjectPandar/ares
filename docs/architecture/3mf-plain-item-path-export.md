# Plain `--export-3mf`: build-item `p:path` resolution

## Boundary and upstream behavior

Upstream reads the production-extension path with the literal `p:path`
attribute (`_handle_start_item`, `bbs_3mf.cpp:4118-4134`, `PPATH_ATTR` at
`:327`) and resolves build items by `{path, object_id}` through
`_create_object_instance` (`:4361-4396`). A `p:path` naming an external model
part present in the archive is accepted; a root-model item naming the root
model itself (`p:path="/3D/3dmodel.model"`) finds no importer object and the
load fails (Native rc 250).

Rust destination: `crates/ares-core/src/project/export/geometry/load.rs`
(`prepare_plain`) admits the plain route's root model, while the shared full
project loader (`project/load`) resolves `p:path` targets and expands their
volumes. The admission guard only rejects a build item whose path resolves to
the root model itself; it does not implement a second object lookup or parse
external model parts.

## Contract

1. A plain 3MF build item with `p:path` pointing to an external model part in
   the package is accepted and exported with the same archive contents as
   Native.
2. A root-model `p:path="/3D/3dmodel.model"` build item keeps Native's refusal.
3. External model target resolution, object lookup and geometry loading come
   from the full project loader; the plain writer only carries the loaded
   objects to `write_package`.

## Included and deferred behavior

Included: valid external build-item `p:path` (relative or absolute package
path) and the root-model refusal. Deferred: eliminating the plain admission
parse itself.

## Verification

Public-API parity test generates both the accepted external path input and the
refused root path input, runs both binaries in both lanes, and compares the
exported archive member-for-member.
