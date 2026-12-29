# Split painting preservation and remapping

Source boundary: OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), `Model.cpp:2230-2360`
(`ModelObject::split`), `Model.cpp:2976-3037` (`ModelVolume::split`),
`Model.cpp:2177-2216` (`save_painting` / `restore_painting`),
`TriangleSelector.cpp:2498-2617` (`remap_painting`), and
`GLGizmoSimplify.cpp:562-575` (Simplify's `keep_painting` save/restore pair).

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
  (`Model.cpp:2192-2216`). With `remap_paint` false `saved_painting` is empty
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

`crates/ares-core/src/project/domain/painting.rs` owns one `SavedPainting`
type, `ProjectVolume::save_painting`, and the free
`restore_painting(mesh, saved, target_shift, provenance)` pair
(`Model.cpp:2177-2216`; `GLGizmoSimplify.cpp:562-575` for Simplify).
`save_painting` returns nothing for an unpainted volume, a non-model volume,
or an empty mesh. `restore_painting` clears all four annotations and, when a
painting was saved, spatially remaps them to the target mesh translated by
its `init_shift` (`translation_transform(mesh().get_init_shift())`). Fix
Model, Split and Simplify call the same pair; Fix Model's exact
repair-provenance remap runs before the spatial fallback. Split calls it with
the component mesh (which is not a volume yet) for single-volume objects and
split-to-parts.

`crates/ares-core/src/project/domain/split.rs` and
`crates/ares-core/src/plater/split.rs`:

- Multi-volume split-to-objects takes each model-part volume as one whole
  mesh and copies its four annotations at split time (`COPY_FACETS`), even
  when `keep_painting` is false. `SplitPreview` caches components only for
  single-volume geometry; a cancelled Auto-Drop prompt therefore cannot leave
  stale painting for a later split.
- Single-volume split-to-objects captures `save_painting` at split time when
  `keep_painting` is true and remaps it onto each result shell; false clears
  the result annotations.
- Split-to-parts captures `save_painting` once when `keep_painting` is true
  and remaps it onto every result part; false clears them.
- The new-mesh constructor copies the source precise-seam type, cut connector
  (`cut_info`), emboss shape and, for split-to-parts, volume config including
  other options; split resets `text_configuration` on the source before
  construction (`Model.cpp:2247,2988`), and resets source provenance, source
  transform and STL conversion as upstream does.
- Split-to-objects follows `Model.cpp:2338-2352` for every instance: the
  instance offset receives `get_matrix_no_offset() * new_volume_offset`, the
  assemble transform becomes `assemble_matrix * instance_inverse *
  linear_inverse`, and `offset_to_assembly` is the new volume offset.
- Session methods keep `split_to_objects` / `split_to_parts` as the default
  off wrappers and add `split_to_objects_with_painting` /
  `split_to_parts_with_painting`; wasm `splitToObjects` / `splitToParts` take
  an optional `keep_painting` argument, and the web `platerOps` passes
  `keepPaintingAfterMeshChange()`.

## Witnesses

`tests/parity/split-painting/two-parts-painted.3mf` (two model parts, each
painted with supports, seam, colour and fuzzy skin on specific triangles),
`one-part-shells-painted.3mf` (one model part with two disconnected painted
shells), `two-parts-floating-painted.3mf` (multi-part object that opens the
Auto-Drop question), `meta-part.3mf` (emboss shape, text and cut connector),
and `assembly-two-shells.3mf` (two instances with linear transforms and
assemble items). Core tests compare exact saved paint maps against native
expected fixtures for split-to-parts and remapped single-part split-to-objects,
and compare parametric, cut and assemble saved 3MF records for metadata and
assembly. The browser test checks multi-part and single-part split painting
through the saved project. The model probe `tools/chain-probe/split-painting.nix`
cuts `ModelObject::split` and `ModelVolume::split` from the 2.5.5 source and
compares both modes with `keep_painting` false and true, including reopened 3MF
paint attributes, saved parametric/cut metadata and assemble items.
