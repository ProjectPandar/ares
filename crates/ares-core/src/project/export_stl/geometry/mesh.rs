use super::super::{Face, SliceError, Vertex, invalid, unsupported};

pub(crate) struct Mesh {
    pub name: String,
    pub vertices: Vec<Vertex>,
    pub faces: Vec<Face>,
    pub(crate) center: [f64; 3],
    pub(crate) offset: [f64; 3],
    pub(crate) unit_converted: bool,
    pub(crate) from_plain_3mf: bool,
    pub(crate) from_saved_project: bool,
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
        let (min, max) = vertices.iter().fold((first, first), |(min, max), p| {
            (
                std::array::from_fn(|i| min[i].min(p[i])),
                std::array::from_fn(|i| max[i].max(p[i])),
            )
        });
        // ModelVolume::center_geometry_after_creation; then ModelObject::ensure_on_bed
        // (standalone import, before explicit repair). Its bounds are in double precision.
        let center = std::array::from_fn(|i| 0.5 * (f64::from(min[i]) + f64::from(max[i])));
        if center != [0.0; 3] {
            for point in &mut vertices {
                *point = std::array::from_fn(|i| point[i] + -(center[i] as f32));
            }
        }
        let min_z = vertices.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min);
        offset[2] += -(f64::from(min_z) + (center[2] + offset[2]));
        Ok(Self {
            name,
            vertices,
            faces,
            center,
            offset,
            unit_converted: false,
            from_plain_3mf: false,
            from_saved_project: false,
        })
    }

    pub(crate) fn placed_vertices(&self) -> Result<Vec<Vertex>, SliceError> {
        self.vertices.iter().map(|p| self.place_vertex(p)).collect()
    }

    /// Vertices under an arranged instance matrix. Mirrors upstream
    /// `ModelInstance::transform_mesh` (`Model.cpp:3184`): one path for
    /// every matrix, acting on the raw (center-restored) vertices in
    /// double precision with a binary32 round-trip per transform, as
    /// `its_transform` does.
    pub(crate) fn arranged_vertices(&self, matrix: [f64; 16]) -> Vec<Vertex> {
        self.vertices
            .iter()
            .map(|point| {
                let raw: [f64; 3] = std::array::from_fn(|i| {
                    f64::from((f64::from(point[i]) + self.center[i]) as f32)
                });
                apply_column_major(&raw, &matrix)
            })
            .collect()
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

    fn place_vertex(&self, p: &Vertex) -> Result<Vertex, SliceError> {
        let mut out = [0.0; 3];
        for (i, component) in out.iter_mut().enumerate() {
            let restored = f64::from(p[i]) + self.center[i];
            let raw = restored as f32;
            // Unit conversion uses Native's two binary32 rounds (Model.cpp:1675–1703).
            // Keep the existing exact-restoration restriction for unconverted meshes.
            if !self.unit_converted && self.offset[i] != 0.0 && f64::from(raw) != restored {
                return Err(unsupported(
                    "STL export placement requires exact volume restoration",
                ));
            }
            *component = (f64::from(raw) + self.offset[i]) as f32;
        }
        Ok(out)
    }
}

fn apply_column_major(point: &[f64; 3], matrix: &[f64; 16]) -> Vertex {
    std::array::from_fn(|row| {
        (point[0] * matrix[row]
            + point[1] * matrix[4 + row]
            + point[2] * matrix[8 + row]
            + matrix[12 + row]) as f32
    })
}
