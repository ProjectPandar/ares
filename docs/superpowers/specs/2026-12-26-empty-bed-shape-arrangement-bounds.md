# Empty `printable_area` Arrangement Bounds Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Arrange.cpp:163, 344` (`update_selected_items_inflation`, `get_shrink_bedpts`):
  - Computes `BoundingBox bedbb = Polygon(get_bed_shape(*print_cfg)).bounding_box();`.
- `OrcaSlicer/src/libslic3r/MultiPoint.cpp:100-103` & `OrcaSlicer/src/libslic3r/BoundingBox.hpp:24, 34-36`:
  - `Polygon({}).bounding_box()` constructs a default empty `BoundingBox` (`min = (0, 0)`, `max = (0, 0)`, `defined = false`), yielding `size() = (0, 0)` and `center() = (0, 0)` without aborting.
  - `Arrange.cpp:1259-1288` then dispatches empty `bedpts` to `InfiniteBed(Point(0, 0))`, allowing `--slice 0` on `--load-settings` STL inputs and `--arrange 1 --slice 0` on 3MF projects with `"printable_area": []` to succeed (`rc=0`).

## Rust Destination Boundary

- `crates/ares-core/src/arrangement/params.rs:23-25` (`bed_bounds`):
  - Replace `.expect("a bed shape")` with `.unwrap_or_else(|| BoundingBox::new(Point::new(0, 0), Point::new(0, 0)))` so empty `config.bed_shape` returns the zero bounds matching `BoundingBoxBase()` instead of panicking (`rc=101`), allowing `Bed::from_points(&[])` (`arrangement/types.rs:214`, `Bed::Infinite`) to complete arrangement identically to upstream.

## Included and Deferred Behavior

- **Included**:
  - Empty `"printable_area": []` in `--load-settings` machine presets during STL `--slice 0` and in 3MF `project_settings.config` during `--arrange 1 --slice 0`.
- **Deferred**:
  - Non-empty 1-point and 2-point `printable_area` shapes already succeed cleanly and match upstream.
- **Compatibility Shells**:
  - None; `bed_bounds` directly ports `Polygon(get_bed_shape(*print_cfg)).bounding_box()` in `Arrange.cpp:163, 344`.
