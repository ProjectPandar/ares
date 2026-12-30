//! `Cut::perform_by_contour` (`CutUtils.cpp:450-545`) through the part selection data.
use super::super::{CutPlacement, PlaterSession};
use super::CutPlane;
use super::plane::CutFrame;
use crate::SliceError;
use crate::project::CutIdentityUpdate;

pub struct CutContourOptions<'a> {
    pub frame: CutFrame,
    pub selected: &'a [bool],
    pub placement: CutPlacement,
    pub keep: [bool; 2],
    pub keep_paint: bool,
}

impl PlaterSession {
    /// Cuts by contour: each selected island or part goes to the upper object, the rest to the lower.
    pub fn cut_by_contour(
        &mut self,
        (object, instance): (usize, usize),
        options: CutContourOptions<'_>,
    ) -> Result<(), SliceError> {
        let CutContourOptions {
            frame,
            selected,
            placement,
            keep,
            keep_paint,
        } = options;
        let plane = CutPlane::from_frame(frame)?;
        if !keep[0] && !keep[1] {
            return Err(SliceError::InvalidInput(
                "the cut must keep a result".into(),
            ));
        }
        let removed = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .id();
        self.check(object, instance)?;
        let source = self.project.objects()[object].clone();
        let mut selection = source.part_selection(instance, &plane)?;
        if selected.len() != selection.parts.len() {
            return Err(SliceError::InvalidInput(format!(
                "selected has {} entries but the cut has {} parts",
                selected.len(),
                selection.parts.len()
            )));
        }
        for (index, value) in selected.iter().enumerate() {
            selection.set_selected(index, *value)?;
        }
        if selection.is_one_object() {
            return Err(SliceError::InvalidInput(
                "the cut keeps a single object".into(),
            ));
        }
        let offset = source.instances()[instance]
            .transform()
            .transform_point(crate::project::Point3d::new(0.0, 0.0, 0.0));
        let oriented = source
            .cut_connectors()
            .iter()
            .map(|connector| super::stored_cut::oriented(connector, [offset.x, offset.y, offset.z]))
            .collect::<Vec<_>>();
        let object_id = self.project.allocate_object_id();
        let volume_count = selection.object.volumes.len() as u32;
        let volume_id = self.project.allocate_volume_ids(volume_count as usize);
        let source_identity = source.cut_identity();
        let dowels_count = oriented
            .iter()
            .filter(|connector| {
                matches!(
                    connector,
                    crate::CutOrientedConnector::Dowel(_)
                        | crate::CutOrientedConnector::RoundDowel(_)
                        | crate::CutOrientedConnector::HexagonalDowel(_)
                        | crate::CutOrientedConnector::TriangularDowel(_)
                )
            })
            .count() as u32;
        let update = CutIdentityUpdate {
            keep_upper: keep[0],
            keep_lower: keep[1],
            create_dowels: dowels_count > 0,
            dowels_count: dowels_count as usize,
            invalidate_cut_info: source_identity.is_none() && oriented.is_empty(),
            connectors_added: oriented.len(),
            fresh_id: u64::from(object_id),
        };
        let first = self.project.objects().len() - 1;
        let mut replacements = selection
            .object
            .perform_by_contour(crate::project::ContourCut {
                source: &source,
                instance,
                plane: &plane,
                parts: &selection.parts,
                placement,
                keep,
                keep_paint,
                connectors: &oriented,
                object_id,
                label: self.next_identify_id(),
            })?;
        let mut next_volume = volume_id;
        for replacement in &mut replacements {
            for volume in &mut replacement.volumes {
                volume.id = next_volume;
                next_volume += 1;
            }
        }
        self.project.reserve_ids_above(&replacements);
        for plate in self
            .plates
            .plates
            .iter_mut()
            .chain([&mut self.plates.unprintable])
        {
            let members = plate
                .instances
                .iter()
                .filter_map(|&(item, instance)| (item == object).then_some(instance))
                .collect::<Vec<_>>();
            if members.is_empty() {
                continue;
            }
            for offset in 1..=replacements.len() {
                plate
                    .instances
                    .extend(members.iter().map(|&instance| (first + offset, instance)));
            }
        }
        self.plates.notify_object_removed(object);
        self.project.install_cut(object, replacements, update);
        self.arrange_orders.retain(|&(id, _), _| id != removed);
        self.cut_plane = None;
        Ok(())
    }
}
