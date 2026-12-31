//! `ToolOrdering.cpp:445-476`: reorder, wipe-tower partitions, and final statistics.

use super::{
    CollectedLayers, LayerTools, ToolOrdering, max_layer_height, mixed, nozzle_group, partitions,
    reorder, statistics,
};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

pub(super) fn apply_reorder(
    layers: &mut [LayerTools],
    traversal: &PreparedPostClassicTraversal,
    seeded: bool,
    dynamic: Option<&[Vec<usize>]>,
) -> Result<(), crate::SliceError> {
    if let Some(sequences) = dynamic {
        for (layer, sequence) in layers.iter_mut().zip(sequences) {
            layer.extruders.clone_from(sequence);
        }
    } else {
        reorder::apply(layers, traversal, seeded)?;
    }
    Ok(())
}

pub(super) fn finalize_ordering(
    traversal: &PreparedPostClassicTraversal,
    layers: Vec<LayerTools>,
    used_mixed_filaments: Vec<usize>,
    prime_type2: bool,
) -> ToolOrdering {
    let settings = &traversal.resolved.views.full;
    let requested = super::super::wipe_tower::requested(
        settings,
        super::super::tags::Tags::of(traversal).is_bbl(),
    );
    let (all_extruders, first_extruder) = statistics::collect(&layers, prime_type2);
    let last_layer_per_extruder =
        statistics::collect_last_layer_per_extruder(&layers, &all_extruders);
    let tower_type = requested.filter(|_| {
        first_extruder.is_some() && layers.first().is_some_and(|layer| layer.has_wipe_tower)
    });
    ToolOrdering {
        layers,
        nozzle_groups: nozzle_group::static_groups(settings),
        grouped_filaments: Vec::new(),
        used_mixed_filaments,
        all_extruders,
        last_layer_per_extruder,
        first_extruder,
        tower_type,
        layered_group: None,
        saved_diagnostics: Vec::new(),
        filament_change_stats: Default::default(),
    }
}

pub(super) fn finish_layers(
    traversal: &PreparedPostClassicTraversal,
    collected: CollectedLayers,
    seeded: bool,
    dynamic: Option<&[Vec<usize>]>,
) -> Result<ToolOrdering, crate::SliceError> {
    let mut layers = collected.layers;
    let object_bottom_z = collected.object_bottom_z;
    let root_sequences = super::layer_sequences(&layers);
    apply_reorder(&mut layers, traversal, seeded, dynamic)?;
    let mut current_sequences = super::layer_sequences(&layers);
    mixed::enforce_component_order(&mut layers);
    let settings = &traversal.resolved.views.full;
    let max_height = max_layer_height(settings, collected.max_object_layer_height);
    partitions::fill(&mut layers, settings, object_bottom_z, max_height);
    if partitions::insert_extruder(&mut layers, settings) {
        if dynamic.is_none() {
            reorder::apply(&mut layers, traversal, seeded)?;
        }
        current_sequences = super::layer_sequences(&layers);
        mixed::enforce_component_order(&mut layers);
        partitions::fill(&mut layers, settings, object_bottom_z, max_height);
    }
    let mut ordering = finalize_ordering(traversal, layers, collected.used_mixed_filaments, false);
    super::compute_filament_change_stats(
        &mut ordering,
        traversal,
        current_sequences,
        root_sequences,
        None,
    )?;
    Ok(ordering)
}
