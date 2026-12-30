# `--info` volume uses the pre-centering mesh statistics

## Upstream boundary

`ModelObject::raw_mesh` (`Model.cpp:1703-1715`) copies each model volume's
`TriangleMesh` and applies its matrix. `ModelVolume::center_geometry_after_creation`
(`Model.cpp:2806-2820`) translates the stored vertices with
`TriangleMesh::translate`, which updates bounds but leaves the cached
`TriangleMeshStats::volume` unchanged (`TriangleMesh.cpp:287-300`); that volume
was computed on the uncentered vertices by `fill_initial_stats`
(`TriangleMesh.cpp:61-70`, `its_volume` `:1479-1498`). `ModelObject::print_info`
(`Model.cpp:2613`) prints that cached, determinant-scaled volume.

## Ares destination

`crates/ares-core/src/project/load/mesh_prepare.rs` centered the loaded 3MF
mesh vertices and kept the volume lazy, so `ProjectMesh::stats_volume` became
`its_volume` on the already-centered f32 vertices. Centering changes float
coordinates before the `its_volume` sum and moves it by a few f32 ulps on some
meshes. The loader now computes `its_volume` on the uncentered vertices after
winding correction and stores it as the mesh's cached statistics volume, matching
the upstream cached value that `raw_mesh` scales by the volume determinant.

Included: 3MF/AMF/prusa mesh preparation cached volume (`mesh_prepare::prepare`)
and `ProjectMesh::set_stats_volume`.

Deferred: mesh editing operations that intentionally recompute volume follow
their own existing cached-volume paths.

## Witness

`--info` on `pressure-equalizer-real-geometry/pe-high-precision.3mf`,
`auto-brim-first-instance-height/first-instance-z-scaled.3mf`,
`auto-brim-first-instance-height/second-instance-z-scaled.3mf`,
`hole-to-polyhole/twisted-43-sincos.3mf` and
`hole-to-polyhole/untwisted-fine-radius.3mf`: Ares reported volumes differing
from the reference by 6 to 8 decimal places after centering; the cached
pre-centering volume matches byte-for-byte.
