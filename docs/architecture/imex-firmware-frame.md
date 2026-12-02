# IMEX firmware-managed print coordinates

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) derives its
offset at export from the selected print object’s mode, the printer’s IMEX
settings, and the plate-local printable area. `Print.cpp:4527–4558` and
`IMEXHelpers.cpp:634–642` use the center of the primary zone when
`imex_firmware_managed_zones` is enabled on an IMEX printer. Primary, empty and
unresolved modes and layouts without a primary zone have a zero offset.

In `gcode_emit/motion/origin.rs`, derive that shift using the existing zone
layout. Install the physical plate origin plus the shift on the writer as in
`Print.cpp:4008–4016` and `GCode.hpp:270–274`. The processor keeps its existing
physical plate origin. Model geometry, the generator’s local origin, and mode
templates retain their own coordinate roles. Klipper object centers and
polygons follow print space as in `GCode.cpp:11490–11501,11546–11553`.

Public CLI comparisons use pairs of template-free IDEX Copy and Mirror
projects that differ only in the firmware flag. Compare positive-extrusion XY/E
moves and object definitions against both references and check that the flag
shifts both XY outputs by the primary zone center while preserving extrusion.
