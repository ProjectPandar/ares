# Post-approach Z restatement for an undefined generator position

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) preserves two
independent states during a manual first filament approach. In
`GCode.cpp:9363–9374`, `_extrude_piece` snapshots `_last_pos_undefined` before
calling `travel_to`. The combined XYZ approach can then define the generator
position and reach nominal Z, but the saved snapshot remains true. The
following `GCode.cpp:9378–9382` call to `travel_to_z(m_nominal_z, …, true)`
therefore remains required. `GCodeWriter.cpp:1156–1199` handles this forced
call without applying the ordinary same-Z suppression, emitting the separate
nominal-Z line.

The first manual filament change reaches this path because
`GCode.cpp:11344–11376` skips the first change macro, including its writer
clarity update, while `GCode.cpp:11469–11472` still invalidates the generator
position. The writer remains clear and the generator is undefined at approach
entry. This is a general undefined-at-entry rule, not an X1C or
`manual_filament_change` special case.

## Implementation boundary

Carry the existing pre-travel undefined-generator snapshot into the existing
post-approach writer-restatement decision. On the clear-writer branch where a
combined XYZ approach already sets nominal Z, request the writer's forced
nominal-Z travel when that snapshot was true. Preserve the separate generator
position and writer clarity flags; do not clear the writer during the skipped
macro, alter approach coordinates, add a printer or manual-mode condition,
or change M73 processing. Keep ordinary same-Z suppression for approaches that
were defined at entry.

The Rust destination is the existing motion path boundary:
`motion/path/start_travel.rs:89–90` captures the generator-position state,
`motion/path/start_travel/approach/move_emit.rs:164–185` reports the clear-
writer cancelled-lift XYZ outcome, and
`motion/path/start_travel/restate.rs:71–74` decides whether to emit the
post-approach restatement. This slice ports the upstream snapshot and forced
writer branch only. Layer-change pending state, sloped unlift behavior, tower
entry restoration, processor progress placement, macro parsing, and other
approach outcomes remain unchanged.

## Verification

Add public-API whole-file comparisons using the existing towerless
multi-filament fixture and runtime-derived manual-on and manual-off projects.
The manual-on output must contain the separate nominal-Z line immediately
before the following progress and unretract lines, in the same order as
Native. The manual-off control must remain byte-identical to Native. Run both
official and seeded reference modes with strict whole-file comparison; retain
startup, eager-lift, and Type2 nominal-Z approach controls. Do not strip Z,
M73, or unretract lines and do not normalize their ordering. No committed
Native output is part of this slice.

## Deferred behavior

This slice does not revise manual tool-change accounting, M73 generation,
writer clearing, approach planning, layer-Z restoration, tool-tower behavior,
or any path whose generator position was defined at approach entry. Any
neighboring discrepancy outside the strict whole-file case requires its own
upstream source boundary and test premise.
