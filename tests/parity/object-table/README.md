# Object/Part Parameter Table saved fixtures (OrcaSlicer v2.5.5)

`printable_wall5_255.3mf` and `part_wall5_255.3mf` were saved by the original
OrcaSlicer v2.5.5 window through `gui-probe --orca 2.5.5`:

- `printable_wall5_255.3mf` starts from `tests/parity/adaptive-cubic-bodies/x1c-adaptive.3mf`,
  unchecks Printable for the object, sets Wall loops to 5 in the Parameter Table
  (`Edit in Parameter Table`), and saves the project.
- `part_wall5_255.3mf` starts from
  `tests/parity/coints-comma-regression/seam-variant.3mf`, unchecks Printable for the
  object, sets the first part's Wall loops to 5 in the Parameter Table, and saves the
  project (the second part keeps its Wall loops 2 override).

- `outer_wall180_object_255.3mf` starts from
  `tests/parity/adaptive-cubic-bodies/x1c-adaptive.3mf` and sets the object's Outer wall
  speed to 180 in the Parameter Table (`Edit in Parameter Table`), keeping the inherited
  second nozzle variant (`180,350`).
- `outer_wall180_part_255.3mf` starts from
  `tests/parity/coints-comma-regression/seam-variant.3mf` and sets the first part's Outer
  wall speed to 180 in the Parameter Table (`180,350`).
