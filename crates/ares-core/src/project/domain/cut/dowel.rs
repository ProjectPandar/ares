//! The prismatic `Dowel` branch of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutMesh, CutPart, Point3d, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d, cut_mesh,
};
use crate::{CutDowel, SliceError, project::cut_information::DowelConnector};

const CONNECTOR: &str = "Connector-1";
const HOLE_OVERLAP: f32 = 0.05;

impl ProjectObject {
    pub(super) fn cut_dowel(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (dowel, from_cut): (CutDowel, Transform3d),
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let offset = selected
            .transform()
            .transform_point(Point3d::new(0.0, 0.0, 0.0));
        let [x, y] = dowel.center;
        let center = Point3d::new(x - offset.x, y - offset.y, 0.0);
        let radius = f64::from(dowel.radius);
        let height = f64::from(2.0 * dowel.depth_per_side);
        let prism = square_prism();
        // In the horizontal cut frame only Z differs from the instance frame.
        let hole_transform = connector_transform(
            radius + f64::from(dowel.radius_tolerance),
            height + f64::from(dowel.height_tolerance),
            center,
        );
        let holes = hole_tools(&prism, hole_transform, from_cut)?;
        let connector = DowelConnector {
            radius_tolerance: dowel.radius_tolerance,
            height_tolerance: dowel.height_tolerance,
        };

        let mut objects = Vec::with_capacity(3);
        for (side, ((solid, hole), suffix)) in
            halves.into_iter().zip(holes).zip(["A", "B"]).enumerate()
        {
            let side = side as u32;
            let mut tool = CutPart::centered(
                hole,
                volume_id + 2 * side + 1,
                &self.source_model_path,
                (
                    format!("{CONNECTOR}_{suffix}"),
                    ProjectVolumeType::NegativeVolume,
                    Default::default(),
                ),
            );
            tool.volume.cut_connector = Some(connector);
            objects.push(self.cut_object(
                selected,
                vec![solid.volume, tool.volume],
                (object_id + side, label + side),
                (Transform3d::IDENTITY, solid.uncentered_min_z),
            ));
        }

        let mut pin = ProjectVolume::new(
            self.source_model_path.clone(),
            volume_id + 4,
            ProjectMesh::new(
                prism.vertices.into_iter().map(point).collect(),
                prism.triangles,
                Vec::new(),
            ),
            connector_transform(radius, height, center),
            (
                CONNECTOR.into(),
                ProjectVolumeType::ModelPart,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        );
        pin.cut_connector = Some(connector);
        let mut pin_object = self.cut_object(
            selected,
            vec![pin],
            (object_id + 2, label + 2),
            (Transform3d::IDENTITY, -0.5 * height),
        );
        pin_object.name.push_str("-Dowel-");
        pin_object.name.push_str(CONNECTOR);
        objects.push(pin_object);
        Ok(objects)
    }
}

fn point([x, y, z]: [f32; 3]) -> Point3d {
    Point3d::new(f64::from(x), f64::from(y), f64::from(z))
}

fn connector_transform(radius: f64, height: f64, center: Point3d) -> Transform3d {
    Transform3d::from_rows([
        [radius, 0.0, 0.0, center.x],
        [0.0, radius, 0.0, center.y],
        [0.0, 0.0, height, center.z],
        [0.0, 0.0, 0.0, 1.0],
    ])
}

fn hole_tools(
    prism: &CutMesh,
    to_cut: Transform3d,
    from_cut: Transform3d,
) -> Result<[CutMesh; 2], SliceError> {
    let vertices: Vec<_> = prism
        .vertices
        .iter()
        .map(|&v| transform(to_cut, v))
        .collect();
    let [upper, _] = cut_mesh(vertices.clone(), &prism.triangles, -HOLE_OVERLAP)?;
    let [_, lower] = cut_mesh(vertices, &prism.triangles, HOLE_OVERLAP)?;
    Ok([upper, lower].map(|mut hole| {
        for v in &mut hole.vertices {
            *v = transform(from_cut, *v);
        }
        hole
    }))
}

fn transform(frame: Transform3d, v: [f32; 3]) -> [f32; 3] {
    let Point3d { x, y, z } = frame.transform_point(point(v));
    [x as f32, y as f32, z as f32]
}

fn square_prism() -> CutMesh {
    // `its_make_cylinder` with four sectors, centered like `ModelObject::add_volume`.
    let mut vertices = vec![
        [0.0, 0.0, -0.5],
        [0.0, 0.0, 0.5],
        [0.0, 1.0, -0.5],
        [0.0, 1.0, 0.5],
    ];
    let mut triangles = Vec::with_capacity(16);
    for sector in 1..4 {
        let angle = (f64::from(sector) * std::f64::consts::FRAC_PI_2) as f32;
        let (sin, cos) = angle.sin_cos();
        vertices.extend([[-sin, cos, -0.5], [-sin, cos, 0.5]]);
        let i = 3 + 2 * sector;
        triangles.extend([
            [0, i - 1, i - 3],
            [i, 1, i - 2],
            [i, i - 2, i - 3],
            [i, i - 3, i - 1],
        ]);
    }
    triangles.extend([[0, 2, 8], [3, 1, 9], [9, 2, 3], [9, 8, 2]]);
    CutMesh {
        vertices,
        triangles,
    }
}
