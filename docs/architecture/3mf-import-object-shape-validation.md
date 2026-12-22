# 3MF import: object shape and mesh validation scope

Upstream truth: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Format/bbs_3mf.cpp`.

## Upstream behaviour

- `_generate_current_object_list` (`bbs_3mf.cpp:5171-5209`): components take
  precedence over an object's own mesh when components are non-empty; an
  object with neither mesh nor components contributes zero volumes and is
  accepted at load (`object-neither`).
- `_generate_volumes_new` (`:5304-5312`): triangle vertex-index bounds are
  validated only when a build-reachable object is expanded into a volume.
  Unreferenced invalid objects are discarded (`:3742-3752`), while a referenced
  bad index still fails.
- `_handle_start_vertex` (`:3984-3999`): non-finite vertex coordinates remain
  rejected at parse time.

## Ares destination

- `crates/ares-core/src/project/model_xml.rs`: stop requiring exactly one of
  mesh/components for every object; keep finite-vertex validation, move
  triangle vertex-index validation out of eager document validation.
- `crates/ares-core/src/project/load/assemble/volumes.rs`: expand non-empty
  components before mesh; do not emit a volume for objects with neither; validate
  triangle indices when a build-reachable mesh is expanded (preserving the
  referenced-bad-index refusal); leave zero-volume objects empty.
- `crates/ares-core/src/project/load/assemble/component_graph.rs`: component
  walk already tolerates missing targets and sub-model path semantics.
- `crates/ares-core/src/project/load/assemble/prusa.rs`: validate triangle
  indices on used meshes so legacy Prusa behavior remains safe.

## Included / deferred

Included: mesh+components precedence, object with neither mesh nor components,
unreferenced bad triangle indices, and retaining referenced bad-index refusal
and parse-time non-finite vertex rejection.
Deferred: additional mesh validation edge cases outside the measured probe set.
