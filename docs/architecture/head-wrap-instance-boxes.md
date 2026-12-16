# Head-wrap detect zone with instance bounding boxes

OrcaSlicer v2.5.0 (`40ecc66f7`) evaluates `in_head_wrap_detect_zone` against
the union of each instance's model bounding-box projection and the print's
first-layer convex hull, then clips that union's outline against the configured
detect zone. It does not test polygon areas.

## OrcaSlicer producer

- `src/libslic3r/GCode.cpp:3936-3951` visits every print object and every
  instance on it. For each instance, `PrintInstance::get_bounding_box`
  (`Print.cpp:7124-7126`) returns `ModelObject::instance_bounding_box`
  with its full transformation (`Model.cpp:1782-1793`), merging the
  transformed bounds of every model-part volume through the instance and
  volume matrices. The XY extents are converted to the scaled lattice with
  `coord_t(scale_(bbox.min.x()))` and the equivalent maximum coordinates, then
  emitted as the four corners of an axis-aligned projection rectangle.
- `src/libslic3r/GCode.cpp:3938-3953` appends
  `print.first_layer_convex_hull()` to those instance projections and unions
  all polygons with `union_`. The hull is the print-level hull in print/model
  coordinates, not a per-object contour hull; it already contains every
  selected instance's shifted first-layer islands plus whatever skirt, brim,
  support, or wipe-tower geometry `Print::finalize_first_layer_convex_hull`
  merged into it.
- `src/libslic3r/GCode.cpp:3953-3959` scales each configured detect-zone point
  and adds the scaled writer plate offset:
  `scale_(point).cast<coord_t>() + scale_(plate_offset).cast<coord_t>()`, where
  `plate_offset = m_writer.get_xy_offset()`. The writer offset carries the
  plate origin and, on firmware-managed IMEX printers, the primary-zone shift
  installed by `set_gcode_offset_with_imex_shift` (`Print.cpp:4005-4015`).
  Configured zone coordinates are therefore plate-local and are translated
  into the same print/model frame as the hull and instance boxes before
  comparison.
- `src/libslic3r/GCode.cpp:3959` stores
  `!intersection_pl(project_polys, {head_wrap_detect_zone}).empty()`.
  `intersection_pl` treats the union polygon contours as open polylines and
  clips them against the filled zone polygon. It reports `true` only when a
  portion of the union outline lies inside the zone area: a zone wholly inside
  the union with no outline crossing gives `false`, and a hull outline that
  lies inside a containing instance rectangle disappears from the union
  before clipping, so a zone crossing only that inner hull outline also gives
  `false`.

## Rust destination

- `crates/ares-core/src/project_slice/gcode_emit/orchestration/state.rs`
  computes the print-level first-layer hull with
  `footprint::first_layer_convex_hull`, then evaluates the zone once per
  emission with `placeholders/bounds.rs::head_wrap_detect_zone`. The cached
  `in_head_wrap_detect_zone` boolean is stored on `EmitState` next to
  `first_layer_hull` and listed by `placeholders::base_config`, so every
  template render uses the same observed or recomputed print hull as the rest
  of the emitter.
- `head_wrap_detect_zone` builds one four-corner polygon per selected instance
  from `footprint::instance_model_bounds`, converting all four coordinates with
  `CoordinateScale::checked_scale` (the truncating scaled-lattice conversion
  matching `coord_t(scale_(...))`). It appends the print hull polygon when it
  has at least three points, unions all projection polygons with
  `geometry::union_polygons_paths` (non-zero fill, matching `union_`), and
  clips the resulting union contours against the zone polygon with
  `geometry::intersection_pl`. `in_head_wrap_detect_zone` is `true` when that
  polyline clip returns at least one polyline.
- Zone points are converted with `checked_scale(point.x)` and
  `checked_scale(point.y)` and then offset by the separately truncated
  `checked_scale(offset.x)` and `checked_scale(offset.y)` components from
  `motion::writer_xy_offset(traversal)`. That helper returns the plate origin,
  augmented by the IMEX primary-zone shift when firmware-managed zones are
  active, matching `m_writer.get_xy_offset()`. Empty or fewer-than-three-point
  detect zones remain `false`.
- The earlier approach of intersecting each projection's filled area with the
  zone, and the earlier per-object first-layer contour hull without instance
  shifts, do not match this producer.

## Included behaviour

- A stock MK4 project with a bed-covering detect zone and a start template that
  renders `in_head_wrap_detect_zone` publishes and renders `true` on a tilted
  belt printer (`--belt-printer=1`), matching Native even when the per-object
  first-layer hull alone misses the zone.
- The same project sliced without belt mode (`--belt-printer=0`) remains `true`
  and matches Native as a control.
- On a clean MK4 project with brim and skirt hull expansion disabled, a small
  zone wholly inside the object footprint (`120x100` to `130x110`) renders
  `false`, matching Native because the union outline does not enter the zone.
- On the same clean project, the print hull lies inside the instance bounding
  box; a zone inside the box crossing only a chamfered hull edge
  (`156.2x74.8` to `157.2x76.5`) renders `false`, matching Native because the
  union of the box and contained hull has no outline crossing that zone.
- On the second plate of the two-plate validation fixture, a plate-local zone
  (`90x100` to `100x120`) crossing the placed union outline renders `true`,
  matching Native only when the writer plate offset is added to the scaled zone
  points.
- Empty or fewer-than-three-point detect zones still evaluate to `false`.

## Deferred behaviour

- The first-layer print bounds and center, adaptive bed mesh, `max_print_z`,
  and progress/wall ordering are unchanged.

## Failure modes

- Testing filled polygon areas instead of clipping the union outline reports
  `true` for a zone wholly inside an object footprint and for a zone wholly
  inside an instance box.
- Clipping each projection independently without first unioning all projections
  keeps a hull outline that is contained by an instance box and reports `true`
  where Native reports `false`.
- Using a per-object first-layer contour hull without instance shifts omits the
  print-level hull placement and misses other instances' hull geometry.
- Omitting the scaled writer plate offset compares plate-local configured zone
  points against print/model-frame projections and reports `false` on later
  plates.
- Using rounded or untruncated coordinates instead of separately truncated
  scaled coordinates changes boundary intersection results.
- Treating a degenerate or short detect zone as a hit emits `true` where Native
  emits `false`.

## Verification

- Confirm with Native that the clean MK4 witness zones wholly inside the
  footprint and crossing only the contained hull outline both render
  `; HEADWRAP false`, and that the plate-2 zone crossing the placed outline
  renders `; HEADWRAP true`.
- Compare the executable block from `; EXECUTABLE_BLOCK_START` through the
  first layer-change marker (`;LAYER_CHANGE` on the MK4 fixtures and
  `; CHANGE_LAYER` on the plate-2 fixture) against Native for the belt and flat
  bed-covering controls, the two clean MK4 witnesses, and the selected plate-2
  witness.
- Exclude the rest of the file because of deferred progress and wall ordering
  differences. Run the cases in both official and seeded reference modes.
