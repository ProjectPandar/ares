# Belt adaptive and support cubic octree frame

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.

## Upstream boundary

- `PrintObject.cpp:1169-1257` (`prepare_adaptive_infill_data`) builds the
  AdaptiveCubic and SupportCubic octrees from `model_object()->raw_indexed_triangle_set()`.
  It rotates the mesh with `to_octree * object_trafo`, where
  `object_trafo = this->trafo_sliced()` and `object_trafo.translation().z() +=
  m_belt_global_z_offset` (`PrintObject.cpp:1191-1196`).
- `PrintObjectSlice.cpp:1729-1744` defines `trafo_sliced()` as
  `trafo_centered()` passed through
  `BeltSliceStrategy::apply_preslice_transforms` (`BeltSliceStrategy.cpp:12-81`):
  the belt forward rotation followed by the per-object floor lift.
- `PrintObjectSlice.cpp:995-1048` computes the belt global Z correction from
  the clamped lift, the centering correction under the forward transform, and
  the bed-position correction, then adds it to every `Layer::print_z`. The
  same correction is `m_belt_global_z_offset`, so adaptive overhang triangles
  are placed at `Layer::bottom_z()` (`PrintObject.cpp:1209`, `Layer.hpp:152`)
  in the shifted print-Z frame, while the model mesh enters the octree frame
  from `trafo_sliced()` plus that same Z correction (`PrintObject.cpp:1195-1196`).
- `PrintObject.cpp:1133-1166` (`split_mesh_by_body`) and
  `PrintObject.cpp:1219-1256` split the already transformed mesh into
  separated bodies for per-body octrees; overhang triangles are assigned to
  bodies from the shifted `Layer::bottom_z()` values.

## Ares destination boundary

- `crates/ares-core/src/project_slice/fill_entities/adaptive.rs`
  (`centered_transform`, `build_object_octree`, `object_input`)
- `crates/ares-core/src/project_slice/fill_entities/adaptive/body_mesh.rs`
  (`Mesh::rotated`)
- `crates/ares-core/src/project_slice/fill_entities/adaptive/body_trees.rs`
  (`prepare`, `build_tree`)
- `crates/ares-core/src/project_slice/fill_entities/adaptive/preparation.rs`
  (`prepare_single_body`, overhang `bottom_z`)
- `crates/ares-core/src/project_slice/centering.rs` (`sliced_frame`)

## Included behaviour

- The adaptive octree mesh transform uses the same slice frame as
  `raw_intersections` and `support_material/facet_projection`: for a belt
  object it is `BeltSlice::centered_transform` (forward rotation plus floor
  lift); for a planar object it remains the centered group transform.
- On a belt object the transform translation receives the object's
  `BeltSlice::print_z_offset`, matching `object_trafo.translation().z() +=
  m_belt_global_z_offset`. Overhang triangles already use the shifted
  `layer.print_z - layer.height`, so both octree inputs and `FillAdaptive`
  queries share the shifted frame.
- The same transform feeds `split_mesh_by_body` and the single-body octree
  path, so one-part, two-part, modifier-spacing, rotated, and scaled copies
  use the upstream frame.
- Non-belt output remains byte-identical: `print_z_offset` is only present on
  belt slices and is zero when the belt correction is zero.

## Deferred

- No changes to octree construction, cell selection, filler geometry,
  overhang triangulation, per-region spacing, or body splitting rules.
- No changes to non-belt infill or support geometry.

## Failure modes

- Building the octree from the unrotated, unshifted centered transform gives
  a different adaptive lattice and different sparse-infill feed rates on belt
  printers even when every other feature matches.
- Applying the belt rotation without the per-object floor lift or without
  `print_z_offset` leaves the mesh and `Layer::bottom_z()` overhang planes in
  different Z frames.
- Adding `print_z_offset` to only the single-body path, or only to body
  splitting, makes one-part and two-part/multi-body objects diverge from each
  other and from Native.
- Adding the offset to the planar path changes non-belt output.
