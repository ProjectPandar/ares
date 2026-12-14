# 3MF object member order

Upstream writes each `3D/Objects/*.model` member from a
`tbb::parallel_for` body and inserts it into the archive under a mutex
(`src/libslic3r/Format/bbs_3mf.cpp:7467-7497`). The mutex serializes the
insertion, not the scheduling of the parallel bodies, so the member order is
not fixed. On the same input, Native has been observed writing both
`3D/Objects/cube10.stl_1.model`, `3D/Objects/cube10.stl_3.model` and
`3D/Objects/cube10.stl_3.model`, `3D/Objects/cube10.stl_1.model`.

The sliced-3MF comparator and the unsliced one (`compare_archive_members`)
therefore treat the object model members as an unordered set: same names, same bytes, same count, and the same ZIP metadata
per member. Every other member keeps its strict position, and the comparator
asserts that the object span and the remaining members stay aligned before
comparing them pairwise. A test must not add a strict name-order loop over
the whole archive before calling the comparator, because that would reject
the parallel order above.
