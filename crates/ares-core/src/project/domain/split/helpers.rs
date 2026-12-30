//! Helper functions for `split_object` / `split_volume`.

use super::super::{Point3d, ProjectMesh, ProjectObject, ProjectVolume, Transform3d};
use super::components::{Component, split_mesh, whole_component};
use crate::SliceError;

pub(super) fn object_split_components(
    mesh: &ProjectMesh,
    multi_volume: bool,
) -> Result<Vec<Component>, SliceError> {
    let mut components = split_components(mesh, multi_volume)?;
    // `ModelObject::split` (`Model.cpp:2246`) drops pieces under 3 triangles.
    components.retain(|component| component.mesh.triangles().len() >= 3);
    Ok(components)
}
pub(super) fn split_components(
    mesh: &ProjectMesh,
    multi_volume: bool,
) -> Result<Vec<Component>, SliceError> {
    if !multi_volume {
        return split_mesh(mesh);
    }
    if mesh.triangles().len() < 3 {
        return Ok(Vec::new());
    }
    Ok(vec![whole_component(mesh)])
}
pub(super) fn apply_split_metadata(
    result: &mut ProjectObject,
    source_metadata: &[crate::project::model_settings::Metadata],
    volume_overrides: &crate::RegionOptionOverrides,
) -> Result<(), SliceError> {
    for item in source_metadata {
        result
            .config_edits
            .insert(item.key.clone(), Some(item.value.clone()));
    }
    for (key, value) in volume_overrides.serialized_options()? {
        if result
            .region_overrides
            .deserialize_known_field(&key, &value)?
        {
            result.config_edits.insert(key, Some(value));
        }
    }
    Ok(())
}
pub(super) fn extend_split_identities(
    instances: &mut Vec<[u32; 3]>,
    identity: [u32; 3],
    old_id: u32,
    results: &[ProjectObject],
) -> bool {
    if identity[0] != old_id {
        instances.push(identity);
        return false;
    }
    for instance in results.iter().filter_map(|object| {
        object
            .instances
            .iter()
            .find(|instance| instance.instance_id == identity[1])
    }) {
        instances.push([
            instance.object_id,
            instance.instance_id,
            instance.labeled_id(),
        ]);
    }
    true
}
pub(super) fn split_object_name(
    one_component: bool,
    volume: &ProjectVolume,
    source: &ProjectObject,
    object_counter: usize,
) -> String {
    if one_component {
        return volume.name.clone();
    }
    format!("{}_{}", source.name, object_counter)
}

pub(super) fn split_volume_geometry(
    source: &ProjectVolume,
    component: Component,
    id: u32,
    keep_offset: bool,
    keep_config: bool,
) -> (ProjectVolume, Point3d) {
    // `center_geometry_after_creation` (`Model.cpp:2793-2810`) adds the local bbox
    // centre to the copied volume offset, without the volume's linear part.
    let origin = source
        .transform
        .transform_point(Point3d::new(0.0, 0.0, 0.0));
    let shift = Point3d::new(
        origin.x + component.center.x,
        origin.y + component.center.y,
        origin.z + component.center.z,
    );
    let transform = if keep_offset {
        source.transform.without_translation().pretranslated(shift)
    } else {
        source.transform.without_translation()
    };
    let overrides = if keep_config {
        source.region_overrides.clone()
    } else {
        Default::default()
    };
    let mut volume = ProjectVolume::new(
        String::new(),
        id,
        component.mesh,
        transform,
        (
            source.name.clone(),
            source.volume_type,
            overrides,
            Transform3d::IDENTITY,
        ),
    );
    // The new-mesh constructor copies these; split resets text on the source first.
    volume.precise_seam = source.precise_seam;
    volume.cut_connector = source.cut_connector;
    volume.emboss_shape = source.emboss_shape.clone();
    if keep_config {
        volume.other_options = source.other_options.clone();
    }
    (volume, shift)
}
