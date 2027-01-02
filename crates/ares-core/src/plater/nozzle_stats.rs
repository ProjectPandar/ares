//! The sidebar nozzle count (`Widgets/MultiNozzleSync.cpp`): the seed on a printer load, the card
//! badge, "Set nozzle count" and the flow switch's carry-over, kept as the edited printer config's
//! `extruder_nozzle_stats`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::PlaterSession;
use crate::options::json_deserialize::decode;
use crate::options::registry::option_definition;
use crate::options::{canonical_variant, format_nozzle_counts};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{ExtruderType, NozzleVolumeType, SliceError};

/// The printer options the nozzle count reads.
#[derive(Clone, Debug)]
pub struct NozzleCountPrinter {
    /// `extruder_max_nozzle_count`; `None` is nil.
    max_counts: Vec<Option<i32>>,
    /// Each extruder's `extruder_type` and `extruder_variant_list` entry.
    variants: Vec<Option<(ExtruderType, String)>>,
    /// `PresetBundle::get_printer_extruder_count`, the `nozzle_diameter` size.
    extruders: usize,
    /// The printer's `default_nozzle_volume_type` (`Tab.cpp:6519-6520`).
    default_volume_types: Vec<NozzleVolumeType>,
}

/// What the sidebar shows for the extruder cards.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NozzleCountState {
    /// `updateNozzleCountDisplay` (MultiNozzleSync.cpp:262–281) per extruder: the count the badge
    /// shows, or `None`, which hides the badge and its edit button (Plater.cpp:680–695).
    pub badges: Vec<Option<i32>>,
    /// Whether each extruder's flow combo offers Hybrid (Plater.cpp:4045–4064).
    pub hybrid: Vec<bool>,
}

/// One count choice of "Set nozzle count".
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NozzleCountRow {
    pub volume_type: NozzleVolumeType,
    pub count: i32,
}

/// `ManualNozzleCountDialog` (MultiNozzleSync.cpp:105–210) as `manuallySetNozzleCount` opens it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NozzleCountDialog {
    pub extruder: usize,
    pub volume_type: NozzleVolumeType,
    /// Standard, High Flow and E3D High Flow, each where it is shown; the choices are 0 to `max`.
    pub rows: Vec<NozzleCountRow>,
    pub max: i32,
    pub force_no_zero: bool,
    /// The error label while it is shown; Confirm is disabled with it.
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct NozzleStats {
    printer: NozzleCountPrinter,
    counts: Vec<BTreeMap<i32, i32>>,
}

const DIALOG_TYPES: [NozzleVolumeType; 3] = [
    NozzleVolumeType::Standard,
    NozzleVolumeType::HighFlow,
    NozzleVolumeType::E3dHighFlow,
];

impl NozzleCountPrinter {
    /// Reads a printer option map as stored in presets or project settings.
    pub fn from_config_json(config: &str) -> Result<Self, SliceError> {
        let config = serde_json::from_str(config)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        Ok(Self::from_raw(&config))
    }

    fn from_raw(config: &ProjectSettingsRaw) -> Self {
        let max_counts = tokens(config, "extruder_max_nozzle_count")
            .into_iter()
            .map(|token| token.and_then(|count| count.parse().ok()))
            .collect();
        let types = tokens(config, "extruder_type");
        let lists = tokens(config, "extruder_variant_list");
        let variants = types
            .into_iter()
            .zip(lists)
            .map(|(extruder_type, list)| {
                let extruder_type = match extruder_type?.as_str() {
                    "Direct Drive" => ExtruderType::DirectDrive,
                    "Bowden" => ExtruderType::Bowden,
                    _ => return None,
                };
                Some((extruder_type, list?))
            })
            .collect();
        let default_volume_types = tokens(config, "default_nozzle_volume_type")
            .into_iter()
            .filter_map(|token| {
                let token = token?;
                serde_json::from_value(serde_json::Value::String(token)).ok()
            })
            .collect();
        Self {
            max_counts,
            variants,
            extruders: tokens(config, "nozzle_diameter").len(),
            default_volume_types,
        }
    }

    /// The multi-nozzle gate: a count above 1 that is not nil (MultiNozzleSync.cpp:268–271).
    fn multi_nozzle(&self) -> bool {
        self.max_counts
            .iter()
            .any(|count| count.is_some_and(|count| count > 1))
    }

    /// `get_at` falls back to the first entry (Plater.cpp:4048–4053).
    fn offers_hybrid(&self, extruder: usize) -> bool {
        self.max_counts
            .get(extruder)
            .or(self.max_counts.first())
            .copied()
            .flatten()
            .is_some_and(|count| count > 1)
    }

    /// `get_extruder_supported_nozzle_volume_types` (PrintConfig.cpp:840–858) over
    /// `get_valid_nozzle_volume_type` (PrintConfig.hpp:680–692); empty where the profile cannot be
    /// read.
    fn supported_types(&self, extruder: usize) -> Vec<NozzleVolumeType> {
        let Some(Some((extruder_type, list))) = self.variants.get(extruder) else {
            return Vec::new();
        };
        [
            NozzleVolumeType::Standard,
            NozzleVolumeType::HighFlow,
            NozzleVolumeType::TpuHighFlow,
            NozzleVolumeType::E3dHighFlow,
            NozzleVolumeType::ExtraHighFlow,
        ]
        .into_iter()
        .filter(|&volume| list.contains(&canonical_variant(*extruder_type, volume)))
        .collect()
    }

    /// The badges and flow choices of a printer without a session: freshly seeded stats.
    #[must_use]
    pub fn seeded_state(&self, volume_types: &[NozzleVolumeType]) -> NozzleCountState {
        NozzleStats::seeded(self.clone(), volume_types).state(volume_types)
    }
}

/// Every token of a vector option, `None` for nil.
fn tokens(config: &ProjectSettingsRaw, key: &str) -> Vec<Option<String>> {
    let Some(value) = config.get(key) else {
        return Vec::new();
    };
    // A JSON string holds the serialized vector (ConfigBase::load_from_json).
    let decoded = match (value, option_definition(key)) {
        (RawConfigValue::Text(wire), Some(definition)) => decode(definition.kind, wire).ok(),
        _ => None,
    };
    let value = decoded.as_ref().unwrap_or(value);
    (0..value.len())
        .map(|index| value.element(index).and_then(RawConfigValue::token))
        .collect()
}

fn volume_type(volume_types: &[NozzleVolumeType], extruder: usize) -> NozzleVolumeType {
    volume_types.get(extruder).copied().unwrap_or_default()
}

impl NozzleCountDialog {
    /// A count choice, then `update_nozzle_error` (MultiNozzleSync.cpp:161–184), which sums every
    /// shown choice.
    pub fn choose(&mut self, volume_type: NozzleVolumeType, count: i32) {
        if let Some(row) = self
            .rows
            .iter_mut()
            .find(|row| row.volume_type == volume_type)
        {
            row.count = count;
        }
        let total: i32 = self.rows.iter().map(|row| row.count).sum();
        if 0 < total && total <= self.max && self.error.is_some() {
            self.error = None;
        } else if (total == 0 && self.force_no_zero) || total > self.max {
            self.error = Some(if total == 0 {
                "Error: Can not set both nozzle count to zero.".to_owned()
            } else {
                format!("Error: Nozzle count can not exceed {}.", self.max)
            });
        }
    }

    /// `GetNozzleCount`: 0 for a type the dialog does not show.
    fn count(&self, volume_type: NozzleVolumeType) -> i32 {
        self.rows
            .iter()
            .find(|row| row.volume_type == volume_type)
            .map_or(0, |row| row.count)
    }
}

impl NozzleStats {
    /// `seedExtruderNozzleStats` (MultiNozzleSync.cpp:283–305): each extruder gets its maximum count
    /// (nil means 1) of its volume type, with Hybrid seeded as Standard.
    fn seeded(printer: NozzleCountPrinter, volume_types: &[NozzleVolumeType]) -> Self {
        let mut stats = Self {
            printer,
            counts: Vec::new(),
        };
        for extruder in 0..stats.printer.extruders {
            let volume = match volume_type(volume_types, extruder) {
                NozzleVolumeType::Hybrid => NozzleVolumeType::Standard,
                volume => volume,
            };
            let count = stats
                .printer
                .max_counts
                .get(extruder)
                .copied()
                .flatten()
                .unwrap_or(1);
            stats.set(extruder, volume, count, true);
        }
        stats
    }

    /// `setExtruderNozzleCount` (MultiNozzleSync.cpp:223–245).
    fn set(&mut self, extruder: usize, volume: NozzleVolumeType, count: i32, clear_all: bool) {
        if volume == NozzleVolumeType::Hybrid {
            return;
        }
        if self.counts.len() < self.printer.extruders {
            self.counts
                .resize_with(self.printer.extruders, BTreeMap::new);
        }
        let Some(counts) = self.counts.get_mut(extruder) else {
            return;
        };
        if clear_all {
            counts.clear();
        }
        counts.insert(volume as i32, count);
    }

    fn count(&self, extruder: usize, volume: NozzleVolumeType) -> i32 {
        self.counts
            .get(extruder)
            .and_then(|counts| counts.get(&(volume as i32)))
            .copied()
            .unwrap_or(0)
    }

    fn total(&self, extruder: usize) -> i32 {
        self.counts
            .get(extruder)
            .map_or(0, |counts| counts.values().sum())
    }

    fn state(&self, volume_types: &[NozzleVolumeType]) -> NozzleCountState {
        let printer = &self.printer;
        let multi_nozzle = printer.multi_nozzle();
        NozzleCountState {
            badges: (0..printer.extruders)
                .map(|extruder| {
                    multi_nozzle.then(|| match volume_type(volume_types, extruder) {
                        NozzleVolumeType::Hybrid => self.total(extruder),
                        volume => self.count(extruder, volume),
                    })
                })
                .collect(),
            hybrid: (0..printer.extruders)
                .map(|extruder| printer.offers_hybrid(extruder))
                .collect(),
        }
    }

    pub(super) fn wire(&self) -> Vec<String> {
        self.counts.iter().map(format_nozzle_counts).collect()
    }
}

impl PlaterSession {
    /// The seed `TabPrinter::on_preset_loaded` runs on every printer load (Tab.cpp:6512–6520): the
    /// loaded edited config lacks the key, which no preset stores. Seeds from `printer`, or the
    /// project's own printer without one, and the extruders' `nozzle_volume_type`.
    pub fn seed_nozzle_stats(
        &mut self,
        printer: Option<NozzleCountPrinter>,
        volume_types: &[NozzleVolumeType],
    ) -> NozzleCountState {
        let printer = printer.unwrap_or_else(|| {
            NozzleCountPrinter::from_raw(&self.project.documents().project_settings_raw)
        });
        let seeded_types = if printer.default_volume_types.is_empty() {
            volume_types.to_vec()
        } else {
            printer.default_volume_types.clone()
        };
        let stats = NozzleStats::seeded(printer, &seeded_types);
        let state = stats.state(&seeded_types);
        self.nozzle_stats = Some(stats);
        state
    }

    /// Keeps the edited printer's stats when web replaces the session without a printer load.
    pub fn inherit_nozzle_stats(&mut self, previous: &Self) {
        self.nozzle_stats.clone_from(&previous.nozzle_stats);
    }

    /// The badges after the session's seed, or `None` before it.
    #[must_use]
    pub fn nozzle_count_state(
        &self,
        volume_types: &[NozzleVolumeType],
    ) -> Option<NozzleCountState> {
        Some(self.nozzle_stats.as_ref()?.state(volume_types))
    }

    /// `manuallySetNozzleCount` (MultiNozzleSync.cpp:319–350) up to the dialog; `None` where it
    /// returns before one. A nil maximum for the extruder opens none either: its choices would run
    /// to `INT_MAX`.
    #[must_use]
    pub fn nozzle_count_dialog(
        &self,
        extruder: usize,
        volume_types: &[NozzleVolumeType],
    ) -> Option<NozzleCountDialog> {
        let stats = self.nozzle_stats.as_ref()?;
        let printer = &stats.printer;
        if !printer.multi_nozzle() || extruder >= volume_types.len() {
            return None;
        }
        let max = (*printer.max_counts.get(extruder)?)?;
        let volume_type = volume_types[extruder];
        let peer_zero = 1usize
            .checked_sub(extruder)
            .is_none_or(|other| stats.total(other) == 0);
        let force_no_zero =
            volume_type == NozzleVolumeType::Hybrid || (volume_types.len() > 1 && peer_zero);
        // An empty set skips the filter (MultiNozzleSync.cpp:343–345).
        let supported = printer.supported_types(extruder);
        let rows = DIALOG_TYPES
            .into_iter()
            .filter(|&shown| {
                shown == volume_type
                    || (volume_type == NozzleVolumeType::Hybrid
                        && (supported.is_empty() || supported.contains(&shown)))
            })
            .map(|shown| NozzleCountRow {
                volume_type: shown,
                count: stats.count(extruder, shown),
            })
            .collect();
        Some(NozzleCountDialog {
            extruder,
            volume_type,
            rows,
            max,
            force_no_zero,
            error: None,
        })
    }

    /// Confirm (MultiNozzleSync.cpp:351–357): a Hybrid extruder writes every dialog type.
    pub fn set_nozzle_counts(
        &mut self,
        dialog: &NozzleCountDialog,
        volume_types: &[NozzleVolumeType],
    ) -> Option<NozzleCountState> {
        let stats = self.nozzle_stats.as_mut()?;
        let extruder = dialog.extruder;
        if dialog.volume_type == NozzleVolumeType::Hybrid {
            for (index, volume) in DIALOG_TYPES.into_iter().enumerate() {
                stats.set(extruder, volume, dialog.count(volume), index == 0);
            }
        } else {
            stats.set(
                extruder,
                dialog.volume_type,
                dialog.count(dialog.volume_type),
                true,
            );
        }
        Some(stats.state(volume_types))
    }

    /// `onNozzleVolumeTypeSwitch` (MultiNozzleSync.cpp:307–317): `recalculate` is the Preferences
    /// dialog's `auto_calculate_flush == "all"` gate (`Tab.cpp:2607`).
    pub fn switch_nozzle_volume(
        &mut self,
        extruder: usize,
        volume_types: &[NozzleVolumeType],
        recalculate: bool,
    ) -> Option<NozzleCountState> {
        if recalculate {
            self.recalculate_nozzle_flush(extruder, volume_types);
        }
        let stats = self.nozzle_stats.as_mut()?;
        let volume = volume_type(volume_types, extruder);
        if volume != NozzleVolumeType::Hybrid {
            let total = stats.total(extruder);
            stats.set(extruder, volume, total, true);
        }
        Some(stats.state(volume_types))
    }
}
