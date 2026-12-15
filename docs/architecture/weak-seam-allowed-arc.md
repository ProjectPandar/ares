# Keep fitted seams within the allowed arc

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths are relative to `src/libslic3r/GCode`.

## Projection rule

`SeamPlacer.cpp:691–701,749–758,883–885` collects weak modifier segments
independently of painted facet intervals. `PreciseSeam.cpp:968–1026` applies
those segments to the perimeter candidates. A neutral candidate can therefore
have a blocked neighbor even on a model with no seam paint.

`SeamPlacer.cpp:1998–2078` fits a curve to a seam string and projects blended
targets onto the loop. `place_on_loop` at lines 1523–1627 checks every
successful projection against the allowed arc in both directions using the
final candidate types. A neutral walk stops before a blocked point. An
enforced run can extend by the oversampling distance (`SeamPlacer.hpp:150`)
unless its ends are exact, and never extends into a blocked point. When both
limits are exceeded, choose the closer endpoint in XY, favoring the forward
endpoint on a tie.

In `crates/ares-core/src/project_slice/seam_placement/alignment/loop_normal.rs`,
apply the existing `paint_rules::allowed_arc` walks even when the perimeter
has no facet paint metadata. In that case `exact_enforced_ends` is false.
Preserve candidate generation, string selection, fitting, sharp corner
snapping, strong seam restoration and belt coordinates.

## CLI parity

Slice the saved one-slot belt prism with a weak blocked modifier and no
painted facets. With aligned seams the first misplaced projection crosses
the forward limit. Rear placement exercises the reverse limit. Compare the
entire ordered plate G-code against the live reference, normalizing only the
generator line. Repeat with the blocked tag removed and with nearest placement
to cover paths unaffected by the projection change.
