# Avoid-crossing boundary uses `Layer::lslices` directly

## Upstream boundary

`PrintObjectSlice.cpp:1463-1502` keeps a single-region layer's region
slices; `PrintObjectSlice.cpp:1557-1558` then calls
`Layer::make_slices` (`Layer.cpp:56-84`). A single-region layer takes the
ordered `ExPolygon` list directly (`Layer.cpp:59-61`), while multi-region
layers unite the region paths with `union_safety_offset_ex`
(`Layer.cpp:62-67`). `AvoidCrossingPerimeters.cpp:1122-1127::get_boundary`
passes `layer.lslices` directly to `inner_offset` and only unites the
offset results afterwards.

The slice can contain a tiny hole touching its contour, for example after
modifier partitioning and `closing_ex` (`PrintObjectSlice.cpp:540-541`) on
a sloped model surface. In the single-region path that hole survives in
`Layer::lslices`; Ares's `inner_offset`
(`AvoidCrossingPerimeters.cpp:1013-1116`) then removes holes
that collapse under the `scale_(0.1f)` probe before the variable inward
offset. A boolean union of the already-built `lslices` is not part of this
upstream path: it turns a boundary-touching hole into an open notch and
changes the avoid-crossing detour.

## Ares boundary and fix

`crates/ares-core/src/project_slice/gcode_emit/emit_helpers.rs:24-62`
(`layer_boundary_slices_rc`) supplies `geometry.layer_slices` for the
avoid-crossing boundary. It previously ran `union_expolygons` over the
traversal object's `PostCompensationPrintObject::lslices` before returning
them. That extra union did not exist upstream and changed the single-region
hole/notch representation.

The fix returns the object's `lslices` slice directly from the cache. This
matches `Layer::lslices` for both the single-region direct list and the
multi-region `union_safety_offset_ex` result already built by
`build_lslices`.

## Witness

`aligned-template-identity/aligned-global45-local45.3mf` with
`reduce_crossing_wall=1`: at layer slice `Z:10.2` Native routes travel to
`G1 X124.389 Y114.389` / `G1 X124.389 Y113.901` / `G1 X124.206 Y113.901`.
The extra union produced the open-notch boundary
`G1 X124.826 Y114.201` / `G1 X124.595 Y113.716` / `G1 X124.206 Y113.901`.
The fixture is covered by `avoid_crossing_collinear.rs::
aligned_template_single_region_boundary_matches_native`.

The same extra union caused the belt rows
`belt-placement/ir3-v2-negative-volume.3mf` and
`belt-placement/ir3-v2-two-negative-volumes.3mf` with the 0.125 mm sweep
settings (`layer_height=0.125`, `initial_layer_print_height=0.225`,
`enable_support=1`, `support_type=tree(auto)`, `reduce_crossing_wall=1`):
at `Z:111.576` Native leaves the boundary at `G1 X93.62 Y2.662 Z111.576`
before `G1 X93.2 Y2.691`, while the extra union finished at
`G1 X93.62 Y2.691`. Both rows are equal after returning `lslices` directly.
