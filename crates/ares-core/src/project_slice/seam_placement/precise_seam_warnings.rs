//! Print-wide Precise Seam modifier registration and warning aggregation
//! (`SeamPlacer.cpp:2120-2147,2215-2318`).

use std::collections::BTreeSet;

use crate::{
    CancelToken, SliceError,
    project_slice::{
        island_print_order::OrderedExtrusionLayer,
        perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

use super::{
    alignment, mesh,
    precise_seam::{self, ModifierKey, PreciseSeamWarnings},
};

pub(super) fn register(traversal: &PreparedPostClassicTraversal) -> PreciseSeamWarnings {
    let mut warnings = PreciseSeamWarnings::new();
    let mut seen = BTreeSet::new();
    for index in 0..traversal.objects.len() {
        let source = traversal.print_object_config(index).0.source_object_index;
        if !seen.insert(source) {
            continue;
        }
        for (volume_index, volume) in traversal.project.objects()[source]
            .volumes()
            .iter()
            .enumerate()
        {
            if volume.precise_seam().is_some() {
                warnings.register((source, volume_index));
            }
        }
    }
    warnings
}

pub(super) fn warning_text(
    traversal: &PreparedPostClassicTraversal,
    warnings: &PreciseSeamWarnings,
) -> Option<String> {
    let mut seen = BTreeSet::new();
    let mut modifiers: Vec<(ModifierKey, &str, &str)> = Vec::new();
    for index in 0..traversal.objects.len() {
        let source = traversal.print_object_config(index).0.source_object_index;
        if !seen.insert(source) {
            continue;
        }
        let object = &traversal.project.objects()[source];
        for (volume_index, volume) in object.volumes().iter().enumerate() {
            if volume.precise_seam().is_some() {
                modifiers.push(((source, volume_index), volume.name(), object.name()));
            }
        }
    }
    warnings.warning_text(&modifiers)
}

/// Evaluate Precise Seam modifier warnings without placing seams: spiral mode
/// and the visibility-less early return in `apply_objects` still run
/// `SeamPlacer::init`'s modifier extraction (`SeamPlacer.cpp:2115-2147`).
pub(super) fn evaluate_object_warnings(
    layers: &[OrderedExtrusionLayer],
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    (nozzle_diameter, warnings, cancel): (f32, &PreciseSeamWarnings, &CancelToken),
) -> Result<(), SliceError> {
    let (source, group) = traversal.print_object_config(object_index);
    if !warnings.has_object(source.source_object_index) {
        return Ok(());
    }
    let layer_zs = traversal.objects[object_index]
        .physical_layers()
        .iter()
        .map(|layer| layer.slice_z as f32)
        .collect::<Vec<_>>();
    let precise_transform = traversal.objects[object_index]
        .belt_slice_transform()
        .unwrap_or_else(|| {
            mesh::centered_transform(
                &traversal.project.objects()[source.source_object_index],
                group,
                traversal.scale,
            )
        });
    let (precise_slices, weak_slices) = precise_seam::modifier_slices(
        &traversal.project.objects()[source.source_object_index],
        (source.source_object_index, precise_transform),
        traversal.scale,
        &layer_zs,
        cancel,
    )?;
    alignment::prepare(
        (layers, &layer_zs),
        traversal,
        object_index,
        nozzle_diameter,
        alignment::PreparationInput {
            visibility: None,
            paint: None,
            precise: &precise_slices,
            weak: &weak_slices,
            warnings,
            cancel,
        },
    )?;
    Ok(())
}

pub(super) fn evaluate_without_placement(
    objects: &[Vec<OrderedExtrusionLayer>],
    traversal: &PreparedPostClassicTraversal,
    nozzle_diameter: f32,
    cancel: &CancelToken,
) -> Result<Option<String>, SliceError> {
    let warnings = register(traversal);
    for (object_index, layers) in objects.iter().enumerate() {
        evaluate_object_warnings(
            layers,
            traversal,
            object_index,
            (nozzle_diameter, &warnings, cancel),
        )?;
    }
    Ok(warning_text(traversal, &warnings))
}
