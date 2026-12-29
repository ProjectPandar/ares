# Sequential clearance uses the model hull

## Upstream behavior

`Print::sequential_print_clearance_valid` (`Print.cpp:896-1016` v2.5.5)
checks every printable instance with `ModelObject::convex_hull_2d`, the
projection of each part's cached 3-D convex hull under the instance
transform (`Print.cpp:940-951`). It inflates that hull by the clearance
distance and rejects intersecting inflated hulls with
`STRING_EXCEPT_OBJECT_COLLISION_IN_SEQ_PRINT` (`-63`, Unix exit 193).

The CLI runs arrangement first (`OrcaSlicer.cpp:5297-5727`), then the
volume gate (`:6562-6573`), then `Print::validate` before slicing
(`:7045-7120`). A project whose hull is clear after arrange reaches
slicing and reports "No layers were detected..." through the
`std::exception` catch (`:7280-7285`): the catch writes only
`found slicing or export error for partplate N` to the log and writes the
exception text to stderr. Empty-volume and invalid-repetition messages go
only to the log; Qhull's import warnings precede the stderr text.

## Ares correction

`print/validate/sequential_clearance.rs::instances` built the hull from
the projected raw model vertices instead of the cached 3-D hull. For
`arrange-hull/mirror-minimal.3mf` duplicated to two instances with
by-object printing, the raw 2-D hull is larger than the 3-D hull
projection, so Ares reported the sequential collision after arrange
(exit 193) while 2.5.5 placed the copies clear and reached slicing
(exit 156). Use `plater::convex_hull_2d` for the instance hull.

## Routes and witnesses

`tests/parity/arrange-hull/{duplicate-original,mirror-minimal,duplicate-minimal}.3mf`
with `--slice 0`, `--arrange 1 --slice 0`, and
`--repetitions 2 --arrange 1 --slice 0` are covered by the parity test:
the log gets only the plain caught-slicing or invalid-params record, the
stderr suffix carries the exception text, and the two-copy by-object
arrange route exits 156 with the no-layers message.


## Exact instance frame and offset order

`Print.cpp:941-951` does not hull the instance at its world matrix. It rebuilds
the instance frame from `rotation`, `scaling_factor` and `mirror` with XY
translation zero (`assemble_transform({0, 0, offset.z}, ...)`; skew from a 3MF
matrix is dropped), computes `ModelObject::convex_hull_2d` in that centred
frame, calls `offset(hull, obj_distance, jtRound, scale_(0.1)).front()`, and
only then translates the inflated polygon by `instance.shift -
center_offset()`, the integer `Point::new_scale(instance offset)` truncated at
`PrintApply.cpp:206`/`PrintObject.cpp:159,179`.

Ares `sequential_clearance.rs` previously hulled with the full instance matrix
at the final world position, so skew and world-position round joins changed the
polygon. It now uses the centred `instance_hull_frame`
(`plater/arrange_job/polygon.rs`, `transformation::assemble_transform` frame
from rotation, scaling_factor and mirror with skew dropped), inflates that
local hull, then translates by the truncated instance offset before
intersection.
The vertical y-overlap test consumes the bounding box of the same translated
inflated polygon (`Print.cpp:1168-1180`); `colliding_bed_exclusion`
(`Print.cpp:952-986`) remains independent of the hull and keeps using the
instance transform (Ares `layered_exclusion::collision_message`).

Witness: `tests/parity/sequential-clearance-skewed/witness.3mf` has two copies
of `cube10.stl` printed by object at clearance radius 20: one at (100,100), the
other at (131.45,100) rotated 30 degrees, non-uniformly scaled (1.3, 0.7) and
sheared (0.8). Native accepts (exit 0); the old full-matrix/world-offset frame
refused with exit 193 and `cube10.stl is too close to others, and collisions
may be caused.`.


## Additional route checks

The same three `arrange-hull` projects were checked on `--slice 1`
(`compare_case` covers the raw projects) and on bare `--arrange 1` /
`--repetitions 2` without a slicing action. In the latter case both engines
take the no-action GUI fallback (`OrcaSlicer.cpp:1523`): the CLI now prints
`Neither DISPLAY nor a Wayland socket found, GUI mode not available.` on
stderr, matching Native's exit 1 and stderr bytes. `--inspect-mesh` returns
exit 0 and the same JSON summary shape; its only differences on these
degenerate meshes are the temporary input path in `sources`, Native's Qhull
stderr prefix, and a one-ULP facet-center rounding in
`duplicate-original.3mf`.
