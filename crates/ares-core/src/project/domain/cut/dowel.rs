//! The prismatic `Dowel` branch of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutMesh, CutPart, Point3d, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
    connector::{HOLE_OVERLAP, connector_transform, point, square_mesh},
    cut_mesh,
};
use crate::{
    CutDowel, SliceError,
    project::cut_information::{CutConnector, CutConnectorKind},
};

impl ProjectObject {
    pub(super) fn cut_dowels(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (dowels, from_cut): (&[CutDowel], Transform3d),
        (object_id, label): (u32, u32),
    ) -> Result<Vec<Self>, SliceError> {
        let offset = selected
            .transform()
            .transform_point(Point3d::new(0.0, 0.0, 0.0));
        let first_pin_id = halves[1].volume.id() + dowels.len() as u32 + 1;
        let mut halves = halves.map(|part| (part.uncentered_min_z, vec![part.volume]));
        let mut pins = Vec::with_capacity(dowels.len());
        for (index, dowel) in dowels.iter().enumerate() {
            let index = index as u32;
            let ordinal = index + 1;
            let name = format!("Connector-{ordinal}");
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
            let holes = hole_tools(&prism, hole_transform, from_cut)?;
            let connector = CutConnector {
                kind: CutConnectorKind::Dowel,
                radius_tolerance: dowel.radius_tolerance,
                height_tolerance: dowel.height_tolerance,
            };
            for (((_, volumes), hole), suffix) in halves.iter_mut().zip(holes).zip(["A", "B"]) {
                let mut tool = CutPart::centered(
                    hole,
                    volumes[0].id() + ordinal,
                    &self.source_model_path,
                    (
                        format!("{name}_{suffix}"),
                        ProjectVolumeType::NegativeVolume,
                        Default::default(),
                    ),
                );
                tool.volume.cut_connector = Some(connector);
                volumes.push(tool.volume);
            }

            let pin_suffix = format!("-Dowel-{name}");
            let mut pin = ProjectVolume::new(
                self.source_model_path.clone(),
                first_pin_id + index,
                ProjectMesh::new(
                    prism.vertices.into_iter().map(point).collect(),
                    prism.triangles,
                    Vec::new(),
                ),
                connector_transform(radius, height, center),
                (
                    name,
                    ProjectVolumeType::ModelPart,
                    Default::default(),
                    Transform3d::IDENTITY,
                ),
            );
            pin.cut_connector = Some(connector);
            let mut pin_object = self.cut_object(
                selected,
                vec![pin],
                (object_id + 2 + index, label + 2 + index),
                (Transform3d::IDENTITY, -0.5 * height),
            );
            pin_object.name.push_str(&pin_suffix);
            pins.push(pin_object);
        }

        let halves = halves
            .into_iter()
            .enumerate()
            .map(|(index, (min_z, volumes))| {
                let side = index as u32;
                self.cut_object(
                    selected,
                    volumes,
                    (object_id + side, label + side),
                    (Transform3d::IDENTITY, min_z),
                )
            });
        Ok(halves.chain(pins).collect())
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
