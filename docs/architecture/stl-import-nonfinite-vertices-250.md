# STL import of non-finite vertices

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`deps_src/admesh/stlinit.cpp:225-310,334-340` (`stl_read`, `stl_allocate`):
`stl_allocate` value-initializes every facet slot, and `stl_read` skips a
facet whose vertex coordinates contain a NaN (`:297-306`). The skipped slot
therefore remains a zeroed facet (`:337`). Infinite finite-format coordinates
are not tested by `isnan` and are stored like ordinary coordinates (`:308`);
infinite normals are also read without rejection. Later repair removes the
all-zero repeated-corner slot by swap-removal (`connect.cpp:441-454`) and
removes isolated infinite facets with the ordinary unconnected pass.

## Included behavior

- Binary and ASCII readers store finite and infinite vertex coordinates;
  a facet with any NaN vertex coordinate leaves a zeroed facet slot at its
  input position instead of failing the file.
- Read statistics (`min`/`max`, `shortest_edge`, `bounding_diameter`) are
  collected while reading, after the NaN skip (`stlinit.cpp:297-310`), so a
  skipped slot changes neither the first facet nor the bounding box; a real
  all-zero facet still counts, and an all-skipped file keeps zero statistics.
- The ASCII facet normal uses the three-token parser, with a non-numeric
  normal reset to zero as in `stlinit.cpp:272-279`; non-finite normal tokens
  are accepted.
- Normal directions, volume, shared vertices, and repair see the same facets
  as upstream after NaN-slot and repeated-corner handling. Row-7 binary and
  ASCII witnesses (`nan_extra_facet`, `b_nan_first/middle/last/replaces`,
  `b_inf_extra/open`, `a_nan_vertex`, `a_nan_vertex_first`, `a_inf_vertex`)
  match Native.

## Deferred

ASCII line counting, cursor grammar, and arbitrary normal words remain chain 3
(`stlinit.cpp:129-155,241-282`). Binary/ASCII non-finite normal strings outside
the tokens accepted by the existing charset remain chain 3.

## Surviving infinite vertices and UB boundary

When an infinite vertex belongs to a connected facet it survives import repair
(`a_overflow_vertex`). Native downstream transforms turn that geometry into NaN
bounding boxes and the slicing route ends with CLI 206; downstream placement,
sorting, and coordinate conversion of non-finite mesh vertices are undefined in
Native. Ares accepts the import (`load_model` returns the repaired indexed
geometry, as `stlinit.cpp` does) but refuses to build a slicing/export/3D
project volume with surviving non-finite coordinates using
`SliceError::NonFiniteStlGeometry`. The UB boundary and refusal are recorded in
[ARD-0120](ard-0120-stl-nonfinite-vertices.md).

## Tests

Public CLI tests compare binary STL bytes with Native for NaN slots in first,
replaced and extra positions, infinite extra/open facets, and ASCII NaN/Inf
facets; a sliced removed-infinite-facet control compares complete G-code; the
surviving infinite vertex case records Native's 206 and verifies Ares's typed
refusal. Fixtures are generated in the test, not committed as STL files.
