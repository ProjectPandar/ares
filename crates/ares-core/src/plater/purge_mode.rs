use serde::{Deserialize, Serialize};

use super::PlaterSession;
use crate::options::{json_deserialize::decode, registry::OptionValueKind};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{OrcaBool, OrcaInt, ProjectPrimeVolumeMode, SliceError};

/// The printer options read by Tab.cpp:6491–6510.
#[derive(Clone, Copy, Debug)]
pub struct PurgeModePrinter {
    multiple_sub_nozzles: bool,
    support_fast_purge_mode: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PurgeModeState {
    pub show: bool,
    pub mode: ProjectPrimeVolumeMode,
    /// Standard, then Fast (`FastMode`) or Prime Saving (`MultiNozzle`) (Plater.cpp:3313–3316,
    /// PurgeModeDialog.cpp:57–79).
    pub options: [ProjectPrimeVolumeMode; 2],
}

impl PurgeModePrinter {
    /// Reads a printer option map as stored in presets or project settings.
    pub fn from_config_json(config: &str) -> Result<Self, SliceError> {
        let config = serde_json::from_str(config)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        Ok(Self::from_raw(&config))
    }

    fn from_raw(config: &ProjectSettingsRaw) -> Self {
        let counts = config.get("extruder_max_nozzle_count");
        // A JSON string holds the serialized vector (ConfigBase::load_from_json).
        let decoded = match counts {
            Some(RawConfigValue::Text(wire)) => decode(OptionValueKind::IntsNullable, wire).ok(),
            _ => None,
        };
        // `nil` fails to parse; its in-memory sentinel is `i32::MAX` (Config.hpp:1083).
        let multiple_sub_nozzles = decoded.as_ref().or(counts).is_some_and(|counts| {
            (0..counts.len())
                .filter_map(|index| counts.element(index))
                .any(|count| {
                    OrcaInt::deserialize(count)
                        .is_ok_and(|OrcaInt(count)| (2..i32::MAX).contains(&count))
                })
        });
        let support_fast_purge_mode = config
            .get("support_fast_purge_mode")
            .is_some_and(|value| OrcaBool::deserialize(value).is_ok_and(|OrcaBool(value)| value));
        Self {
            multiple_sub_nozzles,
            support_fast_purge_mode,
        }
    }

    /// Sidebar visibility and the project mode after loading this printer (Tab.cpp:6491–6510).
    #[must_use]
    pub fn resolve(self, mode: ProjectPrimeVolumeMode) -> PurgeModeState {
        use ProjectPrimeVolumeMode::{Default, Fast, Saving};
        let show = self.multiple_sub_nozzles || self.support_fast_purge_mode;
        let mode = match mode {
            _ if !show => Default,
            Saving if !self.multiple_sub_nozzles => Default,
            Fast if !self.support_fast_purge_mode => Default,
            _ => mode,
        };
        PurgeModeState {
            show,
            mode,
            options: [
                Default,
                if self.support_fast_purge_mode {
                    Fast
                } else {
                    Saving
                },
            ],
        }
    }
}

impl PlaterSession {
    /// The loaded or confirmed project setting (PurgeModeDialog.cpp:49–56).
    pub fn purge_mode(&self) -> ProjectPrimeVolumeMode {
        self.purge_mode
            .unwrap_or(self.project.settings().project.print.prime_volume_mode)
    }

    /// Commits the project's purge mode (Plater.cpp:3317–3324).
    pub fn set_purge_mode(&mut self, mode: ProjectPrimeVolumeMode) -> bool {
        if self.purge_mode() == mode {
            return false;
        }
        self.purge_mode = Some(mode);
        true
    }

    /// Loads `printer`, or the session's own printer without one, into the project mode.
    pub fn sync_purge_mode(&mut self, printer: Option<PurgeModePrinter>) -> PurgeModeState {
        let printer = printer.unwrap_or_else(|| self.project_printer());
        let state = printer.resolve(self.purge_mode());
        self.set_purge_mode(state.mode);
        state
    }

    /// Keeps the project setting when web replaces a session for the same non-3MF input.
    pub fn inherit_purge_mode(&mut self, previous: &Self) {
        let mode = self.project_printer().resolve(previous.purge_mode()).mode;
        self.set_purge_mode(mode);
    }

    fn project_printer(&self) -> PurgeModePrinter {
        PurgeModePrinter::from_raw(&self.project.documents().project_settings_raw)
    }
}
