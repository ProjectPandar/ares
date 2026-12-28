# Empty printable area keeps the undefined zero bed box

## Boundary and authority

`get_bed_shape` (`PrintConfig.cpp:13808-13852`) turns `printable_area: []` and
`[[]]` into an empty point list. Upstream helpers then use the default
undefined `BoundingBox` (`BoundingBox.hpp:24,98-112`): `min == max == (0, 0)`,
size zero, centre zero. Consequently:

- `Arrange.cpp:163,189-192,217-219` computes zero bed size and margins against
  that box instead of crashing;
- `Arrange.cpp:354-365` returns an empty bed point list, and
  `call_with_bed` (`:1280-1286`) selects `InfiniteBed{}` centered at `(0, 0)`;
- `IMEXArrange.cpp:92-94` constructs its `bed_bb` from the empty point set as
  zero bounds; `room_in` (`:127-135`) finds no positive room;
- `WipeTower::move_box_inside_polygon` (`GCode/WipeTower.cpp:1829-1836`)
  returns zero shift for an empty polygon set;
- `BuildVolume.cpp:35-39` keeps zero extents, and `GCode.cpp:3887` inserts
  `print_bed_min`, `print_bed_max` and `print_bed_size` as `(0, 0)` so custom
  G-code `print_bed_max[1]` resolves to zero.

## Ares boundary and rule

Use the same zero undefined box whenever a bed/printable-area point set is
empty:

- `arrangement/params.rs::bed_bounds` and `arrangement/imex.rs` use
  `BoundingBox::new(0, 0, 0, 0)` instead of `expect`;
- `plate_bounds::shape` returns zero bounds for an empty area, so the plate
  grid is a zero-size box around the origin rather than an inverted
  `MAX/MIN` range;
- `project_slice/state/print_volume.rs::extents` returns zero bounds for an
  empty area;
- `placeholders/bounds.rs::insert_print_bed_bounds` inserts zero
  `print_bed_min`/`max`/`size` instead of omitting the variables;
- `plater/plate_list/tower_default.rs::move_box_inside_polygon` returns zero
  shift for an empty bed polygon.

The saved-project arrange path also records `!allow_rotations` for the
pre-apply empty-volume reason (`OrcaSlicer.cpp:6013`), so a saved project
whose empty bed leaves no object inside reports the arrange reason instead of
the generic empty-plate message.

The arranger then uses its existing `Bed::Infinite` center at `(0, 0)` and the
invalid bed classification's overlap check accepts the centered object, so
the CLI slice succeeds like Native.

## Failure model

Panicking on `expect`, producing infinite bed extents, dropping the instance
from plate membership, failing placeholder parsing for custom G-code, or
rejecting the arranged object from the print volume all diverge.
