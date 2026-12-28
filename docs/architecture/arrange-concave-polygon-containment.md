# Arrange Non-Convex Polygon Bin Containment

## Upstream Source Boundary

- `OrcaSlicer/deps_src/libnest2d/include/libnest2d/utils/boost_alg.hpp:378-382`: `shapelike::isInside(PolygonImpl, PolygonImpl, PolygonTag, PolygonTag)` delegates to `boost::geometry::within(sh1, sh2)`, which requires the entire guest polygon (both vertices and interior/edges) to lie inside the host polygon.
- `OrcaSlicer/deps_src/libnest2d/include/libnest2d/placers/nfpplacer.hpp:494-501,838`: `_NofitPolyPlacer::overfit(const RawShape& chull, const RawShape& bin)` and `boundaryCheck` call `sl::isInside(chull, bin)` to reject placements whose convex hull extends outside a polygon bed.
- `OrcaSlicer/src/libslic3r/Arrange.cpp:1093`: Irregular and concave `printable_area` beds are packed using the polygon bin specialization (`Bin::Polygon`).

## Rust Destination Boundary

- `crates/ares-core/src/arrangement/nest/geometry.rs`: Update `shape_within(guest: &ExPolygon, host: &ExPolygon)` to supplement the vertex point-in-polygon precheck with `subtract(std::slice::from_ref(guest), std::slice::from_ref(host)).is_empty()`.

## Included Behavior

- Rejecting polygon-bin placements whose vertices all lie inside a concave bed (for example, opposite arms of a U-shaped or L-shaped bed) while edges or interior cross a concave cutout.
- Preserving vertex-containment fast rejection for convex and concave beds alike.

## Deferred Adjacent Behavior

- Host polygons containing interior holes (bed shapes from `get_bed_shape` are single contours without holes).
- Circular bin area computation in `crates/ares-core/src/arrangement/nest/bin.rs` (tracked separately).
