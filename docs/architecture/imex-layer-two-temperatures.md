# Set IMEX heater temperatures on layer two

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) owns this
transition in `GCode.cpp:6906–6955`. Port its parallel-mode branch into
`gcode_emit/machine.rs::append_second_layer_transition`. Iterate the active
physical roster in order. The physical head of the layer’s first printing
filament uses that filament’s temperature. Each other head uses its selected
plate override or the first matching route from the effective physical map
(`IMEXHelpers.cpp:556–575`).

Check the logical slot against the loaded filament count before reading its
selected variant. Emit every positive regular temperature for eligible heads
through the explicitly addressed writer format (`GCodeWriter.cpp:316–355`).
An unchanged initial and regular temperature still produces a command. Primary
and other ordinary modes retain the existing temperature path. Start-template
heating and the firmware-managed XY frame are separate export behavior.

Public CLI cases check ordered layer-two `M104` commands against both references
using distinct loaded temperatures, a plate override with equal first and
regular temperatures, and a single loaded slot on a two-head printer.
