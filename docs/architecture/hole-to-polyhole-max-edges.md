# Maximum polyhole edge count

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`PrintObject.cpp:209–212,282–285,332`, reads `hole_to_polyhole_max_edges`
from each candidate's region and places it after twist in the ordered
grouping key. The upward scan still matches by extruder, center, and
radius tolerance. A matched span uses the cap of the candidate that
seeded it, not a print-wide setting or the cap of a later layer.

Promote the persisted option into effective region options and add it to
`HoleId` in `project_slice/hole_to_polyhole.rs`. The existing post-
compensation transform passes the key's cap to `create_polyholes` in
`hole_to_polyhole/polyhole.rs`. The edge count is the smaller of the cap
and the existing radius/nozzle count, which has a minimum of three.
`PrintConfig.cpp:8589–8596` sets the cap's minimum to three and default
to 50. Circularity, span matching, nozzle selection, and twisted
variant order remain unchanged.

Slice the same synthetic cylindrical hole with conversion enabled and
twist disabled. At cap 6 its first hole wall has six extrusion segments;
with the default cap 50 the calculated count for this hole is 42. Compare
the complete Native, validated project API, and `ares slice` streams in
both cases.
