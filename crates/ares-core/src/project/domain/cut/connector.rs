use super::{
    CutMesh, CutPart, CutPlane, Point3d, ProjectInstance, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d, placed_min_z,
};
use crate::CutPlacement;

impl ProjectObject {
    pub(super) fn cut_oriented_halves(
        &self,
        (selected, plane): (&ProjectInstance, &CutPlane),
        halves: [CutPart; 2],
        tools: [ProjectVolume; 2],
        (object_id, label): (u32, u32),
    ) -> Vec<Self> {
        let placement = CutPlacement::default();
        halves
            .into_iter()
            .zip(tools)
            .zip([placement.upper, placement.lower])
            .enumerate()
            .map(|(side, ((part, tool), placement))| {
                let rotation = plane.placement(side, placement);
                let mut min_z = placed_min_z(&part.volume, rotation);
                if tool.volume_type == ProjectVolumeType::ModelPart {
                    min_z = min_z.min(placed_min_z(&tool, rotation));
                }
                self.cut_object(
                    selected,
                    vec![part.volume, tool],
                    (object_id + side as u32, label + side as u32),
                    (rotation, min_z),
                )
            })
            .collect()
    }
}

pub(super) const HOLE_OVERLAP: f64 = 0.05;

pub(super) fn point([x, y, z]: [f32; 3]) -> Point3d {
    Point3d::new(f64::from(x), f64::from(y), f64::from(z))
}

pub(super) fn connector_transform(radius: f64, height: f64, center: Point3d) -> Transform3d {
    Transform3d::from_rows([
        [radius, 0.0, 0.0, center.x],
        [0.0, radius, 0.0, center.y],
        [0.0, 0.0, height, center.z],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

pub(super) fn square_mesh(top_radius: f32) -> CutMesh {
    radial_mesh(top_radius, 4)
}

// `its_make_cylinder` and `its_make_frustum`, centered on creation.
pub(super) fn radial_mesh(top_radius: f32, sectors: u32) -> CutMesh {
    let mut vertices = Vec::with_capacity((2 * sectors + 2) as usize);
    vertices.extend([
        [0.0, 0.0, -0.5],
        [0.0, 0.0, 0.5],
        [0.0, 1.0, -0.5],
        [0.0, top_radius, 0.5],
    ]);
    let mut triangles = Vec::with_capacity((4 * sectors) as usize);
    let angle_step = std::f64::consts::TAU / f64::from(sectors);
    for sector in 1..sectors {
        let angle = (f64::from(sector) * angle_step) as f32;
        let (sin, cos) = crate::scalar_math::sincosf::sin_cos(angle);
        vertices.extend([
            [-sin, cos, -0.5],
            [-sin * top_radius, cos * top_radius, 0.5],
        ]);
        let i = 3 + 2 * sector;
        triangles.extend([
            [0, i - 1, i - 3],
            [i, 1, i - 2],
            [i, i - 2, i - 3],
            [i, i - 3, i - 1],
        ]);
    }
    let last = 2 * sectors + 1;
    triangles.extend([
        [0, 2, last - 1],
        [3, 1, last],
        [last, 2, 3],
        [last, last - 1, 2],
    ]);
    CutMesh {
        vertices,
        triangles,
    }
}
