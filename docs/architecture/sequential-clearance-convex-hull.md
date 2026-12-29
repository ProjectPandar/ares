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
