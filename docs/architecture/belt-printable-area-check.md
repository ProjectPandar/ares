# Belt printable-area check

Upstream boundary: `GCodeProcessor::check_multi_extruder_gcode_valid`
(`OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp:2930-3112`), called from
`GCode::do_export` (`GCode.cpp:3024-3030`). This is a post-export gate over
`GCodeProcessorResult::moves`, not a streaming bounds accumulator.

## Coordinates

The reference processor records final moves through `store_move_vertex`
(`GCodeProcessor.cpp:7569-7603`):

- `Print::export_gcode` (`Print.cpp:4015`) sets the processor offset
  (`GCode::set_gcode_offset_with_imex_shift`, `GCode.hpp:270-273`) to the raw
  plate origin; the writer offset additionally carries the IMEX shift.
- `MoveVertex.position` is the G-code endpoint plus that processor plate origin,
  plus `m_extruder_offsets[filament]` (selected through `filament_map`).
- On a belt printer `BeltKinematics::to_machine` applies the machine-frame
  shear/scale after the G-code axis remap; `compare_pos`
  (`GCodeProcessor.cpp:2959-2975`) removes the plate and extruder offsets,
  applies `MachineFrameTransform::apply_inverse`, and re-adds the plate offset.
  It does not undo the axis remap; the grouped coordinates are therefore the
  post-remap coordinates the reference checks against the translated plate
  polygon.
- `BeltGCode::on_set_origin` changes only the writer origin; the processor
  offset stays the raw plate origin.

## Move universe and grouping

The gate walks every `EMoveType::Extrude` vertex in the final `moves` vector,
including the additional vertices inserted by `calculate_time`
(`GCodeProcessor.cpp:8150-8180`) and by `OptionsZCorrector`. It groups points
and the maximum height by `(object_label_id, filament_id)`; custom-role points
go to a separate `pos_custom` list that the area loop does not append to.
`m_object_label_id` and `m_print_z` come from `process_tags` (`:4423-4463`);
belt printers also read the non-BBL `;Z:` tag.

The plate polygon is `Polygon::new_scale(printable_area)` translated by the
processor plate offset. Its bounding box uses `MultiPoint::bounding_box`
(`MultiPoint.cpp:100-103`, `BoundingBox.hpp:60-89`) and is only enabled when
`min < max` on both axes; the reference computes the translated plate bounds
with its adjacent-lane integer comparator, so a tall translated plate whose
coordinates cross the 32-bit sign boundary inside one high word has swapped
min/max (and therefore an undefined box) and skips the bed-rectangle branch.
The check applies the 2 mm bbox expansion, the non-belt plate/height limits,
and the per-extruder unprintable polygon masks (`:3045-3106`). Belt printers
skip both height checks because the recorded Z grows with belt travel.

## Ares boundary

- `project_slice/gcode_emit/processor.rs` (`ProcessorConfig`) carries the raw
  plate origin and a check flag. Normal slices keep `StatsOnly`/`CacheOnly`
  move recording; `MoveVertex` keeps its existing layout (no plate origin and
  no tag fields) so the web preview (`web/app/src/viewport/Viewport.ts`) and
  `--dump-moves` stay on the plate-local positions they already place.
- `gcode_processor/printable_area.rs` ports the exact gate over
  `ChunkedMoves` (`check_moves_exact`), using the same plate/extruder offsets,
  machine-frame inverse, post-remap coordinates, grouping, 2 mm plate bounds,
  height limits and `UnprintableAreas` masks. `gcode_processor/printable_area/
  tracker.rs` keeps a two-box streaming approximation per `(object, filament)`
  from the parsed G-code: the inner box takes the non-custom extrusion ends and
  the outer box also takes the position before each extrusion. Every vertex
  inserted by `calculate_time` lies between those endpoints, so its final
  bounds lie between the two boxes. When both boxes produce the same error code
  and limit-filament masks, that result is used without a second pass. If they
  differ, or a translated plate coordinate or outer-box coordinate reaches the
  `2^31` scaled-unit signed low-word regime, `process_to_sink` runs an exact
  `RecordMode::Full` pass over the complete text. In that pass `MoveRecorder`
  keeps `object_label_id`/`print_z` as source-line change points beside the
  moves and applies the reference position order
  `(end + plate_origin) as f32 + extruder_offset` for the check; its moves are
  not exposed as the result.
- `orchestration_finish.rs::build_processor_config` supplies the raw plate
  origin and enables the streaming check for slice exports; IMEX writer shifts
  remain a writer-only offset.

Included: final-move enumeration with actual-speed vertices, belt machine-frame
inverse and plate/extruder offsets, plate/path bounds, non-belt height checks,
multi-extruder unprintable area masks and filament map limits.

Deferred: the reference's `wrapping_exclude_area` check is commented out in
the same source block. The physical-unprintable filament mask from
`Print::get_physical_unprintable_filaments` is not part of this slice; belt
print-area parity uses the area/height/error-code path.
