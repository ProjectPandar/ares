# Premise: belt By-object printing with GUI custom layer G-code

## Scope

A one-filament belt plate with two distinct model objects may use By-object
sequencing while its active plate contains GUI-made custom layer G-code events.
The event types in this premise are pause, custom, and color change.

The witness uses `tests/parity/belt-placement/by-object.3mf` with
`print_sequence = by object`, no support, no brim, and a non-empty
`Metadata/custom_gcode_per_layer.xml` entry at the first matching belt layer.
The controls use the same event records with `print_sequence = by layer`, plus
By-object and By-layer projects with no custom event.

## Native behavior

The source boundary is OrcaSlicer v2.5.0 source, pinned to revision
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`GCode.cpp:6969–6972` emits per-print-Z custom G-code only when
`single_object_instance_idx == size_t(-1)`, which is the non-sequential path.
Native accepts a By-object plate with custom event records but skips their
per-Z emission during sequential object processing.

`GCode.cpp:5697–5774` emits pause and custom events for the non-sequential
path. The color-change block is compiled out at `GCode.cpp:5725–5755`, so the
one-filament color-change control produces no color-change command on this
printer.

## Implementation boundary

Remove only the non-empty plate custom-G-code rejection from
`crates/ares-core/src/project_slice/belt/sequential_admission.rs`.

Gate `layer_tools.custom_gcode` emission in
`crates/ares-core/src/project_slice/gcode_emit/layers/boundary.rs:384–385` so
custom per-Z events are appended only for the non-sequential path, matching
Native `GCode.cpp:6969–6972`. Preserve event emission for By-layer controls and
all other belt and sequential predicates.

The complete ordered G-code comparison must pass for pause, custom, and color
By-object cases and their controls in both Native lanes.
