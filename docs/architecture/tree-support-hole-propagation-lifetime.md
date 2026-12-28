# Tree-support hole propagation entry lifetime

## Upstream behavior

`TreeSupport::draw_circles()` propagates holes down into lower support layers
inside its non-lightning, no-infill branch (`Support/TreeSupport.cpp:2739-2835`).
Propagation metadata is stored in
`std::map<const Polygon*, std::tuple<int, Point, Point>> holePropagationInfos`,
keyed by the address of each `Polygon` element in the target area's
`ExPolygon::holes` vector (`TreeSupport.cpp:2740-2741, 2778-2786, 2790-2797`).
When a hole cannot start a new propagation (`intersects_contour` reports an
intersection or the first point is outside the lower contour), its continued
propagation looks the current hole's address up in that map.

The lower area receives propagated holes through
`base_area_lower.holes.push_back(...)`. When that `std::vector` has to grow,
all addresses of its existing elements change; the map still holds the old
addresses, so a subsequent lookup for an earlier hole in that vector misses
and its continued propagation is skipped. Holes pushed after the final
reallocation keep valid addresses and continue normally. Holes that can start
a fresh propagation through the first branch do not depend on the map.

## Ares correction

The port must preserve the pointer-keyed map's lifetime behavior rather than
keying propagation metadata by a permanent layer/group/hole tuple. Each area's
holes vector is tracked as a C++-style vector: its initial capacity matches
the vector's reserved capacity, and every push at capacity grows it like
`std::vector` (`size + max(size, 1)`) and advances a storage generation. An
entry is valid for lookup only while its recorded generation equals the
current generation of its holes vector. A reallocation therefore invalidates
earlier entries exactly as the original dangling-pointer map misses do, while
holes added after the last reallocation remain usable.

## Witness

`tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf` with
`enable_support="1"`, `support_style="tree_strong"` and `raft_layers="3"`
exercises propagated holes reaching the first tree-support layer and the
upper support layers. Before the correction, the lower layer receives extra
holes, raft and tree-support fills diverge, and the support G-code differs
from the original; after the correction all support layers and the plate
G-code match the original.
