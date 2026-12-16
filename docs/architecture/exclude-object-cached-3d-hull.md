# Cached 3D hull vertices for Klipper exclusion outlines

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) computes the ordinary Klipper `EXCLUDE_OBJECT_DEFINE POLYGON` from each model-part volume's cached 3D convex hull. Paths below are relative to `src/libslic3r/`.

## Upstream sequence

- `Model.cpp:2811-2815` `ModelVolume::calculate_convex_hull` stores `this->mesh().convex_hull_3d()`; `TriangleMesh.cpp:515-520` produces it through `its_convex_hull`.
- `Model.cpp:2846-2875` `ModelVolume::get_convex_hull_2d` composes `trafo_instance * m_transformation.get_matrix()` and reuses the cached volume polygon until the matrix, rotation, mirror, or scaling changes.
- `Model.cpp:2818-2837` `ModelVolume::calculate_convex_hull_2d` returns without contributing points when the cached hull has no vertices (`:2821-2822`). Otherwise it projects only the cached 3D hull vertices through `transformation.get_matrix_no_offset()` (`:2825-2831`), truncating scaled XY with `coord_t(scale_(...))`, forms the part's 2D `Geometry::convex_hull` (`:2834`), and translates the polygon by the separately scaled offset (`:2837`, `MultiPoint.hpp:38`).
- `Model.cpp:1819-1880` `ModelObject::convex_hull_2d` loops over model-part volumes (`:1840-1852`), appends each translated volume hull from `get_convex_hull_2d(trafo_instance)` (`:1842,1851`), and returns the outer `Geometry::convex_hull(pts)` (`:1879`).
- `Print.cpp:7128-7132` `PrintInstance::get_convex_hull_2d` obtains the object hull and applies closed-polygon Douglas-Peucker with `scale_(print->config().exclude_object_tolerance.value)` (`Polygon.cpp:112-118`, `MultiPoint.cpp:175-241`). `GCode.cpp:11542-11553` emits the outline; `GCode.cpp:11490-11501` repeats the first point.
- The centre remains the transformed mesh bounding-box centre: `Print.cpp:7124-7126` and `Model.cpp:1782-1794`, written at `GCode.cpp:11548-11552`.

## Rust destination

`crates/ares-core/src/project_slice/gcode_emit/footprint.rs::klipper_body` currently projects every raw `volume.mesh().vertices()` vertex before the 2D hull and active-lattice offset arithmetic. Change the point source to each model-part volume's 3D hull vertices, following the existing `crates/ares-core/src/plater/arrange_job/polygon.rs::convex_hull_2d` shape and reusing `crates/ares-core/src/geometry/quickhull/mod.rs::convex_hull_3d` unchanged.

For each `ModelPart` volume, convert the ordered mesh vertices to `f32` `[x, y, z]` and call `convex_hull_3d`. On a hull result, cast each returned vertex coordinate with `f64::from` and project only those vertices through the composed matrix's linear part, scale and truncate each XY coordinate, form the per-volume 2D hull, and add the separately truncated XY offset as an integer translation. Collect the translated volume hull points and form the object 2D hull. Preserve the existing center bounds computed from all raw transformed mesh vertices, the `scale.scaled_delta(tolerance_mm)` closed-polygon Douglas-Peucker call, print-space subtraction, labels, and formatting. When the 3D hull has no vertices, contribute no points, matching the upstream early return.

## Boundaries

Included: the Klipper exclusion outline point source, per-volume 2D hull, offset translation, and outer hull. Deferred: persistent model-load hull caching, arrange/first-layer/tower/sequential/clone hull consumers, Dovetail frame handling, and non-Klipper label behavior. The existing arrange and first-layer consumers remain unchanged.

## Verification

Compare the complete ordered G-code (normalizing only the generated-by line) and line count against Native for a direct-STL slice using the Neptune 4 stock profile and `tests/parity/counterbore-partiallybridge/two-islands.stl`. The existing rotation-residue, identity/axis-aligned, and tolerance-activation exclusion outline cases remain controls.
