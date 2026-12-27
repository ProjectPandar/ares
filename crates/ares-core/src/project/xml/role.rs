#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum XmlRole {
    Relationships,
    Model,
    ModelSettings,
    SliceInfo,
}

impl XmlRole {
    pub(super) fn uses_expat_buffer(self) -> bool {
        matches!(
            self,
            Self::Relationships | Self::ModelSettings | Self::SliceInfo
        )
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Relationships => "relationships",
            Self::Model => "model",
            Self::ModelSettings => "model settings",
            Self::SliceInfo => "slice info",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum JsonRole {
    FilamentSequences,
    Plate,
}

impl JsonRole {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::FilamentSequences => "filament sequences",
            Self::Plate => "plate metadata",
        }
    }
}
