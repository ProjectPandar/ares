//! `GLCanvas3D::CenterOfMass::model_markers` (`GLCanvas3D.cpp:1014-1020,
//! 1041-1158`) marker records and caches.

mod cache;
mod support;

use std::collections::BTreeMap;

use super::MassProperties;
use crate::gcode_processor::{MassBox, ObjectMassSum};
use crate::{Point3d, ProjectObject, SliceError, Transform3d};

pub use cache::CenterOfMassCache;
use support::mass_sum;

#[derive(Clone, Debug, PartialEq)]
pub struct CenterOfMassMarker {
    pub sum: ObjectMassSum,
    pub bounds: MassBox,
    pub assembly: bool,
    /// The model object and instance the marker belongs to, for object and body markers.
    pub object: Option<usize>,
    pub instance: Option<usize>,
    /// The session plate the marker's object instance is on.
    pub plate: Option<usize>,
    pub name: String,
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

impl CenterOfMassMarkers {
    /// Applies a dragged instance's world delta matrix to its markers on the
    /// client, as `MassProperties::transformed` does for sums and centres and
    /// through the transform's box corners for boxes (`GLCanvas3D.cpp:1158`).
    /// The plate marker is rebuilt from its transformed objects in object order.
    pub fn transformed_instance(&self, object: usize, instance: usize, delta: Transform3d) -> Self {
        let belongs = |marker: &CenterOfMassMarker| {
            marker.object == Some(object) && marker.instance == Some(instance)
        };
        let mut moved = self.clone();
        for marker in moved
            .objects
            .iter_mut()
            .chain(moved.bodies.iter_mut())
            .chain(moved.supports.iter_mut())
            .filter(|marker| belongs(marker))
        {
            transform_marker(marker, delta);
        }
        let mut plates: BTreeMap<usize, CenterOfMassMarker> = BTreeMap::new();
        for marker in &moved.objects {
            let Some(plate) = marker.plate else {
                continue;
            };
            let plate_marker = plates.entry(plate).or_insert_with(|| CenterOfMassMarker {
                sum: ObjectMassSum::default(),
                bounds: MassBox::default(),
                assembly: false,
                object: None,
                instance: None,
                plate: Some(plate),
                name: String::new(),
            });
            plate_marker.sum.add(&marker.sum);
            plate_marker.bounds.merge_box(&marker.bounds);
        }
        moved.plates = plates.into_values().collect();
        moved
    }
}

fn transform_marker(marker: &mut CenterOfMassMarker, delta: Transform3d) {
    if marker.sum.mass <= 0.0 {
        return;
    }
    let mass = marker.sum.mass;
    let center = marker.center();
    let moments = marker.sum.second_moments();
    let spread = std::array::from_fn(|row| {
        std::array::from_fn(|column| moments[row][column] / mass - center[row] * center[column])
    });
    let properties = MassProperties {
        mass,
        volume: marker.sum.volume,
        center,
        spread,
    };
    marker.sum = mass_sum(&properties.transformed(delta));
    if marker.bounds.defined {
        marker.bounds = transformed_box(marker.bounds, delta);
    }
}

fn transformed_box(bounds: MassBox, delta: Transform3d) -> MassBox {
    let mut transformed = MassBox::default();
    for corner in 0..8 {
        let point = Point3d::new(
            if corner & 1 == 0 {
                bounds.min[0]
            } else {
                bounds.max[0]
            },
            if corner & 2 == 0 {
                bounds.min[1]
            } else {
                bounds.max[1]
            },
            if corner & 4 == 0 {
                bounds.min[2]
            } else {
                bounds.max[2]
            },
        );
        let point = delta.transform_point(point);
        transformed.merge_point([point.x, point.y, point.z]);
    }
    transformed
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
            object: marker.object,
            instance: marker.instance,
            plate: marker.plate,
            name: marker.name.clone(),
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
    let plate = plate_of(context.object_index, instance_index);
    let mut marker = CenterOfMassMarker {
        sum: ObjectMassSum::default(),
        bounds: MassBox::default(),
        assembly: context.assembly,
        object: Some(context.object_index),
        instance: Some(instance_index),
        plate,
        name: context.object.name().to_owned(),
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
    if let Some(plate) = plate {
        let plate_marker = sink
            .plates
            .entry(plate)
            .or_insert_with(|| CenterOfMassMarker {
                sum: ObjectMassSum::default(),
                bounds: MassBox::default(),
                assembly: false,
                object: None,
                instance: None,
                plate: Some(plate),
                name: String::new(),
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
