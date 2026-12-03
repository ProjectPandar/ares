//! The `Plug` branch of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutPart, Point3d, ProjectInstance, ProjectMesh, ProjectObject, ProjectVolume,
    ProjectVolumeType, Transform3d,
    connector::{CONNECTOR, HOLE_OVERLAP, connector_transform, point, square_mesh},
};
use crate::{
    CutPlug, CutPlugStyle,
    project::cut_information::{CutConnector, CutConnectorKind},
};

impl ProjectObject {
    pub(super) fn cut_plug(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (plug, from_cut): (CutPlug, Transform3d),
        (object_id, volume_id, label): (u32, u32, u32),
    ) -> Vec<Self> {
        let origin = Point3d::new(0.0, 0.0, 0.0);
        let offset = selected.transform().transform_point(origin);
        let radius = f64::from(plug.radius);
        let depth = f64::from(plug.depth);
        let height_tolerance = f64::from(plug.height_tolerance);
        let peg_center = Point3d::new(
            plug.center[0] - offset.x,
            plug.center[1] - offset.y,
            from_cut.transform_point(origin).z + 0.5 * depth,
        );
        let hole_center = Point3d::new(
            peg_center.x,
            peg_center.y,
            peg_center.z + 0.5 * (height_tolerance - HOLE_OVERLAP),
        );
        let hole = connector_transform(
            radius + f64::from(plug.radius_tolerance),
            depth + height_tolerance + HOLE_OVERLAP,
            hole_center,
        );
        let peg = connector_transform(radius, depth, peg_center);
        let profile = square_mesh(match plug.style {
            CutPlugStyle::Prism => 1.0,
            CutPlugStyle::Frustum => 0.5,
        });
        let mesh = ProjectMesh::new(
            profile.vertices.into_iter().map(point).collect(),
            profile.triangles,
            Vec::new(),
        );
        halves
            .into_iter()
            .zip([
                (hole, ProjectVolumeType::NegativeVolume),
                (peg, ProjectVolumeType::ModelPart),
            ])
            .enumerate()
            .map(|(side, (solid, (transform, kind)))| {
                let side = side as u32;
                let mut connector = ProjectVolume::new(
                    self.source_model_path.clone(),
                    volume_id + 2 * side + 1,
                    mesh.clone(),
                    transform,
                    (
                        CONNECTOR.into(),
                        kind,
                        Default::default(),
                        Transform3d::IDENTITY,
                    ),
                );
                connector.cut_connector = Some(CutConnector {
                    kind: CutConnectorKind::Plug,
                    radius_tolerance: plug.radius_tolerance,
                    height_tolerance: plug.height_tolerance,
                });
                self.cut_object(
                    selected,
                    vec![solid.volume, connector],
                    (object_id + side, label + side),
                    (Transform3d::IDENTITY, solid.uncentered_min_z),
                )
            })
            .collect()
    }
}
