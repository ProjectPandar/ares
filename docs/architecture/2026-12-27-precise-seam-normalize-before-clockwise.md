# Precise Seam Normalization Before Clockwise Loop Orientation (`SeamPlacer.cpp:524-533,676-681`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:522-533`:
  - When precise-seam modifiers exist, `extract_perimeter_polygons` removes consecutive duplicate points and the repeated closing point from each perimeter polygon before `process_perimeter_polygon`.
- `OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:676-681`:
  - `process_perimeter_polygon` copies the normalized polygon and calls `polygon.make_counter_clockwise()`, which reverses a clockwise polygon after the closing point has been removed; that reversal rotates the candidate start vertex.
- The resulting candidate order feeds aligned seam selection and weak modifier zones (`:687-710,882-962`).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/seam_candidates.rs::process_polygon`:
  - When strong or weak precise-seam modifiers are present, remove consecutive duplicates and the closing point before `signed_area` / `points.reverse()`; keep the existing normalization inside `prepare_precise_polygon` as an idempotent guard.
  - Without precise-seam modifiers, preserve the existing candidate order and behavior.

## Included Upstream Behavior

- Outer walls, holes, and multi-path loops with precise-seam modifiers select the same seam candidate and starting vertex as Native for `wall_direction` `cw`, `ccw`, and `auto`.

## Deferred Upstream Behavior

- Seam placement on projects without precise-seam modifiers is unchanged.
