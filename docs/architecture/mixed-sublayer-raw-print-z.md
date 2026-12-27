# Mixed sub-layer groups restore raw `print_z`

## Upstream boundary

Port `OrcaSlicer/src/libslic3r/GCode.cpp:8123-8129`: after `layer_tools.mixed_sub_layer_groups` finish for a layer, upstream flushes pending object-end labels, assigns `m_nominal_z = print_z` and sets `m_need_change_layer_lift_z = true`. `print_z` is the raw layer print height from `collect_layers_to_print`; the printer `z_offset` is only added when a Z move is actually emitted (`GCode.cpp:5692`), so restoring nominal Z after the group must not add `z_offset` a second time.

## Ares destination boundary

`crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc:375` currently passes `layer_z + state.options.z_offset` as `nominal_z` to `tool_entry::finish_mixed_tool` (`layers/tool_entry.rs:337-347`). That value then becomes `state.layer_z` for the next layer-change travel and is offset again by writer Z moves. Pass the raw `layer_z` instead; `tool_entry/sublayer.rs:78,153` already restores the raw layer Z while sub-layers emit.

## Included and deferred

Included: the nominal Z restored at the end of every mixed sub-layer tool pass, for positive, negative and zero `z_offset`, including a deferred `z_hop` on the following travel.

Deferred: `z_offset` handling in advance/layer-boundary/spiral writers (`layers/boundary.rs`, `advance.rs`), which already separates raw `print_z` from writer-domain Z.
