//! `GLCanvas3D::CenterOfMass::model_markers` (`GLCanvas3D.cpp:1014-1020,
//! 1041-1158`) marker records and caches.

mod cache;
mod support;

use std::collections::BTreeMap;

use crate::gcode_processor::{MassBox, ObjectMassSum};
use crate::{ProjectObject, SliceError, Transform3d};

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
    pub(super) bodies: Option<&'a [super::solid_bodies::SolidBody]>,
    pub(super) densities: &'a [f64],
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
    bodies: &[super::solid_bodies::SolidBody],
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

pub(super) fn add_instance<F: Fn(usize, usize) -> Option<usize>>(
    mesh: &mut cache::MeshCache,
    context: &ObjectMarkers<'_>,
    (instance_index, instance): (usize, &crate::ProjectInstance),
    plate_of: &F,
    sink: &mut MarkerSink,
) -> Result<(), SliceError> {
    let instance_transform = instance.transform();
    let mut marker = CenterOfMassMarker {
        sum: ObjectMassSum::default(),
        bounds: MassBox::default(),
        assembly: context.assembly,
    };
    for volume in context
        .volumes
        .iter()
        .filter(|volume| volume.volume_type() == crate::ProjectVolumeType::ModelPart)
    {
        let hull_box = hull_bounds(volume, instance_transform);
        marker.bounds.merge_box(&hull_box);
    }
    if context.assembly {
        let bodies = context.bodies.unwrap_or(&[]);
        let parts = assembly_parts(bodies, instance_transform, &mut marker);
        if parts.len() > 1 {
            sink.markers.bodies.extend(parts);
        }
    } else {
        mesh.add_parts(context, instance_transform, &mut marker);
    }
    if marker.sum.mass <= 0.0 {
        return Ok(());
    }
    if let Some(plate) = plate_of(context.object_index, instance_index) {
        let plate_marker = sink
            .plates
            .entry(plate)
            .or_insert_with(|| CenterOfMassMarker {
                sum: ObjectMassSum::default(),
                bounds: MassBox::default(),
                assembly: false,
            });
        plate_marker.sum.add(&marker.sum);
        plate_marker.bounds.merge_box(&marker.bounds);
    }
    sink.markers.objects.push(marker);
    Ok(())
}

fn hull_bounds(volume: &crate::ProjectVolume, instance_transform: Transform3d) -> MassBox {
    let mut bounds = MassBox::default();
    let transform = instance_transform.then(volume.transform());
    if let Some(hull) = volume.mesh().convex_hull_3d()
        && !hull.vertices.is_empty()
    {
        for vertex in &hull.vertices {
            let p = transform.transform_point(crate::Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            ));
            bounds.merge_point([p.x, p.y, p.z]);
        }
    } else if let Some((min, max)) = volume.mesh().transformed_bounding_box(transform) {
        bounds.merge_point(min);
        bounds.merge_point(max);
    }
    bounds
}
