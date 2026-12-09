# Type2 wipe-tower exclusion in traditional timelapse

Extend the [Type1 picker exclusion](timelapse-tower-keepout.md) to prepared
Type2 towers in traditional by-layer prints. This changes the area used to
pick the snapshot position, not when the snapshot or tower is emitted.

## OrcaSlicer source

All source lines refer to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
under `src/libslic3r/`.

- `Print.cpp:5568–5577` records `WipeTower2::get_bbx()` after generation.
  `GCode/WipeTower2.cpp:2132–2135` saves the bounds of the actual first-layer
  polygon (including brim) in tower-local coordinates. `GCode/WipeTower2.hpp:88–100`
  uses these bounds when defined, with a nominal fallback before they exist.
- `Print.cpp:5613–5622` sets the Type2 fake tower position to the saved tower
  position plus the tower-local rib offset **rotated into the bed frame**.
  The offset is zero for a rectangle (`GCode/WipeTower2.hpp:97–100`). The
  picker translates the **unrotated** bounds, not the rotated first-layer
  hull (`GCode/TimelapsePosPicker.cpp:106–121`). Truncate the fake position
  to whole millimeters before scaling, then expand the rectangle by half
  the nozzle clearance radius for by-layer printing (`:274–291`).
- `GCode.cpp:3412–3418` initializes the picker and detects templates naming
  its results. `GCode/TimelapsePosPicker.cpp:29–44,124–129` subtracts the
  tower after bed exclusions and before printable-area clipping for each
  nozzle. `GCode.cpp:6494–6505,6544–6573,6738–6742,7404–7408` routes the
  selected point to the `time_lapse_gcode` placeholders unless the caller
  skips picking or the template does not reference the position. Traditional
  picking uses the current-layer branch (`GCode/TimelapsePosPicker.cpp:469–477`).

Use the prepared Type2 bounds and placement in the existing keepout
subtraction, preserving the Type1 placement rule. Do not infer the shape
from the nominal dimensions, a travel endpoint, or the rotated hull. When
there is no prepared tower footprint, keep the current printable area.
Do not change tower generation, schedule, fit, the picker’s object/camera
exclusions, opening or candidate scoring, or expand the port to smooth or
by-object picking.

## Public behavior

The Xplorer IDEX rectangle at `(225,240)` selects `(264,195,true)` rather
than `(211,254,true)`. The MyToolChanger rib rotated 90° at `(190,210)`
selects `(225,174,true)` rather than `(225,175,true)`. This is observable on
all 50 layer markers per project. Disabling the tower or changing only Y
to `150` for Xplorer or `100` for MyToolChanger restores the latter
positions. The parity tests compare complete ordered Native, API, and CLI
G-code with only the generator banner normalized.
