//! The prismatic `Dowel` branch of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutMesh, CutPart, CutPlane, Point3d, ProjectInstance, ProjectMesh, ProjectObject,
    ProjectVolume, ProjectVolumeType, Transform3d,
    connector::{HOLE_OVERLAP, connector_transform, point, square_mesh},
    cut_mesh,
};
use crate::{
    CutDowel, SliceError,
    project::cut_information::{CutConnector, CutConnectorKind},
};

impl ProjectObject {
    pub(super) fn cut_oriented_dowel(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (dowel, plane, offset, from_cut, to_cut): (
            CutDowel<[f64; 3]>,
            &CutPlane,
            Point3d,
            Transform3d,
            Transform3d,
        ),
        (object_id, label): (u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let [x, y, z] = dowel.center;
        let center = Point3d::new(x - offset.x, y - offset.y, z - offset.z);
        let [upper, lower] = halves.each_ref().map(|part| part.volume.id() + 1);
        let (tools, pin) = self.dowel_volumes(
            dowel,
            (center, from_cut, Some(to_cut)),
            "Connector-1",
            [upper, lower, lower + 1],
        )?;
        let mut objects =
            self.cut_oriented_halves((selected, plane), halves, tools, (object_id, label));
        objects.push(self.cut_dowel_pin(
            selected,
            pin,
            (object_id + 2, label + 2),
            dowel.depth_per_side,
        ));
        Ok(objects)
    }

    pub(super) fn cut_dowel_pin(
        &self,
        selected: &ProjectInstance,
        pin: ProjectVolume,
        ids: (u32, u32),
        depth_per_side: f32,
    ) -> Self {
        let suffix = format!("-Dowel-{}", pin.name);
        let mut object = self.cut_object(
            selected,
            vec![pin],
            ids,
            (Transform3d::IDENTITY, -f64::from(depth_per_side)),
        );
        object.name.push_str(&suffix);
        object
    }

    pub(super) fn dowel_volumes<Center>(
        &self,
        dowel: CutDowel<Center>,
        (center, from_cut, to_cut): (Point3d, Transform3d, Option<Transform3d>),
        name: &str,
        [upper_id, lower_id, pin_id]: [u32; 3],
    ) -> Result<([ProjectVolume; 2], ProjectVolume), SliceError> {
        let radius = f64::from(dowel.radius);
        let height = f64::from(2.0 * dowel.depth_per_side);
        let prism = square_mesh(1.0);
        let hole_transform = connector_transform(
            radius + f64::from(dowel.radius_tolerance),
            height + f64::from(dowel.height_tolerance),
            center,
        );
        let hole_transform = if let Some(to_cut) = to_cut {
            let rotated = from_cut
                .without_translation()
                .then(hole_transform.without_translation())
                .pretranslated(center);
            to_cut.then(rotated)
        } else {
            hole_transform
        };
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
            connector_transform(radius, height, Point3d::new(center.x, center.y, 0.0)),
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
