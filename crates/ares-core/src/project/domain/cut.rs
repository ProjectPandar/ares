//! `CutUtils.cpp` plane and groove cuts.

use super::{
    Point3d, Project, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
};
use crate::{
    CutConnectorEntry, SliceError,
    geometry::cut_mesh::{CutMesh, cut_mesh},
    plater::{CutConnectors, CutOutput, CutPlane},
};

mod connector;
mod contour;
mod dowel;
mod groove;
mod groove_piece;
mod install;
mod multi;
mod multi_connectors;
mod one_sided;
mod oriented;
mod painting;
mod part;
mod single;
mod snap;

pub(crate) use connector::connector_unit_bounds;
pub(crate) use contour::{ContourCut, CutPartSelection, PartSelection};
use painting::{
    SavedPainting, is_paint_target, restore_volume_paintings, swap_triangle_winding, transform_its,
};
use part::{CutPart, center_vertices, centered_mesh, cut_vertex, placed_min_z};

impl ProjectObject {
    pub(super) fn saved_paintings(
        &self,
        instance: usize,
    ) -> Result<Vec<SavedPainting>, SliceError> {
        let Some(selected) = self.instances.get(instance) else {
            return Err(SliceError::InvalidInput(format!(
                "no instance {instance} of object {}",
                self.id
            )));
        };
        let instance_linear = selected.transform().without_translation();
        let mut saved = Vec::new();
        for volume in &self.volumes {
            if volume.volume_type != ProjectVolumeType::ModelPart
                || volume.mesh.triangles().is_empty()
                || !volume.mesh.has_painted_facets()
            {
                continue;
            }
            let transform = instance_linear.then(volume.transform);
            let vertices = transform_its(volume.mesh.vertices(), transform);
            let mut triangles = volume.mesh.triangles().to_vec();
            if transform.linear_determinant() < 0.0 {
                swap_triangle_winding(&mut triangles);
            }
            saved.push(SavedPainting {
                supported: volume.mesh.supported_facets.clone(),
                seam: volume.mesh.seam_facets.clone(),
                mmu: volume.mesh.mmu_segmentation_facets.clone(),
                fuzzy: volume.mesh.fuzzy_skin_facets.clone(),
                vertices,
                triangles,
            });
        }
        Ok(saved)
    }

    pub(super) fn restore_paintings(
        replacements: &mut [Self],
        saved: &[SavedPainting],
    ) -> Result<(), SliceError> {
        if saved.is_empty() {
            return Ok(());
        }
        for object in replacements {
            for volume in object
                .volumes
                .iter_mut()
                .filter(|volume| is_paint_target(volume))
            {
                restore_volume_paintings(volume, saved)?;
            }
        }
        Ok(())
    }

    pub(crate) fn cut(
        &self,
        instance: usize,
        plane: &CutPlane,
        output: CutOutput<'_>,
        (ids, keep_paint): ((u32, u32, u32), bool),
    ) -> Result<Vec<Self>, SliceError> {
        let saved = if keep_paint {
            self.saved_paintings(instance)?
        } else {
            Vec::new()
        };
        let mut replacements = self.cut_inner(instance, plane, output, ids)?;
        Self::restore_paintings(&mut replacements, &saved)?;
        Ok(replacements)
    }

    fn cut_inner(
        &self,
        instance: usize,
        plane: &CutPlane,
        output: CutOutput<'_>,
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let Some(selected) = self.instances.get(instance) else {
            return Err(SliceError::InvalidInput(format!(
                "no instance {instance} of object {}",
                self.id
            )));
        };
        if let CutOutput::Groove(groove, placements) = &output {
            return self.cut_groove(
                instance,
                plane,
                (*groove, *placements),
                (object_id, volume_id, label),
            );
        }
        let single_solid = self.volumes.len() == 1
            && self.volumes[0].volume_type == ProjectVolumeType::ModelPart
            && !self.volumes[0].mesh.triangles().is_empty();
        if !single_solid || self.instances.len() != 1 {
            return match output {
                CutOutput::Separate(_) | CutOutput::Parts | CutOutput::Selection => {
                    self.cut_multi(instance, plane, output, (object_id, volume_id, label))
                }
                CutOutput::Connectors(connectors) => self.cut_connectors_multi(
                    instance,
                    plane,
                    connectors,
                    (object_id, volume_id, label),
                ),
                CutOutput::Groove(_, _) => unreachable!(),
            };
        }
        let [volume] = self.volumes.as_slice() else {
            unreachable!();
        };
        self.cut_single_solid(
            (selected, plane, volume),
            output,
            (object_id, volume_id, label),
        )
    }

    fn cut_with_connector_entries(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (connectors, offset, from_cut): (&[CutConnectorEntry], Point3d, Transform3d),
        (object_id, label): (u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let solid_ids = halves.each_ref().map(|part| part.volume.id());
        let pin_start = solid_ids[1] + 1 + connectors.len() as u32;
        let mut halves = halves.map(|part| (part.uncentered_min_z, vec![part.volume]));
        let mut pins = Vec::new();
        let plane_z = from_cut.transform_point(Point3d::new(0.0, 0.0, 0.0)).z;
        for (index, &entry) in connectors.iter().enumerate() {
            let ordinal = index as u32 + 1;
            let name = format!("Connector-{ordinal}");
            let ids = solid_ids.map(|id| id + ordinal);
            let tools = match entry {
                CutConnectorEntry::Plug(plug) => {
                    self.plug_volumes(plug, (offset, plane_z), &name, ids)
                }
                CutConnectorEntry::Snap(snap) => {
                    self.snap_volumes(snap, (offset, plane_z), &name, ids)
                }
                CutConnectorEntry::Dowel(dowel) => {
                    let pin_index = pins.len() as u32;
                    let [upper, lower] = ids;
                    let [x, y] = dowel.center;
                    let center = Point3d::new(x - offset.x, y - offset.y, 0.0);
                    let profile = match dowel.shape {
                        crate::CutDowelShape::Square => dowel::DowelProfile::Square,
                        crate::CutDowelShape::Circle => dowel::DowelProfile::Round,
                        crate::CutDowelShape::Hexagon => dowel::DowelProfile::Hexagon,
                        crate::CutDowelShape::Triangle => dowel::DowelProfile::Triangle,
                    };
                    let (tools, pin) = self.dowel_volumes(
                        (dowel, profile),
                        (center, from_cut, None),
                        &name,
                        [upper, lower, pin_start + pin_index],
                    )?;
                    pins.push(self.cut_dowel_pin(
                        selected,
                        pin,
                        (object_id + 2 + pin_index, label + 2 + pin_index),
                        dowel.depth_per_side,
                    ));
                    tools
                }
            };
            for ((_, volumes), tool) in halves.iter_mut().zip(tools) {
                volumes.push(tool);
            }
        }
        let halves = halves
            .into_iter()
            .enumerate()
            .map(|(side, (min_z, volumes))| {
                let side = side as u32;
                self.cut_object(
                    selected,
                    volumes,
                    (object_id + side, label + side),
                    (Transform3d::IDENTITY, min_z),
                )
            });
        Ok(halves.chain(pins).collect())
    }

    pub(super) fn cut_object(
        &self,
        selected: &ProjectInstance,
        volumes: Vec<ProjectVolume>,
        (object_id, label): (u32, u32),
        (rotation, min_z): (Transform3d, f64),
    ) -> Self {
        let offset = selected
            .transform
            .transform_point(Point3d::new(0.0, 0.0, 0.0));
        let transform = rotation.pretranslated(Point3d::new(offset.x, offset.y, -min_z));
        let instance =
            ProjectInstance::new([object_id, 0, label], selected.printable, true, transform);
        Self {
            id: object_id,
            backup_id: None,
            cut_identity: None,
            volumes,
            import_instances: vec![instance.clone()],
            instances: vec![instance],
            ..self.clone()
        }
    }
}
