# Spiral-Vase Disablement on Layers With a Filament Change

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:6656-6670` (`GCode::process_layer`): computes
  `LayerResult::spiral_vase_enable` from the spiral-mode print, single-object
  layer, brim/skirt gates, bottom shell layer, perimeter count, and fill count.
- `src/libslic3r/GCode.cpp:7500-7574` (`GCode::process_layer`): for each tool
  pass, builds a local `std::string gcode_toolchange`. On the wipe-tower path
  it is filled only when `!m_wipe_tower->is_empty_wipe_tower_gcode(...)` and
  `m_wipe_tower->tool_change(...)` returns non-empty (`:7511-7545`); on the
  non-tower path it is `this->set_extruder(...)` (`:7568`). When the resulting
  string is non-empty, `result.spiral_vase_enable = false` (`:7571-7573`), so
  every layer that emits a filament change — including a wipe-tower change —
  is excluded from the spiral filter regardless of its geometry.
- `src/libslic3r/GCode.cpp:5196-5198` and `:5292-5294`: the spiral filter
  receives `in.spiral_vase_enable` per layer and is disabled for the whole
  layer chunk when false.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/spiral_vase.rs`:
  `SpiralVaseFilter` tracks a per-layer toolchange disable flag
  (`begin_layer`, `note_toolchange`, `toolchange_disabled`). Geometry keeps
  the pre-toolchange spiral `is_body_layer` result (so `state.spiral_vase_layer`
  and `m_enable_loop_clipping` match `GCode.cpp:6656-6670`), while
  `object_entry.rs` passes `enabled = spiral_body_layer && !toolchange_disabled()`
  to the filter.
- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc` /
  `object_entry.rs`: at each merged layer chunk, compute the initial
  `GCode.cpp:6656-6670` spiral eligibility from the full un-split object layer
  (`prepare_spiral_layer`, preserving `m_enable_loop_clipping` geometry), then
  determine whether any tool pass in `by_tool` emits a toolchange (tower
  `has_gcode` path or non-tower `needs_change` path) and mark only the filter
  disabled for the whole chunk.
- `crates/ares-core/src/project_slice/gcode_emit/layers/object_entry.rs`:
  publishes the per-layer body flag; the single `spiral.process_layer` call
  moved to `layers/drive.inc` for every finished non-nop layer (see
  `spiral-layer-filter-feed.md`).

## Included vs deferred and excluded behavior

- **Included**:
  - `GCodeWriter::lazy_lift`'s `m_lifted == 0 && m_to_lift == 0` gate
    (`GCodeWriter.cpp:917-932`) on spiral retracts following a toolchange eager
    lift, so no duplicate Z lift is emitted before the next travel.
  - Single-object spiral-mode layers with per-layer custom toolchange G-code
    (`session-tool-change-remap-once/x1c-cube-tool-change-to-3.3mf` and the
    after-delete-2-gui fixture), filament-override layers
    (`modifier-feature-filament/sparse_infill.3mf`), and wipe-tower Type 1/2
    toolchange layers (`type2-tower-entry-z/mytoolchanger-two-tools.3mf`,
    `type1-cross-head-ramming-rate/h2d-{changed,control}.3mf`,
    `timelapse-type2-tower-keepout/xplorer-away.3mf`).
- **Deferred / excluded**:
  - First-layer `Print::has_brim()` vs generated-brim disagreement is a
    separate slice documented in `spiral-first-layer-brim.md`.
  - Settings-block insertion of normalized spiral options is owned by the
    W37 normalization branch.

## Related Native crash (out of scope)

A gdb backtrace of `timelapse-type2-tower-keepout/mytoolchanger-off.3mf` with
`spiral_mode=1` and `print_sequence=by object` (SIGSEGV) lands in
`Slic3r::Extruder::extruder_id()` at `src/libslic3r/Extruder.cpp:41`
(`m_config->filament_map`), called from
`GCodeWriter::toolchange` at `src/libslic3r/GCodeWriter.cpp:807`
(`m_curr_extruder_id = filament_extruder_iter->extruder_id()`), reached through
`GCode::set_extruder` (`GCode.cpp:11048`/`:11384`) from
`GCode::process_layer`. The writer's `lower_bound` found no registered extruder
for the requested filament id; Ares exits cleanly, so no code change.
