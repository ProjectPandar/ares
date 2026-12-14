# Exact wide edge-angle compare in the convex NFP sort

Upstream sorts the Minkowski edge list in `nfpConvexOnly` with a comparator
that, inside one quadrant, compares `sign * lcos^2 / lsq` for the two edges as
`boost::rational<LargeInt>` values (`geometry_traits_nfp.hpp:285-345`, the
rational form at `:331-335`; `LargeInt` is `__int128` or
`boost::multiprecision::int128_t` per `Arrange.cpp:53-56`, instantiated at
`Arrange.cpp:73`). Rational comparison normalizes and cross-multiplies
internally; it never traps on large coordinates.

The Ares port (`arrangement/nest/geometry.rs`, `edge_before`) cross-multiplies
in `i128`: `sign * c1 * c1 * magnitude(p2)` against
`sign * c2 * c2 * magnitude(p1)`, where `magnitude` is `x*x + y*y` over
scaled-integer points (Normal scale 1e-6 mm per unit). For same-quadrant edge
pairs with components around 1e10 units (edges of roughly 3.6e3 mm or larger),
the product exceeds `i128`: debug builds panic with multiply overflow and
release builds wrap silently, misordering the sort. The overflow is reachable
today on admitted closed meshes whose arrangement hull has large
same-quadrant edges when the placer computes an NFP against preloaded items
(excluded bed regions from the machine profile): a generated closed 24-gon
prism of radius 20000 mm panics on the plain arranged STL export route.

## Ares destination

Keep the exact integer comparison, widened to 256 bits. The two factors of
each side (`c^2` and `|p|^2`) are computed in `u128` from the `i64` point
components, which cannot overflow for any `Point` pair. Their product is
formed by a hand-written hi/lo `u128 * u128 -> [u64; 4]` multiply (new
`arrangement/nest/wide.rs` module) and compared lexicographically, so the
result is the exact mathematical order for every input — the same order the
upstream rational compare computes — with no panic and no wrap. Quadrant and
sign handling are unchanged.

## Included and deferred

Included: the widened compare in `edge_before`, plus a parity witness whose
input is generated in the test (a closed 24-gon prism, radius 20000 mm,
height 10 mm; no committed fixture) on the plain arranged `--export-stl`
route against live Native with the harness presets, in both parity lanes.

Deferred: nothing about the comparator. The retained-open orient/convert
admission that first exposed the overflow is stacked separately (signed
`its_volume` for unit conversion, orient gate removal, empty hull on hull
failure); this slice only removes the trap so those routes can be witnessed.
