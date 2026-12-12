# Height-range extruder above the filament count

`x1c-range-extruder-3-of-2.3mf` is an OrcaSlicer 2.5.0 GUI save of the X1C table-colours project after
assign 3, assign 2, Delete slot 3 and Undo (two filaments). A 4-8 mm height range with `extruder` 3 and
`layer_height` 0.2 was added to `Metadata/layer_config_ranges.xml`, and the file was then resaved by the
Native CLI (`--export-3mf`). That resave sets the object `extruder` to 1 (`bbs_3mf.cpp:2376-2384`) and keeps the range
`extruder` 3, since height-range options are read verbatim (`bbs_3mf.cpp:3083-3102`).

Input SHA256:
`a0f709083a9ff188635e26675e44e8bce73b14b7949133f36b288d149443006a`.

Native slices the range on filament 1 (`PrintObject.cpp:4424-4430`). The raw 3 still counts as a used
filament (`Print.cpp:705-726`), so the printed config keeps the prime tower on and independent support
layer height off. The public API/CLI test uses live Native double replay and the complete generator-only
comparator. Native outputs are not committed.
