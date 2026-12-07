# Tilted Triangle Prism Plug

Accept a Prism Plug with `shape: "triangle"` in the framed connector list. On `f373d7a93b` the request fails while decoding `CutPlugShape`. Add Triangle to the shared Rust Plug shape and expose it with the Prism style in the framed TypeScript API. Reuse the existing centered radial mesh with three sectors and the Plug path for tolerances, placement, and archive bindings.

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) uses a three-sector cylinder for this shape and style. It centers the mesh on its bounds before applying the connector transform. `GLGizmoCut.cpp:4070–4123` defines the mesh and transform, and `CutUtils.cpp:100–137` produces the upper negative tool and lower positive Plug.

## Verification

Use `cut-frustum.3mf` with a +12° Y rotation about `[135.5, 136, 5]` mm. Place the Plug at `[136.75, 135, 4.734304297912472]` mm with 1.5 mm radius and depth, 0.25 mm radial tolerance, 0.5 mm depth tolerance, and zero spin. Use the Hexagon Prism Plug at the same pose and dimensions as the control.

In each reference lane compare the live and reopened family with Native. Expect two volumes per member, 12 triangles in each Triangle connector volume, a shared cut ID, checksum 2, connector count 1, and connector ordinal 1 in each member. Compare both isolated whole normalized G-code streams. The failing-first witness runs the Native cut and slices before reaching the Ares decoder error. Verify that rejection preserves the scene and archive bytes.
