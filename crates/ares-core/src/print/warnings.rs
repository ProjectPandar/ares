//! Fresh-slice `PrintStateBase::Warning` data (`PrintBase.hpp:61-73,305-333`).

/// Object identity for a warning/error link: `ProjectObject::id()` (the
/// upstream `ModelObject` id) and, when the producer names a `ModelInstance`,
/// its `ProjectInstance::instance_id()`. `name` is the display snapshot only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObjectRef {
    pub object_id: u32,
    pub instance_id: Option<u32>,
    pub name: String,
}

impl ObjectRef {
    pub fn object(object_id: u32, name: impl Into<String>) -> Self {
        Self {
            object_id,
            instance_id: None,
            name: name.into(),
        }
    }

    pub fn instance(object_id: u32, instance_id: u32, name: impl Into<String>) -> Self {
        Self {
            object_id,
            instance_id: Some(instance_id),
            name: name.into(),
        }
    }

    pub fn from_object(object: &crate::ProjectObject) -> Self {
        Self::object(object.id(), object.name())
    }

    pub fn from_instance(object: &crate::ProjectObject, instance: &crate::ProjectInstance) -> Self {
        Self::instance(object.id(), instance.instance_id(), object.name())
    }
}

/// Native `StringObjectException.object` + `opt_key`, or a slicing warning's
/// object id. Validation keeps one object (the first Native keeps); slicing
/// errors may carry several.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WarningLink {
    pub object: Option<ObjectRef>,
    pub option_key: Option<String>,
}

impl WarningLink {
    pub fn object(object: ObjectRef) -> Self {
        Self {
            object: Some(object),
            option_key: None,
        }
    }

    pub fn option(option_key: impl Into<String>) -> Self {
        Self {
            object: None,
            option_key: Some(option_key.into()),
        }
    }

    pub fn object_option(object: ObjectRef, option_key: impl Into<String>) -> Self {
        Self {
            object: Some(object),
            option_key: Some(option_key.into()),
        }
    }
}

/// `StringObjectException` bed/filament parameters (`Print.cpp:2848-2870`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BedFilamentMismatch {
    pub plate: u32,
    pub bed: String,
    /// 1-based filament id (`StringObjectException::params[2]`).
    pub filament: u32,
    pub warning: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationWarning {
    pub message: String,
    pub link: Option<WarningLink>,
    pub bed_filament: Option<BedFilamentMismatch>,
}

impl ValidationWarning {
    /// Builds a validation warning from the three values a `Print::validate`
    /// check returns: text, optional setting key, optional object/instance.
    pub fn from_check(
        text: impl Into<String>,
        option_key: Option<&str>,
        object: Option<ObjectRef>,
    ) -> Self {
        let link = match (object, option_key) {
            (Some(object), Some(key)) => Some(WarningLink::object_option(object, key)),
            (Some(object), None) => Some(WarningLink::object(object)),
            (None, Some(key)) => Some(WarningLink::option(key)),
            (None, None) => None,
        };
        Self {
            message: text.into(),
            link,
            bed_filament: None,
        }
    }
}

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
    pub link: Option<WarningLink>,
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
