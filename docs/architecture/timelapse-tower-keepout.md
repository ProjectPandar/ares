# Wipe-tower exclusion in the timelapse position picker

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode/TimelapsePosPicker.cpp:106–129`, subtracts the wipe-tower
footprint from the bed after the bed exclusions and before clipping to each
nozzle's printable area. It translates the generated tower bounding box by
the fake tower's XY position, truncating the position to whole millimeters
before scaling it. The resulting rectangle is expanded by half the nozzle
clearance radius for by-layer printing (`:274–291`). The tower bounds are
unrotated here; do not substitute the rotated first-layer hull or infer a
keepout from the last wipe move. `src/libslic3r/Print.cpp:5460,5491–5495`
provides the Type1 generated bounds and fake tower placement.

Port this subtraction in
`crates/ares-core/src/project_slice/gcode_emit/timelapse_pos.rs`, using the
prepared Type1 tower geometry for traditional by-layer timelapse. When there
is no prepared tower footprint, preserve the printable area without this
subtraction. The existing object and camera exclusions, opening, and candidate
selection are unchanged (`TimelapsePosPicker.cpp:530–552`). Do not change when
the snapshot is emitted or modify the tower paths. The Type2 footprint and the
picker's other gaps (smooth, by-object, raft, rod limits, and multi-nozzle
selection) are outside this slice.

## Public behavior

In the stock A1 mini two-slot project, the Type1 tower at `(18,120)` makes
Orca select `(129,152)` for the traditional snapshot on all 16 layers. With
the tower disabled, or only its Y position changed to `54`, both slicers
select `(125,152)`. Observe the coordinates through the existing timelapse
placeholders and compare the entire ordered Native, public API, and CLI
G-code with only generator-banner normalization.
