# 3MF import: package-level model relationship gate

Upstream truth: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp:1870-1885`.

## Upstream behaviour

- Package `_rels/.rels` is scanned first. The first matching 3dmodel
  relationship sets the start part; later matching relationships are queued as
  sub-model paths (`_handle_start_relationship`: `bbs_3mf.cpp:5153-5170`).
- The sub-model import block runs only when the root model's derived `.rels`
  part exists in the archive. When that part is absent, upstream loads only the
  root model and ignores package-level extra model relationship paths.

## Ares destination

- `crates/ares-core/src/project/load/graph.rs`: enqueue package-level extra
  model relationship targets only when the root model `.rels` archive member is
  present; keep root relationship resolution and namespace mapping unchanged.
- `crates/ares-cli/tests/orca_parity/export_3mf/plain_dup_rels.rs`: add the
  resave regression covering a package extra model relationship whose target is
  absent when the root `.rels` part is missing.

## Included / deferred

Included: regression where `--export-3mf` resave of a plain 3MF with root
package relationship plus absent extra model relationship succeeds like Native.
Deferred: none.
