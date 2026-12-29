use std::sync::Arc;

use super::{
    Component, Project, ProjectObject, ProjectVolumeType, SliceError,
    helpers::{object_split_components, split_volume_geometry},
    instances::shifted_instances,
    split_result_min_z,
};
use crate::project::domain::mesh::MeshGeometry;

impl Project {
    /// `Plater::priv::split_object` prompt check without mutating the model:
    /// whether the split would produce at least two results and any result
    /// instance 0 has `get_instance_min_z(0) >= threshold`. The split
    /// components are returned so the split that follows does not split again.
    pub(crate) fn split_preview(
        &self,
        object: usize,
        threshold: f64,
    ) -> Result<(bool, SplitPreview), SliceError> {
        let source = self
            .objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let multi_volume = source.volumes.len() > 1;
        let mut count = 0;
        let mut floating = false;
        let mut all_components = Vec::with_capacity(source.volumes.len());
        for volume in &source.volumes {
            if volume.volume_type != ProjectVolumeType::ModelPart {
                all_components.push(Vec::new());
                continue;
            }
            let components = object_split_components(&volume.mesh, multi_volume)?;
            let mut kept = Vec::with_capacity(components.len());
            for component in components {
                count += 1;
                let (result_volume, shift) =
                    split_volume_geometry(volume, component.clone(), 0, false, false);
                let instances = shifted_instances(&source.instances, shift, source.id)?;
                floating |=
                    split_result_min_z(std::slice::from_ref(&result_volume), instances.first())
                        >= threshold;
                kept.push(component);
            }
            all_components.push(if multi_volume { Vec::new() } else { kept });
        }
        let preview = SplitPreview {
            geometries: source
                .volumes
                .iter()
                .map(|volume| Arc::clone(&volume.mesh.geometry))
                .collect(),
            components: all_components,
        };
        Ok((count > 1 && floating, preview))
    }
}

#[derive(Clone)]
pub(crate) struct SplitPreview {
    pub(super) geometries: Vec<Arc<MeshGeometry>>,
    pub(super) components: Vec<Vec<Component>>,
}

impl SplitPreview {
    pub(super) fn matches(&self, source: &ProjectObject) -> bool {
        self.geometries.len() == source.volumes.len()
            && self
                .geometries
                .iter()
                .zip(&source.volumes)
                .all(|(geometry, volume)| Arc::ptr_eq(geometry, &volume.mesh.geometry))
    }
}
