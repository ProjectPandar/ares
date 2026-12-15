# Plate coordinates for the Type1 tower exit wipe

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) selects
Type1 for Bambu Lab printers even when the project stores Type2
(`src/OrcaSlicer.cpp:6992–7005`, `src/libslic3r/Print.hpp:1345–1347`).

## Coordinate conversion

In `src/libslic3r/GCode.cpp:1123–1146,1643–1657`,
`WipeTowerIntegration::append_tcr` rotates and translates the tower path.
It adds the plate origin to the end position for the writer and the last
nozzle position. On a same-height exit, it passes the transformed wipe
points directly to `wipe_tower_point_to_object_point` (`:752–755`),
which subtracts the object origin and scales the coordinates.

`Wipe::wipe` (`:699–710,731–742`) replaces the first stored point with the
actual nozzle position, clips to the wipe distance and divides retraction
between the remaining segments. Adding the plate origin to the tail as
well changes the direction and length of the first segment on later plates.

In `crates/ares-core/src/project_slice/gcode_emit/motion/tower.rs`, separate
plate translation from conversion to the object grid. The same-height exit
in `wipe_tower/type1/emit.rs` uses the transformed tail directly. Keep the
plate translation for nozzle changes and Type2 exits (`GCode.cpp:1252–1255,
1960–1974`). Tower placement, different-height exits, clipping and return
travel are unchanged.

## Verification

Have the Native CLI resave `tests/parity/validation/print-bed-two-plates.3mf`
with `--export-3mf saved.3mf --prime-tower-skip-points=0`. Slice plate 2
in both engines. Check that the first tower ends with an XY wipe before
the first toolchange. Direct returns avoid the unset X read described in
[the tower return decision](2026-10-30-tower-return-travel-uninitialized-read.md)
(`GCode.cpp:1226–1227,1513–1538`).

Repeat on plate 1 of `print-bed-multi-used.3mf` with the same option. For
a towerless control, resave the two-plate source with `--enable-prime-tower=0`
and slice plate 2. Compare the full ordered G-code in all three cases,
normalizing only the generator line. This includes progress, time estimates
and temperature commands.
