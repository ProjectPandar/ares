# Planar Cut: tilted Square/Frustum and identity-frame Square/Prism Plugs

Ares base: `d11e9b3eaa24e3c8d2ac0086340fe0383fd5f236`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream behavior

`src/libslic3r/Model.hpp:262–329` defines `CutConnector` and its type, style,
and shape attributes. `GLGizmoCut3D::init_connector_shapes`
(`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3771–3785`) includes both Square Plug
styles. `get_connector_mesh` (`GLGizmoCut.cpp:4070–4101`) uses four sectors
for Square. It calls `its_make_frustum(1, 1, 2 * PI / 4)` for the Frustum Plug
and `its_make_cylinder(1, 1, 2 * PI / 4)` for Prism.
`src/libslic3r/TriangleMesh.cpp:936–977,978–1021` uses the same cap and ring
index order for both. The Frustum's top ring has half the bottom radius;
the Prism's rings have equal radius. Neither generator depends on the
frame rotation.

`GLGizmoCut.cpp:3479–3518,4104–4123` aligns the connector to the cut rotation
`R`, shifts its on-plane point by half the nominal depth along `n = R * Z`,
and adds the transformed negative source volume. At zero spin the centered
local mesh uses `T(p − O + n * depth/2) * R * S`, where `p` is the bed-space
on-plane point, `O` the instance offset, and `S` the nominal scale by radius
and depth. With identity `R` the shift is along bed Z, but the request still
uses the frame-bearing path. Do not bake `R` into the local mesh.

`Cut::perform_with_plane` (`src/libslic3r/CutUtils.cpp:316–367`) dispatches
ordered connectors to `process_connector_cut` (`:100–136`). Both Plug copies
keep the local mesh and the lower copy becomes a nominal model part. The
upper stays negative: `:28–57` adds the radial tolerance to both radial
scales and adds the height tolerance plus `0.05 mm` of overlap to the depth.
The upper center moves by `n * (height_tolerance − 0.05 mm)/2`. Neither
operation filters the Plug by frame angle. The Dowel branch (`:137–166`)
is unchanged by this slice.

## Runtime admission and Ares destination

Extend `PlaterSession.cut(object, instance, frame, { connectors })` for the
following two Plug entries, using the existing ordered framed-list
transport and bed-space XYZ centers:

| Newly admitted shape/style | Frame rotation |
|---|---|
| Square/Frustum | Proper non-horizontal frame: a nonzero bed-XY component of the plane normal, as in the existing tilted path |
| Square/Prism | Identity rotation (`[1, 0, 0, 0, 1, 0, 0, 0, 1]` in the existing column-major convention) |

This lifts only the identity-frame portion of the horizontal Square/Prism
restriction in [the previous slice](2026-12-07-planar-cut-tilted-square-plug.md).
Identity constrains the rotation, not the plane origin. Do not admit
Square/Prism on other horizontal rotations, Square/Frustum on horizontal
frames, or Circle/Frustum on any frame. Existing Circle/Prism and tilted
Square/Prism admission, horizontal multi-Snap rejection, and all numeric-Z
forms stay unchanged. Admission is per Plug entry; no singleton restriction
is added. The two singleton witnesses give a direct comparison without
other connector geometry.

- In `crates/ares-core/src/plater/cut/one_sided.rs:196–202`, the current guard
  rejects the tilted Frustum by style and the identity-frame Prism by shape.
  Open those two cases only. Keep all dimension/tolerance, proper-frame,
  finite XYZ, `1e-9 mm` on-plane, and option-exclusion checks. Failed requests
  leave the scene unchanged.
- In `crates/ares-core/src/project/domain/cut/one_sided.rs:15–30`, use the
  existing four-sector profile for both Square styles: top radius `0.5`
  for Frustum and `1.0` for Prism, matching the numeric-Z selection at
  `:33–51` and `square_mesh` in `connector.rs:18–20`. Keep the framed
  component transforms, tolerance handling, encounter order, and atomic
  installation. Opening the Frustum guard without selecting the tapered
  profile would not reproduce Native.
- The framed WASM decoder already carries both fields in
  `crates/ares-wasm/src/plater/transform/cut.rs:26–38,69–97`. No new request
  fields or archive records are needed. This slice specifies runtime
  admission; the separate exported TypeScript `CutOrientedEntry` mismatch
  noted in the premise is not part of this change.

Keep one supported solid and one instance, both halves, default upper Place
on Cut and lower Keep Orientation, bed drop and source plate membership.
Keep the existing complete-family format and ordinal bindings. Further
shapes, styles or frame combinations, spin, GUI placement or collision
checks, changed dimensions or tolerances, alternate keep/placement modes,
multiple solids or instances, recutting, and assembled overlapping slicing
are out of scope.

## Witnesses and controls

Use `tests/parity/planar-cut/cut-frustum.3mf` and frame center
`[135.5, 136, 5]` mm for all rows. Tilted is `+12°` about bed Y. Use zero
spin, Plug radius/depth `1.5/1.5 mm`, and radial/height tolerances
`0.25/0.5 mm`.

| Case | Frame and explicit bed XYZ | Expected base behavior |
|---|---|---|
| Tilted Square/Frustum Plug | Tilted, `[136.75,135,4.734304297912472]` | Native `[2,2]` volumes; Ares rejects at the framed Plug guard. |
| Identity-frame Square/Prism Plug | Identity rotation, `[136.75,135,5]`; use `frame`, not numeric Z | Native `[2,2]` volumes; Ares rejects at the same guard. |
| Tilted Square/Prism Plug control | Same frame, XYZ and dimensions as the tilted Frustum; change style to Prism | Keep the accepted tilted Square Plug witness passing. |
| Tilted Square/Prism Dowel control | Tilted, `[138,138,4.468608595824945]`, radius/per-side depth `0.8/1.0 mm`, tolerances `0.15/0.3 mm` | Native and Ares `[2,2,1]`; keep the two negative clips and nominal upright pin. |

The accepted premise used the pinned `ARES_ORCA_CUT_TILTED_DOWEL_BIN` probe
for `Cut::perform_with_plane`. The two Plug witnesses keep `[normal_part,
negative_part]` above and `[normal_part, normal_part]` below. Their
`Connector-1` meshes have 10 vertices and 16 triangles. The indexed local
mesh SHA-1 is `608b9430de02d8a382443522c59127947fc34cf2` for the Frustum and
`2d94aaaf60b7ba0b872299120c094b9734b4343c` for the Prism. Each Plug family has
one nonzero ID, checksum `2`, connector count `1` and one ordinal-1/type-0
binding on each half with input tolerances. Native readback and each
isolated member stream agree across the official and seeded lanes.

## Verification

- **Failing first:** run the exact Native witness for each new case before
  the Ares assertion in both lanes. Both must fail on unchanged Ares at
  `an oriented cut needs round prismatic plugs`; verify full scene equality
  and byte-identical Save Project output after each rejection. Both tilted
  controls must pass. Missing references or unrelated failures do not count.
- **After implementation:** compare ordered live geometry and first-save
  geometry to Native `objects`, and reopened/resaved geometry to Native
  `reopened_objects`. Compare exact indexed local mesh hashes, volume types
  and names, transforms, placement and plate membership. Verify family ID
  retention, ordinal bindings and tolerances through Native readback and
  Ares reopen/resave, not raw ZIP equality or equality of independently
  allocated IDs.
- Isolate each member before slicing. Compare the Ares-authored project's
  full upper/lower G-code to the corresponding independently Native-authored
  member in both lanes. Slice the Ares saved family with Native as an archive
  check. Use only the established generator/timestamp normalization. Keep
  the existing positive Dowel and tilted Square/Prism controls intact.

Keep the spec-only, failing-tests-only and code-only commits separate. The
PR and Merge Queue CI run the full suite.
