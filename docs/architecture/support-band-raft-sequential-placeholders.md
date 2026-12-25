# Support band, raft heights and parity, object placeholders, and sequential equalizer flush

Five targeted parity slices ported from OrcaSlicer v2.5.0 (`40ecc66f78`) across support infill, G-code placeholders, sequential-object cooling, raft layer planning, and infill layer numbering.

## Included

| Upstream | Behavior | Ares |
| --- | --- | --- |
| `src/libslic3r/Fill/FillBase.cpp:2237,2366-2369,2569-2577` | `Fill::connect_base_support` computes the arch band `[left, right]` with `line_spacing - line_half_width` and `line_half_width`. When support spacing is `0` (or `<= 2 * line_half_width`), `left >= right`. Release builds omit `assert(left < right)` and `emit_loops_in_band` traces the contour cleanly with `left >= right`. Drop the panicking `debug_assert!(left < right)`. | `crates/ares-core/src/fill/base_support/mod.rs` |
| `src/libslic3r/PrintBase.cpp:37-77` | `PrintBase::update_object_placeholders` scans `m_model.objects` and selects `first_object_name` and `input_filename_base` from the first object that has at least one printable instance (`ModelInstance::is_printable()`), falling back to `input_file` when the object name is empty. | `crates/ares-core/src/project_slice/gcode_emit/placeholders.rs` |
| `src/libslic3r/GCode.cpp:4670-4714,5268` | In `by object` sequential printing, each object runs its own `GCode::process_layers` pipeline, which feeds a trailing NOP layer to flush the one-layer-delayed `PressureEqualizer` before power-loss-recovery completion and the inter-object travel transition. | `crates/ares-core/src/project_slice/gcode_emit/layers/cooling_result.rs`, `drive.inc` |
| `src/libslic3r/Slicing.cpp:204-224` | `SlicingParameters::create_from_config` computes `base_raft_layer_height`, `interface_raft_layer_height`, and `contact_raft_layer_height` whenever `raft_layers > 0` (before splitting `base_raft_layers` and `interface_raft_layers`), then overrides `contact_raft_layer_height` to `initial_layer_print_height` when `raft_layers == 1`. | `crates/ares-core/src/project_slice/parameters.rs` |
| `src/libslic3r/Fill/Fill.cpp:84-94` | `calculate_infill_rotation_angle` subtracts `object->get_layer(0)->id()` from `layer_id` so rotation templates index object layers rather than raft-offset layer IDs. | `crates/ares-core/src/project_slice/group_fills/params/projection/rotation/meta.rs` |

## Deferred

- `PrintBase::update_object_placeholders` (`PrintBase.cpp:58-74`) `scale`, `num_objects`, `num_instances`, and `input_filename` bindings remain deferred until a template requires them.
- `Layer::make_fills` (`Fill.cpp:1378`) and `Layer::make_ironing` (`Fill.cpp:1820`) intentionally retain `this->id()` without subtracting raft layers; `fill_entities/generate.rs` and `fill_entities/ironing.rs` are unchanged.

## Verification

Each slice is covered by a Native-backed CLI parity test under `crates/ares-cli/tests/orca_parity/sweep_parity/` run in both official and seeded comparison lanes, comparing complete G-code output against OrcaSlicer v2.5.0.
