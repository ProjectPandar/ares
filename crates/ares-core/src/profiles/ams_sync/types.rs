use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::FilamentSlotState;

/// `auto_calculate_flush` (`AppConfig.cpp:536-538`), the preference of the AMS sync's
/// flushing volume loop (`Plater.cpp:6469-6478`).
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum AutoCalculateFlush {
    #[default]
    #[serde(rename = "disabled")]
    Disabled,
    #[serde(rename = "color change")]
    ColorChange,
    #[serde(rename = "all")]
    All,
}

/// Preset selection and slot state to sync from a device document.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AmsSyncProject {
    pub printer: String,
    pub process: String,
    pub installed_filaments: Vec<String>,
    pub state: AmsSyncState,
    pub mode: AmsSyncMode,
    #[serde(default)]
    pub auto_calculate_flush: AutoCalculateFlush,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AmsSyncRequest {
    pub printer: String,
    pub process: String,
    pub installed_filaments: Vec<String>,
    pub state: AmsSyncState,
    #[serde(deserialize_with = "deserialize_signed_map")]
    pub trays: BTreeMap<i32, AmsTray>,
    pub mode: AmsSyncMode,
    #[serde(default)]
    pub auto_calculate_flush: AutoCalculateFlush,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AmsTray {
    pub filament_id: String,
    pub tag_uid: String,
    pub ams_id: String,
    pub slot_id: String,
    pub filament_type: String,
    pub tray_name: String,
    pub filament_colour: String,
    pub filament_colour_type: String,
    pub filament_multi_colour: Vec<String>,
    pub filament_exist: bool,
    pub filament_slot_placeholder: bool,
    pub filament_is_support: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_changed: Option<bool>,
}

impl AmsTray {
    pub(super) fn loaded(&self) -> bool {
        !self.filament_id.is_empty()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct AmsTrayRef {
    pub ams_id: String,
    pub slot_id: String,
}

impl AmsTrayRef {
    pub(super) fn matches(&self, tray: &AmsTray) -> bool {
        self.ams_id == tray.ams_id && self.slot_id == tray.slot_id
    }
}

pub type AmsTrayMapping = BTreeMap<i32, AmsTrayRef>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AmsSyncMode {
    Overwrite,
    Mapped {
        #[serde(deserialize_with = "deserialize_signed_map")]
        mapping: AmsTrayMapping,
        append_unmapped: bool,
    },
    ColourOnly {
        #[serde(default, deserialize_with = "deserialize_optional_mapping")]
        mapping: Option<AmsTrayMapping>,
    },
}

fn deserialize_signed_map<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<BTreeMap<i32, T>, D::Error> {
    parse_signed_map(BTreeMap::deserialize(deserializer)?)
}

fn deserialize_optional_mapping<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<AmsTrayMapping>, D::Error> {
    Option::<BTreeMap<String, AmsTrayRef>>::deserialize(deserializer)?
        .map(parse_signed_map)
        .transpose()
}

// The internally tagged mode buffers fields before deserialization, so it
// cannot use serde_json's direct integer-object-key decoding.
fn parse_signed_map<T, E: serde::de::Error>(
    map: BTreeMap<String, T>,
) -> Result<BTreeMap<i32, T>, E> {
    map.into_iter()
        .map(|(key, value)| {
            let index = key
                .parse::<i32>()
                .ok()
                .filter(|index| index.to_string() == key)
                .ok_or_else(|| E::custom(format!("invalid signed AMS key '{key}'")))?;
            Ok((index, value))
        })
        .collect()
}

impl AmsSyncMode {
    pub(super) fn mapping_mut(&mut self) -> Option<&mut AmsTrayMapping> {
        match self {
            Self::Overwrite => None,
            Self::Mapped { mapping, .. } => Some(mapping),
            Self::ColourOnly { mapping } => mapping.as_mut(),
        }
    }

    pub(super) fn into_mapping(self) -> Option<AmsTrayMapping> {
        match self {
            Self::Overwrite => None,
            Self::Mapped { mapping, .. } => Some(mapping),
            Self::ColourOnly { mapping } => mapping,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AmsSyncState {
    #[serde(flatten)]
    pub slots: FilamentSlotState,
    pub support_filament: i32,
    pub support_interface_filament: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_is_mixed: Option<Vec<bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_mixed_components: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_mixed_sublayer_ratios: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_mixed_gradient: Option<Vec<bool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_mixed_gradient_range: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_mixed_gradient_curve: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_mixed_gradient_per_part: Option<Vec<bool>>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AmsSyncResult {
    pub state: AmsSyncState,
    pub sync_count: usize,
    /// 0-based physical slots whose flush transitions the page recalculates.
    pub flush_recalculation_slots: Vec<usize>,
    pub mapping: Option<AmsTrayMapping>,
    pub notices: Vec<AmsTrayNotice>,
    pub same_tray_slot_groups: Vec<Vec<i32>>,
    pub extruder_tray_keys: Vec<Vec<i32>>,
    pub system_filaments_to_install: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AmsNoticeCode {
    IncompatibleGeneric,
    UnknownGeneric,
    UnknownPrevious,
    IncompatibleRandom,
    UnknownRandom,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AmsTrayNotice {
    pub tray_key: i32,
    pub code: AmsNoticeCode,
}
