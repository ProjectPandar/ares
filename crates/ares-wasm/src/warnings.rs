use std::{cell::RefCell, fmt, rc::Rc};

use ares_core::{
    BedFilamentMismatch, ObjectRef, PlacementNotices, PlateValidationOutcome, PrintWarning,
    SliceError, SlicingNotificationType, ValidationWarning, WarningLevel, WarningLink,
};
use serde_json::{Map, Value, json};

/// Validation failure exposed to wasm callers: the unchanged error message
/// plus Native's link target and the warnings collected before the error.
#[derive(Clone, Debug, PartialEq)]
pub struct SliceFailure {
    pub message: String,
    pub target: Option<Box<WarningLink>>,
    pub warnings: Vec<ValidationWarning>,
    pub bed_filament: Option<Box<BedFilamentMismatch>>,
    pub placement: Option<Box<PlacementNotices>>,
    pub validation: bool,
}

impl SliceFailure {
    pub fn from_error(error: SliceError) -> Self {
        Self::from_error_and_warnings(error, Vec::new())
    }

    pub(crate) fn from_error_and_warnings(
        error: SliceError,
        collected: Vec<ValidationWarning>,
    ) -> Self {
        let warnings = if error.validation_warnings().is_empty() {
            collected
        } else {
            error.validation_warnings().to_vec()
        };
        Self {
            message: error.to_string(),
            target: error.warning_link().cloned().map(Box::new),
            warnings,
            bed_filament: error.validation_bed_filament().cloned().map(Box::new),
            placement: error.validation_placement().cloned().map(Box::new),
            validation: error.is_validation_error(),
        }
    }

    /// `{message, target?, warnings}` JSON, matching the warning records.
    pub fn json(&self) -> String {
        let mut map = self.fields();
        map.insert(
            "warnings".to_owned(),
            Value::Array(
                self.warnings
                    .iter()
                    .map(validation_record)
                    .collect::<Vec<_>>(),
            ),
        );
        Value::Object(map).to_string()
    }

    pub(crate) fn fields(&self) -> Map<String, Value> {
        let mut map = Map::new();
        map.insert("message".to_owned(), Value::String(self.message.clone()));
        if let Some(target) = &self.target {
            map.insert("target".to_owned(), target_json(target));
        }
        if let Some(bed_filament) = &self.bed_filament {
            map.insert("bedFilament".to_owned(), bed_filament_json(bed_filament));
        }
        if let Some(placement) = &self.placement
            && !placement.is_empty()
        {
            map.insert("placement".to_owned(), placement_json(placement));
        }
        if self.validation {
            map.insert("validation".to_owned(), Value::Bool(true));
        }
        map
    }

    pub(crate) fn error_json(&self) -> Value {
        Value::Object(self.fields())
    }

    pub(crate) fn js_value(&self) -> wasm_bindgen::JsValue {
        #[cfg(target_arch = "wasm32")]
        {
            let error = js_sys::Error::new(&self.message);
            let _ = js_sys::Reflect::set(
                &error,
                &wasm_bindgen::JsValue::from_str("failure"),
                &wasm_bindgen::JsValue::from_str(&self.json()),
            );
            error.into()
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            wasm_bindgen::JsValue::from_str(&self.message)
        }
    }
}

impl From<SliceError> for SliceFailure {
    fn from(error: SliceError) -> Self {
        Self::from_error(error)
    }
}

impl From<String> for SliceFailure {
    fn from(message: String) -> Self {
        Self {
            message,
            target: None,
            warnings: Vec::new(),
            bed_filament: None,
            placement: None,
            validation: false,
        }
    }
}

impl fmt::Display for SliceFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for SliceFailure {}

/// Collects validation advisories through `SlicerContext::with_validation_warning`
/// so a later slice failure can keep them in its `SliceFailure`.
pub(crate) struct ValidationCollector(Rc<RefCell<Vec<ValidationWarning>>>);

impl ValidationCollector {
    pub(crate) fn new() -> (Self, impl FnMut(&ValidationWarning) + 'static) {
        let collected = Rc::new(RefCell::new(Vec::new()));
        let callback = {
            let collected = Rc::clone(&collected);
            move |warning: &ValidationWarning| collected.borrow_mut().push(warning.clone())
        };
        (Self(collected), callback)
    }

    pub(crate) fn failure(&self, error: SliceError) -> SliceFailure {
        SliceFailure::from_error_and_warnings(error, self.0.borrow().clone())
    }
}

/// Serializes the core warnings for `SliceResult.warnings` without changing their order.
pub(crate) fn json(warnings: &[PrintWarning], validation_warnings: &[ValidationWarning]) -> String {
    let mut records = Vec::with_capacity(validation_warnings.len() + warnings.len());
    records.extend(validation_warnings.iter().map(validation_record));
    records.extend(warnings.iter().map(slicing_record));
    Value::Array(records).to_string()
}

pub(crate) fn validation_record(warning: &ValidationWarning) -> Value {
    let mut map = Map::new();
    map.insert("kind".to_owned(), Value::String("validation".to_owned()));
    map.insert("message".to_owned(), Value::String(warning.message.clone()));
    if let Some(link) = &warning.link {
        map.insert("target".to_owned(), target_json(link));
    }
    if let Some(bed_filament) = &warning.bed_filament {
        map.insert("bedFilament".to_owned(), bed_filament_json(bed_filament));
    }
    Value::Object(map)
}

fn bed_filament_json(bed: &BedFilamentMismatch) -> Value {
    json!({
        "plate": bed.plate,
        "bed": bed.bed,
        "filament": bed.filament,
        "warning": bed.warning,
    })
}

/// Live validation result JSON: `{warnings: [...], error?: {...}, placement?: {...}}`.
pub(crate) fn validation_outcome_json(
    result: Result<PlateValidationOutcome, SliceError>,
) -> String {
    let (warnings, placement, error) = match result {
        Ok(outcome) => (outcome.warnings, Some(outcome.placement), None),
        Err(error) => {
            let failure = SliceFailure::from_error(error);
            let warnings = failure.warnings.clone();
            (warnings, None, Some(failure))
        }
    };
    let mut map = Map::new();
    map.insert(
        "warnings".to_owned(),
        Value::Array(warnings.iter().map(validation_record).collect()),
    );
    let placement = placement.or_else(|| {
        error
            .as_ref()
            .and_then(|failure| failure.placement.as_deref().cloned())
    });
    if let Some(placement) = placement.filter(|placement| !placement.is_empty()) {
        map.insert("placement".to_owned(), placement_json(&placement));
    }
    if let Some(error) = error {
        map.insert("error".to_owned(), error.error_json());
    }
    Value::Object(map).to_string()
}

fn placement_json(placement: &PlacementNotices) -> Value {
    let mut fields = Map::new();
    for (key, text) in [
        ("objectClashed", &placement.object_clashed),
        ("leftExtruder", &placement.left_extruder_unprintable),
        ("rightExtruder", &placement.right_extruder_unprintable),
    ] {
        if let Some(text) = text {
            fields.insert(key.to_owned(), Value::String(text.clone()));
        }
    }
    if placement.regroup {
        fields.insert("regroup".to_owned(), Value::Bool(true));
    }
    if !placement.plate.is_empty() {
        let mut plate = Map::new();
        for (key, text) in [
            ("filamentPrintable", &placement.plate.filament_printable),
            ("plaPetgMixed", &placement.plate.pla_petg_mixed),
            (
                "mixtureFilamentIncompatible",
                &placement.plate.mixture_filament_incompatible,
            ),
            (
                "singleExtruderMixedFilament",
                &placement.plate.single_extruder_mixed_filament,
            ),
            ("flushingVolumeZero", &placement.plate.flushing_volume_zero),
            (
                "nozzleFilamentIncompatible",
                &placement.plate.nozzle_filament_incompatible,
            ),
            (
                "mixedFilamentBroken",
                &placement.plate.mixed_filament_broken,
            ),
        ] {
            if let Some(text) = text {
                plate.insert(key.to_owned(), Value::String(text.clone()));
            }
        }
        plate.insert(
            "mixedFilamentBrokenUsed".to_owned(),
            Value::Bool(placement.plate.mixed_filament_broken_used),
        );
        fields.insert("plate".to_owned(), Value::Object(plate));
    }
    Value::Object(fields)
}

fn slicing_record(warning: &PrintWarning) -> Value {
    let mut map = Map::new();
    map.insert("kind".to_owned(), Value::String("slicing".to_owned()));
    map.insert(
        "level".to_owned(),
        Value::String(level(warning.level).to_owned()),
    );
    map.insert(
        "messageType".to_owned(),
        Value::String(message_type(warning.message_type).to_owned()),
    );
    map.insert("message".to_owned(), Value::String(warning.message.clone()));
    if let Some(link) = &warning.link {
        map.insert("target".to_owned(), target_json(link));
    }
    Value::Object(map)
}

fn object_json(object: &ObjectRef) -> Value {
    let mut map = Map::new();
    map.insert("objectId".to_owned(), json!(object.object_id));
    if let Some(instance_id) = object.instance_id {
        map.insert("instanceId".to_owned(), json!(instance_id));
    }
    map.insert("objectName".to_owned(), Value::String(object.name.clone()));
    Value::Object(map)
}

fn target_json(link: &WarningLink) -> Value {
    let mut map = Map::new();
    if let Some(object) = &link.object
        && let Value::Object(fields) = object_json(object)
    {
        map.extend(fields);
    }
    if let Some(option_key) = &link.option_key {
        map.insert("optionKey".to_owned(), Value::String(option_key.clone()));
    }
    Value::Object(map)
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
