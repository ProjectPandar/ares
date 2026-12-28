# Preheat target with undefined tool-change travel

`validation/print-bed-multi-used.3mf` with the raft/support settings of sweep 2
prints `M104 T1 S124 N0 ;Multi extruder pre cooling` while Ares prints `S125`.
The preheat arithmetic in `GCodeProcessor::PreCoolingInjector`
(`OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:2156-2164,2378-2425`)
matches Ares `processor/pre_heating/injector.rs`: the cooling drop is
`int(cooling_time * hotend_cooling_rate)` with the same f32 time prefix and
rates, and the generated `M104` is the same when travel is defined.

With the fixture's stock X2D `change_filament_gcode` (no G1 X/Y) and
`prime_tower_skip_points=1`, Native's undefined-X Type-1 tower-entry travel
(`GCode.cpp:1521-1538`, documented in `known-native-differences-1227.md`)
differs in XY (`Y240.397` vs `Y243.265`), changing the 4-hour cumulative time
by 1 s and moving the heating-window boundary; the block's cooling target then
truncates from 96 to 95 °C. Setting `prime_tower_skip_points=0` selects the
defined travel and makes Native and Ares byte-identical, including `S125` and
the total time. No separate preheat repair is needed; the fixture with
`prime_tower_skip_points=0` is kept as a regression witness.
