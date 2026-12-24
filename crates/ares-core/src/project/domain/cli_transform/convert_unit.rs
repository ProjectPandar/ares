use std::sync::Arc;

use super::super::{Point3d, Project, ProjectObject, ProjectVolumeType, StlUnit};

const METERS_VOLUME_THRESHOLD: f64 = 0.008;
const INCHES_VOLUME_THRESHOLD: f64 = 8.0;

impl Project {
    pub(super) fn convert_cli_saved_units(&mut self) {
        let volumes: Vec<f32> = self.objects.iter().map(object_solid_volume).collect();
        let unit = if volumes
            .iter()
            .any(|volume| f64::from(*volume) < METERS_VOLUME_THRESHOLD)
        {
            StlUnit::Meters
        } else if looks_like_imperial_units(&self.objects, &volumes) {
            StlUnit::Inches
        } else {
            return;
        };
        for (object, volume) in self.objects.iter_mut().zip(volumes) {
            if unit.scales_volume(volume) {
                scale_object_after_creation(object, unit);
            }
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
        let vertices: Vec<[f32; 3]> = volume
            .mesh()
            .vertices()
            .iter()
            .map(|point| [point.x as f32, point.y as f32, point.z as f32])
            .collect();
        let mesh_volume =
            crate::its_volume::its_volume(&vertices, volume.mesh().triangles().iter().copied());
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

fn scale_object_after_creation(object: &mut ProjectObject, unit: StlUnit) {
    let factor = unit.millimeter_scale();
    let single_volume = object.volumes.len() == 1;
    for volume in &mut object.volumes {
        let geometry = Arc::make_mut(&mut volume.mesh.geometry);
        for vertex in &mut geometry.vertices {
            *vertex = Point3d::new(
                f64::from(vertex.x as f32 * factor),
                f64::from(vertex.y as f32 * factor),
                f64::from(vertex.z as f32 * factor),
            );
        }
        geometry.clear_convex_hull();
        if !single_volume {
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
        }
        match unit {
            StlUnit::Meters => volume.source_provenance.converted_from_meters = true,
            StlUnit::Inches => volume.source_provenance.converted_from_inches = true,
        }
        volume
            .mesh_preparation
            .set_geometry(volume.mesh.geometry.clone());
        volume.mesh_preparation.component = volume.transform;
        volume.mesh_preparation.init_shift = Point3d::new(0.0, 0.0, 0.0);
    }
}
