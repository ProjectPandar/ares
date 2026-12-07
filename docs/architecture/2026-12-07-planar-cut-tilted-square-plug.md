# Planar Cut with a square prismatic Plug on a tilted frame

Ares base: `4eba29b0b47e7a11a09a5dcfa3c5ff2b9f6534c9`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream behavior

`src/libslic3r/Model.hpp:262–329` defines `CutConnector` and its
`CutConnectorAttributes`: for this case the type, style and shape are `Plug`,
`Prism` and `Square`. `GLGizmoCut3D::get_connector_mesh`
(`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:4070–4101`) maps Square to four sectors
and Prism to `its_make_cylinder(1.0, 1.0, 2 * PI / 4)`.
`src/libslic3r/TriangleMesh.cpp:936–977` builds two cap centers and four pairs
of ring vertices, with 16 indexed triangles in the original winding and
order. The square profile is measured by its circumradius, not by a side
length. The generator does not depend on the cut frame.

Let `R` be the cut-frame rotation, `n = R * Z` its normal, `p` the on-plane
bed-space connector center, and `O` the instance offset. The manual authoring
path (`GLGizmoCut.cpp:3479–3518,3694–3751,3880–3904,4104–4123`) uses
`T(plane_center − O) * R` for the cut and places the centered, zero-spin Plug
with `T(p − O + n * depth/2) * R * S`, where `S` scales by
`(radius, radius, depth)`. Keep `R` in the component transform; do not bake it
into the local mesh or apply the instance linear transform a second time.

`Cut::perform_with_plane` (`src/libslic3r/CutUtils.cpp:316–367`) dispatches the
Plug with the same frame as the other volumes. `process_connector_cut`
(`:100–136`) copies its mesh verbatim into both halves. Only the upper copy
remains a negative volume and receives `apply_tolerance` (`:28–57`): add the
radial tolerance to both radial scales, add height tolerance plus `0.05 mm`
overlap to its depth, and move its center by
`n * (height_tolerance − 0.05 mm)/2`. The lower copy is a model part with the
nominal transform. There is no Plug shape restriction based on frame angle.

## Public contract and Ares destination

The existing `PlaterSession.cut(object, instance, frame, { connectors })`
accepts a Plug entry with `shape: "square"`, `style: "prism"` and a bed-space
XYZ center on a proper **non-horizontal** frame. Admission is per entry, as
in the [ordered tilted connector list](2026-12-07-planar-cut-tilted-ordered-connectors.md);
the single-Plug witness below does not impose a singleton restriction. Keep
the current frame classification (nonzero plane-normal XY component), frame
validation, finite XYZ and size checks, `1e-9 mm` on-plane tolerance, and
option exclusions. A rejected request must leave the scene unchanged.

- `web/packages/ares-wasm-js/src/publicExports.ts:37` already exposes Square
  and Prism, and `crates/ares-wasm/src/plater/transform/cut.rs:26–38,69–97`
  preserves both on framed decode. No transport or API changes.
- Open the Circle-only guard in `validate_oriented_plug`
  (`crates/ares-core/src/plater/cut/one_sided.rs:196–202`) for Square/Prism
  entries on tilted frames. Keep Circle/Prism admission, reject Square/Prism
  on horizontal frames (including identity) as before, and keep unsupported
  style rejection. Do not change numeric-Z Square Plug behavior or the
  horizontal multi-Snap restriction.
- In `oriented_plug_volumes`
  (`crates/ares-core/src/project/domain/cut/one_sided.rs:15–28`), select the
  existing `square_mesh(1.0)` profile (`connector.rs:18–20`) used by the
  numeric-Z Square/Prism path (`one_sided.rs:30–49`), rather than the
  hard-coded round profile. Reuse the existing oriented one-sided transform
  and tolerance path. The same local square mesh serves hole and peg; their
  scales and centers differ. Keep encounter order, atomic installation, and
  complete-family handling unchanged.

The cut still takes one supported solid and one instance. Retain both
halves, with upper Place on Cut and lower Keep Orientation, final bed drop
and source plate membership. For the single-Plug witness, each half has one
instance, the cut solid, then `Connector-1`; no detached pin. The halves have
one shared nonzero cut ID, checksum `2`, connector count `1`, and one binding
each at volume ordinal `1` with Plug type `0` and the input tolerances.
Preserve each archive's own ID across reopen/resave. No new shape field or
other archive format change.

Deferred: Triangle or Hexagon, tilted Frustum, other Snap or Dowel variants,
nonzero spin, adjusted dimension/tolerance rules, GUI authoring/collision
checks, alternate placement or keep modes, multiple solids or instances,
recutting, and slicing the two overlapping halves together.

## Witness and controls

Start each case from `tests/parity/planar-cut/cut-frustum.3mf`. For all three
cases use radius/depth `1.5/1.5 mm` and radial/height tolerance `0.25/0.5 mm`.
For the tilted cases use frame center `[135.5, 136, 5]` mm and `+12°` about
bed Y (the existing column-major frame convention). Place the Plug at
`[136.75, 135, 4.734304297912472]` mm, where `z = 5 − 1.25 * tan(12°)`.

| Case | Public request | Baseline outcome |
|---|---|---|
| Tilted Square/Prism witness | Frame and one Square/Prism entry in `connectors` | Pinned Native accepts in both lanes; Ares rejects at `an oriented cut needs round prismatic plugs`. |
| Tilted Circle/Prism control | Same frame and entry, changing only shape to Circle | Preserve the tilted round Plug parity test in `web/e2e/planarCutTiltedPlug.spec.ts`; live and first-save geometry matched Native in both premise lanes. |
| Horizontal Square/Prism control | Existing numeric `z = 5` and `plug` with XY `[136.75, 135]` | Preserve the passing horizontal Square/Prism authoring and archive test in `web/e2e/planarCutPlugSave.spec.ts`. |

The pinned headless tilted probe (`ARES_ORCA_CUT_TILTED_DOWEL_BIN`,
`Cut::perform_with_plane`) authors the Plug with the upstream Square/Prism
attributes and lifts the fixture XY to the same plane. Both Native lanes
produce the upper/lower pair with volume counts `[2, 2]`, upper part subtypes
`[normal_part, negative_part]`, and lower `[normal_part, normal_part]`.
Both square copies have 10 local vertices, 16 triangles, and indexed mesh
SHA-1 `2d94aaaf60b7ba0b872299120c094b9734b4343c`. Native readback retains
the bindings and tolerances. Each isolated square half matches across Native
lanes and differs from its corresponding round control stream.

## Verification

- **Failing first:** on unchanged production code, reproduce the accepted
  Native witness in both lanes before the public Ares assertion. The new
  tilted Square case must fail at the framed Plug guard and verify full
  scene equality and byte-identical Save Project output after rejection.
  Both controls must pass; missing references, skips and unrelated failures
  are not evidence.
- **After implementation:** compare the Ares-authored live scene and first
  save to that case's Native `objects`; compare reopen and resave geometry
  to `reopened_objects`. Check ordered names, volume types, transforms,
  placement, plate membership and exact indexed mesh hashes using the
  existing oracle. Check the shared archive ID and bindings, tolerances and
  order through both Native readbacks and Ares reopen/resave. Do not compare
  independently allocated IDs or raw ZIP bytes between implementations.
- Reopen the Ares-authored family and slice one half at a time, removing the
  other object. Compare each full ordered G-code stream to its independently
  Native-authored member in both official and seeded lanes. Also check that
  Native slices of the Ares saved family match the Native-authored member.
  Only the established generator/timestamp normalization is allowed.

Keep the spec-only, failing-tests-only and code-only commits separate. The
PR and Merge Queue CI run the full suite.
