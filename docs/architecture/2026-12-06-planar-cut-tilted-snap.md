# Planar Cut with one tilted round Snap

Ares predecessor: `d94c0293229f43d3bb4425faa7e29da4956d9fd1`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

This slice lifts the single tilted Snap deferral from the
[ordered tilted connector list](2026-12-06-planar-cut-tilted-connector-list.md).
It ports only the Snap case of `Cut::perform_with_plane` in
`src/libslic3r/CutUtils.cpp:344–367`, where unprocessed connector volumes are
dispatched in source order using the same cut matrix as the solid split.

- **Snap source volume.** `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2468–2473`
  fixes the connector shape to Circle. At `:4092–4093`, `get_connector_mesh`
  calls `its_make_snap(1.0, 1.0, m_snap_space_proportion,
  m_snap_bulge_proportion)`. `GLGizmoCut.hpp:146–147` sets the defaults to bulge
  `0.15f` and space `0.3f`. `src/libslic3r/TriangleMesh.cpp:1237–1356` builds
  the two jaws using the gap and tapered, bulged profile. `GLGizmoCut.cpp:3485–3497`
  sets the plane rotation and translates the nominal center by half the depth
  along the cut normal. At `:4111–4121`, `apply_cut_connectors` materializes
  the mesh with translation, plane rotation, local Z rotation and scale, and
  attaches the connector kind and tolerances. This slice uses zero local spin.
- **Upper hole.** `src/libslic3r/CutUtils.cpp:111–128` builds a unit cylinder
  with `its_make_cylinder(1.0, 1.0, PI / 180.)` at `:115`. The last argument is
  the angular step; `src/libslic3r/TriangleMesh.cpp:936–940` computes
  `ceil(2 * PI / fa)` (360 segments). The upper volume is a `NEGATIVE_VOLUME`
  with the connector's transform, name and cut info. The code applies
  `volume_matrix`, then `apply_tolerance`.
- **Tolerance and lower peg.** `src/libslic3r/CutUtils.cpp:28–56` adds radial
  tolerance to the hole's X and Y scale, and height tolerance plus
  `CONNECTOR_HOLE_OVERLAP` to its Z scale. For Snap and Plug it translates the
  hole by half of `(height_tolerance - CONNECTOR_HOLE_OVERLAP)` along the
  connector's rotated Z axis. `src/libslic3r/CutUtils.hpp:16` sets the overlap
  to `0.05 mm`. `CutUtils.cpp:130–135` copies the authored Snap mesh and nominal
  transform into the lower half as a `MODEL_PART`, without hole tolerance.

The GUI is a reference for constructing the connector volume, not a UI port.

## Ares boundary

Accept a singleton `snap` entry on the existing frame-scoped `PlaterSession.cut`
connector list. The entry takes an on-plane bed XYZ center and the existing
`radius`, `depth`, `radiusTolerance` and `heightTolerance` fields. Shape and
proportions are fixed; there is no dedicated framed `snap` option. Keep the
numeric-Z forms and their XY centers unchanged. Keep the list's mutual
exclusion with dedicated connector fields, keep flags, placement and
`keepAsParts`. The already supported oriented Plug/Dowel lists are unchanged.

Extend `CutSnap` in `crates/ares-core/src/plater/cut/one_sided.rs` with a center
type defaulting to XY, and extend `CutOrientedConnector` in
`crates/ares-core/src/plater/cut.rs` with the XYZ Snap variant. Replace the
blanket rejection in `crates/ares-wasm/src/plater/transform/cut.rs:63` with
framed Snap center decoding and handoff through `cut_with_oriented_connectors`.
Require XYZ for framed Snap and exactly one entry in any framed list containing
Snap; reject a mixed or multiple-Snap list even if its centers and dimensions
are valid. Apply the same check to direct Rust callers. Use the existing finite
center, positive radius/depth, nonnegative tolerance and `1e-9 mm` signed
plane-distance validation. Validation failures must not change the scene.
Expose the singleton XYZ form via `web/packages/ares-wasm-js/src/protocol.ts`
and `web/packages/ares-wasm-js/src/publicExports.ts` without a second transport.

In `crates/ares-core/src/project/domain/cut/oriented.rs`, dispatch Snap in the
existing oriented list pass. In `crates/ares-core/src/project/domain/cut/one_sided.rs`,
reuse the horizontal Snap's round hole and the centered jaws built by
`snap_mesh` in `crates/ares-core/src/project/domain/cut/snap.rs`. Reuse Plug's
`one_sided_volumes` frame path: rotate each mesh once and use the frame normal
for both the depth shift and the hole tolerance shift. Preserve connector
metadata, naming and atomic installation. Output upper then lower, with the
cut solid before the connector in each half. Snap makes no detached pin.

## Verification

First obtain a pinned Native `Cut::perform_with_plane` witness on
`tests/parity/planar-cut/cut-frustum.3mf`: one solid and one instance, both
halves kept, center `[135.5, 136, 5]`, and `+12°` about bed Y. Use the Snap
center `[136.75, 135, 4.734304297912472]`, radius and depth `1.5 mm`, radius
tolerance `0.25 mm`, and height tolerance `0.5 mm`. Run a horizontal Snap
control with the same dimensions to distinguish mesh construction from
placement. The expected topology is two objects, four volumes, no pin; the
Native receipt supplies the actual geometry and transforms.

In the public packages test, compare ordered object/volume names, types,
mesh fingerprints, transforms, placed bounds and plate membership against
Native. Compare the saved and reopened family and its connector records, and
slice the two isolated halves against official and seeded Native using the
existing normalization only. Check that wrong-arity and off-plane centers,
and well-formed mixed and multiple-Snap framed lists, are rejected without
scene mutation. Retain existing horizontal Snap and tilted Plug/Dowel controls.

Deferred: mixed and multiple tilted Snap connectors, nondefault bulge or space
proportions, local Z spin, other shapes, GUI authoring, collision checks,
alternate placement/keep modes, and slicing the overlapping assembly as one.
