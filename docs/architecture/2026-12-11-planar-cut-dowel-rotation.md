# Planar Cut Dowel rotation

## Upstream boundary

This slice ports the horizontal square Prism Dowel rotation behavior from `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp` and `src/libslic3r/CutUtils.cpp` at OrcaSlicer commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

The Native GUI exposes the shared connector Rotation control at `GLGizmoCut.cpp:2494–2497`, stores the angle on each connector at `:3880–3904`, and applies the local-Z rotation to the connector volume at `:4104–4123`. `CutUtils.cpp:100–165` owns the Dowel-specific split. Lines 137–151 clone a standalone pin, reset its rotation and Z offset, and append it as a separate object. Lines 154–165 apply tolerance and process the rotated Dowel volume into the upper and lower holes. The Dowel holes therefore carry the connector rotation in their mesh geometry while the standalone pin remains unrotated.

## Ares destination

Extend `CutDowel` in `crates/ares-core/src/plater/cut/dowel.rs`, the WASM conversion in `crates/ares-wasm/src/plater/transform/cut.rs`, and the public TypeScript `CutDowel` export in `web/packages/ares-wasm-js/src/publicExports.ts` with optional `zAngle` degrees. Existing requests default to zero degrees.

Apply the angle in `crates/ares-core/src/project/domain/cut/dowel.rs` before the hole mesh is split. Keep the pin transform on the existing axis-aligned path. The existing connector identity, tolerance, save, reopen, and member-slicing behavior remains the source of the family contract.

## Included behavior

- One horizontal square Prism Dowel on one solid and one instance.
- Both cut halves retained with one standalone pin.
- A zero-degree control and a 45-degree witness.
- Public `PlaterSession.cut` through the ordered `connectors` request.
- Native-first official and seeded checks before the public Ares request.
- Whole saved-family geometry, connector records, and isolated upper, lower, and pin G-code comparisons.
- The 45-degree witness changes both hole mesh hashes, keeps hole transforms axis-aligned, and preserves the unrotated pin mesh and transform.

## Deferred behavior

Dowel rotation on additional profiles, multiple independently rotated Dowels, tilted-frame Dowel rotation, Snap rotation, GUI collision checks, and toolbar integration remain separate slices. Dovetail groove behavior is outside this boundary.

## Verification

The focused browser case runs the rooted Native connector-list probe for the zero-degree control and 45-degree witness in both lanes. It compares the public Ares scene after the cut, the saved and reopened family, and each isolated member's G-code against its corresponding Native lane.
