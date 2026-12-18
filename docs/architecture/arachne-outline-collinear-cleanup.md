# Arachne outline collinear cleanup

## Upstream boundary

Pin OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`src/libslic3r/Arachne/WallToolPaths.cpp:505-519` prepares the polygon outline
for Arachne skeletal trapezoidation. After the three-step offset, simplify,
self-intersection repair and degenerate-vertex removal, `:509` runs
`removeColinearEdges(prepared_outline, 0.005)` (`:417-490`); the pipeline then
repairs self-intersections and degenerate vertices again before small-area
removal and the final union.

The point cleanup is order-sensitive:

- `LinearAlg2D::getAngleLeft(prev, pt, next)` (`Arachne/utils/linearAlg2D.hpp:48-65`)
  returns an angle in `[0, 2*pi]`; angles at least `pi` are folded by subtracting
  `pi`.
- a vertex is kept only when the folded angle is strictly between `0.005` and
  `pi - 0.005` (`WallToolPaths.cpp:457-463`);
- otherwise, unless the vertex is the final index, the following vertex is
  emitted in its place, the loop advances past it, and the new position is
  recorded in `skip_indices` (`:464-470`); the final index is also handled
  specially when the first vertex was removed (`:445-450`);
- `skip_indices` becomes `process_indices` for the next pass of the current
  iteration (`:475-476`), and the outer loop repeats while any vertex was
  removed (`:420-478`); paths reduced to at most three vertices are returned
  early (`:431-432`).

## Ares boundary

`crates/ares-core/src/arachne/wall_toolpaths/outline.rs` prepares polygon
outlines before raw wall generation. Its `clean_collinear` pass compared the
absolute cross-product sine of each corner against `sin(0.005)` and restarted
from the first vertex after a removal. It did not use `getAngleLeft`, did not
skip the vertex following a removed vertex, and did not carry the per-vertex
skip mask between passes.

For CORE ONE with `--xy-contour-compensation 0.5`, the compensation stage feeds
the adjusted contour into Arachne along the elephant-foot path
(`PrintObjectSlice.cpp:1443-1444,1467-1485,1705-1736`). The two cleanup
policies retain different vertices, so the prepared outline differs before
skeletal trapezoidation. Downstream, Native emits `;WIDTH:0.533296` at the
layer surface where the old Ares path emitted `;WIDTH:0.533272`, and the wall
split shifts. The `--elefant-foot-compensation 0` control takes the direct
compensation path into the same Arachne preparation and must keep the same
behavior.

The fix ports `removeColinearEdges` and `getAngleLeft` into
`wall_toolpaths/outline.rs`, preserving vertex order, using the folded angle
test and skip-index state machine, and dropping polygons with fewer than three
remaining vertices. The offset/simplify/self-intersection/degenerate stages,
small-area removal, union order, and XY compensation polygon construction are
unchanged.

## Scope

Only the Arachne outline collinear cleanup changes. Both the CORE ONE
`--xy-contour-compensation 0.5` elephant-foot path row and its
`--elefant-foot-compensation 0` control row must match official and seeded
Native references through the public API and CLI after normalising only the
generator banner line.
