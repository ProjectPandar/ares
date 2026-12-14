use super::super::{Face, SliceError, Vertex, invalid, unsupported};
use crate::Point3d;
use crate::project::Transform3d;

pub(crate) struct Mesh {
    pub name: String,
    pub vertices: Vec<Vertex>,
    pub faces: Vec<Face>,
    pub(crate) center: [f64; 3],
    pub(crate) offset: [f64; 3],
    pub(crate) unit_converted: bool,
    /// The build item matrix of a plain 3MF object (`bbs_3mf.cpp:4464-4472`).
    pub(crate) plain_item: Option<Transform3d>,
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
            plain_item: None,
            from_saved_project: false,
        })
    }

    pub(crate) fn placed_vertices(&self) -> Vec<Vertex> {
        match self.plain_item {
            Some(item) if !self.unit_converted => self.plain_vertices(item),
            _ => self.vertices.iter().map(|p| self.place_vertex(p)).collect(),
        }
    }

    /// The plain fold (`bbs_3mf.cpp:2337-2358`) leaves one instance
    /// matrix, `item * translate(center)`, over an identity volume.
    /// `ensure_on_bed` (`OrcaSlicer.cpp:1978`, `Model.cpp:1644-1667,1896-1921`)
    /// grounds it and `ModelInstance::transform_mesh` (`Model.cpp:3184`)
    /// applies it with one binary32 cast.
    fn plain_vertices(&self, item: Transform3d) -> Vec<Vertex> {
        let [x, y, z] = self.center;
        let mut m = item
            .then(Transform3d::IDENTITY.translated(Point3d::new(x, y, z)))
            .to_column_major();
        let min_z = self
            .vertices
            .iter()
            .map(|p| m[2] * f64::from(p[0]) + m[6] * f64::from(p[1]) + m[10] * f64::from(p[2]))
            .fold(f64::MAX, f64::min)
            + m[14];
        if min_z != 0.0 {
            m[14] += -min_z;
        }
        self.vertices
            .iter()
            .map(|p| apply_column_major(&p.map(f64::from), &m))
            .collect()
    }

    /// The orient and arranged routes place through `center`/`offset`,
    /// which cannot carry a build item's linear part.
    pub(crate) fn require_translation_only(&self) -> Result<(), SliceError> {
        if self
            .plain_item
            .is_some_and(|item| item.without_translation() != Transform3d::default())
        {
            return Err(unsupported(
                "STL export requires a printable mesh with translation only and automatic bed placement",
            ));
        }
        Ok(())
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

    /// The volume matrix `translate(center)` and the grounded instance each
    /// cast once (`Model.cpp:1675-1703`, `stl.h:362-366`).
    fn place_vertex(&self, p: &Vertex) -> Vertex {
        std::array::from_fn(|i| {
            let raw = (f64::from(p[i]) + self.center[i]) as f32;
            (f64::from(raw) + self.offset[i]) as f32
        })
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
