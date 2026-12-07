# Planar Cut with a tilted hexagonal Dowel

This extends the tilted round Dowel path at Ares `4cef0db660` with the
hexagonal Prism profile from OrcaSlicer v2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. See the
[tilted round Dowel specification](2026-12-07-planar-cut-tilted-round-dowel.md).

## Orca mesh and cut

- The Cut tool selects Prism for a Dowel and leaves its shape picker enabled.
  It registers a Hexagon Prism mesh and builds it with
  `its_make_cylinder(1.0, 1.0, 2 * PI / 6)`. The cylinder generator emits two
  cap centers, two ring vertices per sector, and four triangles per sector
  in its regular ring and cap order. The Hexagon pin therefore has 14
  vertices and 24 triangles.
  (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2459–2475,3771–3785,4070–4101`,
  `src/libslic3r/TriangleMesh.cpp:936–976`)
- The Dowel authoring path doubles the per-side depth, centers the volume
  on the plane, and aligns it with the cut frame. The cut clones the pin
  before applying tolerance, clears the pin's rotation and component Z
  offset, and clips the enlarged volume just past the cut plane on each
  side to create the two negative volumes.
  (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3479–3500,4104–4123`,
  `src/libslic3r/CutUtils.cpp:28–57,137–166,345–367`)

## Ares interface

Extend the existing single shaped Dowel entry in the framed `PlaterSession.cut`
connector list to accept `shape: "hexagon"`. The entry uses the same finite
on-plane XYZ center, positive radius and depth per side, and nonnegative
finite tolerances as `shape: "circle"`. Omitting `shape` selects Square.
Extend the shaped Dowel spelling in the TypeScript declaration and carry the
selected profile through the framed request decoder to the oriented cut.
(`web/packages/ares-wasm-js/src/publicExports.ts:41–59`,
`crates/ares-wasm/src/plater/transform/cut.rs:42–55,100–119`,
`crates/ares-core/src/plater/cut.rs:14`,
`crates/ares-core/src/project/domain/cut/oriented.rs:39–66`)

Use `radial_mesh(1.0, 6)` in the existing `dowel_volumes` path. Its profile
selection supplies the unit mesh for both the toleranced hole tools and the
nominal printable pin. Reuse the current frame transforms, clipping, placement,
and cut-family save and reopen behavior. Build order is upper, lower, pin.
Each half has a solid and a negative volume, and the pin has one solid volume.
The shape is stored in the indexed mesh. Save the three members with the
shared cut ID, checksum `3`, connector count `1`, Dowel binding ordinals
`1/1/0`, and the input tolerances.
(`crates/ares-core/src/project/domain/cut/connector.rs:23–57`,
`crates/ares-core/src/project/domain/cut/dowel.rs:14–119`,
`src/libslic3r/Format/bbs_3mf.cpp:7883–7944`)

The scope is a single zero-spin Hexagon Dowel in a framed cut of one solid
volume and one instance.

## Public verification

Use `tests/parity/planar-cut/cut-frustum.3mf` and the pinned
`ARES_ORCA_CUT_TILTED_DOWEL_BIN` probe to author independently with Native in
both official and seeded lanes. Use a frame centered at `[135.5, 136, 5]` mm
with a `+12°` rotation about bed Y, a Dowel center of
`[136.75, 135, 4.734304297912472]` mm, radius and depth per side of `1.5 mm`,
radial tolerance `0.25 mm`, height tolerance `0.5 mm`, and zero spin.

1. Author and reopen the Hexagon family with Native. It has `[2, 2, 1]`
   volumes and the negative tools and pin have 34, 34, and 24 triangles at
   this pose. The base browser rejects `shape: "hexagon"` at decoding.
2. Cut through the public browser session, save, and reopen. Compare ordered
   volume roles, local indexed meshes, transforms, placement, and cut-family
   bindings with the corresponding Native stages. Check that each archive
   retains its own cut ID through readback.
3. Isolate the upper, lower, and pin in turn without moving the retained
   member. Compare complete G-code from each Ares-authored member with the
   corresponding Native-authored member in each lane using the existing
   generator and timestamp normalization. Run the existing square and round
   Dowel cases as written. (`web/e2e/planarCutTiltedDowel.spec.ts`,
   `web/e2e/orcaGcode.ts`)
