# Adaptive PA tags on loop paths and support multipaths

Status: fix slice for TODO 632 sweep 5.

## Source boundary

- Upstream `GCode.cpp::_extrude` evaluates adaptive PA on an extrusion path (`GCode.cpp:9794-9810`) and emits the `; PA_CHANGE` marker at `9885-9911`; `AdaptivePAProcessor.cpp:307-318` prints the marker and `APA` comment block when `gcode_comments=1`.
- The suppression flag in `GCode.cpp` is the explicit `m_multi_flow_segment_path_pa_set`: `extrude_loop` clears it before the loop, sets it after each complete path (`GCode.cpp:8697-8704`), scarf/sloped loops set it after each child (`:8734-8739`), and `GCode::extrude_path` clears it before a standalone path (`:8889`). `GCode::_extrude` checks it in `_extrude_piece`; on belt printers one path may be cut into several pieces (`belt_cut_at_band_edges`, `GCode.cpp:9226-9238`) and all pieces of the first path still print the marker because the flag only becomes true after the complete path returns. `GCode::extrude_multi_path` averages child flows, clears the flag before children, sets it after each child (`GCode.cpp:8839-8860`), and `GCode::extrude_support` dispatches `ExtrusionMultiPath` through the same path (`9077-9078`).
- Rust `motion/loop_paths.rs:166-177` supplies the loop average flow, while `motion/path/adaptive_pa.rs:35` was writing `adaptive_pa_emitted` from the tag function itself (`adaptive_pa_flow.is_some()`). The tag function must only read the flag; the ordinary loop and scarf branch mark the flag after each complete emitted sub-path. In `motion/support.rs` the support `MultiPath` branch emitted children through `emit_path` with no average flow and no child suppression.

## Witness and RED

`belt-brim-fallback/auto-brim-adaptive-pa.3mf` with only `gcode_comments=1` (original `0`): Native emits 723 `PA_CHANGE` blocks (11953 lines), Ares 663 (11533 lines); first difference at raw line 2845: Native `; PA_CHANGE:T0 MM3MM:0.0814159 ACCEL:0 BR:0 RC:0 OV:0` vs Ares `M106 S0 ; disable fan`. All missing blocks are suppressed markers in ordinary loops plus support interface multipath averages; belt pieces of the first path must all retain the marker. The ordinary-loop witnesses with adaptive PA enabled (`per-object-skirt-brim-types/brim-ears`, `lateral-multiline/ll-n2-1BOiIb`, `3mf-import-attribute-defaults/metadata-after-named-missing`) confirm first-path-only markers per loop.

## Fix boundary

- `motion/path/adaptive_pa.rs`: remove the flag write from `tag`; the tag function only decides whether to print based on the current flag and role change.
- `motion/loop_paths.rs`: after each complete ordinary loop sub-path emission set `state.adaptive_pa_emitted = true` (same as the scarf branch); clearing at loop end is unchanged. Belt cutting inside that one sub-path still emits the marker for every piece because the flag stays false until the whole sub-path returns.
- `motion/support.rs`: support `MultiPath` computes length-weighted mean `mm3_per_mm` over children, clears the flag before them, sets it after each child, and clears average/flag at the end.
