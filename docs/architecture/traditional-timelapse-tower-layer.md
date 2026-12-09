# Traditional timelapse on tower layers

OrcaSlicer derives `has_wipe_tower` from the current layer's tool schedule and the live tower integration (`GCode.cpp:6723`). The traditional i3 snapshot between perimeters and infill requires `!has_wipe_tower` in both object traversal paths (`GCode.cpp:7771–7777,8072–8079`). On a tower layer, the existing non-empty tower-entry hook can take the snapshot after the preceding object's infill (`GCode.cpp:7510–7531`).

Ares uses the same per-layer tower predicate when enabling the pre-infill interlude. A stock two-color A1 mini job must emit its first snapshot after the first bottom infill and before the first tower block. With only the tower disabled, that snapshot must precede the bottom infill. Both projects must match Native across the complete API and CLI streams, including retraction, object labels, and timing.
