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
  refreshes `printable_area` to the Creality preset's `0x0..220x220` while the
  stored tower position is `15,220`; Ares now refits the tower after the
  profile overlay (`docs/architecture/web-project-prime-tower-reload.md`), so
  the session route slices instead of reporting the post-slice unprintable
  area error (`OrcaSlicer.cpp:7199-7205`).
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
