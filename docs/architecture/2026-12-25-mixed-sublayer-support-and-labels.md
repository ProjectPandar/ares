# Mixed-color sublayer end-label flush and support emission

## Upstream boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:8123-8129` (`GCode::process_layer_single_object`):
  at the end of every extruder iteration in `layer_tools.extruders`, whenever
  `!layer_tools.mixed_sub_layer_groups.empty()`, flushes any pending
  exclude-object end label (`m_writer.add_object_end_labels(gcode)`), restores
  `m_nominal_z = print_z`, and sets `m_need_change_layer_lift_z = true`. This
  applies even when the extruder emitted only ordinary (non-mixed) geometry on
  that layer.
- `OrcaSlicer/src/libslic3r/GCode.cpp:7817-8122` (`GCode::process_layer_single_object`):
  for each mixed sublayer component, emits the mixed slot's object islands
  (`emit_plan`, `:8045-8086`) first and then emits the slot's shared support
  (`object_by_extruder.support`, `:8088-8099`) inside the same sublayer block
  with `m_sub_layer_flow_ratio`, `m_sub_layer_height`, and `m_nominal_z` set to
  the sublayer's Z/height (including on layers where the mixed slot owns only
  support or support interface and no object islands). The shared instance
  footer (`:8102-8118`) queues the exclude-object end label once after support
  without emitting a `; stop printing object` comment.

## Rust boundary

- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc`,
  `tool_buckets.rs`, and `tool_entry.rs`:
  - Replace the per-entry `Entry::ends_mixed_block` flag (which only flushed
    when a tool ended with a sublayer entry) with a post-tool flush gated on
    `!layer_tools.mixed_sublayers.is_empty()` (`GCode.cpp:8123-8129`).
- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_entry.rs`,
  `object_entry.rs`, and `support_entry.rs`:
  - When `bucket.sublayer` is `Some(sublayer)`, enter `state.mixed_sublayer`
    and sublayer Z before dispatching, emit object islands first (deferring
    object stop labels and `layer_end` when trailing support is present), then
    emit support in the same sublayer state (including support-only layers and
    layers where the mixed slot only owns support/support-interface), and
    suppress the `; stop printing object` comment while `state.mixed_sublayer`
    is active (`GCode.cpp:8102-8118`).

## Included and deferred

- Included: end-of-tool exclude-object label flush on mixed-sublayer layers
  (`GCode.cpp:8123-8129`); mixed-slot support and support-interface emission
  inside the sublayer block with scaled height/flow and post-object ordering
  (`GCode.cpp:8088-8122`), including support-only layers and multi-filament
  prime-tower combinations.
- Deferred: whole-layer mixed resolution (`index == 0` /
  `enable_mixed_color_sublayer == 0`) for support extruders, matching upstream
  `GCode.cpp:7021-7102` which keys support buckets by configured slot without
  remapping.
