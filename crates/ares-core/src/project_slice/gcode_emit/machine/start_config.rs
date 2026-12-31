//! `self_start_config` — the template placeholder `Config` assembled
//! for the machine-start render
//! (`GCode.cpp:3002-3040`, `PrintConfig` machine-limit keys).

use super::super::{placeholders, value};
use super::footprint;
use crate::{
    GenerationMetadata, SliceError,
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

pub(super) fn self_start_config(
    traversal: &PreparedPostClassicTraversal,
    state: &super::super::motion::EmitState,
    metadata: GenerationMetadata,
    first_layer_bounds: Option<footprint::FirstLayerBounds>,
) -> Result<value::Config, SliceError> {
    let mut config = placeholders::base_config(
        traversal,
        metadata,
        (
            first_layer_bounds,
            state.first_layer_center,
            state.in_head_wrap_detect_zone,
        ),
        Some(&state.template_rng),
        (
            state.total_layer_count,
            state.writer_temperatures,
            state.initial_filaments.non_support(),
            state.filament_map_layers,
        ),
    )?;
    super::super::motion::refresh_writer_state(&mut config, state);
    state.initial_filaments.insert(&mut config);
    Ok(config)
}
