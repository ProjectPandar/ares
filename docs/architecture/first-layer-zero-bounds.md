# Zero first-layer bounds for empty hulls

OrcaSlicer v2.5.0 (`40ecc66f7`) publishes the first-layer print bounds, adaptive
bed-mesh bounds, and first-layer center for every template render even when the
first-layer convex hull is empty.

## OrcaSlicer producer

- `src/libslic3r/Print.cpp:3862-3907` clears `m_first_layer_convex_hull`, unions
  the first-layer islands with brim areas and the lowest belt-brim prologue band
  when present, runs `_make_skirt()`, then calls
  `finalize_first_layer_convex_hull()` (`:4649-4658`). On a tilted belt printer
  the first physical layer can have no sliced polygons while later layers print;
  with no brim, skirt, or wipe tower this leaves the hull empty.
  `Print::first_layer_islands` (`:4442-4464`) only reads the first object layer's
  `lslices` and first support layer, so an empty lead-in layer contributes no
  island polygons.
- `src/libslic3r/GCode.cpp:3890,3925-3933` declares a default `BoundingBoxf`
  whose undefined box is `(0,0)-(0,0)` (`BoundingBox.hpp:24`); an empty point
  range leaves that box unchanged because the range constructor only assigns
  bounds when the range is non-empty (`BoundingBox.hpp:30-36,98-112`). The code
  translates every hull point with `Print::translate_to_print_space` before
  building the box, then always publishes `first_layer_print_min`,
  `first_layer_print_max`, and `first_layer_print_size`. For an empty hull the
  three values are the print-space zero box, not a plate-origin-shifted box.
- `src/libslic3r/GCode.cpp:3970-3992` clamps `bed_mesh_min` and `bed_mesh_max`
  against that same `bbox` and publishes `adaptive_bed_mesh_min`,
  `adaptive_bed_mesh_max`, `bed_mesh_probe_count`, and `bed_mesh_algo` from the
  clamped box. The probe count applies the minimum of three points per axis and
  the bicubic/lagrange selection (`:3977-3990`).
- `src/libslic3r/GCode.cpp:3993-4000` initializes `bbox_wo_wt` as a default
  zero box, merges each object's unscaled `PrintObject::get_first_layer_bbox`,
  takes `BoundingBoxBase::center()` (`BoundingBox.cpp:227-234`), and always
  publishes `first_layer_center_no_wipe_tower`. When no object box is defined
  the published center is `(0,0)`. The object producer itself uses `get_layer(0)`
  slice boxes and, on belt printers, also merges belt-brim areas and prologue
  bands (`Print.cpp:3197-3238`).

## Rust destination

- `crates/ares-core/src/project_slice/gcode_emit/placeholders/bounds.rs::insert_first_layer_bounds`
  always registers `first_layer_center_no_wipe_tower` and
  `first_layer_print_min`, `first_layer_print_max`, `first_layer_print_size`.
  A missing center publisher uses `(0,0)`. Missing hull bounds publish the zero
  box `(0,0)` directly in print space; defined hull bounds keep subtracting the
  plate origin once. The definitions come from `footprint::FirstLayerBounds`
  and `footprint::first_layer_object_center`; this change only gives the absent
  values the upstream default box instead of skipping their registration.
- `insert_adaptive_bed_mesh` runs after the bounds registration and reads those
  values, so the zero box participates in its clamp and probe-count calculation
  without a separate path.
- `first_layer_print_convex_hull` emission and the hull/bounds producers keep
  their existing results; an empty hull is already published as an empty list.

## Included behaviour

- Templates using `first_layer_print_min`, `first_layer_print_max`,
  `first_layer_print_size`, `first_layer_center_no_wipe_tower`, and the adaptive
  bed-mesh placeholders render successfully on a belt printer whose first model
  layer has no polygons and whose hull is empty, matching Native output.
- A tilted cube project with a template consuming all of those placeholders
  matches Native across the complete generated G-code.
- The stock MK4 project sliced with `belt_printer=1` matches Native in the
  executable start block through the first layer change; its machine start
  template consumes the first-layer bounds in `M555`.
- Defined first-layer bounds, non-belt machines, and existing belt-brim bounds
  keep their current output.

## Deferred behaviour

- The center producer does not yet merge belt-brim layer/prologue areas into its
  object box (`Print.cpp:3222-3237`); only the default zero center for an
  undefined object box is covered here.
- `in_head_wrap_detect_zone` does not yet include per-instance bounding-box
  projections (`GCode.cpp:3935-3959`).
- `max_print_z` still derives from summed layer heights instead of the highest
  layer `print_z` (`GCode.cpp:3962-3967`).
- Progress-line (`M73`) ordering and wall/seam ordering after the start region
  on the tilted MK4 project differ for unrelated reasons; the MK4 comparison is
  limited to the start region and does not change those later blocks.

## Failure modes

- Returning before registering `first_layer_print_*` leaves template references
  unresolved and fails custom G-code rendering.
- Subtracting the plate origin from the empty default would shift zero bounds on
  plates whose origin is non-zero, while upstream's default box is already zero
  in print space.
- Skipping the zero center leaves templates that reference it unresolved.
- Omitting the zero bounds registration makes the adaptive mesh read its
  bed-mesh extremes instead, producing a much larger probe grid than Native.

## Verification

- Tilt the cube project around the belt X axis at 45 degrees, install a start
  template that renders the minimum, maximum, size, center, convex-hull size,
  adaptive mesh bounds, probe count, and mesh algorithm, and slice with Native
  and Ares. Compare the complete `plate_1.gcode` after the existing
  generator-banner normalization.
- Slice the stock MK4 project with the CLI `--belt-printer=1` override and a
  start template that consumes `first_layer_print_min` and
  `first_layer_print_max` (`M555`). Compare the executable block from
  `; EXECUTABLE_BLOCK_START` through the first `;LAYER_CHANGE` line; the rest of
  the file is excluded because of the deferred progress and ordering
  differences above.
- Run both verification cases in the official and seeded reference modes.
