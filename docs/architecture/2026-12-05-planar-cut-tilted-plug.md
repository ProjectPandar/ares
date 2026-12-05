# Planar Cut with a single tilted Plug

Ares base: `86af65188470ba1597249dcba7280c7c9d9011dc`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Orca behavior

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3694–3751,3880–3904` obtains a point on
  the cutting plane and stores it relative to the selected instance. For FFF,
  let `p` be that point in bed space, `O` the instance offset, `R` the plane
  rotation, and `n = R * Z` the plane normal. `GLGizmoCut.cpp:3479–3518,4070–4126`
  uses `T(plane_center − O) * R` to cut the solid. Separately it transforms the
  zero-spin round prismatic Plug by `T(p − O + n * depth/2) * R * S`, where `S`
  scales the centered unit cylinder by `(radius, radius, depth)`. The instance
  linear transform is already accounted for in the connector's placement; do
  not apply it to the tool again (`src/libslic3r/CutUtils.cpp:100–136`).
- `CutUtils.cpp:28–57,100–136` copies the Plug as an upper negative hole and a
  lower positive peg. Only the hole gains the radial tolerance and axial
  tolerance plus `0.05 mm` of overlap. Its center shifts an additional
  `n * (height_tolerance − 0.05)/2`. This is a displacement along the **plane
  normal**, not along bed Z. Use the existing 360-sector cylinder and preserve
  its local mesh, triangle order and winding (`src/libslic3r/TriangleMesh.cpp:936–977`).
- `CutUtils.cpp:59–98,217–289,316–368` splits the solid and returns upper then
  lower. Keep both (`GLGizmoCut.cpp:3613–3637`); use upper Place on Cut (`R⁻¹`)
  and lower Keep Orientation (identity). Drop each result with its final
  instance rotation and all positive volumes; the upper hole is ignored when
  measuring the print bed offset. See `src/slic3r/GUI/Plater.cpp:10390,19480–19508`
  and `src/libslic3r/Model.cpp:1632–1671,1896–1918`.
- `GLGizmoCut.cpp:3521–3539,4104–4126` sets the shared identity when both
  halves are retained. `src/libslic3r/Format/bbs_3mf.cpp:2317–2334,2718–2773,7883–7938`
  restores and writes the existing ordinal-based family record. The binding
  carries the kind and tolerances, not the plane rotation.

## Public boundary

Allow the existing oriented `CutFrame` with `PlaterSession.cut` and a
connector list containing exactly one entry:

```ts
{
  connectors: [{
    kind: "plug",
    value: {
      style: "prism",
      shape: "circle",
      center: [x, y, z],
      radius,
      depth,
      radiusTolerance,
      heightTolerance,
    },
  }],
}
```

`center` is a finite **bed-space point on the plane** for this form. Reuse the
existing frame and size checks; reject a point whose signed distance from the
provided plane exceeds `1e-9 mm` in magnitude. Do not infer the point by
projecting bed XY or by assuming the frame center's Z. A numeric-Z request
still takes `[x, y]` and keeps all its current forms and semantics. The
oriented connector list excludes a dedicated connector field, keep flags,
explicit placement, and `keepAsParts`. Other kinds, shapes, styles, list
lengths and spin remain unsupported in the oriented form. A failure leaves the
scene unchanged.

Cut a single solid volume with one instance. Require two nonempty halves and
replace the source only after both results are ready. Preserve source plate
membership and instance XY. Each half has one instance and two volumes, with
the cut solid first and `Connector-1` second. Keep the source object name on
both halves. The upper types are `[ModelPart, NegativeVolume]`; the lower
types are `[ModelPart, ModelPart]`. There is no extra object. Retain the
existing complete-family save and reopen rules, not new archive fields.

## Ares destination

- Extend the existing frame-bearing Cut request in
  `web/packages/ares-wasm-js/src/{protocol.ts,publicExports.ts}` and decode the
  frame-scoped Plug entry in `crates/ares-wasm/src/plater/transform.rs:241–336`.
  Continue using `platerEdit.ts:17–22` and the existing `cut` transport. Do not
  add a second browser operation or extend the dedicated numeric-Z methods.
- At `crates/ares-core/src/plater/cut/one_sided.rs:42–76` and `plater/cut.rs:35–82,301–369`,
  pass the validated frame and on-plane point into the existing connector Cut
  path instead of reducing them to a scalar height.
  In `crates/ares-core/src/project/domain/cut.rs:81–122,183–244`, reuse the
  solid splitter, ordered connector dispatch and existing placement logic for
  the two resulting objects. Replace the bed-Z-only assumption for oriented
  Plugs in `project/domain/cut/one_sided.rs:14–34,54–102` with Orca's
  frame-oriented copies and hole tolerance. Keep the existing unit cylinder
  from `project/domain/cut/connector.rs`, not a rotated mesh generator.
- Keep the identity and binding rules in `project/domain/cut.rs:20–47` and
  `project/cut_information.rs:110–176,183–276`. Do not reinterpret Plug as a
  new connector kind in the scene or the archive.

Defer tilted Dowel or Snap, additional Plug shapes or styles, multiple tilted
connectors, spin, interactive placement and collision checks, toolbar and
gizmo work, multiple solids or instances, explicit placement overrides, re-cut,
contour and groove cuts, standalone negative-volume save, and slicing the
installed overlapping halves together. KeepAsParts with connectors is not an
Orca Cut combination (`GLGizmoCut.cpp:3014–3026,3620–3622`).

## Public verification

Use the pinned tilted Plug `Cut::perform_with_plane` probe and
`tests/parity/planar-cut/cut-frustum.3mf`. Both authoring paths start from the
original fixture. Use plane center `[135.5, 136, 5]` mm and column-major rotation
for `+12°` about bed Y. Place the Plug on the plane at bed XY `[136.75, 135]`
(`z = 5 − 1.25 * tan(12°)`), radius/depth `1.5/1.5 mm` and radial/height
tolerance `0.25/0.5 mm`. The off-axis point and nonzero normal X component
exercise both coordinate placement and hole tolerance direction.

1. Call public `PlaterSession.cut` on the fixture. Compare the **Ares-authored**
   live scene to the independently Native-authored cut: two objects in
   upper/lower order, ordered volumes and names, types, transforms, bed
   placement and plate membership. Use the existing comparison for matrices
   and bounds. Compare every ordered **local** vertex's `f32` bits and every
   triangle index before saving against the corresponding probe mesh. The
   primary solids reuse the existing oriented cut; the two connector copies
   retain the same local cylinder as the horizontal round Plug. As in the
   round Snap mesh check, `TriangleMesh.cpp:936–977` narrows double ring angles
   to float before trig. The shared Ares cylinder already uses the pinned
   float sine/cosine path; putting `R` in the component transform keeps the
   local vertices exact. Do not round or reorder vertex data. This assertion
   is for the pinned fixture and live local meshes, not for transformed
   world-space vertices or reserialized 3MF mesh coordinates. In particular,
   the upper solid can have different local float bits across archive reopen
   and save even when the ordered topology and sliced output agree.
2. Save the complete Ares family without modifying the live scene. Compare
   the Ares and Native saved projects in build order, then reopen and verify
   the same typed scene and resave both. Check two parts per build item,
   `normal_part` first, upper `negative_part` and lower `normal_part` second;
   one instance on the source plate for each object. In each file the halves
   share one nonzero cut ID, `check_sum=2`, `connectors_cnt=1`. Each binds
   ordinal `1` to `type=0`, `r_tolerance=0.25`, `h_tolerance=0.5`; ordinal `0`
   has no binding. Verify ID retention across each archive's own reopen and
   resave, not numerical equality of independently allocated IDs. Use both
   Native CLI lanes to read the saved families. Compare the ordered part and
   family records, not ZIP, XML serialization or full-archive bytes.
3. In each Native lane (official v2.5.0 and seed 0), slice both members of the
   **Native-authored** project after import, one at a time using that
   project's other identify ID as the skip target. In the browser reopen the
   **Ares-authored** saved project, remove the other object and slice plate 1;
   reopen again for the other half. Compare each complete ordered G-code
   stream byte-for-byte to the corresponding Native stream in **both** lanes
   with only `web/e2e/orcaGcode.ts` generator and timestamp normalization.
   Do not substitute slicing a Native-authored input in Ares for this check.
4. Retain the horizontal round Plug and plain oriented Cut controls. Use valid
   horizontal Dowel and Snap parameters with the same tilted frame and verify
   that both remain rejected without changes to the scene. The ordered-list
   forms keep `connectors and other cut options are mutually exclusive`;
   the dedicated forms keep `expected one of dowel, dowels, plug, plugs, snap,
   snaps, keepAsParts, or separate keep flags and placement`.

Run the authored comparison on the base first. The Native probe, Native CLI
producers and existing controls must execute successfully; the new case must
fail at the public Cut call on the base. An unavailable probe or Native lane
is not a passing comparison.
