# 3MF import: production component resolution

Upstream truth: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp` and `Format/3mf.cpp`.

## Upstream behaviour

- `_handle_start_relationship` (`bbs_3mf.cpp:5153-5170`) and archive loading
  (`:1870-1885`, `:1940-1955`) load only package `_rels/.rels` and the root
  model's `3D/_rels/3dmodel.model.rels`; model relationships are not scanned
  for sub-models and there is no relationship-ID uniqueness check.
- `_handle_start_component` (`bbs_3mf.cpp:4076-4095`) stores the current
  sub-model path when loading a sub-model (ignoring `p:path`), otherwise the
  literal `p:path`; target existence is not validated at component parse time.
- `_generate_current_object_list` (`:5171-5209`) expands build-reachable
  components and silently skips missing object identities; objects with no
  expanded volume contribute zero volumes.
- `_create_object_instance` (`:4361-4435`) and `_handle_start_item`
  (`:4118-4135`) require the build item target to exist.
- Duplicate `(sub-model path, object id)` remains an error at
  `_handle_end_object` (`:3822-3884`).
- Legacy Prusa `3mf.cpp:1818-1836` still rejects an invalid component object id
  at parse time, so Prusa-origin refusal semantics are preserved separately.

## Ares destination

- `crates/ares-core/src/project/load/graph.rs`: resolve component paths without
  the relationship-authorization refusal for BBS/plain files; stop enqueueing
  component-path models and remove eager validation of every object's component
  references. Keep duplicate object identities and build-item missing-target
  failures.
- `crates/ares-core/src/project/load/assemble/component_graph.rs`: when walking
  components for cycle checks, use the current sub-model path for sub-model
  components (`p:path` ignored there) and skip missing targets.
- `crates/ares-core/src/project/load/assemble/volumes.rs`: expansion already
  ignores sub-model `p:path` and skips absent literal importer IDs.
- `crates/ares-core/src/project/load/assemble/prusa.rs`: retain legacy
  component validation (missing/unauthorized references rejected) before Prusa
  assembly.

## Included / deferred

Included: missing referenced component (skipped while valid sibling volumes
remain), unreferenced missing component, unauthorized referenced/unreferenced
component paths, sub-model `p:path` ignored for unauthorized and authorized
different paths, nested sub-model and build-item `p:path` controls.
Deferred: relationship admission relaxations (duplicate IDs, orphan `.rels`,
alternate relationship type URIs, package `.rels` extra sub-model paths) in the
next chain.
