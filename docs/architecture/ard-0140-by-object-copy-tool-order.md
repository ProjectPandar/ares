# ARD-0140: By-object copy tool order

## Upstream source boundary

All citations are the OrcaSlicer v2.5.5 tree used by the release lane; the
same rules are present in v2.5.0 with the noted line ranges.

- `OrcaSlicer/src/libslic3r/GCode.cpp:3640-3670` (v2.5.0
  `3616-3647`): the pre-export pass walks the model-ordered instances, builds
  one unseeded or previous-first tool ordering per instance, remembers the
  first printing instance, and collects `first_filaments`,
  `first_non_support_filaments` and `max_additional_fan`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:4671-4705` (v2.5.0 `4641-4670`): the
  by-object export loop runs once per **copy**. It rebuilds the ordering when
  the object changes or the previous plan's first extruder differs from the
  previous copy's final extruder, uses the cached selector plan when present,
  seeds a fresh `ToolOrdering(object, final_extruder_id)`, skips a copy whose
  first extruder is `-1` without updating `prev_object` or the final tool, and
  otherwise updates `initial_extruder_id` and `final_extruder_id`.
- `OrcaSlicer/src/libslic3r/Print.cpp:3861-3885` (v2.5.0 `3772-3797`): the
  process pass loops per instance, caches selector-object plans, builds fresh
  static plans seeded by the running first extruder (which is cleared when a
  plan has none), records the first-layer mixed resolution per object, and
  appends the first-layer tools of every printable instance for brim matching.
- `OrcaSlicer/src/libslic3r/GCode.cpp:4754-4762`: per-copy filament-change
  statistics are accumulated from the copy's ordering, and
  `m_sorted_layer_filaments` receives every layer of that ordering.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/sequential.rs`:
  `CopyPlan`/`CopyOrdering`, `build_copy_orderings` for the export loop,
  `build_startup_orderings` for the pre-export pass and
  `build_process_orderings` for the `Print::process` per-instance loop.
  Cached selector plans are `CopyPlan::Shared`; fresh plans are
  `CopyPlan::Owned(Arc<ToolOrdering>)` so a reused plan is not re-planned.
- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs`,
  `layers/schedule/brim.rs`: `Schedule` stores `copy_orderings`,
  `startup_orderings` and `process_orderings`. Brim print extruders and
  per-object first-layer tools read the process orderings; `ExportOrdering`
  remains the last-instance or print-wide ordering for the non-copy path.
- `crates/ares-core/src/project_slice/gcode_emit/layers.rs`: by-object
  `DrivePhase`s follow `copy_orderings`, so origin travel, tool changes,
  `M73`, cooling and layer emission all see the copy's plan.
- `crates/ares-core/src/project_slice/gcode_emit/layer_filaments.rs`:
  `m_sorted_layer_filaments` is appended once per copy from the copy ordering.
- `crates/ares-core/src/project_slice/gcode_emit/archive/slice_info.rs`:
  mixed slot reporting unions the copy plans.
- `crates/ares-core/src/project_slice/gcode_emit/machine/first_filaments.rs`,
  `machine/first_filaments/startup.rs`: `first_filaments`,
  `first_non_support_filaments`, the initial tool and `max_additional_fan`
  consume the startup pre-loop orderings.

## Decision

The by-object export path plans per copy, not per object. Its seed is the last
extruder of the previous printed copy (or none for the first copy), subject to
the original rebuild condition and skip rule. Cached selector plans are shared
verbatim across copies. The pre-export first-filament pass and the process
brim pass keep their own original per-instance seeding because they answer
different questions; they are not replaced by the export copy plans.

The last-instance `ExportOrdering` is intentionally left alone: it is what
`GCode::do_export` keeps for by-layer prints and for by-object jobs whose planned
wipe tower routes them through the print-wide branch.

## Included upstream behavior

- Every copy of an object starts with the previous copy's last tool when the
  original seeded ordering allows it (raft/support default filament or multiple
  first-layer tools), and returns to the first tool only where the layer really
  needs it.
- Skipped first-extruder-less copies do not update `prev_object` or the final
  tool; repeated copies of the same object reuse a plan when the first tool
  already equals the previous final tool.
- By-object G-code, `M73`, `slice_info.config`, `plate_1.json`, `result.json`,
  brim first-layer tools, mixed-slot lists and first-filament placeholders
  follow the per-copy plans.

## Deferred upstream behavior

- By-object with a printed prime tower continues to use the print-wide ordering
  path; the tower-eligibility decision belongs to the existing by-object tower
  work.
- Selector (dynamic filament-group) plan construction and cross-object nozzle
  status threading stay in `tool_ordering/filament_group/sequential.rs`.
