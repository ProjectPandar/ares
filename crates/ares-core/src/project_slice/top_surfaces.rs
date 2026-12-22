use super::prepare_infill::horizontal_shell_propagation::PreparedPostHorizontalShellPropagation;

pub(super) fn extract(
    staged: &PreparedPostHorizontalShellPropagation,
) -> Vec<Vec<Vec<crate::geometry::ExPolygon>>> {
    staged
        .objects
        .iter()
        .zip(&staged.predecessor.objects)
        .map(|(object, traversal)| extract_one(object, traversal))
        .collect()
}

pub(in crate::project_slice) fn extract_one(
    object: &crate::project_slice::prepare_infill::surface_type_detection::types::PreparedSurfaceTypeObject,
    traversal: &crate::project_slice::perimeters::classic::traversal::PostClassicTraversalPrintObject,
) -> Vec<Vec<crate::geometry::ExPolygon>> {
    let layer_count = traversal
        .records
        .iter()
        .flatten()
        .map(|record| record.layer_index + 1)
        .max()
        .unwrap_or(0);
    let mut layers = vec![Vec::new(); layer_count];
    for (record, input) in object.records.iter().zip(&traversal.records) {
        let (Some(record), Some(input)) = (record, input) else {
            continue;
        };
        let Some(layer) = layers.get_mut(input.layer_index) else {
            continue;
        };
        layer.extend(
            record
                .fill_surfaces
                .iter()
                .filter(|surface| {
                    matches!(
                        surface.as_parts().0,
                        crate::project_slice::region_slices::RegionSurfaceKind::Top,
                    )
                })
                .map(|surface| surface.as_parts().1.clone()),
        );
    }
    layers
}
