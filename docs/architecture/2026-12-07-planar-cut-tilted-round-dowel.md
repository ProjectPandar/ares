# Planar Cut with a tilted round Dowel

Ares base: `c302fcff08d8a4f77ed739d980d82f4edd61446b`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
This extends the [tilted square Dowel](2026-12-05-planar-cut-tilted-dowel.md)
with the round prismatic profile.

## Orca mesh and cut

- `src/libslic3r/Model.hpp:262–337` defines `CutConnectorAttributes` (type,
  style, shape) and stores them on `CutConnector`. In
  `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2453–2493,3771–3787`, Dowel selects
  Prism without disabling the shape control. The registered Dowel Prism
  profiles include Circle and Square.
- `GLGizmoCut3D::get_connector_mesh` (`GLGizmoCut.cpp:4070–4101`) selects 360
  sectors for Circle and four for Square. For Prism it calls
  `its_make_cylinder(1.0, 1.0, 2 * PI / sectorCount)`. The implementation
  (`src/libslic3r/TriangleMesh.cpp:936–977`) adds two cap centers and two ring
  vertices per sector, and emits four triangles per sector. The uncut round
  pin therefore has 722 vertices and 1,440 triangles; the square pin has
  10 vertices and 16 triangles. The sector order and cap indexing belong to
  the upstream cylinder mesh, not the cut frame.
- `GLGizmoCut3D::apply_connectors_in_model` (`GLGizmoCut.cpp:3479–3500`)
  doubles the per-side depth and leaves the Dowel centered on the plane.
  `apply_cut_connectors` (`:4104–4126`) adds the generated negative volume and
  aligns it with the cut frame. The model's mesh overload centers the unit
  mesh on creation (`src/libslic3r/Model.cpp:1402–1413,2793–2809`). The
  nominal scale is `(radius, radius, 2 * depthPerSide)`.
- `Cut::perform_with_plane` (`src/libslic3r/CutUtils.cpp:316–367,396–408`)
  dispatches the authored connector volume and appends the resulting pin.
  `process_connector_cut` (`:137–166`) does not choose a profile: it clones
  the supplied mesh for the positive pin, clears the pin's rotation and
  component Z offset, then widens the original tool and splits it into two
  negative volumes. `apply_tolerance` (`:28–57`) adds radial tolerance to
  both radial scales and height tolerance once to the total height without
  moving the Dowel center. The two hole clips use `−0.05 mm` and `+0.05 mm`
  cut-space planes respectively so each hole breaks through its cut face
  (`src/libslic3r/CutUtils.hpp:16`).

## Ares interface

Admit a single, zero-spin round Prism Dowel through the current framed
connector list on a fresh cut through one solid volume and one instance:

```ts
await session.cut(object, instance, frame, {
  connectors: [{
    kind: "dowel",
    value: { center: [x, y, z], shape: "circle", radius, depthPerSide, radiusTolerance, heightTolerance },
  }],
});
```

Use `shape: "circle"` to select the circular prism in this request. An
omitted shape retains the existing square prism, including all existing
numeric-Z requests. Do not add a style field, a new cut method, or an archive
field. Keep the validated frame and finite on-plane XYZ center, positive
radius and depth, nonnegative finite tolerances, and existing transactional
cut behavior.

- `crates/ares-core/src/plater/cut/dowel.rs:5–13` defines `CutDowel` without
  `shape` and denies unknown fields. Deserialization of the framed list in
  `crates/ares-wasm/src/plater/transform/cut.rs:17–22,43–56,69–96,126–143`
  therefore rejects `shape: "circle"` before cut validation or scene
  mutation. This is an input-schema restriction, not a frame-angle check.
  Carry the profile through the framed Dowel entry and expose it in the
  corresponding TypeScript declaration in
  `web/packages/ares-wasm-js/src/publicExports.ts:21–51`. Keep the existing
  `PlaterSession.cut` transport and unrelated connector options unchanged.
- `crates/ares-core/src/project/domain/cut/oriented.rs:50–67` passes the
  framed Dowel to `dowel_volumes` in `cut/dowel.rs:33–92`, which currently
  assumes `square_mesh(1.0)` for both holes and the pin. Replace that fixed
  profile with the upstream sector choice using the existing
  `radial_mesh` cylinder factory (`cut/connector.rs:21–55`). Reuse the
  existing Dowel transforms, clipping, tolerance, and pin construction.
  The square-only profile is the temporary restriction at this seam; the
  slice does not introduce a second cut implementation.
- Retain upper, lower, pin order and the existing placement and cut-family
  save/reopen behavior. The two halves have a normal part followed by a
  negative connector; the pin has one normal part. The connector's shape
  is carried by its mesh, not by cut-family metadata. Keep the common cut
  ID, checksum `3`, connector count `1`, Dowel binding ordinals `1/1/0`, and
  input tolerances (`src/libslic3r/Format/bbs_3mf.cpp:7883–7944`).

Defer other Dowel profiles, local spin, shape selection in numeric-Z or
separate Dowel options, new mixed or multiple round Dowel behavior, and
interactive placement or collision checks. Existing square, Plug, and Snap
requests retain their behavior.

## Public verification

Use `tests/parity/planar-cut/cut-frustum.3mf` and the pinned
`ARES_ORCA_CUT_TILTED_DOWEL_BIN` probe for independent Native authoring in
both official and seeded lanes. Use frame center `[135.5, 136, 5]` mm,
rotation of `+12°` around bed Y, and on-plane connector center
`[136.75, 135, 4.734304297912472]` mm. Use radius and depth per side of
`1.5 mm` each, radius tolerance `0.25 mm`, height tolerance `0.5 mm`, and
zero local spin. Compare the explicit Circle request with the existing
Square control at the same pose with `shape` omitted in Ares.

1. Author both profiles with Native before testing the browser requests.
   Both yield three objects with `[2, 2, 1]` volumes in both lanes. The
   round holes have 2,158 triangles each and the round pin has 1,440;
   Square has 22, 22, and 16. These counts explain the witness but do not
   replace comparison with the live reference. On the base, the round
   request fails at decoding and leaves the scene and saved bytes
   unchanged. The square request passes and produces the square profile.
2. Compare the successful browser cut through the public session to the
   independently authored Native result: ordered volume roles, names,
   local indexed meshes, transforms and placement. Save, reopen, and
   compare geometry and bindings in build order using the matching Native
   readback stage. Check that each archive retains its own cut ID, not that
   numeric IDs allocated independently match.
3. Reopen the Ares-authored save and slice the upper, lower, and pin
   separately by removing the other objects without moving the retained
   member. In each Native lane, slice the matching isolated member of the
   Native-authored save. Compare complete G-code with only the existing
   generator and timestamp normalization (`web/e2e/orcaGcode.ts`). The
   square control must remain byte-identical to Native. On the base there
   is no Ares round G-code because the request is rejected before cutting.
