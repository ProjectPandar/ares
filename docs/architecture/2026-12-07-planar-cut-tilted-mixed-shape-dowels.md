# Tilted Planar Cut with mixed Dowel profiles

On base `e731e5c3c2`, admit shaped Prism Dowels in the existing ordered
framed connector list. Use the profile of each entry for its two negative
tools and its own printable pin. This extends the singleton admission
specified for tilted hexagonal and triangular Dowels.
[Hexagon profile](2026-12-07-planar-cut-tilted-hex-dowel.md) ·
[Triangle profile](2026-12-07-planar-cut-tilted-triangle-dowel.md)

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) authors each
connector with its own mesh, transform, and tolerances. `Cut::perform_with_plane`
visits the authored volumes in order. For each Dowel, it clones the pin,
clips the tools for the halves, and appends the pin after the halves.
(`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:4070–4123`,
`src/libslic3r/CutUtils.cpp:137–166,348–367,396–408`)

Remove the shaped Dowel singleton check from the framed list validator.
Include the shaped variants in the TypeScript oriented Plug/Dowel list.
Continue validating dimensions, frame, and centers for each entry. The
existing `cut_oriented_connectors` traversal selects each Dowel profile,
assigns its connector ordinal, and appends its pin in list order. Reuse
its current mesh, tolerance, placement, and archive handling.
(`crates/ares-core/src/plater/cut/one_sided.rs:82–121`,
`web/packages/ares-wasm-js/src/publicExports.ts:41–63`,
`crates/ares-core/src/project/domain/cut/oriented.rs:39–83`)

## Public verification

The witness is one Square Dowel followed by one Hexagon Dowel on the
`cut-frustum.3mf` fixture. Use the +12° Y frame centered at `[135.5, 136, 5]`
mm. Project centers `[136.75, 133]` and `[136.75, 139]` mm onto that plane.
Each Dowel has radius and depth per side of 1.5 mm, radial tolerance of
0.25 mm, height tolerance of 0.5 mm, and zero spin. The control changes the
second Dowel to Square at the same pose.

Author with Native before the browser cut in each reference lane. The
base browser rejects the Hexagon entry in the list. A successful cut
produces upper, lower, first pin, and second pin with `[3, 3, 1, 1]`
volumes. Compare live and reopened indexed meshes, transforms, and ordered
volume roles. Check the shared cut ID within each archive, checksum 4,
connector count 2, and Dowel volume ordinals `1/2`, `1/2`, `0`, `0`.
Compare the four isolated whole normalized G-code streams with the
matching Native member streams. Run the existing tilted Dowel controls.
(`src/libslic3r/Format/bbs_3mf.cpp:7883–7944`,
`web/e2e/planarCutTiltedDowel.spec.ts`)
