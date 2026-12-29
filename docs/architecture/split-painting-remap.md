# Split painting preservation and remapping

Source boundary: OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), `Model.cpp:2233-2360`
(`ModelObject::split`), `Model.cpp:2978-3040` (`ModelVolume::split`),
`Model.cpp:2177-2218` (`save_painting` / `restore_painting`),
`TriangleSelector.cpp:2498-2617` (`remap_painting`).

## Original behavior

### `ModelObject::split(new_objects, remap_paint)` (Split to objects)

- `is_multi_volume_object = volumes.size() > 1` (all volume types count).
- Multi-volume object: each model-part volume is taken as one whole mesh, with
  no shell split (`Model.cpp:2268-2274`). After the new object/volume is
  created with empty annotations (`Model.cpp:2320`), every result volume gets
  the source volume's four annotations copied verbatim (`COPY_FACETS`,
  `Model.cpp:2322-2329`: supported, seam, MMU segmentation, fuzzy skin).
  This copy is **independent of `remap_paint`**: the geometry did not change,
  so multi-part split-to-objects keeps painting even when the preference is
  off.
- Single-volume object (including one part with several disconnected shells):
  when `remap_paint` is true, `saved_painting = volume->save_painting()`
  (`Model.cpp:2251-2255`) is captured before splitting; each result mesh is
  centered by `center_geometry_after_creation`, then
  `new_vol->restore_painting(saved_painting)` (`Model.cpp:2330-2332`) resets
  the annotations and spatially remaps all four annotations from the saved
  source mesh to the new part mesh through
  `TriangleSelector::remap_painting(..., translation_transform(mesh().get_init_shift()))`
  (`Model.cpp:2192-2218`). With `remap_paint` false `saved_painting` is empty
  and the result volumes have no painting.
- `save_painting` only saves when the source is painted, is a model part, and
  its mesh is non-empty (`Model.cpp:2179-2189`).
- Volume/object names, config, instances, source reset, offsets and the
  Plater single-result warning are unchanged by painting.

### `ModelVolume::split(max_extruders, remap_paint)` (Split to parts)

- `TriangleMesh::split()` (`TriangleMesh.cpp:406-420`) produces one mesh per
  connected shell and flips negative-volume parts; if there is at most one
  mesh, or no non-empty part with a convex hull, the volume is unchanged
  (`Model.cpp:2980-2998`).
- `saved_painting = remap_paint ? save_painting() : nullopt`
  (`Model.cpp:3000-3001`), with the same `save_painting` guard (model parts
  only).
- The first part reuses the source volume (`set_mesh`, new unique id,
  `reset_extra_facets`, `Model.cpp:3010-3020`); later parts are fresh
  volumes with empty annotations. Every part is centered/translated and named
  `<source name>_<n>` (`Model.cpp:3022-3033`), then calls
  `restore_painting(saved_painting)` (`Model.cpp:3034`): with a saved
  painting it spatially remaps all four annotations from the source mesh to
  the part mesh; with no saved painting (`remap_paint` false, unpainted, or
  non-model volume) painting is reset/removed. No `COPY_FACETS` path exists
  for split-to-parts.

## Ares destination

`crates/ares-core/src/project/domain/split.rs` and
`crates/ares-core/src/plater/split.rs`:

- `split_object` already keeps the four annotations for a multi-volume
  object through `whole_component`, matching `COPY_FACETS`; the tests pin
  that triangle by triangle. It currently drops them for a single-volume
  object even with `keep_painting=true`; add the `keep_painting` parameter and
  remap each result shell from the saved source annotations.
- `split_volume` currently drops painting unconditionally; add the
  `keep_painting` parameter and apply the same saved-source remap to every
  part when it is true, otherwise leave the new parts unpainted.
- The remap calls the existing spatial
  `project::facets_annotation::remap_painting` used by Fix Model
  (`project/domain/repair.rs`), with no second implementation. Target
  vertices are translated by the component centre for the remap so they are
  in the source mesh frame, matching upstream's
  `translation_transform(mesh().get_init_shift())`.
- Session methods keep `split_to_objects` / `split_to_parts` as the default
  off wrappers and add `split_to_objects_with_painting` /
  `split_to_parts_with_painting`; wasm `splitToObjects` / `splitToParts` take
  an optional `keep_painting` argument, and the web `platerOps` passes
  `keepPaintingAfterMeshChange()`.

## Witnesses

`tests/parity/split-painting/two-parts-painted.3mf` (two model parts, each
painted with supports, seam, colour and fuzzy skin on specific triangles) and
`tests/parity/split-painting/one-part-shells-painted.3mf` (one model part
with two disconnected painted shells). Core tests compare saved project paint
attributes triangle by triangle; the browser test checks multi-part split to
objects through the saved project; the model probe
`tools/chain-probe/split-painting.nix` cuts `ModelObject::split` and
`ModelVolume::split` from the 2.5.5 source and compares both modes with
`keep_painting` false and true, including reopened 3MF paint attributes.
