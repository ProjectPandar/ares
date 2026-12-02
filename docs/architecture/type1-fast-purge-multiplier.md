# Type1 Fast purge multiplier

OrcaSlicer v2.5.0 `Print.cpp:5398–5405` selects the physical extruder's
`flush_multiplier_fast` in Fast mode and `flush_multiplier` in Default and
Saving modes. The Type1 planner multiplies the raw flush matrix entry before
allocating purge to model extrusions and subtracting the grab volume. The
multiplier and product use `float` in every mode, as in `Print::_make_wipe_tower`.
The planned purge then feeds the Type1 change-script lengths in
`GCode.cpp:1333–1335,1455–1469`.

Use the existing typed project options in `gcode_emit/wipe_tower/type1/planning.rs`.
For a defined-XY, two-filament X1 Carbon witness, hold the ordinary multiplier
at 0.3 and set the Fast multiplier to 1.2. At 280 mm³ in each direction, Fast
uses 336 mm³. The 0.3 multiplier gives 84 mm³, which the change template raises
to 100 mm³. In Default mode the 1.2 setting stays inert. A Fast control with
both multipliers set to 0.3 produces the same flush block and times as Default.

Verify the first unequal flush move in the regression case and compare the
complete Native, public API, and CLI streams, including the time header and
M73 commands, in the Official and Seeded lanes. The change script ends the
wipe with the existing X165 and Y256 coordinates on a single explicit XY move.
