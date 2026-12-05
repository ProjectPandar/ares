//! The prismatic `Dowel` branch of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutMesh, CutPart, Point3d, ProjectMesh, ProjectObject, ProjectVolume, ProjectVolumeType,
    Transform3d,
    connector::{HOLE_OVERLAP, connector_transform, point, square_mesh},
    cut_mesh,
};
use crate::{
    CutDowel, SliceError,
    project::cut_information::{CutConnector, CutConnectorKind},
};

impl ProjectObject {
    pub(super) fn dowel_volumes(
        &self,
        dowel: CutDowel,
        (offset, from_cut): (Point3d, Transform3d),
        name: &str,
        [upper_id, lower_id, pin_id]: [u32; 3],
    ) -> Result<([ProjectVolume; 2], ProjectVolume), SliceError> {
        let [x, y] = dowel.center;
        let center = Point3d::new(x - offset.x, y - offset.y, 0.0);
        let radius = f64::from(dowel.radius);
        let height = f64::from(2.0 * dowel.depth_per_side);
        let prism = square_mesh(1.0);
        // In the horizontal cut frame only Z differs from the instance frame.
        let hole_transform = connector_transform(
            radius + f64::from(dowel.radius_tolerance),
            height + f64::from(dowel.height_tolerance),
            center,
        );
        let [upper, lower] = hole_tools(&prism, hole_transform, from_cut)?;
        let connector = CutConnector {
            kind: CutConnectorKind::Dowel,
            radius_tolerance: dowel.radius_tolerance,
            height_tolerance: dowel.height_tolerance,
        };
        let tools = [(upper, upper_id, "A"), (lower, lower_id, "B")].map(|(hole, id, suffix)| {
            let mut tool = CutPart::centered(
                hole,
                id,
                &self.source_model_path,
                (
                    format!("{name}_{suffix}"),
                    ProjectVolumeType::NegativeVolume,
                    Default::default(),
                ),
            );
            tool.volume.cut_connector = Some(connector);
            tool.volume
        });
        let mut pin = ProjectVolume::new(
            self.source_model_path.clone(),
            pin_id,
            ProjectMesh::new(
                prism.vertices.into_iter().map(point).collect(),
                prism.triangles,
                Vec::new(),
            ),
            connector_transform(radius, height, center),
            (
                name.to_owned(),
                ProjectVolumeType::ModelPart,
                Default::default(),
                Transform3d::IDENTITY,
            ),
        );
        pin.cut_connector = Some(connector);
        Ok((tools, pin))
    }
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
    let [upper, _] = cut_mesh(vertices.clone(), &prism.triangles, -HOLE_OVERLAP as f32)?;
    let [_, lower] = cut_mesh(vertices, &prism.triangles, HOLE_OVERLAP as f32)?;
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
