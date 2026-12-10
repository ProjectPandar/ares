# Planar Cut Snap rotation

## Upstream boundary

This slice ports the horizontal circular Snap rotation behavior from `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp` and `src/libslic3r/CutUtils.cpp` at OrcaSlicer commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

The Native GUI exposes the shared connector Rotation control at `GLGizmoCut.cpp:2494–2497`, stores the angle on each connector at `:3880–3904`, and applies the local-Z rotation to the Snap volume at `:4104–4123`. `CutUtils.cpp:100–136` retains the Snap's connector volume on both halves. Rotation therefore remains in the upper hole and lower jaw transforms while the local Snap meshes stay unchanged.

## Ares destination

Extend `CutSnap` in `crates/ares-core/src/plater/cut/one_sided.rs`, the WASM conversion in `crates/ares-wasm/src/plater/transform/cut.rs`, and the public TypeScript `CutSnap` export in `web/packages/ares-wasm-js/src/publicExports.ts` with optional `zAngle` degrees. Existing requests default to zero degrees.

Apply the shared `connector_rotation` helper in `crates/ares-core/src/project/domain/cut/one_sided.rs` to both horizontal and framed Snap placements. Keep the circular hole and jaw meshes in their existing local coordinates. Existing connector identity, proportions, tolerance, save, reopen, and slice paths remain the source of behavior.

## Included behavior

- One horizontal circular Snap on one solid and one instance.
- Both cut halves retained.
- A zero-degree control and a 45-degree witness.
- Public `PlaterSession.cut` through the ordered `connectors` request.
- Native-first official and seeded checks before the public Ares request.
- Whole saved-family geometry, connector records, and isolated upper and lower G-code comparisons.
- The 45-degree witness rotates the upper hole and lower jaw transforms while retaining both local mesh hashes.

## Deferred behavior

Dowel and Snap profiles beyond the existing circular Snap, multiple independently rotated Snaps, tilted-frame Snap rotation, GUI collision checks, and toolbar integration remain separate slices. Dovetail groove behavior is outside this boundary.

## Verification

The focused browser case runs the rooted Native connector-list probe for the zero-degree control and 45-degree witness in both lanes. It compares the public Ares scene after the cut, the saved and reopened family, and each isolated member's G-code against its corresponding Native lane.
