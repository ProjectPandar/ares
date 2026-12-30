//! Per-session `GLGizmoBrimEars` editing cache and manual point edits.

use super::default_radius::default_radius;
use super::geometry::{self, VolumeSlice};
use super::{BrimEarExPolygon, BrimPoint};
use crate::geometry::ExPolygon;
use crate::plater::PlaterSession;
use crate::{ProjectVolumeType, SliceError, Transform3d};

pub(crate) const BRIM_EAR_RADIUS_MIN: f32 = 0.1;
pub(crate) const BRIM_EAR_RADIUS_MAX: f32 = 100.0;
pub(super) const MAX_ANGLE_MIN: f32 = 0.0;
pub(super) const MAX_ANGLE_MAX: f32 = 180.0;
const DEFAULT_MAX_ANGLE: f32 = 125.0;
const DEFAULT_DETECTION_RADIUS: f32 = 1.0;

#[derive(Clone, Debug, PartialEq)]
pub struct BrimEarEntry {
    pub point: BrimPoint,
    pub selected: bool,
    pub normal: [f32; 3],
    pub is_error: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BrimEarsView {
    pub object_id: u32,
    pub object_index: usize,
    pub instance: usize,
    pub entries: Vec<BrimEarEntry>,
    pub first_layer: Vec<BrimEarExPolygon>,
    pub detection_radius_max: f64,
    pub new_point_head_radius: f32,
    pub max_angle: f32,
    pub detection_radius: f32,
    pub selection_empty: bool,
    pub invalid_count: usize,
    pub brim_not_painted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BrimEarsPrefs {
    pub new_point_head_radius: Option<f32>,
    pub max_angle: f32,
    pub detection_radius: f32,
}

impl Default for BrimEarsPrefs {
    fn default() -> Self {
        Self {
            new_point_head_radius: None,
            max_angle: DEFAULT_MAX_ANGLE,
            detection_radius: DEFAULT_DETECTION_RADIUS,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BrimEarsEdit {
    pub(super) object_id: u32,
    pub(super) instance: usize,
    pub(super) entries: Vec<BrimEarEntry>,
    pub(super) first_layer: Vec<ExPolygon>,
    pub(super) detection_radius_max: f64,
    pub(crate) new_point_head_radius: f32,
    pub(crate) max_angle: f32,
    pub(crate) detection_radius: f32,
    pub(super) selection_empty: bool,
    pub(super) drag_index: Option<usize>,
    pub(super) drag_origin: Option<BrimEarEntry>,
    pub(super) drag_backup: Option<BrimEarEntry>,
}

impl BrimEarsEdit {
    pub(super) fn find_single(&mut self, transform: Transform3d) -> Result<(), SliceError> {
        let points: Vec<BrimPoint> = self.entries.iter().map(|entry| entry.point).collect();
        let errors = geometry::find_single(&points, &self.first_layer, transform)?;
        for (entry, error) in self.entries.iter_mut().zip(errors) {
            entry.is_error = error;
        }
        Ok(())
    }

    pub(crate) fn object_transform(
        project: &crate::Project,
        object_id: u32,
        instance: usize,
    ) -> Result<Transform3d, SliceError> {
        let object = project
            .objects()
            .iter()
            .find(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such brim ears object".into()))?;
        object
            .instances()
            .get(instance)
            .map(|instance| instance.transform())
            .ok_or_else(|| SliceError::InvalidInput("No such brim ears instance".into()))
    }

    pub(super) fn write_model(&self, project: &mut crate::Project) -> Result<(), SliceError> {
        let index = project
            .objects()
            .iter()
            .position(|object| object.id() == self.object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such brim ears object".into()))?;
        project.set_object_brim_points(
            index,
            self.entries.iter().map(|entry| entry.point).collect(),
        );
        Ok(())
    }

    pub fn view(&self, project: &crate::Project) -> BrimEarsView {
        let object_index = project
            .objects()
            .iter()
            .position(|object| object.id() == self.object_id)
            .unwrap_or(0);
        let invalid_count = self.entries.iter().filter(|entry| entry.is_error).count();
        let brim_not_painted = project
            .objects()
            .iter()
            .find(|object| object.id() == self.object_id)
            .is_none_or(|object| {
                object
                    .object_overrides()
                    .brim_type
                    .unwrap_or(project.settings().process.object.brim_type)
                    != crate::ProcessBrimType::Painted
            });
        BrimEarsView {
            object_id: self.object_id,
            object_index,
            instance: self.instance,
            entries: self.entries.clone(),
            first_layer: self
                .first_layer
                .iter()
                .map(BrimEarExPolygon::from_geometry)
                .collect(),
            detection_radius_max: self.detection_radius_max,
            new_point_head_radius: self.new_point_head_radius,
            max_angle: self.max_angle,
            detection_radius: self.detection_radius,
            selection_empty: self.selection_empty,
            invalid_count,
            brim_not_painted,
        }
    }
}

struct VolumeData {
    volume_type: ProjectVolumeType,
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    transform: Transform3d,
}

impl BrimEarsEdit {
    pub(crate) fn open(
        session: &PlaterSession,
        object: usize,
        instance: usize,
        prefs: &BrimEarsPrefs,
    ) -> Result<Self, SliceError> {
        let project = session.project();
        let item = project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput("No such brim ears object".into()))?;
        let instance_transform = item
            .instances()
            .get(instance)
            .map(|instance| instance.transform())
            .ok_or_else(|| SliceError::InvalidInput("No such brim ears instance".into()))?;
        let data = item
            .volumes()
            .iter()
            .map(|volume| VolumeData {
                volume_type: volume.volume_type(),
                vertices: volume
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|point| [point.x as f32, point.y as f32, point.z as f32])
                    .collect(),
                triangles: volume.mesh().triangles().to_vec(),
                transform: volume.transform(),
            })
            .collect::<Vec<_>>();
        let slices: Vec<VolumeSlice> = data
            .iter()
            .map(|volume| VolumeSlice {
                volume_type: volume.volume_type,
                vertices: volume.vertices.as_slice(),
                indices: volume.triangles.as_slice(),
                instance: instance_transform,
                volume: volume.transform,
            })
            .collect();
        let first_layer = geometry::first_layer(&slices)?;
        let detection_radius_max = geometry::detection_radius_max(&first_layer);
        let entries = project
            .object_brim_points(object)
            .iter()
            .map(|&point| BrimEarEntry {
                point,
                selected: false,
                normal: [0.0, 0.0, 1.0],
                is_error: false,
            })
            .collect();
        let mut edit = Self {
            object_id: item.id(),
            instance,
            entries,
            first_layer,
            detection_radius_max,
            new_point_head_radius: prefs
                .new_point_head_radius
                .unwrap_or_else(|| default_radius(session)),
            max_angle: prefs.max_angle,
            detection_radius: prefs.detection_radius.min(detection_radius_max as f32),
            selection_empty: true,
            drag_index: None,
            drag_origin: None,
            drag_backup: None,
        };
        edit.find_single(instance_transform)?;
        Ok(edit)
    }
}
