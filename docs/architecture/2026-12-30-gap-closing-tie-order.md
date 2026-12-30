# Gap-closing endpoint lookup tie order

## Upstream boundary

`Point.hpp:515-620` (`ClosestPointInRadiusLookup`) stores endpoints in a
`std::unordered_multimap` keyed by grid cell. `find()` scans the four cells
around the rounded query and updates only on a strictly smaller squared
distance (`d2 < dist_min`). For equidistant endpoints in one cell the winner is
the first one visited by `equal_range`. With libstdc++ that range is in reverse
insertion order.

`TriangleMeshSlicer.cpp:1409-1510` (`chain_open_polylines_close_gaps`) inserts
each open polyline's start (and, in the reversed pass, end) in the order of
`sorted_by_length`, queries `find()` for the current end, and closes the loop
only when the gap is below `scale_(2.)`. The tie winner changes which open
chains are joined into a loop on meshes with inconsistent winding or touching
shells.

## Ares destination

`crates/ares-core/src/mesh_slicer/chaining/gaps/spatial.rs` (`RadiusGrid`)
ports the same grid, four-cell scan, radius check and first-found tie rule.
Its cell vectors must be scanned in reverse insertion order to match
libstdc++'s `equal_range`; scanning in insertion order picked the other
equidistant endpoint and produced different raw slice loops.

## Included and deferred

Included: insertion/removal order in one cell and the resulting
`find()` tie selection used by both gap-closing passes.

Deferred: no change to the open-polyline sorting, loop orientation reversal,
or the surrounding slice union pipeline. Existing Ares scaffolding remains a
temporary compatibility shell around the upstream slicer port.

## Witness

`tests/parity/validation/brim_support_and_painted_ears/ears.3mf` (Creality
Ender-3) and `ears-x1c.3mf` (Bambu Lab X1 Carbon) both contain the two-shell
overhang model; with `--orient 1 --slice 0` the old tie order produced a
wrong upper-layer slice (diagonal/notched walls, a spurious gap-fill
retraction/wipe/Z lift, and shifted `M73` lines). The reversed scan matches the
reference byte-for-byte after generator normalization.
