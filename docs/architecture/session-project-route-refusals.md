# Session project route shared refusals and tower fit

Status: Accepted slice note.

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

TODO 614's remaining session-only classes were checked against the original
plater:

- `support-continuity/floating-indep0` and `floating-indep1`: the original
  plater slice exits 156 with `cube10.stl: One object has an empty first layer
  and can't be printed.` (shared `Print.cpp` empty-first-layer check); no Ares
  repair needed.
- `cli-saved-unsliced-overrides/saved`: the original full plater config
  refreshes `printable_area` to the Creality preset's `0x0..220x220`; the
  object's skirt reaches x=-2.528/y=-2.56 (past the 2 mm plate tolerance),
  while the stored tower position is `15,220`. `Print.cpp:1673-1699` gates the
  tower hull with `has_wipe_tower`; a degenerate hull (`width=depth=0`) offsets
  to an empty `offset()`, so every tower clearance check passes; Ares now
  follows the same gated empty hull and empty offset without an early return
  (`print/validate/estimated_tower.rs`). The GUI keeps the exported G-code
  when only `GCodeProcessor::check_multi_extruder_gcode_valid` reports the
  retained path outside the refreshed plate (`GLCanvas3D` warning); the
  original CLI exits 154/-102 with the same retained `plate_1.gcode`, and Ares
  now returns that retained result on the plater session route instead of
  rejecting it. The original plater slice of the exported config and the Ares
  session G-code agree.
- `saved-many-plates/smaller-saved-bed`: the tower fit lets plate 1 slice; the
  original plater slice of plate 2 also exits 206 with `The plate has nothing
  to slice` because the saved `neck.stl` lies outside the refreshed Anycubic
  printable area. Ares intentionally keeps that shared refusal.

- The 29 prime-tower projects still refused after the reload fit are
  original refusals too: 26 carry `wipe_tower_rotation_angle=90` under
  Snapmaker J1/Prusa XL, where `PartPlate.cpp:4060-4086` clamps the unrotated
  footprint (`//float a` is commented out) and `Print.cpp:1524-1545` validates
  the rotated body around `(x,y)`; the 3 BBL X2D projects keep `x=15` while
  `get_extruder_shared_printable_polygon` (`Print.cpp:5027-5038`,
  `:1732-1740`) intersects the two extruder areas starting at `x=20.5`. The
  original plater export+slice exits 192/`LayeredPrintCollision` with the same
  message. The A fit port remains in the session route for projects whose
  clamp actually changes the stored position (e.g. the tower fixture with
  rotation 0).

- `partial-volume/missing-record`: the refusal is right, not a regression.
  The original window assigns the object to a plate by its geometry and does
  not slice an object that crosses the plate border. Ares now reports the same
  `Some objects are located over the boundary of the heated bed.` refusal after
  the shared plate-membership reload.
