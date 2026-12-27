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
  `SpiralVaseFilter` must track a per-layer toolchange disable flag
  (`begin_layer`, `note_toolchange`) and make `is_body_layer` return false for
  that layer.
- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`: at each
  merged layer chunk, reset the flag, determine whether any tool pass in
  `by_tool` emits a toolchange (tower `has_gcode` path or non-tower
  `needs_change` path), and mark the layer disabled before any object entry is
  emitted so the whole chunk receives `enabled = false`.
- `crates/ares-core/src/project_slice/gcode_emit/layers/object_entry.rs`:
  keeps passing `spiral_body_layer` to `spiral.process_layer`, which now sees
  the disabled flag.

## Included vs deferred and excluded behavior

- **Included**:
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
