//! The four facet-painting channels (`GLGizmoPainterBase` subclasses at v2.5.0
//! `40ecc66f7`): their serialized names and per-channel selector state ceiling.

use crate::SliceError;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// `ModelVolume` facet annotations: color, support, seam and fuzzy skin.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum PaintChannel {
    Color,
    Support,
    Seam,
    Fuzzy,
}

impl PaintChannel {
    pub const ALL: [Self; 4] = [Self::Color, Self::Support, Self::Seam, Self::Fuzzy];

    /// `EnforcerBlockerType` ceiling of the channel's selector: Color is
    /// `ExtruderMax` (32), support and seam stop at `BLOCKER` (2), fuzzy at
    /// `FUZZY_SKIN` (1) (`TriangleSelector.hpp:24-60`, `GLGizmoFuzzySkin.cpp:387-391`).
    pub const fn max_state(self) -> u8 {
        match self {
            Self::Color => crate::project::facets_annotation::SELECTOR_MAX_STATE,
            Self::Support | Self::Seam => 2,
            Self::Fuzzy => 1,
        }
    }
}

impl FromStr for PaintChannel {
    type Err = SliceError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "color" => Ok(Self::Color),
            "support" => Ok(Self::Support),
            "seam" => Ok(Self::Seam),
            "fuzzy" => Ok(Self::Fuzzy),
            _ => Err(SliceError::InvalidInput("Unknown paint channel".into())),
        }
    }
}
