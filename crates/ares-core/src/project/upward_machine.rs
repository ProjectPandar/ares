//! OrcaSlicer.cpp:1732-1769,2517-2536: original machine, not final overlays.
use serde::Deserialize;

use super::{
    ArchiveLimits, ProjectArchive, load::read_optional, model_identity::ModelIdentity,
    raw_settings::ProjectSettingsRaw,
};
use crate::SliceError;

/// Original BBL machine identity and its embedded upward vector. Adapters
/// supply optional machine_full JSON bytes; core never resolves filesystem paths.
pub struct UpwardMachineSource {
    pub(crate) printer_id: String,
    pub(crate) printer_variant_counts: (usize, usize),
    pub(crate) process_compatible: bool,
    system_printer: String,
    system_process: String,
    system_filaments: Vec<String>,
    embedded: Vec<String>,
    hybrid_heads: usize,
}

/// Mutually exclusive upstream source branches. Public CLI refresh/overlay
/// orchestration is separate; these inputs port only their vector selection.
#[derive(Clone, Copy)]
pub enum UpwardMachineInput<'a> {
    Embedded,
    /// Process-source name checks are owned by the refresh controller,
    /// not this upward-vector projection. That public controller is deferred.
    UpToDateFiles(&'a [crate::LoadSettingsFile<'a>]),
    UpToDateOriginal(Option<&'a [u8]>),
    RetainedRefresh(&'a crate::NativeRefreshPresets),
    FetchOriginal(Option<&'a [u8]>),
}

/// Saved printer identity for the `cli_config.json` downward default target list
/// (`OrcaSlicer.cpp:1815-1894`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedPrinterIdentity {
    pub model: String,
    pub system_name: String,
}

impl SavedPrinterIdentity {
    pub(crate) fn from_raw_settings(raw: &ProjectSettingsRaw) -> Result<Self, SliceError> {
        let fields = fields_from_raw(raw)?;
        let group = fields
            .inherits_group
            .as_deref()
            .filter(|group| group.len() >= 2)
            .unwrap_or_default();
        let system_name = group
            .last()
            .filter(|name| !name.is_empty())
            .cloned()
            .unwrap_or(fields.printer_settings_id);
        Ok(Self {
            model: fields.printer_model,
            system_name,
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct MachineFields {
    printer_model: String,
    printer_settings_id: String,
    print_settings_id: String,
    filament_settings_id: Vec<String>,
    inherits_group: Option<Vec<String>>,
    upward_compatible_machine: Vec<String>,
}

impl UpwardMachineSource {
    /// Reads only package identity/settings, without building or copying mesh
    /// geometry. Non-BBL projects and geometry-only saves have no machine source.
    pub fn from_project(input: &[u8]) -> Result<Option<Self>, SliceError> {
        let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
        let identity = ModelIdentity::read(&mut archive)?;
        if !identity.metadata().any(|entry| {
            entry.name == "Application"
                && (entry.value.starts_with("BambuStudio-")
                    || entry.value.starts_with("OrcaSlicer-"))
        }) {
            return Ok(None);
        }
        let Some(bytes) = read_optional(&mut archive, "Metadata/project_settings.config")? else {
            return Ok(None);
        };
        // bbs_3mf.cpp:2806-2810: the importer records a JSON parse/load error
        // and continues with the empty embedded config, including when a
        // valid JSON value has an unexpected type.
        let raw = ProjectSettingsRaw::from_embedded_json(crate::profiles::without_utf8_bom(&bytes))
            .map(|(raw, _)| raw)
            .unwrap_or_default();
        Self::from_raw_settings(&raw).map(Some)
    }

    pub(super) fn from_raw_settings(raw: &ProjectSettingsRaw) -> Result<Self, SliceError> {
        let fields = fields_from_raw(raw)?;
        let group = fields
            .inherits_group
            .as_deref()
            .filter(|group| group.len() >= 2)
            .unwrap_or_default();
        let system_name = |identity, inherited: Option<&String>| {
            inherited
                .filter(|name| !name.is_empty())
                .cloned()
                .unwrap_or(identity)
        };
        let system_printer = system_name(fields.printer_settings_id.clone(), group.last());
        let system_process = system_name(fields.print_settings_id, group.first());
        let system_filaments = fields
            .filament_settings_id
            .into_iter()
            .enumerate()
            .map(|(slot, name)| {
                system_name(
                    name,
                    group
                        .get(1..group.len().saturating_sub(1))
                        .and_then(|group| group.get(slot)),
                )
            })
            .collect();
        Ok(Self {
            process_compatible: crate::project_slice::compatibility::reject_incompatible_process(
                raw,
            )
            .is_ok(),
            printer_id: fields.printer_settings_id,
            printer_variant_counts: raw.printer_variant_counts(),
            system_printer,
            system_process,
            system_filaments,
            embedded: fields.upward_compatible_machine,
            hybrid_heads: hybrid_heads(raw),
        })
    }

    pub fn hybrid_head_count(&self) -> usize {
        self.hybrid_heads
    }

    pub fn system_printer(&self) -> &str {
        &self.system_printer
    }

    pub fn system_process(&self) -> &str {
        &self.system_process
    }

    pub fn system_filaments(&self) -> &[String] {
        &self.system_filaments
    }

    /// CLI:1769/2301/2385/2534. Missing original-machine files keep the
    /// embedded vector; present files replace it, even with an empty vector.
    pub fn select(&self, input: UpwardMachineInput<'_>) -> Result<Vec<String>, SliceError> {
        match input {
            UpwardMachineInput::Embedded => Ok(self.embedded.clone()),
            UpwardMachineInput::UpToDateFiles(files) => self.explicit_values(files),
            UpwardMachineInput::RetainedRefresh(presets) => Ok(presets
                .machine
                .as_ref()
                .map_or_else(|| self.embedded.clone(), |preset| preset.upward_machines())),
            UpwardMachineInput::UpToDateOriginal(machine_full)
            | UpwardMachineInput::FetchOriginal(machine_full) => {
                if self.system_printer.is_empty() {
                    return Ok(self.embedded.clone());
                }
                match machine_full {
                    Some(json) => {
                        let profile =
                            crate::profiles::ProfileFragment::from_original_machine_bytes(json)?;
                        validate_source(&profile)?;
                        Ok(fields(json)?.upward_compatible_machine)
                    }
                    None => Ok(self.embedded.clone()),
                }
            }
        }
    }
    fn explicit_values(
        &self,
        files: &[crate::LoadSettingsFile<'_>],
    ) -> Result<Vec<String>, SliceError> {
        let mut values = self.embedded.clone();
        for file in files {
            let profile = file_profile(file.json.as_bytes())?;
            match profile.kind() {
                crate::profiles::ProfileKind::Machine => {}
                // Process update/name validation belongs to its controller.
                crate::profiles::ProfileKind::Process => continue,
                crate::profiles::ProfileKind::Filament => {
                    return Err(SliceError::InvalidInput(
                        "invalid up-to-date config type".into(),
                    ));
                }
            }
            if profile.name() != self.system_printer {
                return Err(SliceError::InvalidInput(
                    "up-to-date machine does not match original system printer".into(),
                ));
            }
            values = fields(file.json.as_bytes())?.upward_compatible_machine;
        }
        Ok(values)
    }
}

// OrcaSlicer.cpp:1824–1845 reads the original head volumes before preset replacement.
fn hybrid_heads(raw: &ProjectSettingsRaw) -> usize {
    use super::raw_settings::RawConfigValue;
    let Some(volumes) = raw.get("nozzle_volume_type") else {
        return 0;
    };
    let heads = raw.get("nozzle_diameter").map_or(1, RawConfigValue::len);
    (0..heads)
        .filter(|&head| {
            matches!(volumes.element(head).or_else(|| volumes.element(0)),
                Some(RawConfigValue::Text(volume)) if volume == "Hybrid")
        })
        .count()
}

// OrcaSlicer.cpp:2205–2263 accepts system, User and user sources. A failed
// explicit-file load must not be interpreted as an absent machine file.
fn file_profile(json: &[u8]) -> Result<crate::profiles::ProfileFragment, SliceError> {
    let profile = crate::profiles::ProfileFragment::from_up_to_date_file_bytes(json)?;
    validate_source(&profile)?;
    Ok(profile)
}

fn validate_source(profile: &crate::profiles::ProfileFragment) -> Result<(), SliceError> {
    if !matches!(profile.from(), Some("system" | "User" | "user")) {
        return Err(SliceError::InvalidInput(
            "unsupported machine source from metadata".into(),
        ));
    }
    Ok(())
}

fn fields(json: &[u8]) -> Result<MachineFields, SliceError> {
    let raw: ProjectSettingsRaw = serde_json::from_slice(crate::profiles::without_utf8_bom(json))
        .map_err(|error| {
        SliceError::InvalidInput(format!("invalid machine source JSON: {error}"))
    })?;
    fields_from_raw(&raw)
}

fn fields_from_raw(raw: &ProjectSettingsRaw) -> Result<MachineFields, SliceError> {
    let mut selected = ProjectSettingsRaw::default();
    selected.extend(
        raw.entries()
            .filter(|(key, _)| {
                matches!(
                    key.as_str(),
                    "printer_model"
                        | "printer_settings_id"
                        | "print_settings_id"
                        | "filament_settings_id"
                        | "inherits_group"
                        | "upward_compatible_machine"
                        | "different_settings_to_system"
                )
            })
            .map(|(key, value)| {
                // The CLI reads scalar preset IDs from a singleton array too.
                let value = match value {
                    super::raw_settings::RawConfigValue::List(items)
                        if matches!(
                            key.as_str(),
                            "printer_model" | "printer_settings_id" | "print_settings_id"
                        ) && items.len() == 1 =>
                    {
                        &items[0]
                    }
                    _ => value,
                };
                (key.clone(), value.clone())
            }),
    );
    selected
        .normalize_option_scalars()
        .map_err(SliceError::InvalidInput)?;
    let bytes = serde_json::to_vec(&selected)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| SliceError::InvalidInput(format!("invalid machine source: {error}")))
}
