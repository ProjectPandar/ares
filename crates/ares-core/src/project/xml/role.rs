#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum XmlRole {
    Relationships,
    Model,
    ModelSettings,
    LayerConfigRanges,
    CutInformation,
}

impl XmlRole {
    pub(super) fn uses_expat_buffer(self) -> bool {
        matches!(self, Self::Relationships | Self::ModelSettings)
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Relationships => "relationships",
            Self::Model => "model",
            Self::ModelSettings => "model settings",
            Self::LayerConfigRanges => "layer configuration ranges",
            Self::CutInformation => "cut information",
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
