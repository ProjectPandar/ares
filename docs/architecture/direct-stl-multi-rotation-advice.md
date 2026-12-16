# Rotation advice for multiple STL inputs

This extends [direct STL rotation](direct-stl-allow-rotations.md) to the
loaded-preset plate batch. Source references use OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), under `src/`.

## Upstream behavior

`OrcaSlicer.cpp:1546,1597–1599,5269,5964,6009–6013` reads the rotation
option (default false) and uses it in the global arrangement. The flag
recording an arrangement without rotations starts false. Each executed
arrangement sets it if rotation was disabled. The number of inputs does
not enter this decision. The packer uses the option for its candidate
angles and initial orientation (`libslic3r/Arrange.cpp:395–399,1175–1189`).

If no object lies fully inside the volume before apply,
`OrcaSlicer.cpp:6558–6575` always logs the same diagnostic. After an
unrotated arrangement it also prints the plate and advice to stderr and
uses the bare advice as the −50 report reason. With rotations allowed or
arrangement disabled it keeps the default reason and silent stderr.
A partially overlapping object alongside an inside object can still
trigger −52 (`OrcaSlicer.cpp:6615–6619`).

## Rust boundary

Remove the single-input gates on the parsed option in
`ares-cli/src/direct_stl.rs` and `ares-core/src/project_slice/cli_stl.rs`.
Keep the existing loaded-settings and filament requirements. Pass the
result of `profile_entry::load_profile_slice` through to `state::apply_plate`
for every selected plate. Keep the existing packer, `DiagnosticLog::volume_error`
and −50 mapping. Grounding, Y-axis alignment, printer selection, admission,
saved projects and other export routes are unchanged.

## Live verification

Compare two cubes in either input order with stock Kobra 3 presets. Exercise
the default, explicit false, enabled rotations and disabled arrangement.
Compare both streams, status, log and stable report bytes. Check the
notched model together with the neck mesh on MK4 and X1 Carbon, including
full G-code with only the generator banner removed and a fixed-pose
partial-volume control. Normalize report times only.
