//! The one-sided connectors of `CutUtils.cpp::process_connector_cut`.

use super::{
    CutMesh, CutPart, CutPlane, Point3d, ProjectInstance, ProjectMesh, ProjectObject,
    ProjectVolume, ProjectVolumeType, Transform3d, centered_mesh,
    connector::{HOLE_OVERLAP, connector_transform, point, radial_mesh, square_mesh},
    placed_min_z,
    snap::snap_mesh,
};
use crate::{
    CutPlacement, CutPlug, CutPlugShape, CutPlugStyle, CutSnap,
    project::cut_information::{CutConnector, CutConnectorKind},
};

impl ProjectObject {
    pub(super) fn cut_oriented_plug(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (plug, plane, offset, from_cut): (CutPlug<[f64; 3]>, &CutPlane, Point3d, Transform3d),
        (object_id, label): (u32, u32),
    ) -> Vec<Self> {
        let ([x, y, z], sizes) = plug.dimensions();
        let center = Point3d::new(x - offset.x, y - offset.y, z - offset.z);
        let mesh = profile(radial_mesh(1.0, 360));
        let tools = self.one_sided_volumes(
            sizes,
            (CutConnectorKind::Plug, [mesh.clone(), mesh]),
            (center, Some(from_cut.without_translation())),
            (
                "Connector-1",
                halves.each_ref().map(|part| part.volume.id() + 1),
            ),
        );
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

    pub(super) fn plug_volumes(
        &self,
        plug: CutPlug,
        (offset, z): (Point3d, f64),
        name: &str,
        ids: [u32; 2],
    ) -> [ProjectVolume; 2] {
        let top_radius = match plug.style {
            CutPlugStyle::Prism => 1.0,
            CutPlugStyle::Frustum => 0.5,
        };
        let mesh = profile(match plug.shape {
            CutPlugShape::Circle => radial_mesh(top_radius, 360),
            CutPlugShape::Square => square_mesh(top_radius),
        });
        let ([x, y], sizes) = plug.dimensions();
        self.one_sided_volumes(
            sizes,
            (CutConnectorKind::Plug, [mesh.clone(), mesh]),
            (Point3d::new(x - offset.x, y - offset.y, z), None),
            (name, ids),
        )
    }

    pub(super) fn snap_volumes(
        &self,
        snap: CutSnap,
        (offset, z): (Point3d, f64),
        name: &str,
        ids: [u32; 2],
    ) -> [ProjectVolume; 2] {
        let ([x, y], sizes) = snap.dimensions();
        self.one_sided_volumes(
            sizes,
            (
                CutConnectorKind::Snap,
                [profile(radial_mesh(1.0, 360)), centered_mesh(snap_mesh()).0],
            ),
            (Point3d::new(x - offset.x, y - offset.y, z), None),
            (name, ids),
        )
    }

    fn one_sided_volumes(
        &self,
        [radius, depth, radial, axial]: [f32; 4],
        (connector_kind, [hole_mesh, peg_mesh]): (CutConnectorKind, [ProjectMesh; 2]),
        (plane_point, rotation): (Point3d, Option<Transform3d>),
        (name, [upper_id, lower_id]): (&str, [u32; 2]),
    ) -> [ProjectVolume; 2] {
        let [radius, depth] = [radius, depth].map(f64::from);
        let height_tolerance = f64::from(axial);
        let normal = rotation.map(|r| r.transform_point(Point3d::new(0.0, 0.0, 1.0)));
        let shift = |p: Point3d, distance: f64| {
            if let Some(n) = normal {
                Point3d::new(
                    p.x + n.x * distance,
                    p.y + n.y * distance,
                    p.z + n.z * distance,
                )
            } else {
                Point3d::new(p.x, p.y, p.z + distance)
            }
        };
        let transform = |radius, height, center| {
            if let Some(rotation) = rotation {
                rotation
                    .then(connector_transform(
                        radius,
                        height,
                        Point3d::new(0.0, 0.0, 0.0),
                    ))
                    .pretranslated(center)
            } else {
                connector_transform(radius, height, center)
            }
        };
        let peg_center = shift(plane_point, 0.5 * depth);
        let hole_center = shift(peg_center, 0.5 * (height_tolerance - HOLE_OVERLAP));
        let hole = transform(
            radius + f64::from(radial),
            depth + height_tolerance + HOLE_OVERLAP,
            hole_center,
        );
        let peg = transform(radius, depth, peg_center);
        let cut_connector = CutConnector {
            kind: connector_kind,
            radius_tolerance: radial,
            height_tolerance: axial,
        };

        [
            (upper_id, hole_mesh, hole, ProjectVolumeType::NegativeVolume),
            (lower_id, peg_mesh, peg, ProjectVolumeType::ModelPart),
        ]
        .map(|(id, mesh, transform, kind)| {
            let mut volume = ProjectVolume::new(
                self.source_model_path.clone(),
                id,
                mesh,
                transform,
                (
                    name.to_owned(),
                    kind,
                    Default::default(),
                    Transform3d::IDENTITY,
                ),
            );
            volume.cut_connector = Some(cut_connector);
            volume
        })
    }
}

fn profile(mesh: CutMesh) -> ProjectMesh {
    ProjectMesh::new(
        mesh.vertices.into_iter().map(point).collect(),
        mesh.triangles,
        Vec::new(),
    )
}
