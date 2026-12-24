//! `Model.cpp:2924-2935` precise-seam type strings and wire vocabulary.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreciseSeamType {
    Center,
    Left,
    Right,
    Enforced,
    Blocked,
    Neutral,
}

impl PreciseSeamType {
    pub(crate) fn from_wire(value: &str) -> Option<Self> {
        Some(match value {
            "precise_seam_center" => Self::Center,
            "precise_seam_left" => Self::Left,
            "precise_seam_right" => Self::Right,
            "precise_seam_enforced" => Self::Enforced,
            "precise_seam_blocked" => Self::Blocked,
            "precise_seam_neutral" => Self::Neutral,
            _ => return None,
        })
    }

    pub(crate) fn wire(self) -> &'static str {
        match self {
            Self::Center => "precise_seam_center",
            Self::Left => "precise_seam_left",
            Self::Right => "precise_seam_right",
            Self::Enforced => "precise_seam_enforced",
            Self::Blocked => "precise_seam_blocked",
            Self::Neutral => "precise_seam_neutral",
        }
    }
}
