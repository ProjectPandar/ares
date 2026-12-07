# Running maximum Z in layer-change G-code

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) exposes `layer_z` and `max_layer_z` through `GCode::process_layer_change_gcode` (`src/libslic3r/GCode.cpp:6106–6112`). `layer_z` is the nominal Z of the current layer. `max_layer_z` is the running maximum in the writer Z domain (`GCode.cpp:6215–6226,6686–6697`). In a sequential print, the maximum can still belong to the previous object when the next object starts.

Bind `max_layer_z` in `layer_gcode.rs::append_layer_change` using the value already passed in `LayerTemplateContext`. The layer boundary owns the running maximum. This binding covers both the regular layer boundary and the belt apron through their shared renderer.

Orca's uninitialized `e_retracted` read on shared extruders is excluded. `Extruder::reset` initializes the shared retraction vector, while the placeholder getter reads the uninitialized private member (`Extruder.hpp:17–28,62` and `GCode.cpp:2252–2260`). The fixtures expand only height placeholders.

## Whole-stream parity

Derive a pair from `tests/parity/no-move-z-lift/kobra3-by-object-stock-hop.3mf` by appending a comment to `layer_change_gcode`. The first layer of the second object is at `layer_z = 0.2` and has `max_layer_z = 9.96`. Assert both values in the corresponding Native streams at that boundary. The control expands `layer_z` and matches Native throughout. The maximum-Z case currently fails in template expansion with an undefined variable. After the binding, require the complete API and CLI streams to match Native with `golden::compare_ordered_bytes_generator_only` in both `parity-official` and `parity-seeded`.
