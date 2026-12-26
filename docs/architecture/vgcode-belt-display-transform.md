# libvgcode Belt Printer Display Back-Transform Conversion

Source: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream Boundary

- **Upstream:** `OrcaSlicer/src/slic3r/GUI/LibVGCode/LibVGCodeWrapper.cpp:240-255,290-334` (`convert(const GCodeProcessorResult&, ..., const Slic3r::Transform3d* belt_xform)`).
- **Behavior:** When a caller provides an optional 4x4 row-major `f64` affine matrix (`belt_xform`), both phantom path-start vertices (`prev.position`) and move vertices (`curr.position`) transform their display `position` in `f64` (`(*belt_xform * v.cast<double>()).cast<float>()`), while `layer_id`, `times`, `mm3_per_mm`, `height`, `width`, `feedrate`, and `actual_feedrate` remain in machine space. Passing `None` keeps existing `from_processor_result` / `ProcessorConversion::new` output bit-identical.
- **Destination:** `crates/ares-vgcode/src/convert.rs` (`from_processor_result_with_belt_xform`, `ProcessorConversion::with_belt_xform`).

## Included vs Deferred

- **Included:** Optional 4x4 `f64` affine display-position transform during `GCodeProcessorResult` → `GCodeInputData` conversion (both chunked `ProcessorConversion::with_belt_xform` and one-shot `from_processor_result_with_belt_xform`).
- **Deferred:** GUI upright model bounding-box anchoring in `GCodeViewer::load_as_gcode` (caller folds any anchoring translation into `belt_xform`, matching `LibVGCodeWrapper.cpp:331-334`).
