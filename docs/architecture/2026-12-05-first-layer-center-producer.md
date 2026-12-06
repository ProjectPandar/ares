# First-layer center without the wipe tower

Ares base `a81b262778da8ff56e0d3d98412350d4f09510d3` and OrcaSlicer pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## OrcaSlicer producer

`src/libslic3r/GCode.cpp:3994–4000` merges the unscaled
`PrintObject::get_first_layer_bbox` of each print object into a `BoundingBoxf`.
It publishes the resulting box's midpoint as `first_layer_center_no_wipe_tower`.
The source is not `first_layer_print_convex_hull` or any of the
`first_layer_print_min`, `first_layer_print_max`, and `first_layer_print_size`
values (`GCode.cpp:3921–3933`).

- **Default box.** `Print.cpp:3197–3214` merges the first model layer's
  `lslices_bboxes` after shifting them by the first print instance only.
  `PrintObjectSlice.cpp:941–955` derives these boxes from the sliced polygons,
  not extrusion widths or model-wide bounds. The instance shift excludes the
  plate offset (`Print.cpp:7135–7140`). This box does not include support, even
  when support prints on the first layer.
- **Defined brim box.** `Print.cpp:3216–3221` uses the brim box instead if
  `PrintObject::has_brim()` and the box is defined. `Print.hpp:419–423` includes
  positive-width brim other than no-brim, auto brim, and painted brim with
  points, subject to no raft. `Brim.cpp:950–984` forms the per-object box from
  bottom model contours and the first support layer's
  `support_fills.polygons_covered_by_spacing()` for all the object's instances,
  plus the final areas in that object's brim map. The first support layer is
  taken by index, not by matching the first model layer's Z. The spacing
  query uses zero extra epsilon (`ExtrusionEntity.hpp:145–149`). The bottom
  model contours may instead come from the elephant-foot-compensated outline
  when that option applies (`Brim.cpp:95–102, 965–966`). A defined box can include
  support even if auto brim emits no loops. A support slice contour, printed
  brim centerline, or toolpath-width envelope is not a substitute for these inputs.
- **Units and midpoint.** Build the geometry boxes in scaled coordinates, merge
  their unscaled corners in the plate-local frame, and take `(min + max) / 2`
  in double millimeters (`BoundingBox.hpp:256–262, 292–293` and
  `BoundingBox.cpp:227–234`). Do not average object centers, find a hull
  centroid, truncate a scaled midpoint, or apply a second plate translation.
  The parser emits the double using its usual six-significant-digit format
  (`PlaceholderParser.cpp:358–379, 1355`), not a G-code motion formatter.

Skirt, wipe tower, and custom purge moves are not inputs to this center.

## Ares rewrite boundary

Under `crates/ares-core/src/project_slice/gcode_emit/`, derive the object box
at the `footprint` boundary, where instance, support, and brim geometry are
available. `footprint/first_layer.rs::first_layer_object_center` is existing
scaffolding currently called only when preparing a wipe tower. Reuse or
replace it to match the default and defined-brim box rules; its current
signature and approximations do not define the new producer.

Pass the center independently of the general first-layer bounds.
`placeholders/bounds.rs:78–101` currently sets it to the midpoint of those
bounds, and `timelapse.rs:135–158` repeats that insertion after the writer
refresh. Replace those uses with the same per-object value for common template
configuration and time-lapse rendering, including machine end and prints
without a tower. Preserve unrelated tower placeholders and do not let writer
refresh replace the center with broad print bounds. Keep the placeholder
cache keyed to the facts used to build its base configuration.

This slice includes the flat-plate model fallback and the defined flat-brim
box with instance-expanded model contours, first-support spacing coverage,
and owned brim areas. It does not change `first_layer_print_*`, the print
hull, adaptive bed mesh, head-wrap zone, toolpath generation, brim clipping,
or time-lapse insertion, retraction, or safe-position selection. Additional
corrections for belt brim, raft, compensated and painted brim, and nonzero
multi-plate publication are separate. Preserve their existing behavior and
do not port undefined empty-box behavior.

## Public CLI parity

Generate a watertight 20-triangle STL by extruding an L-shaped YZ profile
4 mm in X. The stem is 6 mm deep in Y and 0.8 mm tall; the 0.4 mm thick cap
extends 4 mm beyond the stem on one side. Its asymmetric overhang produces
normal support under that side and keeps the print small.

Use the stock Bambu Lab A1 0.4 nozzle machine, 0.20mm Standard @BBL A1
process, and Bambu PLA Basic @BBL A1 filament. Stage the vendor manifest,
its preset tree and filament library in a temporary directory. At runtime,
replace the machine's included `time_lapse_gcode` template with a comment
that renders both components of `first_layer_center_no_wipe_tower`. Leave
the stock machine-end template, which also consumes the center, unchanged.
Set normal automatic support and run with auto brim. Test two controls on
the same STL: only switch to `brim_type=no_brim`, leaving support on; and
only set `enable_support=0`, leaving auto brim selected. The first checks
that printed support does not enter the model fallback. The second already
matches on the base and checks that a model-only center stays unchanged.

For each input run Ares and the corresponding Native CLI with `--slice 1`,
`--outputdir`, `--load-settings`, and `--load-filaments`, using the same
staged preset paths. Require successful slicing and compare every byte of
`plate_1.gcode` after the existing generator-banner normalization, in both
the official AppImage and seed-replay modes. Do not exclude the rendered
center, the related machine-end move, or any progress or estimate output.
Verify that the support-on inputs actually emit support and that the
support-off input does not. The support-on inputs must match their live
references after the producer change, and the support-off input must remain
equal. Do not store Native output or numeric center expectations in the fixture.
