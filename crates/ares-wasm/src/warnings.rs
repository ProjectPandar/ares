use ares_core::{PrintWarning, SlicingNotificationType, WarningLevel};
use serde_json::json;

/// Serializes the core warnings for `SliceResult.warnings` without changing their order.
pub(crate) fn json(warnings: &[PrintWarning], validation_warnings: &[String]) -> String {
    let mut records = Vec::with_capacity(validation_warnings.len() + warnings.len());
    for message in validation_warnings {
        records.push(json!({ "kind": "validation", "message": message }));
    }
    for warning in warnings {
        records.push(json!({
            "kind": "slicing",
            "level": level(warning.level),
            "messageType": message_type(warning.message_type),
            "message": warning.message,
        }));
    }
    serde_json::to_string(&records).expect("warnings serialize")
}

fn level(level: WarningLevel) -> &'static str {
    match level {
        WarningLevel::NonCritical => "non_critical",
        WarningLevel::Critical => "critical",
    }
}

fn message_type(message_type: SlicingNotificationType) -> &'static str {
    match message_type {
        SlicingNotificationType::SlicingDefaultNotification => "default",
        SlicingNotificationType::NeedSupportOn => "needSupportOn",
        SlicingNotificationType::EmptyGcodeLayers => "emptyGcodeLayers",
        SlicingNotificationType::GcodeOverlap => "gcodeOverlap",
        SlicingNotificationType::SlicingExclusionVolumeToolpath => "exclusionVolumeToolpath",
        SlicingNotificationType::SlicingPreciseSeamWarning => "preciseSeamWarning",
    }
}
