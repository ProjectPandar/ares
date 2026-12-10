# Planar Cut square Plug rotation

## Upstream boundary

This slice ports the horizontal connector rotation field from `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp` and `src/libslic3r/CutUtils.cpp` at OrcaSlicer commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

The Native Cut gizmo renders connector Rotation in degrees and converts the edited value to radians at `GLGizmoCut.cpp:2792–2843`, especially lines 2809 and 2828. The connector editor applies the value to selected connectors at lines 2494–2497. New connectors capture it at lines 3880–3904. The resulting negative volume uses the connector's local-Z rotation at lines 4104–4123. `CutUtils.cpp:100–136` then carries each connector volume to the upper hole and lower Plug part while preserving its transformation.

## Ares destination

Extend the public `CutPlug` payload in `crates/ares-core/src/plater/cut/one_sided.rs`, `crates/ares-wasm/src/plater/transform/cut.rs`, and `web/packages/ares-wasm-js/src/publicExports.ts`. The field is `zAngle` in degrees and defaults to zero for existing requests. The generic ordered connector request in `web/packages/ares-wasm-js/src/cutProtocol.ts` carries the extended Plug type.

Apply the angle in `crates/ares-core/src/project/domain/cut/one_sided.rs` when horizontal Plug volumes are materialized. Convert degrees to radians with the same float-oriented `PI * degrees / 180` arithmetic used by the upstream geometry port, then compose the negative local-Z rotation before scaling and translating the Plug mesh. The existing connector ordering, tolerance, family identity, save, reopen, and slice paths remain the source of behavior.

## Included behavior

- One horizontal square Prism Plug on one solid and one instance.
- Both cut halves retained.
- The existing upper Place on Cut and lower Keep Orientation placement.
- A zero-degree Plug control.
- A 45-degree Plug witness.
- Public `PlaterSession.cut` requests through the ordered `connectors` form.
- Whole saved-family geometry and isolated upper and lower G-code comparisons in the official and seeded Native lanes.
- Existing Plug requests without `zAngle`, which continue to use zero degrees.

## Deferred behavior

Dowel and Snap rotation require their own Native measurements. Multiple independently rotated entries, tilted-frame connector spin, GUI collision checks, out-of-contour admission, and toolbar integration stay outside this slice. Dovetail groove behavior is outside this boundary.

## Verification

The focused browser cases run the Native probe before the public Ares request in both lanes. They compare the zero-degree control and 45-degree witness after save and reopen, then slice each isolated member against the corresponding Native G-code. Existing square Prism Plug coverage remains part of the same focused package suite.
