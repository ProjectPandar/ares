# Snapmaker U1 configured nozzle variants

## Boundary

These saved-project comparisons use OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) as the authority. `PrintConfig.cpp:148–155` and `PrintRegion.cpp:58–61` select a role's nozzle diameter. For non-BBL printers, that selection uses the logical filament index. `GCodeWriter.cpp:803–828` selects the mapped extruder internally but emits the logical filament ID on the non-BBL tool command. `Print.cpp:2779–2806` rejects a multi-bed printer's used filament when the selected plate's temperature is zero.

The Rust boundaries are the public saved-project CLI and core slicing entry, including `print/validate/bed_filament.rs` and `project_slice/gcode_emit/motion/tool_selection.rs` in `ares-core`. No slicing behavior changes in this slice. The existing parity runner supplies stock preset documents and invokes the source behavior; no new slicer or comparison path is introduced.

## Cases

- Use the stock U1 0.2, 0.6, and 0.8 machine, process, and compatible Generic PLA presets. For each variant, slice a single-tool cube and a two-object case with manual assignments to the first and second tools. Select High Temp Plate, which the filaments support. Leave the stock tower configuration intact.
- Use the stock U1 0.4+0.6 machine and process with a compatible stock PLA. Set bridge line width to 0.4 mm to satisfy `PrintConfig.cpp:12584–12610`, and select High Temp Plate. Use logical slots 1 and 3 on physical extruders 1 and 3, with unused slot 2 retained for indexing. Set the third bit of slot 3's printable mask to allow that assignment (`OrcaSlicer.cpp:6891–6907`). The result must select T0 and T2 and emit outer walls at the respective diameters' configured widths (0.42 mm and 0.63 mm).
- Keep the original Cool Plate input as its own public rejection case, with the Native diagnostic and no generated toolpaths.

For each successful input, compare the complete ordered output in the official and seed-replay paths with the supplied preset catalog and the existing generator-only comparator. Check observable tool and extrusion behavior rather than treating serialized settings as proof of execution. Generate the synthetic projects from stock presets and simple meshes; do not store Native output in the repository.

Default-mask admission, validation during unsliced export, other bed and material combinations, and the unmodified stock sweep are outside this slice.
