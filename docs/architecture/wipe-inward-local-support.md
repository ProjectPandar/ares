# Choose inward wipe support at the seam

OrcaSlicer v2.5.0 (`40ecc66f7`) selects the neighbouring wall in
`src/libslic3r/GCode/WipePathHelpers.cpp:495–565`. Both the forward and
reversed candidates use `support_offset_at_start` (lines 737–748 and 865–869).

## Local support

In `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths/wipe_inward/side.rs`,
replace the approximation that uses a distant sample as the default offset.
Across a seam gap, sample along the source path to identify the adjacent
branch. Remove the tangent component only when the remaining normal exceeds
the scaled epsilon. At a shared endpoint the original vector may be the only
usable direction.

Project the actual wall endpoint onto the sampled segment. Keep this local
offset if it exceeds the scaled epsilon and is within the miter limit times
the support distance plus four scaled epsilons. Search that same radius for
aligned segments. The smallest distance divided by alignment wins, with the
local projection retained if no aligned segment is in reach. Without either source
of local support, reject the candidate. A closed seam keeps the existing
direct sample.

## Observable behavior

On the stock MK4 Arachne project, a sample past an inner-wall endpoint can
point away from the material. Reusing it at the seam rejects a valid forward
join and reverses the retract wipe. Compare the complete ordered G-code with
live OrcaSlicer for inward wiping at the default percentage and a small
literal distance. Include a zero-gap control. Check that the printed outer
wall leads to a marked retracting XY wipe. The comparison includes extrusion,
travel and progress commands.

This change leaves wall order, target collection, width limits, seam-area
filtering, candidate validation and retract execution to their respective
upstream boundaries.
