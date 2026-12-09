# Planar Cut with a tilted triangular Dowel

At Ares `d85f900855`, extend the single shaped Dowel entry in the framed
`PlaterSession.cut` connector list to accept `shape: "triangle"`. Carry
`Triangle` through the TypeScript declaration, WASM decoder, and oriented
Dowel profile selection used for Hexagon. Apply the same singleton rule,
frame and center validation, and dimension checks.
(`web/packages/ares-wasm-js/src/publicExports.ts:41–59`,
`crates/ares-wasm/src/plater/transform/cut.rs:42–56,100–120`,
`crates/ares-core/src/plater/cut/one_sided.rs:88–119`)
[Hexagonal Dowel specification](2026-12-07-planar-cut-tilted-hex-dowel.md)

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) registers
Triangle as a Dowel Prism shape. Its GUI selects three sectors and calls
`its_make_cylinder(1.0, 1.0, 2 * PI / 3)`, which produces eight vertices and
12 triangles for the unit pin mesh.
(`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3771–3785,4070–4101`,
`src/libslic3r/TriangleMesh.cpp:936–976`)

Select `radial_mesh(1.0, 3)` in the existing `dowel_volumes` prism path.
That mesh supplies the toleranced hole tools and the nominal pin. Reuse the
existing clipping, placement, and cut-family serialization for the upper,
lower, and pin objects. The scope is one zero-spin Triangle Dowel in a framed
cut of one solid volume and one instance.
(`crates/ares-core/src/project/domain/cut/dowel.rs:39–96`,
`crates/ares-core/src/project/domain/cut/oriented.rs:39–76`,
`src/libslic3r/CutUtils.cpp:137–166`)

## Public verification

Add Triangle to the existing tilted Dowel browser case in
`web/e2e/planarCutTiltedDowel.spec.ts`. Use the same `cut-frustum.3mf` fixture,
12° rotation about bed Y, dimensions, and tolerances as the Hexagon case.
Author and reopen the Triangle family with the pinned Native probe in each
lane before calling the browser cut. The Native family has `[2, 2, 1]` volumes
and 16, 16, and 12 triangles in the connector tools and pin at this pose.
The base browser rejects `shape: "triangle"` at decoding.

Compare the successful cut, saved and reopened geometry, and cut-family
bindings using the existing case. Compare whole normalized G-code for the
isolated upper, lower, and pin in official and seeded lanes. Run the existing
Square, Circle, and Hexagon cases as written.
