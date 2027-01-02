pub(super) mod metadata;
pub(super) mod payload;

use std::{collections::BTreeMap, fmt};

use crate::{
    SliceError,
    options::{
        FilamentOptionsBuilder, PrinterOptionsBuilder, ProcessOptionsBuilder,
        ProjectRuntimeOptionsBuilder, ProjectSettingsBuilder,
    },
};

use self::{
    metadata::{ProfileConfigMetadataPatch, ProfilePresetMetadata},
    payload::ProfilePayload,
};

pub use super::inheritance::merge_profile_fragments;

#[derive(Default)]
pub(super) struct CatalogValuesOptions {
    pub(super) preserve_default_thumbnails: bool,
    pub(super) allow_empty_name: bool,
    pub(super) legacy_normalized: bool,
}

#[derive(Default)]
pub(super) struct CliPresetOverlay {
    pub printer: PrinterOptionsBuilder,
    pub process: ProcessOptionsBuilder,
    pub filament: FilamentOptionsBuilder,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileKind {
    Process,
    Filament,
    Machine,
}

impl ProfileKind {
    pub(super) fn parse(value: &str) -> Result<Self, SliceError> {
        match value {
            "process" => Ok(Self::Process),
            "filament" => Ok(Self::Filament),
            "machine" => Ok(Self::Machine),
            _ => Err(SliceError::InvalidInput(
                "profile type is unsupported".to_owned(),
            )),
        }
    }
}

#[derive(Clone)]
pub struct ProfileFragment {
    preset: ProfilePresetMetadata,
    config: ProfileConfigMetadataPatch,
    payload: ProfilePayload,
}

impl ProfileFragment {
    pub fn from_json_bytes(input: impl AsRef<[u8]>) -> Result<Self, SliceError> {
        let input = super::without_utf8_bom(input.as_ref());
        let parsed = metadata::parse(input)?;
        let payload = payload::parse(input, parsed.preset.kind)?;
        Ok(Self {
            preset: parsed.preset,
            config: parsed.config,
            payload,
        })
    }

    pub(crate) fn from_original_machine_bytes(input: &[u8]) -> Result<Self, SliceError> {
        let json = super::without_utf8_bom(input);
        let parsed = metadata::parse(json)?;
        // OrcaSlicer.cpp:2118–2123 separates flattened direct loads from
        // inherited resources; keep the latter's existing strict handling.
        if parsed.config.inherits.is_some() {
            return Self::from_json_bytes(input);
        }
        Self::from_flattened_config_bytes(json)
    }

    pub(crate) fn from_up_to_date_file_bytes(input: &[u8]) -> Result<Self, SliceError> {
        let json = super::without_utf8_bom(input);
        let parsed = metadata::parse(json)?;
        // OrcaSlicer.cpp:2539–2558 uses the same direct-file loader before
        // selecting the machine's upward vector.
        if parsed.preset.kind != ProfileKind::Machine || parsed.config.inherits.is_some() {
            return Self::from_json_bytes(input);
        }
        Self::from_flattened_config_bytes(json)
    }

    fn from_flattened_config_bytes(input: &[u8]) -> Result<Self, SliceError> {
        let mut values: BTreeMap<String, crate::project::raw_settings::RawConfigValue> =
            serde_json::from_slice(input).map_err(|error| {
                let reason = format!("profile JSON is invalid: {error}");
                SliceError::InvalidPresetFile(crate::PresetFileFailure::PresetOption(
                    crate::PresetOptionFailure {
                        key: String::new(),
                        file: String::new(),
                        error: crate::options::LexicalError::Invalid(reason),
                    },
                ))
            })?;
        // Config.cpp:978–1060 loads strings/arrays; other shapes leave defaults.
        values.retain(|_, value| {
            matches!(
                value,
                crate::project::raw_settings::RawConfigValue::Text(_)
                    | crate::project::raw_settings::RawConfigValue::List(_)
            )
        });
        crate::options::json_deserialize::decode_document_scalar_strings(&mut values)
            .map_err(SliceError::InvalidInput)?;
        // OrcaSlicer.cpp::load_config_file loads into an empty DynamicPrintConfig;
        // collection defaults belong to resolved presets, not flattened files.
        Self::from_catalog_values(
            values,
            BTreeMap::new(),
            CatalogValuesOptions::default(),
            None,
            "",
        )
        .map(|(profile, _)| profile)
    }

    pub(super) fn from_catalog_values(
        mut input: BTreeMap<String, crate::project::raw_settings::RawConfigValue>,
        mut defaults: BTreeMap<String, crate::project::raw_settings::RawConfigValue>,
        options: CatalogValuesOptions,
        cli_overlay: Option<&mut CliPresetOverlay>,
        file: &str,
    ) -> Result<(Self, ProjectRuntimeOptionsBuilder), SliceError> {
        // The collection default bypasses the authored thumbnail composite conversion.
        if options.preserve_default_thumbnails
            && let Some((key, value)) = input.remove_entry("thumbnails")
        {
            defaults.insert(key, value);
        }
        let mut metadata_values = defaults.clone();
        metadata_values.extend(input.clone());
        let parsed = metadata::parse_values_with_name(
            crate::project::raw_settings::RawConfigValue::Object(metadata_values),
            options.allow_empty_name,
        )?;
        if cli_overlay.is_some() {
            input.retain(|key, _| super::catalog::applies_loaded_option(parsed.preset.kind, key));
        }
        if let Some(crate::project::raw_settings::RawConfigValue::Text(thumbnails)) =
            input.get("thumbnails")
        {
            let format = match input
                .get("thumbnails_format")
                .or_else(|| defaults.get("thumbnails_format"))
            {
                Some(crate::project::raw_settings::RawConfigValue::Text(format)) => {
                    Some(format.as_str())
                }
                _ => None,
            };
            if let Err(error) = crate::parse_thumbnail_definitions(thumbnails, format) {
                return Err(SliceError::InvalidPresetFile(
                    crate::PresetFileFailure::Logged(format!(
                        "profile option JSON is invalid: invalid Orca option thumbnails: {}",
                        crate::thumbnail_error_string(error)
                    )),
                ));
            }
        }
        let input = crate::project::raw_settings::RawConfigValue::Object(input);
        // Config.cpp's preset loader uses the same typed legacy normalization as
        // project loading, before parent/child overlay; keep absence as absence.
        let builder = if options.legacy_normalized {
            crate::options::json_deserialize::deserialize_legacy_normalized_preset_config(
                input, file,
            )
        } else {
            crate::options::json_deserialize::deserialize_preset_config_for_profile::<
                ProjectSettingsBuilder,
            >(input, file)
        }
        .map_err(|error| match error {
            SliceError::PresetScalarOverflow(_) | SliceError::InvalidPresetFile(_) => error,
            SliceError::InvalidInput(reason) => SliceError::InvalidPresetFile(
                crate::PresetFileFailure::PresetOption(crate::PresetOptionFailure {
                    key: String::new(),
                    file: file.to_owned(),
                    error: crate::options::LexicalError::Invalid(reason),
                }),
            ),
            other => other,
        })?;
        let (authored_printer, authored_process, authored_filament, authored_runtime) =
            builder.into_profile_parts();
        let (mut printer, mut process, mut filament, mut runtime) =
            ProjectSettingsBuilder::from_creation_defaults(defaults)
                .map_err(SliceError::InvalidInput)?
                .into_profile_parts();
        printer.overlay(authored_printer);
        process.overlay(authored_process);
        filament.overlay(authored_filament);
        runtime.overlay(authored_runtime);
        if let Some(overlay) = cli_overlay {
            overlay.printer.overlay(printer.clone());
            overlay.process.overlay(process.clone());
            overlay.filament.overlay(filament);
            filament = FilamentOptionsBuilder::default();
        }
        let payload = match parsed.preset.kind {
            ProfileKind::Machine => ProfilePayload::Machine {
                options: Box::new(printer),
                process: Box::new(process),
            },
            ProfileKind::Process => ProfilePayload::Process {
                options: Box::new(process),
                printer: Box::new(printer),
            },
            ProfileKind::Filament => ProfilePayload::Filament(Box::new(filament)),
        };
        Ok((
            Self {
                preset: parsed.preset,
                config: parsed.config,
                payload,
            },
            runtime,
        ))
    }

    pub const fn kind(&self) -> ProfileKind {
        self.preset.kind
    }

    pub fn name(&self) -> &str {
        &self.preset.name
    }

    pub fn inherits(&self) -> Option<&str> {
        self.config.inherits.as_deref()
    }

    pub fn from(&self) -> Option<&str> {
        self.preset.from.as_deref()
    }

    pub fn version(&self) -> Option<&str> {
        self.preset.version.as_deref()
    }

    pub fn setting_id(&self) -> Option<&str> {
        self.preset.setting_id.as_deref()
    }

    pub fn instantiation(&self) -> Option<&str> {
        self.preset.instantiation.as_deref()
    }

    pub fn description(&self) -> Option<&str> {
        self.preset.description.as_deref()
    }

    pub fn url(&self) -> Option<&str> {
        self.preset.url.as_deref()
    }

    pub fn renamed_from(&self) -> Option<&str> {
        self.preset.renamed_from.as_deref()
    }

    pub fn filament_id(&self) -> Option<&str> {
        self.preset.filament_id.as_deref()
    }

    pub(super) fn config(&self) -> &ProfileConfigMetadataPatch {
        &self.config
    }

    pub(super) fn payload(&self) -> &ProfilePayload {
        &self.payload
    }
}

impl fmt::Debug for ProfileFragment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProfileFragment")
            .field("kind", &self.kind())
            .field("name", &self.name())
            .field("inherits", &self.inherits())
            .field("from", &self.from())
            .field("version", &self.version())
            .field("setting_id", &self.setting_id())
            .field("instantiation", &self.instantiation())
            .field("description", &self.description())
            .field("url", &self.url())
            .field("renamed_from", &self.renamed_from())
            .field("filament_id", &self.filament_id())
            .field("payload", &self.payload)
            .finish()
    }
}

impl PartialEq for ProfileFragment {
    fn eq(&self, other: &Self) -> bool {
        self.preset == other.preset && self.config == other.config && self.payload == other.payload
    }
}
