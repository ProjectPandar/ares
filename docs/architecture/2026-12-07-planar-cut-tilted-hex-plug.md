# Tilted Hexagon Prism Plug

Accept a `shape: "hexagon", style: "prism"` Plug in the framed connector list. On `9e259004d9`, the request fails while decoding `CutPlugShape`. Add Hexagon to the shared Rust Plug shape and use the existing radial profile generator with six sectors. The framed TypeScript API exposes Hexagon with the Prism style. Keep the existing Plug placement, hole overlap, tolerances, and cut-family storage.

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) selects six sectors for Hexagon and builds a cylinder for Prism. It centers the connector mesh before applying the connector transform. The cut creates an upper negative tool and a lower positive Plug from that profile. `GLGizmoCut.cpp:4070–4123` and `CutUtils.cpp:100–137` define the corresponding upstream paths.

## Verification

Use `cut-frustum.3mf` with a +12° Y rotation about `[135.5, 136, 5]` mm. Place the Plug at `[136.75, 135, 4.734304297912472]` mm with 1.5 mm radius and depth, 0.25 mm radial tolerance, 0.5 mm depth tolerance, and zero spin. Use the Circle Prism Plug at the same pose as the control.

In both official and seeded lanes, compare the live and reopened two-member family with Native. Check the ordered volume types and transforms, the 24-triangle connector volume on each half, the shared cut ID, checksum 2, connector count 1, and volume ordinal 1 within each half. Compare both isolated whole normalized G-code streams after reopening. The failing-first witness must complete the Native cut and member slices, then fail at Ares shape decoding while preserving the scene and archive bytes. Retain the existing framed Plug controls in `web/e2e/planarCutTiltedPlug.spec.ts`.
