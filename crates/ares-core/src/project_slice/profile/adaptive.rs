use crate::{
    Point3d, Project, ProjectObject, ProjectVolumeType, SliceError, Transform3d,
    project::effective_config::resolve_bounded_project_config,
    project_slice::{bounds, extruders, parameters::slicing_parameters},
};

use super::EPSILON;

const LAYER_HEIGHT_CHANGE_STEP: f64 = 0.04;

/// Generates an object's alternating Z and layer-height values without editing the project.
///
/// `object_index` indexes [`Project::objects`]. `quality` is in `[0, 1]`, from
/// finest to coarsest; Orca's default is `0.5`. This ports `Slicing.cpp:319`
/// (`layer_height_profile_adaptive`), called by `GLCanvas3D.cpp:795–802`.
/// The returned profile is not rounded to the 3MF archive's written precision.
/// Belt printers are not supported by this operation.
pub fn generate_adaptive_layer_height_profile(
    project: &Project,
    object_index: usize,
    quality: f32,
) -> Result<Vec<f64>, SliceError> {
    let source = project.objects().get(object_index).ok_or_else(|| {
        SliceError::InvalidInput(format!("invalid project object index {object_index}"))
    })?;
    if !(0.0..=1.0).contains(&quality) {
        return Err(SliceError::InvalidInput(
            "adaptive layer height quality must be in [0, 1]".to_owned(),
        ));
    }
    let instance = source.instances().first().ok_or_else(|| {
        SliceError::InvalidInput(format!("project object {object_index} has no instances"))
    })?;
    let resolved = resolve_bounded_project_config(project)?;
    let settings = &resolved.views.full;
    if settings.printer.remaining.belt_printer.0 {
        return Err(SliceError::UnsupportedProjectFeature(
            "adaptive layer height on a belt printer".to_owned(),
        ));
    }
    let (config_index, object) = resolved
        .objects
        .iter()
        .enumerate()
        .find(|(_, object)| object.source_object_index == object_index)
        .ok_or_else(|| {
            SliceError::InvalidInput(format!("project object {object_index} is not printable"))
        })?;
    let object_extruders = extruders::collect_project_object_extruders(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    );
    // The layer editor passes its float object maximum to PrintObject::slicing_parameters.
    let object_z = f64::from(bounds::object_height(source)? as f32);
    let params = slicing_parameters(
        settings,
        &object.object,
        object_z,
        &object_extruders[config_index],
    )?;

    let mut faces = FaceScan::prepare(source, instance.transform());
    let first = params.first_object_layer_height;
    let mut profile = vec![0.0, first];
    if params.first_object_layer_height_fixed() {
        profile.extend([first, first]);
    }
    let mut print_z = first;
    let top = params.object_print_z_uncompensated_max - params.object_print_z_min;
    let (minimum, maximum) = (params.min_layer_height, params.max_layer_height);
    let quality = f64::from(quality);
    let (extreme, t) = if quality < 0.5 {
        (minimum, 2.0 * quality)
    } else {
        (maximum, 2.0 * (1.0 - quality))
    };
    let deviation = ((1.0 - t) * extreme + t * params.layer_height) as f32;
    let limits = (minimum as f32, maximum as f32);
    while print_z + EPSILON < top {
        let mut height = faces.next_height(print_z as f32, deviation, limits);
        let last = profile[profile.len() - 1];
        if f64::from(height) - last > LAYER_HEIGHT_CHANGE_STEP {
            height = (last + LAYER_HEIGHT_CHANGE_STEP) as f32;
        } else if last - f64::from(height) > LAYER_HEIGHT_CHANGE_STEP {
            height = (last - LAYER_HEIGHT_CHANGE_STEP) as f32;
        }

        // Slicing.cpp:397–402 replaces the cusp height after limiting the change.
        if let Some(range) = source
            .layer_config_ranges()
            .iter()
            .find(|range| print_z >= range.min_z() && print_z <= range.max_z())
        {
            let configured = range.layer_height().ok_or_else(|| {
                SliceError::InvalidInput("adaptive layer range has no layer height".to_owned())
            })?;
            height = configured.0 as f32;
        }
        let next_z = print_z + f64::from(height);
        if !height.is_finite() || next_z <= print_z {
            return Err(SliceError::InvalidInput(
                "adaptive layer height does not advance print Z".to_owned(),
            ));
        }
        profile.extend([print_z, f64::from(height)]);
        print_z = next_z;
    }
    let gap = top - profile[profile.len() - 2];
    if gap > 0.0 {
        profile.extend([top, gap.clamp(minimum, maximum)]);
    }
    Ok(profile)
}

struct Face {
    min_z: f32,
    max_z: f32,
    normal_cos: f32,
    normal_sin: f32,
}

impl Face {
    fn new([a, b, c]: [[f32; 3]; 3]) -> Self {
        let [ux, uy, uz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let [vx, vy, vz] = [c[0] - b[0], c[1] - b[1], c[2] - b[2]];
        // TriangleMesh.hpp:349–350 normalizes both face_normal and its result.
        let [x, y, z] = normalized(normalized([
            uy * vz - uz * vy,
            uz * vx - ux * vz,
            ux * vy - uy * vx,
        ]));
        Self {
            min_z: a[2].min(b[2]).min(c[2]),
            max_z: a[2].max(b[2]).max(c[2]),
            normal_cos: z.abs(),
            normal_sin: (x * x + y * y).sqrt(),
        }
    }

    fn cusp_height(&self, deviation: f32) -> f32 {
        let roughness = deviation / 0.184;
        if f64::from(self.normal_cos) > 1e-5 {
            let slope = (self.normal_sin / self.normal_cos).sqrt();
            roughness.min((1.44 * f64::from(deviation) * f64::from(slope)) as f32)
        } else {
            roughness
        }
    }
}

struct FaceScan {
    faces: Vec<Face>,
    cursor: usize,
}

impl FaceScan {
    // SlicingAdaptive.cpp:81–102: raw model parts followed by the first instance transform.
    fn prepare(object: &ProjectObject, instance: Transform3d) -> Self {
        let mut faces = Vec::new();
        let winding = if instance.linear_determinant() < 0.0 {
            [0, 2, 1]
        } else {
            [0, 1, 2]
        };
        for volume in object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        {
            let mesh = volume.mesh();
            let transform = volume.transform();
            let vertices: Vec<_> = mesh
                .vertices()
                .iter()
                .map(|&vertex| {
                    // admesh/stl.h:362–366: the transform uses double and writes back to float.
                    let [x, y, z] = float_vertex(transform.transform_point(vertex));
                    float_vertex(instance.transform_point(Point3d::new(
                        f64::from(x),
                        f64::from(y),
                        f64::from(z),
                    )))
                })
                .collect();
            faces.extend(
                mesh.triangles()
                    .iter()
                    .map(|triangle| Face::new(winding.map(|i| vertices[triangle[i] as usize]))),
            );
        }
        faces.sort_unstable_by(|a, b| {
            a.min_z
                .total_cmp(&b.min_z)
                .then(a.max_z.total_cmp(&b.max_z))
        });
        Self { faces, cursor: 0 }
    }

    // SlicingAdaptive.cpp:132–195 scans active facets, then looks into the proposed layer.
    fn next_height(&mut self, z: f32, deviation: f32, (min, max): (f32, f32)) -> f32 {
        let touching = f64::from(z) + EPSILON;
        let mut height = max;
        let mut ordered = self.cursor;
        let mut first_hit = None;
        while let Some(face) = self.faces.get(ordered) {
            if face.min_z >= z {
                break;
            }
            let intersects = face.max_z > z;
            if intersects {
                first_hit.get_or_insert(ordered);
            }
            if intersects && f64::from(face.max_z) >= touching {
                height = height.min(face.cusp_height(deviation));
            }
            ordered += 1;
        }
        if let Some(first) = first_hit {
            self.cursor = first;
        }
        if height <= min {
            return min;
        }
        for face in &self.faces[ordered..] {
            if face.min_z >= z + height {
                break;
            }
            if f64::from(face.max_z) < touching {
                continue;
            }
            let reduced = face.cusp_height(deviation);
            let distance = face.min_z - z;
            height = height.min(reduced.max(distance));
        }
        height.max(min)
    }
}

fn float_vertex(point: Point3d) -> [f32; 3] {
    [point.x as f32, point.y as f32, point.z as f32]
}

fn normalized([x, y, z]: [f32; 3]) -> [f32; 3] {
    let squared = x * x + (y * y + z * z);
    if squared > 0.0 {
        let length = squared.sqrt();
        [x / length, y / length, z / length]
    } else {
        [x, y, z]
    }
}
