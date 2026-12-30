//! `GLCanvas3D::CenterOfMass::model_markers` (`GLCanvas3D.cpp:1014-1020,
//! 1041-1158`) and its `m_meshes` / `m_bodies` caches.

mod cache;
mod support;

use std::collections::BTreeMap;

use super::solid_bodies::SolidBody;
use crate::gcode_processor::{MassBox, ObjectMassSum};
use crate::{Project, ProjectObject, SliceError, Transform3d};

pub use cache::CenterOfMassCache;
use support::mass_sum;

#[derive(Clone, Debug, PartialEq)]
pub struct CenterOfMassMarker {
    pub sum: ObjectMassSum,
    pub bounds: MassBox,
    pub assembly: bool,
}

impl CenterOfMassMarker {
    pub fn center(&self) -> [f64; 3] {
        std::array::from_fn(|axis| self.sum.moment[axis] / self.sum.mass)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CenterOfMassMarkers {
    pub plates: Vec<CenterOfMassMarker>,
    pub objects: Vec<CenterOfMassMarker>,
    pub supports: Vec<CenterOfMassMarker>,
    pub bodies: Vec<CenterOfMassMarker>,
}

pub(super) struct MarkerSink {
    pub(super) plates: BTreeMap<usize, CenterOfMassMarker>,
    pub(super) markers: CenterOfMassMarkers,
}

pub(super) struct ObjectMarkers<'a> {
    pub(super) object: &'a ProjectObject,
    pub(super) object_index: usize,
    pub(super) volumes: Vec<&'a crate::ProjectVolume>,
    pub(super) assembly: bool,
    pub(super) bodies: Vec<SolidBody>,
    pub(super) densities: &'a [f64],
    pub(super) plate_instances: &'a [Vec<(usize, usize)>],
}

pub(super) fn assembly_object(object: &ProjectObject) -> bool {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
        .count()
        > 1
        || object
            .volumes()
            .iter()
            .any(|volume| volume.volume_type() == crate::ProjectVolumeType::NegativeVolume)
}

pub(super) fn assembly_parts(
    bodies: &[SolidBody],
    transform: Transform3d,
    marker: &mut CenterOfMassMarker,
) -> Vec<CenterOfMassMarker> {
    let mut parts = Vec::new();
    for body in bodies {
        if body.mass <= 0.0 {
            continue;
        }
        let part = CenterOfMassMarker {
            sum: mass_sum(&body.transformed(transform)),
            bounds: body.bounding_box(transform),
            assembly: false,
        };
        marker.sum.add(&part.sum);
        parts.push(part);
    }
    parts
}

/// The Prepare marker state (`GLCanvas3D::CenterOfMass`): the caches and
/// `model_markers`.
#[derive(Default)]
pub struct CenterOfMass {
    cache: CenterOfMassCache,
}

impl CenterOfMass {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    pub fn model_markers(
        &mut self,
        project: &Project,
        filament_densities: &[f64],
        plate_instances: &[Vec<(usize, usize)>],
        dragging: bool,
    ) -> Result<CenterOfMassMarkers, SliceError> {
        self.cache
            .model_markers(project, filament_densities, plate_instances, dragging)
    }
}

pub(super) fn plate_index(
    plates: &[Vec<(usize, usize)>],
    object: usize,
    instance: usize,
) -> Option<usize> {
    plates
        .iter()
        .position(|instances| instances.contains(&(object, instance)))
}
