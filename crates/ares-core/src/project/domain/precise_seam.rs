// Model.cpp:2924-2935 type strings; stored on the volume beside its
// ParameterModifier type (bbs_3mf.cpp:8343-8347 writes the base type
// as the subtype and the seam type as metadata).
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

    pub fn is_strong(self) -> bool {
        matches!(self, Self::Center | Self::Left | Self::Right)
    }

    pub fn wire(self) -> &'static str {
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
