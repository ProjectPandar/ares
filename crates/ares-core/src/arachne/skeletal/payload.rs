use std::num::NonZeroU32;

use super::super::beading::base::Beading;

/// Compact 4-byte arena slot handle (`Option<StorageId>` is 4 bytes via niche).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StorageId(NonZeroU32);

impl StorageId {
    #[inline]
    pub(crate) fn from_index(index: usize) -> Self {
        Self(NonZeroU32::new((index + 1) as u32).expect("arena index fits in NonZeroU32"))
    }

    #[inline]
    pub(crate) fn index(self) -> usize {
        (self.0.get() - 1) as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TransitionMiddle {
    pub(crate) pos: i64,
    pub(crate) lower_bead_count: i32,
    pub(crate) feature_radius: i64,
}

impl TransitionMiddle {
    pub(crate) const fn new(pos: i64, lower_bead_count: i32, feature_radius: i64) -> Self {
        Self {
            pos,
            lower_bead_count,
            feature_radius,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TransitionEnd {
    pub(crate) pos: i64,
    pub(crate) lower_bead_count: i32,
    pub(crate) is_lower_end: bool,
}

impl TransitionEnd {
    pub(crate) const fn new(pos: i64, lower_bead_count: i32, is_lower_end: bool) -> Self {
        Self {
            pos,
            lower_bead_count,
            is_lower_end,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum EdgeType {
    #[default]
    Normal,
    ExtraVoronoi,
    TransitionEnd,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Central {
    Unknown,
    No,
    Yes,
}

#[derive(Debug)]
pub(crate) struct SkeletalEdge {
    pub(crate) edge_type: EdgeType,
    central: Central,
    transitions: Option<StorageId>,
    transition_ends: Option<StorageId>,
    extrusion_junctions: Option<StorageId>,
}

impl Default for SkeletalEdge {
    fn default() -> Self {
        Self::new(EdgeType::Normal)
    }
}

impl SkeletalEdge {
    pub(crate) fn new(edge_type: EdgeType) -> Self {
        Self {
            edge_type,
            central: Central::Unknown,
            transitions: None,
            transition_ends: None,
            extrusion_junctions: None,
        }
    }

    #[inline]
    pub(crate) fn is_central(&self) -> bool {
        match self.central {
            Central::Yes => true,
            Central::No => false,
            Central::Unknown => panic!("central state must be set before querying it"),
        }
    }

    #[inline]
    pub(crate) fn set_is_central(&mut self, central: bool) {
        self.central = if central { Central::Yes } else { Central::No };
    }

    #[inline]
    pub(crate) fn central_is_set(&self) -> bool {
        self.central != Central::Unknown
    }

    #[inline]
    pub(crate) fn set_transitions(&mut self, id: StorageId) {
        self.transitions = Some(id);
    }

    #[inline]
    pub(crate) fn transitions(&self) -> Option<StorageId> {
        self.transitions
    }

    #[inline]
    pub(crate) fn set_transition_ends(&mut self, id: StorageId) {
        self.transition_ends = Some(id);
    }

    #[inline]
    pub(crate) fn transition_ends(&self) -> Option<StorageId> {
        self.transition_ends
    }

    #[inline]
    pub(crate) fn set_extrusion_junctions(&mut self, id: StorageId) {
        self.extrusion_junctions = Some(id);
    }

    #[inline]
    pub(crate) fn extrusion_junctions(&self) -> Option<StorageId> {
        self.extrusion_junctions
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BeadingPropagation {
    pub(crate) beading: Beading,
    pub(crate) dist_to_bottom_source: i64,
    pub(crate) dist_from_top_source: i64,
    pub(crate) is_upward_propagated_only: bool,
}

impl BeadingPropagation {
    pub(crate) fn new(beading: Beading) -> Self {
        Self {
            beading,
            dist_to_bottom_source: 0,
            dist_from_top_source: 0,
            is_upward_propagated_only: false,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SkeletalJoint {
    pub(crate) distance_to_boundary: i64,
    pub(crate) bead_count: i64,
    pub(crate) transition_ratio: f32,
    beading: Option<StorageId>,
}

impl Default for SkeletalJoint {
    fn default() -> Self {
        Self {
            distance_to_boundary: -1,
            bead_count: -1,
            transition_ratio: 0.0,
            beading: None,
        }
    }
}

impl SkeletalJoint {
    #[inline]
    pub(crate) fn set_beading(&mut self, id: StorageId) {
        self.beading = Some(id);
    }

    #[inline]
    pub(crate) fn beading(&self) -> Option<StorageId> {
        self.beading
    }

    #[inline]
    pub(crate) fn has_beading(&self) -> bool {
        self.beading.is_some()
    }
}
