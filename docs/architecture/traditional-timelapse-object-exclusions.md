# Object exclusions for traditional timelapse

## OrcaSlicer source

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode/TimelapsePosPicker.cpp`, owns the current-layer picker.

- `pick_pos_for_curr_layer` at lines 513–534 passes the full print object
  list to `collect_object_slices_data` and `collect_limit_areas_for_camera`
  for by-layer printing. `collect_object_slices_data` at lines 144–178 visits
  every instance. When its Z bounds intersect the current height range, it
  expands the instance's XY rectangle by half the nozzle clearance radius.
  The range predicate compares millimeter coordinates converted to integers.
- `collect_limit_areas_for_camera` at lines 182–188 collects a polygon from
  the first instance of each print object. `get_limit_area_for_camera` at
  lines 356–371 uses the same bbox in the bed plane and inflates it by
  `sqrt(2) * (int(clearance_radius) / 2)`, with integer division. The
  instance bbox comes from `get_real_instance_bbox` at lines 335–354, which
  removes the plate offset in XY and adds the raft height to maximum Z.
- `pick_pos_for_curr_layer` at lines 530–552 subtracts the union of those
  exclusions from the picture nozzle's printable area and opens it by
  5 mm. `get_objects_center` at lines 563–582 averages the instance centers
  after rounding the individual bounding-box endpoints to millimeters.
  `pick_pos_internal` at lines 397–414 uses that center and, when present,
  scores boundary candidates by L1 distance to the farthest point.
  `GCode.cpp:6554–6558` provides that target in plate-relative coordinates.

## Rust boundary

In `crates/ares-core/src/project_slice/gcode_emit/timelapse_pos.rs`,
`position` at line 230 takes one bbox from `footprint::model_bounds`, which
selects the project's first object and first instance at
`footprint.rs:20–27`. `position` feeds the same box into both exclusions
at lines 282–295 and takes its center at lines 309–313. Replace that
single-box approximation for traditional by-layer prints with the
per-instance projections, per-object camera polygons, and averaged
center described above. Use plate-relative instance bounds and the
current nozzle height range. The slice covers non-raft projects. Smooth
and by-object picking, raft adjustments, bed and tower exclusions,
photo-head selection, and snapshot scheduling are outside its scope.

## Public behavior

For a three-cube H2C project with traditional timelapse and a prime
tower, the rightmost camera exclusion ends near X200.282. The stock
snapshot command uses `U200 V171` on layers that have a safe position.
Compare the entire ordered G-code from the saved-project CLI against live
OrcaSlicer with only the generator banner normalized. The same project
with an empty timelapse template and the A1 mini tower case exercise the
unchanged output paths.
