# Frustum Plug style in framed Plater cuts

## Upstream boundary

This slice ports the public type surface for the existing OrcaSlicer planar-cut connector boundary at pinned source revision `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`:

- `src/libslic3r/Model.hpp:262–283` defines `CutConnectorType`, `CutConnectorStyle` (`Prism` and `Frustum`), and the four connector shapes.
- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:4070–4101` selects the polygon sector count from `CutConnectorShape` and creates a Plug frustum when the style is `Frustum`.
- `src/libslic3r/CutUtils.cpp:100–136` retains a one-sided Plug on each selected half and applies its transform and tolerance.

The existing Ares runtime boundary is already implemented: `CutPlugStyle::Frustum` is deserialized for an oriented `CutPlug`, and `project/domain/cut/one_sided.rs:15–28,165–175` selects the frustum profile for an oriented Plug. The missing behavior is only the package declaration that describes this public API.

## Ares destination and invariant

`web/packages/ares-wasm-js/src/publicExports.ts` must describe the same framed Plug style domain as `CutPlug`: the `CutOrientedEntry` Plug value accepts `style: "prism" | "frustum"` while retaining its existing four shape choices and bed-space 3D center.

`PlaterSession.cut` remains the public API boundary. A typed caller can construct a framed square Frustum Plug and pass it in an ordered connector list without a TypeScript error. Runtime serialization, mesh construction, archive records, placement, slicing, and G-code generation are unchanged.

## Included and deferred behavior

Included:

- the public TypeScript declaration for `style: "frustum"` on a framed Plug;
- a package typecheck usage that passes a 12-degree framed square Frustum Plug through `PlaterSession.cut`;
- preservation of existing `CutOrientedConnectorList` ordering and shape typing.

Deferred:

- new runtime mesh or cut behavior;
- new Frustum shape combinations beyond the measured square witness;
- Snap depth, spin, or tolerance behavior;
- horizontal `CutPlug` declarations, which already expose both styles;
- saved-project or CLI schema changes.

## Verification

The public typecheck must fail on the base revision because `style: "frustum"` is not assignable to the framed Plug declaration, then pass after the declaration is widened. Run the pinned Bun canary with the normal web typecheck. Also run `cargo fmt --check`, web lint, and web unit tests.

The Native-first witness is a 12-degree Y-tilted square Frustum Plug in `tests/parity/planar-cut/cut-frustum.3mf`, measured in both official and seeded lanes. Both retained halves must compare against Native over the complete normalized G-code stream after reopen and slicing; the existing runtime parity result remains the non-regression oracle for this declaration-only change.
