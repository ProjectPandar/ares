# Planar Cut horizontal Dowel shapes

## Upstream boundary

This slice ports Native horizontal Prism Dowel shape selection from `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp` and `src/libslic3r/CutUtils.cpp` at OrcaSlicer commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

The Native connector editor forces Dowel style to Prism and keeps the Shape selector available for Dowel at `GLGizmoCut.cpp:2459–2475`. Native accepts Square, Circle, Hexagon, and Triangle shapes. `GLGizmoCut.cpp:4070–4101` maps those shapes to four, 360, six, and three sectors before creating the Prism connector mesh. `CutUtils.cpp:100–165` carries the connector through the two cut holes and creates the separate Dowel pin. Lines `137–151` reset the pin rotation and Z offset before it is emitted.

## Ares destination

Extend `CutDowel` in `crates/ares-core/src/plater/cut/dowel.rs`, the WASM conversion in `crates/ares-wasm/src/plater/transform/cut.rs`, and the public TypeScript `CutDowel` export in `web/packages/ares-wasm-js/src/publicExports.ts` with an optional `shape` field. The accepted values are `square`, `circle`, `hexagon`, and `triangle`. Serde defaults an absent field to `square` so existing saved projects and callers retain their current payload shape.

Pass the selected profile through the horizontal connector path in `crates/ares-core/src/project/domain/cut.rs`. Reuse the existing `square_mesh` and `radial_mesh` helpers in `crates/ares-core/src/project/domain/cut/dowel.rs`. Circle uses 360 sectors, Hexagon uses six sectors, and Triangle uses three sectors. Preserve the existing tolerance, rotation, cut-hole, standalone-pin, save, reopen, and placement behavior.

## Included behavior

- One horizontal Prism Dowel on one solid and one instance.
- Square control, Circle witness, Hexagon witness, and Triangle witness.
- An absent-shape Square control for backward-compatible payload deserialization.
- Both cut halves retained with one standalone pin.
- Official and seeded Native comparisons.
- Public `PlaterSession.cut` through the horizontal Dowel request.
- Saved and reopened family geometry, connector records, and isolated upper, lower, and pin G-code comparisons.

The Native measurements for all four explicit shapes produce three objects and five volumes in both lanes. The upper and lower solid meshes and component transforms agree across shapes. The connector local meshes differ by sector count. The standalone pin remains the unrotated Dowel profile.

## Deferred behavior

Frustum Dowels, additional connector combinations, independently shaped Dowel lists, tilted-frame shape changes, GUI collision checks, and Dovetail grooves remain outside this slice.

## Verification

The focused browser case runs the rooted connector-list probe for all four explicit shapes in both lanes. It verifies that an absent shape follows the Square control, compares the live Ares family with Native, saves and reopens the family, and slices the upper, lower, and pin members in isolation against both Native lanes. Static checks use the pinned repository toolchain.
