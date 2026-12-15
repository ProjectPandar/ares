# Filament change sequences in sliced 3MF exports

## Native behavior

In OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`libslic3r/GCode.cpp:4725,4807,4996–5029` keeps each layer's extruders
in print order. It sorts a copy for the range table. The change sequence
uses the original order across layers and, for sequential printing,
across instances. A change of filament or nozzle appends both IDs.
Consecutive uses of one filament on one nozzle collapse to a single pair.

`GCode.cpp:3421,6733,10900–10919` applies the published grouping when
available. `MultiNozzleUtils.cpp:319–336` maps the assigned nozzle to
its physical extruder for each slot. Without a published result the
applied filament map stays in effect. `GCode.cpp:4969,5019–5021,5033–5036`
converts positive heads to zero-based indices and uses zero for missing
or nonpositive assignments. The assignment array includes unused slots.

`Print.cpp:4017` and `slic3r/GUI/PartPlate.cpp:8478–8480` pass these
vectors to `libslic3r/Format/bbs_3mf.cpp:8662–8697`. In the static case
`Metadata/filament_sequence.json` stores one-based filament IDs in
`sequence`, zero-based heads in `nozzle_sequence`, and the complete
`optimal_assignment`. Unsliced plates retain empty arrays.

## Rust boundary and verification

In `ares-core`, collect changes while visiting the ordered layers in
`project_slice/gcode_emit/layer_filaments.rs`. Pass them and the published
physical assignments through the existing archive data. Replace the
single-entry sequence in `project/export/xml.rs`. Keep the plate option
maps separate from the assignments used by G-code. Dynamic nozzle
switching, changes to grouping, and slice statistics are outside this
slice.

Resave tracked inputs with the Native CLI. Compare the complete compact
JSON member from both sliced exports and their stable reports. Exercise
two filaments sharing a nozzle, reversed head assignments, unused slots
including a mixed filament, and by-object printing. A single-slot project
checks that repeated use of one tool still produces one entry.
