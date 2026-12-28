use crate::project_slice::gcode_emit::motion;

/// Precise source and writer print-Z inputs to `GCode.cpp::change_layer`
/// (`GCode.cpp:5692`, `Layer.hpp::Layer::print_z`).
pub(in crate::project_slice::gcode_emit::layers) struct LayerHeights {
    pub(super) precise_layer_z: f64,
    pub(super) layer_z: f64,
}

/// Advances the emission state into the new layer. `change_layer`
/// increments `m_layer_index` BEFORE its change-layer retract
/// (`GCode.cpp:5690-5696`), so the deferred hop's
/// `retract_lift_enforce` bottom/top gate must see the NEW layer
/// index — the index advance strictly precedes the deferral.
pub(in crate::project_slice::gcode_emit::layers) fn advance_for_layer(
    state: &mut motion::EmitState,
    LayerHeights {
        precise_layer_z,
        layer_z,
    }: LayerHeights,
    layer_index: usize,
    layer_retract_pending: bool,
) {
    // `GCode.cpp:5692`: `z = print_z + m_config.z_offset` — the writer's
    // Z domain is offset; `source_layer_z`/`;Z:`/comments stay model z.
    state.layer_z = layer_z + state.options.z_offset;
    state.source_layer_z = precise_layer_z;
    state.active_layer_print_z = precise_layer_z;
    state.layer_index = layer_index;
    state.layer_chunk_index = layer_index;
    // `GCode.cpp:6736`: reset before skirt/draft-shield emission; per-object
    // entries set `object_layer_over_raft` in `apply_object_layer`.
    state.object_layer_over_raft = false;
    // `has_insert_timelapse_gcode` is a per-`process_layer` local upstream
    // (`GCode.cpp:4653`).
    state.reset_layer_timelapse();
    // `change_layer` retracts while the writer still sits at the previous
    // layer's z (`GCode.cpp:5693-5706` precede the z move), so the
    // deferred-lift gate must see the OLD `m_pos.z()`; only after the
    // deferral does `change_layer` silently set `m_pos.z() = z`
    // (`GCode.cpp:5712`), which post-change-layer `lazy_lift`/`eager_lift`
    // gating reads as the NEW layer z (`GCodeWriter.cpp:659-662`).
    if layer_retract_pending {
        motion::defer_layer_change_lift(state);
    }
    state.record_z(state.layer_z);
}
