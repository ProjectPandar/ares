# Planar Cut with a single tilted Dowel

Ares base: `db8c678796e5c5cb1ff37e8df644b4f8adcf63ea`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Orca behavior

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2459–2474,3694–3752,3880–3897`
  selects the square prismatic Dowel and records the on-plane hit relative to
  the instance. Let `C` be the plane center, `R` its rotation, `p` the hit in
  bed space, and `O` the instance offset. `GLGizmoCut.cpp:3479–3518,4070–4123`
  cuts in the frame `F = T(C − O) * R` and transforms the centered square unit
  prism by `T(p − O) * R * S` at zero spin. `S` scales by
  `(radius, radius, 2 * depthPerSide)`. Unlike Plug, Dowel does not shift the
  connector center along the plane normal. The prism uses the four-sector
  cylinder from `src/libslic3r/TriangleMesh.cpp:936–977`.
- `src/libslic3r/CutUtils.cpp:28–50,100–111,137–166` copies the pin before
  applying tolerance to the hole source. The pin keeps its nominal scale and
  component XY offset; clear its rotation and component Z offset. The hole
  source keeps its center and orientation, adds `radiusTolerance` to each
  radial scale, and adds `heightTolerance` once to the total height. Transform
  the widened tool to cut coordinates with `F⁻¹`, without applying the instance
  linear transform again. Retain the upper cut at `−0.05 mm` and lower cut at
  `+0.05 mm` in those coordinates. Transform each hole back with `F` before
  centering it as a negative volume (`CutUtils.cpp:59–98,154–166`).
- `GLGizmoCut.cpp:3521–3539,3612–3637` retains both halves and counts the
  detached pin in the same cut family. `CutUtils.cpp:217–289,396–408` places
  the upper half on the cut (`R⁻¹`), keeps the lower orientation, and appends
  the straight pin with identity instance rotation. Drop each result based on
  its positive volumes, not the hole cutting tools
  (`src/slic3r/GUI/Plater.cpp:10390,19480–19508`; `src/libslic3r/Model.cpp:1632–1671,1896–1918`).

## Public boundary

Use the existing frame-bearing connector list, as for the tilted Plug:

```ts
await session.cut(object, instance, frame, {
  connectors: [{
    kind: "dowel",
    value: {
      center: [x, y, z],
      radius,
      depthPerSide,
      radiusTolerance,
      heightTolerance,
    },
  }],
});
```

Include exactly one zero-spin square prismatic Dowel on a fresh cut through
one solid volume with one instance. `center` is a finite bed-space point **on
the plane**. Use the existing frame and Dowel size checks and reject a point
whose signed distance from the plane exceeds `1e-9 mm` in magnitude, as for
the tilted Plug. Do not infer Z or project the supplied point onto the plane.
Numeric-Z Dowel requests retain their `[x, y]` centers and existing forms.
Reject invalid framed requests without changing the scene.

Require two nonempty halves. Replace the source only after all three results
are ready. Preserve source plate membership and instance XY. Return upper,
lower, pin in that order, one instance each. Both halves retain the source
name and have a solid first and `Connector-1_A`/`Connector-1_B` negative second.
The pin is a single positive `Connector-1` volume on
`<source name>-Dowel-Connector-1`.

Reuse the horizontal Dowel's complete-family save and reopen behavior. In
build order the part subtypes are `[normal_part, negative_part]`,
`[normal_part, negative_part]`, and `[normal_part]`. All three share a nonzero
cut ID with `check_sum=3` and `connectors_cnt=1`. Dowel bindings refer to
zero-based volume ordinals `1/1/0` and carry `type=1` and the authored radial
and height tolerances, including on the untoleranced pin. No new archive
fields (`src/libslic3r/Format/bbs_3mf.cpp:2317–2334,2718–2773,7883–7944`).

Defer dedicated framed Dowel fields, multiple or mixed framed connectors,
tilted Snap, other profiles or spin, alternate placements and keep flags,
`keepAsParts`, re-cut, interactive placement and collision checks, painting,
contour and groove cuts, standalone negative-volume export, and CLI Cut
authoring. Slicing the full overlapping family together is not a parity claim.

## Ares destination

- Extend the frame-scoped list in `web/packages/ares-wasm-js/src/{protocol.ts,publicExports.ts}`.
  Keep the `PlaterSession.cut` transport in `platerEdit.ts` and extend list
  decoding and dispatch in `crates/ares-wasm/src/plater/transform.rs:42–55,81–109,290–356`.
  Do not widen the dedicated numeric-Z connector fields.
- Validate the frame and on-plane point at `crates/ares-core/src/plater/cut.rs`,
  reusing the oriented Cut boundary and atomic installation. The existing point
  check is in `crates/ares-core/src/plater/cut/one_sided.rs:80–111`. In
  `crates/ares-core/src/project/domain/cut.rs:81–133,193–279,331–343`, reuse the
  solid splitter, return order, and frame placement. Replace the assumption
  in `project/domain/cut/dowel.rs:15–93` that the cut and instance coordinates
  differ only in Z for this Dowel; reuse the square prism in `cut/connector.rs`
  and the Dowel clip and pin branch rather than implementing them as Plug copies.
- Reuse `project/domain/cut.rs:20–47` and `project/cut_information.rs` for
  family identity and ordinal bindings. The existing project writer and
  reader keep the typed volumes and records without baking the holes into the
  solids or changing the scene on save.

## Public verification

Use Web Playwright `packages` E2E and the pinned `Cut::perform_with_plane`
probe at `$COORD_DIR/gcroots/cut-plane-tilted-dowel-premise-40ecc66f7/bin/cut-plane`.
Use `tests/parity/planar-cut/cut-frustum.3mf` in both independent authoring
paths: plane center `[135.5, 136, 5]`, column-major rotation for `+12°` about
bed Y, Dowel point `[136.75, 135, 4.734304297912472]`, radius/depth per side
`1.5/1.5 mm`, and radial/height tolerances `0.25/0.5 mm`. The Native witness
produces distinct closed holes of half-width `1.75 mm` with normal spans
`[−0.05, 1.75]` and `[−1.75, 0.05]` relative to the point, and a nominal pin
with bed Z `[0, 3]`. Compare to the live probe output, not hard-coded meshes.

1. In each Native lane (official and seed 0), author from the fixture with the
   probe; in the browser, author from the same fixture through
   `PlaterSession.cut`. Compare ordered objects, volume types and names, plate
   membership, transforms and placed bounds with the existing comparison.
   Compare the ordered live local vertices' `f32` bits and triangle indices
   against the probe mesh fingerprints for the pinned fixture. These are live
   local meshes, not transformed world coordinates or reserialized vertices.
2. Save the Ares family without changing the scene. Compare part subtypes,
   placement and family bindings in model order with the Native-authored
   archive. Reopen the Ares archive in the browser and in the corresponding
   Native CLI lane; verify typed geometry and retained bindings. Resave in
   Ares and check that its own cut ID persists; do not compare the numeric
   ID across independently authored projects. Compare reopened geometry to
   Native readback, not to the live local coordinates: the reader can recenter
   volumes and fold the sole pin volume's offset into its instance
   (`bbs_3mf.cpp:2337–2358,5320–5368`). Do not compare whole archive bytes.
3. For each upper/lower/pin member, reopen the **Ares-authored** save in a
   fresh browser session, delete the other two members without moving the
   retained member, and slice plate 1. Independently slice the matching
   single member of the **Native-authored** save in each lane by skipping the
   other two identify IDs. Compare complete G-code byte-for-byte using only
   the generator/timestamp normalization in `web/e2e/orcaGcode.ts`. Do not
   substitute Ares slicing a Native-authored project for the authoring check.
4. Retain the horizontal Dowel, plain tilted cut and tilted Plug controls.
   Keep tilted Snap and dedicated framed Dowel rejected. The existing framed
   list Dowel rejection still applies to its legacy XY center, not the new
   XYZ form; check that it and an off-plane XYZ request leave the scene unchanged.

Run the authored tests on the base first. The Native probe, CLI slices, and
unchanged controls must execute successfully; the new authored cases must fail
at the public Cut call before saving. A missing Native lane is not a pass.
