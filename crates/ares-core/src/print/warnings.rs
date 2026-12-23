//! Fresh-slice `PrintStateBase::Warning` data (`PrintBase.hpp:61-73,305-333`).

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WarningLevel {
    NonCritical,
    Critical,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlicingNotificationType {
    SlicingDefaultNotification = 0,
    NeedSupportOn = 2,
    EmptyGcodeLayers = 3,
    GcodeOverlap = 4,
    SlicingExclusionVolumeToolpath = 5,
    SlicingPreciseSeamWarning = 6,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrintWarning {
    pub level: WarningLevel,
    pub message_type: SlicingNotificationType,
    pub message: String,
}

impl PrintWarning {
    /// `OrcaSlicer.cpp:7151–7172` admits warnings before exporting the plate.
    pub fn rejects_cli_export(&self, no_check: bool, strict: bool) -> bool {
        match self.level {
            WarningLevel::NonCritical => strict,
            WarningLevel::Critical => {
                !no_check
                    && matches!(
                        self.message_type,
                        SlicingNotificationType::EmptyGcodeLayers
                            | SlicingNotificationType::GcodeOverlap
                    )
            }
        }
    }
}
