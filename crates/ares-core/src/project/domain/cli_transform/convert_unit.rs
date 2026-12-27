use std::sync::Arc;

use super::super::{Point3d, Project, ProjectObject, ProjectVolumeType, StlUnit};

const METERS_VOLUME_THRESHOLD: f64 = 0.008;
const INCHES_VOLUME_THRESHOLD: f64 = 8.0;

impl Project {
    pub(crate) fn convert_cli_saved_units(&mut self) {
        convert_objects(&mut self.objects);
    }
}

pub(super) fn convert_objects(objects: &mut [ProjectObject]) {
    // OrcaSlicer.cpp:4039-4055 merges every CLI input into one Model
    // before :4955-4972 runs per model; convert_from_* then scales
    // only sub-threshold objects (`only_small_volumes`, Model.cpp:1003-1041).
    let volumes: Vec<f32> = objects.iter().map(object_solid_volume).collect();
    let unit = if volumes
        .iter()
        .any(|volume| f64::from(*volume) < METERS_VOLUME_THRESHOLD)
    {
        StlUnit::Meters
    } else if looks_like_imperial_units(objects, &volumes) {
        StlUnit::Inches
    } else {
        return;
    };
    for index in 0..objects.len() {
        // Native re-reads the shared mesh stats for each object in order.
        if unit.scales_volume(object_solid_volume(&objects[index])) {
            scale_object_after_creation(objects, index, unit);
        }
    }
}

fn object_solid_volume(object: &ProjectObject) -> f32 {
    let instance = object
        .instances()
        .first()
        .map(|instance| instance.transform());
    let mut total = 0.0_f32;
    for volume in object.volumes() {
        if volume.volume_type() != ProjectVolumeType::ModelPart {
            continue;
        }
        let mesh_volume = volume.mesh().stats_volume();
        let transform = match instance {
            Some(instance) => volume.transform().then(instance),
            None => volume.transform(),
        };
        let determinant = transform.linear_determinant().abs();
        total += (f64::from(mesh_volume) * determinant) as f32;
    }
    total
}

fn looks_like_imperial_units(objects: &[ProjectObject], volumes: &[f32]) -> bool {
    for (index, object) in objects.iter().enumerate() {
        if f64::from(volumes[index]) >= INCHES_VOLUME_THRESHOLD {
            continue;
        }
        let cut_identity = object.cut_identity;
        if cut_identity.is_none() {
            return true;
        }
        let has_large_cut_sibling = objects.iter().enumerate().any(|(other_index, other)| {
            other_index != index
                && other.cut_identity == cut_identity
                && f64::from(volumes[other_index]) >= INCHES_VOLUME_THRESHOLD
        });
        if !has_large_cut_sibling {
            return true;
        }
    }
    false
}

fn scale_object_after_creation(objects: &mut [ProjectObject], object_index: usize, unit: StlUnit) {
    let factor = unit.millimeter_scale();
    let volume_count = objects[object_index].volumes.len();
    for volume_index in 0..volume_count {
        let identity = objects[object_index].volumes[volume_index]
            .mesh()
            .geometry_identity();
        scale_shared_geometry(objects, identity, factor);
        let volume = &mut objects[object_index].volumes[volume_index];
        volume.mesh.scale_own_hull(factor);
        let matrix = volume.transform.to_column_major();
        let offset = Point3d::new(matrix[12], matrix[13], matrix[14]);
        let scale = f64::from(factor);
        volume.transform = volume
            .transform
            .without_translation()
            .pretranslated(Point3d::new(
                offset.x * scale,
                offset.y * scale,
                offset.z * scale,
            ));
        match unit {
            StlUnit::Meters => volume.source_provenance.converted_from_meters = true,
            StlUnit::Inches => volume.source_provenance.converted_from_inches = true,
        }
        volume.mesh_preparation.component = volume.transform;
        volume.mesh_preparation.init_shift = Point3d::new(0.0, 0.0, 0.0);
    }
}

/// Native mutates the shared `TriangleMesh` behind every volume's
/// `shared_ptr`, so one visit scales shared stats and vertices for all
/// volumes pointing at the same geometry; each volume keeps its own hull.
fn scale_shared_geometry(objects: &mut [ProjectObject], identity: usize, factor: f32) {
    let locations: Vec<(usize, usize)> = objects
        .iter()
        .enumerate()
        .flat_map(|(object_index, object)| {
            object
                .volumes()
                .iter()
                .enumerate()
                .filter_map(move |(volume_index, volume)| {
                    (volume.mesh().geometry_identity() == identity)
                        .then_some((object_index, volume_index))
                })
        })
        .collect();
    if locations.iter().any(|&(object_index, volume_index)| {
        !objects[object_index].volumes[volume_index]
            .mesh
            .has_own_hull()
    }) && let Some(hull) = {
        let (object_index, volume_index) = locations[0];
        objects[object_index].volumes[volume_index]
            .mesh
            .shared_hull_snapshot()
    } {
        for &(object_index, volume_index) in &locations {
            let mesh = &mut objects[object_index].volumes[volume_index].mesh;
            if !mesh.has_own_hull() {
                mesh.set_own_hull(Arc::clone(&hull));
            }
        }
    }
    for &(object_index, volume_index) in &locations {
        objects[object_index].volumes[volume_index]
            .mesh
            .scale_stats_volume(factor);
    }
    let mut replacement = None;
    for (object_index, volume_index) in locations {
        let volume = &mut objects[object_index].volumes[volume_index];
        if replacement.is_none() {
            Arc::make_mut(&mut volume.mesh.geometry).scale(factor);
            replacement = Some(volume.mesh.geometry.clone());
        } else {
            volume.mesh.geometry = replacement.clone().unwrap();
        }
        volume
            .mesh_preparation
            .set_geometry(volume.mesh.geometry.clone());
    }
}
