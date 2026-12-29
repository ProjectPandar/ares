use super::super::{Face, SliceError, Vertex, invalid};
use crate::Point3d;
use crate::project::{PlainInstance, Transform3d};

pub(crate) struct FormatMesh {
    pub(crate) volume: Transform3d,
    pub(crate) instances: Vec<Transform3d>,
}

pub(crate) struct Mesh {
    pub name: String,
    pub vertices: Vec<Vertex>,
    pub faces: Vec<Face>,
    pub(crate) center: [f64; 3],
    pub(crate) offset: [f64; 3],
    /// The plain 3MF build-item instances and their object flags.
    pub(crate) plain_instances: Vec<PlainInstance>,
    /// Loaded OBJ/AMF volume and instance transforms.
    pub(crate) format: Option<FormatMesh>,
    pub(crate) input_file: String,
    pub(crate) from_saved_project: bool,
    pub(crate) bbl_family: bool,
    pub(crate) settings_parse_error: Option<String>,
}

fn update_bounds(min: &mut [f32; 3], max: &mut [f32; 3], point: [f32; 3]) {
    for axis in 0..3 {
        if point[axis] < min[axis] {
            min[axis] = point[axis];
        }
        if point[axis] > max[axis] {
            max[axis] = point[axis];
        }
    }
}

impl Mesh {
    pub(crate) fn imported(
        name: String,
        mut vertices: Vec<Vertex>,
        faces: Vec<Face>,
        mut offset: [f64; 3],
    ) -> Result<Self, SliceError> {
        let (Some(&first), false) = (vertices.first(), faces.is_empty()) else {
            return Err(invalid("empty STL export mesh"));
        };
        let (mut min, mut max) = (first, first);
        for point in &vertices[1..] {
            update_bounds(&mut min, &mut max, *point);
        }
        // ModelVolume::center_geometry_after_creation; then ModelObject::ensure_on_bed
        // (standalone import, before explicit repair). Its bounds are in double precision.
        let center = std::array::from_fn(|i| 0.5 * (f64::from(min[i]) + f64::from(max[i])));
        if center != [0.0; 3] {
            for point in &mut vertices {
                *point = std::array::from_fn(|i| point[i] + -(center[i] as f32));
            }
        }
        let mut min_z = vertices[0][2];
        for point in &vertices[1..] {
            if point[2] < min_z {
                min_z = point[2];
            }
        }
        offset[2] += -(f64::from(min_z) + (center[2] + offset[2]));
        Ok(Self {
            name,
            vertices,
            faces,
            center,
            offset,
            plain_instances: Vec::new(),
            format: None,
            input_file: String::new(),
            from_saved_project: false,
            bbl_family: false,
            settings_parse_error: None,
        })
    }

    /// A plain 3MF object from the project loader: centred vertices under
    /// the loaded instance. `ensure_on_bed` (`OrcaSlicer.cpp:1978`) grounds
    /// it with the minimum transformed Z (`Model.cpp:1644-1667,1896-1921`).
    /// A single volume keeps its transform separate from the build-item
    /// instances so later CLI transforms scale the volume offset.
    pub(crate) fn plain(
        name: String,
        (vertices, faces): (Vec<Vertex>, Vec<Face>),
        instances: Vec<PlainInstance>,
        volume: Option<Transform3d>,
        ground: bool,
    ) -> Result<Self, SliceError> {
        if vertices.is_empty() || faces.is_empty() {
            return Err(invalid("empty STL export mesh"));
        }
        let auto_drop = instances.iter().all(|instance| instance.auto_drop);
        let z_offset = if ground && auto_drop {
            -instances
                .iter()
                .map(|instance| {
                    let transform = match volume {
                        Some(volume) => instance.transform.then(volume),
                        None => instance.transform,
                    };
                    min_transformed_z(&vertices, &transform)
                })
                .fold(f64::MAX, f64::min)
        } else {
            0.0
        };
        let instances = if z_offset != 0.0 {
            // translate_instances(z_offset * Vec3d::UnitZ())
            instances
                .into_iter()
                .map(|instance| PlainInstance {
                    transform: instance.transform.pretranslated(Point3d::new(
                        z_offset * 0.0,
                        z_offset * 0.0,
                        z_offset,
                    )),
                    ..instance
                })
                .collect()
        } else {
            instances
        };
        let format = volume.map(|volume| FormatMesh {
            volume,
            instances: instances
                .iter()
                .map(|instance| instance.transform)
                .collect(),
        });
        Ok(Self {
            name,
            vertices,
            faces,
            center: [0.0; 3],
            offset: [0.0; 3],
            plain_instances: instances,
            format,
            input_file: String::new(),
            from_saved_project: false,
            bbl_family: !ground,
            settings_parse_error: None,
        })
    }

    /// `ModelInstance::transform_mesh` (`Model.cpp:3184`) applies a plain
    /// object's instances with one binary32 cast; repeated plain build items
    /// merge into one object mesh as `ModelObject::mesh()` does.
    pub(crate) fn placed_mesh(&self) -> (Vec<Vertex>, Vec<Face>) {
        if let Some(format) = &self.format {
            let mut vertices = Vec::new();
            let mut faces = Vec::new();
            let volume = format.volume.to_column_major();
            for instance in &format.instances {
                let base = vertices.len();
                vertices.extend(self.oriented_vertices(instance.to_column_major(), volume));
                faces.extend(self.faces.iter().map(|face| face.map(|index| index + base)));
            }
            return (vertices, faces);
        }
        if !self.plain_instances.is_empty() {
            let mut vertices = Vec::new();
            let mut faces = Vec::with_capacity(self.faces.len() * self.plain_instances.len());
            for instance in &self.plain_instances {
                let base = vertices.len();
                let m = instance.transform.to_column_major();
                vertices.extend(
                    self.vertices
                        .iter()
                        .map(|p| apply_column_major(&p.map(f64::from), &m)),
                );
                faces.extend(self.faces.iter().map(|face| face.map(|index| index + base)));
            }
            (vertices, faces)
        } else {
            (
                self.vertices.iter().map(|p| self.place_vertex(p)).collect(),
                self.faces.clone(),
            )
        }
    }

    pub(crate) fn output_filename(&self, index: usize) -> String {
        let name = if self.name.is_empty() {
            &self.input_file
        } else {
            &self.name
        };
        let mut filename = format!("obj_{}_{}", index + 1, name);
        if !filename.ends_with(".stl") {
            filename.push_str(".stl");
        }
        filename
    }

    /// Vertices under an oriented volume transform followed by an arranged
    /// instance matrix (`ModelObject::rotate` then instance placement):
    /// `its_transform` round-trips through binary32 per transform, so the
    /// volume application casts before the instance matrix applies.
    pub(crate) fn oriented_vertices(&self, instance: [f64; 16], volume: [f64; 16]) -> Vec<Vertex> {
        self.vertices
            .iter()
            .map(|point| {
                let centered: [f64; 3] = std::array::from_fn(|i| f64::from(point[i]));
                let oriented = apply_column_major(&centered, &volume);
                let oriented: [f64; 3] = std::array::from_fn(|i| f64::from(oriented[i]));
                apply_column_major(&oriented, &instance)
            })
            .collect()
    }

    /// The volume matrix `translate(center)` and the grounded instance each
    /// cast once (`Model.cpp:1675-1703`, `stl.h:362-366`).
    fn place_vertex(&self, p: &Vertex) -> Vertex {
        std::array::from_fn(|i| {
            let raw = (f64::from(p[i]) + self.center[i]) as f32;
            (f64::from(raw) + self.offset[i]) as f32
        })
    }
}

fn min_transformed_z(vertices: &[Vertex], instance: &Transform3d) -> f64 {
    let m = instance.to_column_major();
    vertices
        .iter()
        .map(|p| m[2] * f64::from(p[0]) + m[6] * f64::from(p[1]) + m[10] * f64::from(p[2]))
        .fold(f64::MAX, f64::min)
        + m[14]
}

fn apply_column_major(point: &[f64; 3], matrix: &[f64; 16]) -> Vertex {
    std::array::from_fn(|row| {
        (point[0] * matrix[row]
            + point[1] * matrix[4 + row]
            + point[2] * matrix[8 + row]
            + matrix[12 + row]) as f32
    })
}
