# Planar Cut with a round prismatic Plug

Ares base `8d9499e8ccd719fb6d28800c03d083a9702b61a4` and OrcaSlicer pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## OrcaSlicer behavior

`GLGizmoCut3D::GLGizmoCut3D` (`src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:240–245`) selects Plug, Prism, and Circle. `GLGizmoCut3D::get_connector_mesh` (`:4075–4097`) maps Circle to 360 sectors and Prism to `its_make_cylinder(1.0, 1.0, 2 * PI / sectorCount)`. `src/libslic3r/TriangleMesh.cpp:936–977` builds the cylinder in sector order with float rotations after computing the angular step in double. Centering on volume creation (`src/libslic3r/Model.cpp:1402–1429,2793–2808`) leaves the unit mesh centered on Z.

`GLGizmoCut3D::apply_connectors_in_model` and `apply_cut_connectors` (`GLGizmoCut.cpp:3479–3499,4104–4123`) shift the connector half its depth toward the cut normal and scale the unit cylinder by the requested radius and depth. `process_connector_cut` (`src/libslic3r/CutUtils.cpp:100–135`) copies the mesh as the upper negative volume and the lower solid peg. `apply_tolerance` (`:28–57`) enlarges only the hole using the radial and height tolerances and the 0.05 mm overlap.

## Public Cut boundary

Every public `PlaterSession.cut` Plug request requires an explicit shape. To reproduce the Orca GUI default, web callers send `{ plug: { style: "prism", shape: "circle", ...dimensions } }`. Existing square callers pass `shape: "square"` as part of the API change. The supported pairs are Circle/Prism, Square/Prism, and Square/Frustum. A missing shape or unsupported pair is rejected before Cut changes the session. This slice covers the GUI semantics exposed through the browser Cut API. Enabling the Prepare toolbar Cut gizmo is a separate slice.

Declare the shape in `web/packages/ares-wasm-js/src/protocol.ts` and `crates/ares-core/src/plater/cut/one_sided.rs`. The WASM Cut adapter already deserializes the core Plug value and dispatches it to `PlaterSession::cut_with_plug`. Select the round unit cylinder in `crates/ares-core/src/project/domain/cut/one_sided.rs` using the existing `radial_mesh(1.0, 360)` constructor. Its radial rotations use the existing `scalar_math::sincosf::sin_cos` implementation to match Orca's float trig. The shared constructor applies the same trig at each sector count.

Use the existing one-sided cut, tolerance, and connector metadata path for both copies. This slice covers one manually placed Plug on a horizontal plane through one solid and one instance, with zero spin, upper Place on Cut, lower Keep Orientation, and the existing plate. Preserve the current `Plug` archive record and the established square and no-connector behavior. Circle/Frustum, other shapes, multiple connectors, and interactive connector authoring are deferred.

## Public checks

Use the stock `tests/parity/planar-cut/cut-frustum.3mf` fixture. Cut at bed Z 5 mm with center `[136.75, 135]`, radius and depth 1.5 mm, radial tolerance 0.25 mm, and height tolerance 0.5 mm. The pinned Native probe supplies two ordered 722-vertex, 1,440-triangle meshes for the round Plug, with the same primary solids and placement as the controls.

Run one browser case each for the isolated round upper member, isolated round lower member, square Prism control, and no-connector control. Compare the live meshes, types, transforms, and plate membership to the pinned Native cut. In each case isolate the target member in the live session and compare plate 1 G-code against both official and seeded Native streams with the existing generator normalization. The square control exercises the existing Square/Prism behavior before and after its caller migrates to `shape: "square"`. On the base both round cases fail at the public Cut call after their respective Native references succeed. Both controls pass.
