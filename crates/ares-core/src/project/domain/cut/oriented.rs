use super::{
    CutPart, CutPlane, Point3d, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType,
    Transform3d, dowel::DowelProfile, placed_min_z,
};
use crate::{CutOrientedConnector, SliceError};

impl ProjectObject {
    pub(super) fn cut_oriented_connectors(
        &self,
        selected: &ProjectInstance,
        halves: [CutPart; 2],
        (connectors, plane, offset, from_cut, to_cut): (
            &[CutOrientedConnector],
            &CutPlane,
            Point3d,
            Transform3d,
            Transform3d,
        ),
        ((object_id, label), placement): ((u32, u32), crate::CutPlacement),
    ) -> Result<Vec<Self>, SliceError> {
        let solid_ids = halves.each_ref().map(|part| part.volume.id());
        let pin_start = solid_ids[1] + 1 + connectors.len() as u32;
        let mut halves = halves
            .into_iter()
            .enumerate()
            .map(|(side, part)| {
                let choice = if side == 0 {
                    placement.upper
                } else {
                    placement.lower
                };
                (
                    placed_min_z(&part.volume, plane.placement(side, choice)),
                    vec![part.volume],
                )
            })
            .collect::<Vec<_>>();
        let mut pins = Vec::new();
        for (index, &connector) in connectors.iter().enumerate() {
            let ordinal = index as u32 + 1;
            let name = format!("Connector-{ordinal}");
            let ids = solid_ids.map(|id| id + ordinal);
            let dowel_profile = match connector {
                CutOrientedConnector::RoundDowel(_) => DowelProfile::Round,
                CutOrientedConnector::HexagonalDowel(_) => DowelProfile::Hexagon,
                CutOrientedConnector::TriangularDowel(_) => DowelProfile::Triangle,
                _ => DowelProfile::Square,
            };
            let tools = match connector {
                CutOrientedConnector::Plug(plug) => {
                    self.oriented_plug_volumes(plug, (offset, from_cut, &name, ids))
                }
                CutOrientedConnector::Snap(snap) => {
                    self.oriented_snap_volumes(snap, (offset, from_cut, &name, ids))
                }
                CutOrientedConnector::Dowel(dowel)
                | CutOrientedConnector::RoundDowel(dowel)
                | CutOrientedConnector::HexagonalDowel(dowel)
                | CutOrientedConnector::TriangularDowel(dowel) => {
                    let pin_index = pins.len() as u32;
                    let [upper, lower] = ids;
                    let center = Point3d::new(
                        dowel.center[0] - offset.x,
                        dowel.center[1] - offset.y,
                        dowel.center[2] - offset.z,
                    );
                    let (tools, pin) = self.dowel_volumes(
                        (dowel, dowel_profile),
                        (center, from_cut, Some(to_cut)),
                        &name,
                        [upper, lower, pin_start + pin_index],
                    )?;
                    pins.push(self.cut_dowel_pin(
                        selected,
                        pin,
                        (object_id + 2 + pin_index, label + 2 + pin_index),
                        dowel.depth_per_side,
                    ));
                    tools
                }
            };
            for (side, ((min_z, volumes), tool)) in halves.iter_mut().zip(tools).enumerate() {
                update_min_z(min_z, &tool, side, plane, placement);
                volumes.push(tool);
            }
        }
        let halves = halves
            .into_iter()
            .enumerate()
            .map(|(side, (min_z, volumes))| {
                let side = side as u32;
                self.cut_object(
                    selected,
                    volumes,
                    (object_id + side, label + side),
                    (
                        plane.placement(
                            side as usize,
                            if side == 0 {
                                placement.upper
                            } else {
                                placement.lower
                            },
                        ),
                        min_z,
                    ),
                )
            });
        Ok(halves.chain(pins).collect())
    }
}

fn update_min_z(
    min_z: &mut f64,
    tool: &ProjectVolume,
    side: usize,
    plane: &CutPlane,
    placement: crate::CutPlacement,
) {
    if tool.volume_type != ProjectVolumeType::ModelPart {
        return;
    }
    let choice = if side == 0 {
        placement.upper
    } else {
        placement.lower
    };
    *min_z = (*min_z).min(placed_min_z(tool, plane.placement(side, choice)));
}
