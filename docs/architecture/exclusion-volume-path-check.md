# Processor exclusion-volume path check (v2.5.0)

This slice ports the processor-side exclusion-volume path check and its CLI-visible
reporting from OrcaSlicer v2.5.0 (`40ecc66f7`) into Ares. It owns the finished toolpath
surface checked by `GCodeProcessor`; it does not change toolpath generation or travel
rerouting.

## Upstream source boundary

- `src/libslic3r/GCode/ExclusionVolumePathCheck.hpp:15-90` and `.cpp:21-234`:
  `ExclusionVolumeMotionType`, `ExclusionVolumePathHit`,
  `ExclusionVolumePathCheckResult`, and `ExclusionVolumePathChecker`. `configure`
  (`cpp:108-138`) snapshots `extruder_offset`, obtains regions from
  `get_bed_excluded_regions_by_extruder`, keeps only collision volumes with at least three
  polygon vertices and a valid Z range, and prepares each polygon's bounding box and edge
  tree. `segment_intersects_region` (`cpp:148-176`) clips the segment to the region's Z
  range with `Z_EPSILON_MM = 1e-6`, rejects by bounding box, accepts either endpoint inside
  the polygon, accepts an edge intersection, and falls back to a collinear-boundary overlap
  test. `check_motion` (`cpp:178-232`) skips until configured, after a prior conflict, or
  when either endpoint's XY is unknown; it tests the active physical extruder when valid
  and otherwise every extruder group; it applies that extruder's XY offset to both
  endpoints, records only the first collision, and sets the any/travel/extrusion/other
  flags and hit payload.
- `src/libslic3r/GCode/GCodeProcessor.hpp:343-360`: exclusion result fields
  (`exclusion_volume_path_checked`, conflict flags, conflict G-code id, move id, move type,
  extruder id initialized to `-1`, region id, and unknown-Z flag).
- `src/libslic3r/GCode/GCodeProcessor.cpp:2696-2705,3735-3738,3953-3956,3966-3981,4027`:
  result reset, default axis-known state, checker clear/configure, result copy, and
  finalize hook. `process_G1` (`:5182-5340`) snapshots start axis-known state, updates it
  from linear G1 moves, classifies `Travel` as Travel, `Extrude`/`Wipe` as Extrude, and
  `Retract`/`Unretract` as Other, skips zero-displacement moves and homing moves, and calls
  the checker with both endpoint positions, start/end axis-known state, active extruder
  id, move type, source move type, line id, and move id. `m_line_id` advances once per
  parsed line (`:4195`). `process_G28` (`:6483-6503`) expands homing to a synthetic G1
  without checking it, then clears position-known and sets origin-known for the homed axes
  (or all axes). `process_G92` (`:6530-6555`) sets each axis origin-known from its
  position-known state, and for `G92` with no axes sets all axes. `process_G2_G3`
  (`:6073+`) discretizes arcs with `G1DiscretizationOrigin::G2G3`, so arc segments do not
  mark axes known.
- `src/libslic3r/GCode.cpp:3039-3056`: after processor finalization, a conflict emits a
  Critical `PrintStateBase::SlicingExclusionVolumeToolpath` warning. With a valid hit
  extruder id it formats
  `A G-code move intersects a collision volume for extruder %1%. This may cause a printer collision.`
  with a 1-based extruder number; otherwise it uses
  `A G-code move intersects a collision volume. This may cause a printer collision.`
  If the hit used unknown Z, it appends
  `\nThe intersecting move is at G-code line %1%. Its Z position is unknown after homing, so Orca checked it against every height.`
  using the hit G-code id. The adjacent maximum-printed-mass check only shares
  `gcode_check_result.error_code` bit 11 and is not part of this slice.
- `src/libslic3r/PrintBase.hpp:66-75,443-481` and `PrintBase.cpp:123-139`: warning levels
  and notification types (`SlicingExclusionVolumeToolpath = 5`) and the `SlicingStatus`
  payload carrying `warning_step`, `message_type`, and `warning_level`.
- `src/OrcaSlicer.cpp:468-473,7141-7178`: status callbacks with `warning_step != -1`
  queue a report warning; the pre-export check consumes that queue to set the current
  plate's `warning_message` and log line. Noncritical warnings are recorded in the
  `warnings` array and rejected only under strict mode; Critical warnings reject only
  `SlicingEmptyGcodeLayers` and `SlicingGcodeOverlap` when `--no-check` is off. The check
  runs before export, so a warning created during a plate's export remains queued until
  the following plate's check; on a single-plate run it is never consumed into
  `result.json`.

## Ares destination

- `crates/ares-core/src/project_slice/gcode_emit/processor/exclusion_volume_check.rs`:
  the checker state and geometry test, configured from `DynamicPrintConfig::new(settings)`
  and the existing `crates/ares-core/src/options/bed_exclusion.rs` region resolution. No
  shared collision-volume geometry change is needed because the segment/polygon test is
  local to the checker and uses the existing `Polygon`/`Point` geometry.
- `crates/ares-core/src/project_slice/gcode_emit/processor/motion.rs` and its parse/limits
  submodules: MotionState tracks axis position/origin-known state, global positioning mode,
  and homing-move state alongside the existing origin/relative parser state.
- `crates/ares-core/src/project_slice/gcode_emit/processor/estimate.rs`, `moves.rs`, and
  `filament_change.rs`: the single processor pass feeds linear moves, arc segments, line
  ids, active physical extruder ids, and move-type classification to the checker.
- `crates/ares-core/src/gcode_processor.rs`: `GCodeProcessorResult` gains the exclusion
  result fields, with reset/default values matching the processor constructor.
- `crates/ares-core/src/print/warnings.rs` and
  `crates/ares-core/src/slicer_context/status.rs`: notification type 5 and the warning
  metadata on status callbacks, preserving existing export rejection rules.
- `crates/ares-core/src/project_slice/gcode_emit/orchestration.rs` and CLI
  `crates/ares-cli/src/result_json.rs`, `failure/slicing.rs`, and `slice_plates.rs`: emit
  and carry the processor warning through the pre-export warning check so multi-plate runs
  place the warning on the following plate's `warning_message` while keeping `warnings`
  empty for Critical warnings.

## Included behavior

- Collision-volume configuration and filtering from the resolved print config, including
  per-extruder/shared mode and extruder offsets as resolved by the existing bed-exclusion
  options port.
- Z-range clipping, polygon containment, edge intersection, collinear boundary overlap,
  first-hit recording, and all exclusion result fields.
- Axis-known transitions for initialization, absolute/relative positioning, linear moves,
  arcs, `G28` homing expansion and reset, and `G92` origin updates; homing moves are not
  checked.
- Active extruder selection through the existing filament map/selection state, motion-type
  mapping, source move type, G-code line id, and move id.
- Critical exclusion warning creation after processing, exact message formatting and
  unknown-Z suffix, status callback metadata (`warning_step = 2`, `message_type = 5`,
  Critical), and the pre-export queue lifecycle across plates.
- Existing strict/no-check behavior: the exclusion warning does not reject export, and
  Critical warnings remain excluded from the JSON `warnings` array.

## Deferred behavior

- `GCode/ExclusionVolumeTravelAvoidance` travel rerouting and refusal remain outside this
  slice; its source files are not edited.
- No shared collision-volume geometry extraction is introduced.
- GUI warning display and 3MF `slice_info` exclusion records are not added because the
  upstream CLI does not emit that record for this warning.
- The already ported maximum-printed-mass check and separate placement/validation
  collision errors are unchanged.
- Other subitems of the same upstream TODO inventory remain separate slices.

## Reach and observable result

No shipped profile in the bundled resources sets `bed_exclude_volumes`,
`extruder_bed_exclude_volumes`, or a non-default `bed_exclude_volume_mode`, so the check is
reached through user configuration such as the CLI `--bed-exclude-volumes` override or a
saved project settings block. The observable CLI result is the `result.json`
`warning_message` lifecycle described above, not a G-code geometry change.
