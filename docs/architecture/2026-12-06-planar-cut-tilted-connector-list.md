# Planar Cut with an ordered tilted connector list

Ares base: `cc49d222b56865523655d3e2c092539979c12f52`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Port boundary

This slice ports the connector portion of OrcaSlicer's
`src/libslic3r/CutUtils.cpp:100–166` and `:316–367`. `process_connector_cut`
handles one connector volume according to its type, while
`Cut::perform_with_plane` walks every source volume once and dispatches every
unprocessed connector through that function using the same cut matrix. The
solid split, connector order, upper/lower result order, Dowel pin creation and
existing family metadata remain the existing Ares behavior; the new boundary
is the oriented list that supplies those connector volumes.

The GUI is input-producer reference only. In
`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3479–3518`, each connector receives the
plane rotation, a prismatic Dowel doubles its height, and every one-sided
connector shifts half its height along the cut normal. At `:4104–4126`, the
GUI materializes every connector in input order with its type, tolerances and
plane-aligned transform. This slice ports those rules for the public packages
API, not the GUI.

## Public boundary

Generalize the existing frame-scoped connector result from one entry to one
ordered list:

```ts
await session.cut(object, instance, frame, {
  connectors: [
    {
      kind: "dowel",
      value: {
        center: [x1, y1, z1],
        radius,
        depthPerSide,
        radiusTolerance,
        heightTolerance,
      },
    },
    {
      kind: "plug",
      value: {
        center: [x2, y2, z2],
        style: "prism",
        shape: "circle",
        radius,
        depth,
        radiusTolerance,
        heightTolerance,
      },
    },
  ],
});
```

The frame-scoped list is nonempty, ordered, and contains exactly the two
entries in this slice: a square prismatic Dowel followed by a round prismatic
Plug. Each XYZ center is finite and lies on the supplied frame within the
existing `1e-9 mm` signed-distance tolerance. The public request keeps the
existing mutual exclusions: no dedicated connector field, keep flags,
explicit placement, or `keepAsParts` may be combined with the list.

Replace, rather than preserve, the single-entry oriented forms. In the Rust
core, replace `CutConnectors::OrientedPlug` and
`CutConnectors::OrientedDowel` with one ordered oriented connector collection
whose entries carry the 3D center and retain their connector kind and
parameters. In `web/packages/ares-wasm-js/src/protocol.ts`, replace
`readonly [CutOrientedEntry]` with the ordered oriented-list form. Update
`publicExports.ts` so the oriented list is represented by the same tagged
connector vocabulary; do not retain a separate single-entry transport or
branch. The horizontal list remains a separate numeric-Z form with its
existing two-dimensional centers.

For each entry, apply the shared frame transform exactly once. A prismatic
Dowel is centered on the plane and has its height doubled before its centered
unit prism is scaled. A one-sided Plug is shifted by half its depth along the
plane normal before its centered unit mesh is scaled. The cut matrix is the
plane-center translation followed by the plane rotation. Preserve input order
when creating connector volumes and preserve the existing output order: upper
half, lower half, then detached Dowel pins in Dowel encounter order. Dowel
holes receive the existing cut-frame overlap/tolerance treatment; one-sided
upper holes receive the existing one-sided tolerance treatment, while lower
positive connector volumes retain nominal geometry.

A failed validation or unsupported request leaves the scene unchanged. There
is no parallel legacy oriented path: all oriented connector requests use the
ordered-list dispatch, including the one-entry case after this slice.

## Included and deferred behavior

Included:

- One solid and one instance cut on a non-horizontal frame.
- One ordered square prismatic Dowel followed by one round prismatic Plug.
- Plane-aligned XYZ centers, finite dimensions, tolerances, transforms and
  result ordering.
- Existing family save, reopen, resave, Native readback and isolated-member
  slicing behavior for the resulting two halves and Dowel pin.
- Existing horizontal connector behavior and existing single tilted Plug and
  Dowel controls as compatibility cases.

Deferred:

- Tilted Snap connectors.
- Three or more tilted connectors.
- Other mixed tilted combinations, including Plug+Dowel reverse order and
  Plug+Snap or Dowel+Snap.
- Per-connector local Z angle/spin.
- Multiple solids or instances, interactive connector placement, collision
  checks, toolbar/gizmo integration, alternate placement or keep flags,
  contour/groove cuts, re-cutting and whole-family overlapping slicing.

The reverse-order Plug-then-Dowel case is explicitly deferred. It needs its
own Native receipt and remains a follow-up ordering case; this slice proves
only the Dowel-then-Plug order and does not claim reverse-order parity.

## Ares destination

- Replace the oriented variants in
  `crates/ares-core/src/plater/cut.rs` and the frame connector path in
  `crates/ares-core/src/plater/cut/one_sided.rs` with one ordered oriented
  dispatch. Reuse the existing frame validation, splitter, materializers and
  atomic installation.
- Extend the frame-scoped decode in
  `crates/ares-wasm/src/plater/transform.rs` and the public package request and
  exported types in `web/packages/ares-wasm-js/src/protocol.ts` and
  `publicExports.ts`.
- Keep the horizontal numeric-Z list and all dedicated numeric-Z adapters
  unchanged. Do not add a second browser operation or a compatibility shim for
  the old single-entry oriented transport.

## Public verification

Use the pinned `Cut::perform_with_plane` probe and
`tests/parity/planar-cut/cut-frustum.3mf` with plane center `[135.5, 136, 5]`
and a `+12°` bed-Y rotation. Use the Dowel center
`[136.75, 135, 4.734304297912472]` and Plug center
`[134.75, 137, 5.159417421252517]`; the centers are on the same plane.
Use Dowel radius/depth-per-side `1.5/1.5`, Plug radius/depth `1.2/1.5`, and
Dowel tolerances `0.25/0.5` and Plug tolerances `0.2/0.4` mm.

The Native receipt must report `Cut::perform_with_plane`, three objects and
seven volumes: upper half, lower half and one Dowel pin object. Compare the
ordered live scene and the saved/reopened scene by object and volume names,
types, transforms, placed bounds, mesh fingerprints, plate membership and
family bindings. Compare isolated upper, lower and pin slices against both
Native lanes using only the existing generator/timestamp normalization.

The public packages E2E must exercise `PlaterSession.cut` with the oriented
list, prove that the live result matches the Native receipt, save and reopen
without scene mutation, and verify the existing invalid/off-plane controls.
The test must keep the ordered Dowel-then-Plug sequence explicit; it must not
sort entries or compare only aggregate counts. The new test is a behavior test
for the public API and Native output, not an internal implementation snapshot.
