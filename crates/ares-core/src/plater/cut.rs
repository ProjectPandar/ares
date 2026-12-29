//! `Plater::apply_cut_object_to_model` (`Plater.cpp:19480–19508`).

use super::PlaterSession;
use crate::SliceError;
use crate::project::CutIdentityUpdate;

mod connectors;
mod dowel;
mod groove;
mod one_sided;
mod plane;
mod plane_tools;
pub use dowel::{CutDowel, CutDowelShape};
pub use groove::CutGroove;
pub use one_sided::CutConnectorEntry as CutOneSidedConnector;
pub use one_sided::{CutConnectorEntry, CutPlug, CutPlugShape, CutPlugStyle, CutSnap};
pub use plane::{CutFrame, CutPlacement, CutPlacementChoice, CutPlaneState};
pub(crate) use plane::{CutPlane, CutPlaneEdit};
pub use plane_tools::{CutPlaneCutLine, CutPlaneDragMove, CutPlaneDragRotate};

#[derive(Clone, Copy, Debug)]
pub enum CutOrientedConnector {
    Plug(CutPlug<[f64; 3]>),
    Dowel(CutDowel<[f64; 3]>),
    RoundDowel(CutDowel<[f64; 3]>),
    HexagonalDowel(CutDowel<[f64; 3]>),
    TriangularDowel(CutDowel<[f64; 3]>),
    Snap(CutSnap<[f64; 3]>),
}

impl CutOrientedConnector {
    fn center(self) -> [f64; 3] {
        match self {
            Self::Plug(plug) => plug.center,
            Self::Dowel(dowel)
            | Self::RoundDowel(dowel)
            | Self::HexagonalDowel(dowel)
            | Self::TriangularDowel(dowel) => dowel.center,
            Self::Snap(snap) => snap.center,
        }
    }
}

pub(crate) enum CutOutput<'a> {
    Separate([Option<CutPlacementChoice>; 2]),
    Parts,
    Groove(CutGroove),
    Connectors(CutConnectors<'a>),
}

pub(crate) enum CutConnectors<'a> {
    Horizontal(&'a [CutConnectorEntry], &'static str),
    Oriented(&'a [CutOrientedConnector]),
}

impl CutOutput<'_> {
    fn separate([upper, lower]: [bool; 2], placement: CutPlacement) -> Self {
        Self::Separate([
            upper.then_some(placement.upper),
            lower.then_some(placement.lower),
        ])
    }
}

impl PlaterSession {
    /// Replaces a single-instance solid with the selected halves of a horizontal cut.
    /// The plane is in bed millimetres. The retained halves drop to the bed.
    pub fn cut(
        &mut self,
        target: (usize, usize),
        z: f64,
        keep: [bool; 2],
    ) -> Result<(), SliceError> {
        self.cut_with_placement(target, z, keep, CutPlacement::default())
    }

    /// Cuts with the After Cut placement choice for each retained half.
    pub fn cut_with_placement(
        &mut self,
        target: (usize, usize),
        z: f64,
        keep: [bool; 2],
        placement: CutPlacement,
    ) -> Result<(), SliceError> {
        self.cut_plane(
            target,
            &CutPlane::horizontal(z),
            CutOutput::separate(keep, placement),
        )
    }

    /// Cuts a single solid at the given bed-space frame and drops the retained halves.
    pub fn cut_with_frame(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
        keep: [bool; 2],
        placement: CutPlacement,
    ) -> Result<(), SliceError> {
        self.cut_plane(
            target,
            &CutPlane::from_frame(frame)?,
            CutOutput::separate(keep, placement),
        )
    }

    /// Cuts at a bed height and keeps both halves as volumes in one object.
    pub fn cut_to_parts(&mut self, target: (usize, usize), z: f64) -> Result<(), SliceError> {
        self.cut_plane(target, &CutPlane::horizontal(z), CutOutput::Parts)
    }

    /// Cuts in the given bed-space frame without placing the parts independently.
    pub fn cut_to_parts_with_frame(
        &mut self,
        target: (usize, usize),
        frame: CutFrame,
    ) -> Result<(), SliceError> {
        self.cut_plane(target, &CutPlane::from_frame(frame)?, CutOutput::Parts)
    }

    /// Keeps both halves, placing the plug hole on the upper half and the peg on the lower.
    pub fn cut_with_plug(
        &mut self,
        target: (usize, usize),
        z: f64,
        plug: CutPlug,
    ) -> Result<(), SliceError> {
        self.cut_with_plugs(target, z, &[plug])
    }

    /// Keeps both halves, with the holes and pegs appended in the order of the supplied plugs.
    /// The list must contain at least one plug, and all plugs must share a shape and style.
    pub fn cut_with_plugs(
        &mut self,
        target: (usize, usize),
        z: f64,
        plugs: &[CutPlug],
    ) -> Result<(), SliceError> {
        let Some(first) = plugs.first() else {
            return Err(SliceError::InvalidInput(
                "the cut needs at least one plug".into(),
            ));
        };
        if plugs
            .iter()
            .any(|plug| (plug.shape, plug.style) != (first.shape, first.style))
        {
            return Err(SliceError::InvalidInput(
                "all plugs must have the same shape and style".into(),
            ));
        }
        let entries: Vec<_> = plugs.iter().copied().map(CutConnectorEntry::Plug).collect();
        self.cut_connector_list(target, z, &entries, "plug")
    }

    fn cut_plane(
        &mut self,
        (object, instance): (usize, usize),
        plane: &CutPlane,
        output: CutOutput<'_>,
    ) -> Result<(), SliceError> {
        let [x, y] = plane.center.unwrap_or_default();
        if ![x, y, plane.z]
            .into_iter()
            .all(|value| (value as f32).is_finite())
        {
            return Err(SliceError::InvalidInput(
                "the cut plane must be finite".into(),
            ));
        }
        if matches!(output, CutOutput::Separate([None, None])) {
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
        let object_id = self.project.allocate_object_id();
        let volume_id = self.project.next_volume_id();
        let (connectors_added, dowels_count) = match &output {
            CutOutput::Connectors(CutConnectors::Horizontal(entries, _)) => (
                entries.len(),
                entries
                    .iter()
                    .filter(|entry| matches!(entry, CutConnectorEntry::Dowel(_)))
                    .count(),
            ),
            CutOutput::Connectors(CutConnectors::Oriented(entries)) => (
                entries.len(),
                entries
                    .iter()
                    .filter(|entry| {
                        matches!(
                            entry,
                            CutOrientedConnector::Dowel(_)
                                | CutOrientedConnector::RoundDowel(_)
                                | CutOrientedConnector::HexagonalDowel(_)
                                | CutOrientedConnector::TriangularDowel(_)
                        )
                    })
                    .count(),
            ),
            _ => (0, 0),
        };
        let (keep_upper, keep_lower) = match &output {
            CutOutput::Separate([upper, lower]) => (upper.is_some(), lower.is_some()),
            CutOutput::Parts | CutOutput::Groove(_) | CutOutput::Connectors(_) => (true, true),
        };
        let has_connectors = matches!(output, CutOutput::Connectors(_));
        let is_groove = matches!(output, CutOutput::Groove(_));
        let objects = self.project.objects();
        let source = objects
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let source_identity = source.cut_identity();
        let update = CutIdentityUpdate {
            keep_upper,
            keep_lower,
            create_dowels: dowels_count > 0,
            dowels_count,
            invalidate_cut_info: !has_connectors && !is_groove && source_identity.is_none(),
            connectors_added,
            fresh_id: u64::from(object_id),
        };
        let first = objects.len() - 1;
        let replacements = source.cut(
            instance,
            plane,
            output,
            (object_id, volume_id, self.next_identify_id()),
        )?;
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
