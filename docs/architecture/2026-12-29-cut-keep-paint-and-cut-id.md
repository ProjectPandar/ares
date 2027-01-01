# Cut tool step 0 — KeepPaint and cut identity

Upstream boundary is OrcaSlicer v2.5.5 at `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`
(lines cited from that tree). This step ports the two model-preservation rules
of `GLGizmoCut3D::perform_cut` without adding the interactive Cut gizmo:

- `ModelObjectCutAttribute::KeepPaint` (`GLGizmoCut.cpp:3653-3663`) saves each
  source model part's painting before `Cut` (`CutUtils.cpp:302-401`), and
  `Cut::finalize` (`CutUtils.cpp:293-305`) restores it onto every result model
  part that is not a cut connector (`Model.cpp:2160-2212`:
  `reset_extra_facets`, `save_painting`, `restore_painting`). Each of the four
  annotations (`supported`, `seam`, `mmu`, `fuzzy`; `TriangleSelector.hpp:430-436`)
  is remapped spatially by `TriangleSelector::remap_painting`
  (`TriangleSelector.cpp:2498-2617`) after transforming the saved source mesh
  by the selected instance's linear matrix times the volume matrix.
- Cut identity (`ObjectID.hpp:147-201`, `GLGizmoCut.cpp:3555-3611`,
  `:3613-3663`): `update_object_cut_id` increments checksum by
  `KeepUpper + KeepLower - 1 + (CreateDowels ? dowels_count : 0)` only when
  both halves are kept and `InvalidateCutInfo` is unset; it initializes an
  invalid id first, preserves the id for a re-cut, and skips updating (leaving
  the source identity untouched) for a one-sided result or invalidated cut.
  `apply_cut_connectors` (`:3513-3536`) adds the connector count before the
  update; `synchronize_model_after_cut` (`:3606-3611`) copies the updated
  identity to every other cut object sharing the old id.

## Ares destination

- `crates/ares-core/src/project/facets_annotation/selector/remap.rs`:
  `remap_painting` gains an optional existing target annotation so later saved
  paintings combine with earlier ones, matching `restore_painting(saved, true)`.
- `crates/ares-core/src/project/domain/cut.rs`: `ProjectObject::cut` becomes a
  wrapper that collects saved paintings from model-part volumes with facets
  (`has_painted_facets`), transforms their source vertices by
  `instance_linear.then(volume.transform)` (flipping triangles for a
  left-handed transform), runs the existing plane/parts/groove/connector cut
  paths, and remaps each saved painting onto every result model-part volume
  that is not a `cut_connector`. Target remap coordinates are the centred
  volume vertices transformed by `volume.transform` (the upstream
  `translation_transform(init_shift)`). Painting is always kept; Ares has no
  Preferences `keep_painting` toggle yet.
- `crates/ares-core/src/project/cut_information.rs` and
  `project/domain/cut/install.rs`: `CutIdentity` carries the original
  `update_object_cut_id` rule (checksum increments by retained halves minus
  one, plus pins; connectors increment `connectors_cnt`; invalid ids
  initialize; one-sided or invalidated cuts leave the source identity alone).
  Result objects inherit the source identity before the update instead of
  always allocating a new id. `install_cut` applies the computed identity to
  replacements and `PlaterSession::cut_plane` runs the synchronize step over
  the project model after installing them.
- Multi-volume and multi-instance painted cuts are no longer refused
  (`cut_multi` no longer returns the paint refusal error); the same remap runs
  for `Separate`, `Parts`, `Groove` and connector outputs.

## Included

- Support, seam, colour/MMU and fuzzy-skin facet painting on both halves and on
  Cut to parts, including rotated/framed planes and multi-volume/multi-instance
  inputs.
- Cut identity checksum/count rules for fresh cuts, re-cuts, keep-one,
  invalidated cuts, connectors/pins and grooves, plus post-cut synchronization
  of related cut objects.

## Deferred

- Texture-displacement paint and UV channels (upstream resets them in
  `reset_extra_facets` and has no Ares analogue on this path).
- Duplicate-connector warning and non-manifold repair dialog (checks after the
  cut, later step).
- Interactive Cut tool state/rendering and Preferences `keep_painting` UI.

## Verification

The `cut-groove` oracle probe is extended to `operation: "plane"`, extracting
`update_object_cut_id` and `synchronize_model_after_cut` verbatim from the
pinned `GLGizmoCut.cpp` via `cut-keep-cut.py` and calling the original
`Cut::perform_with_plane` with `KeepPaint`. Tests compare all four painting
annotations per result triangle and cut identity fields against the probe for
painted single-solid, multi-volume and multi-instance cuts, re-cuts, keep-one,
dowels/connectors and grooves.
