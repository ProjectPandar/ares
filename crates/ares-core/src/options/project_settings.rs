use super::{
    FilamentOptions, PresetMetadata, PrinterOptions, ProcessOptions, ProjectRuntimeOptions,
    filament_options::FilamentOptionsBuilder, preset_metadata::PresetMetadataBuilder,
    printer_options::PrinterOptionsBuilder, process_options::ProcessOptionsBuilder,
    project_runtime_options::ProjectRuntimeOptionsBuilder, typed_legacy::JsonDerivedEffect,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectSettings {
    pub printer: PrinterOptions,
    pub process: ProcessOptions,
    pub filament: FilamentOptions,
    pub project: ProjectRuntimeOptions,
    pub metadata: PresetMetadata,
}

#[derive(Default)]
pub(crate) struct ProjectSettingsBuilder {
    printer: PrinterOptionsBuilder,
    process: ProcessOptionsBuilder,
    filament: FilamentOptionsBuilder,
    project: ProjectRuntimeOptionsBuilder,
    metadata: PresetMetadataBuilder,
    derived_support_style: bool,
    derived_is_infill_first: bool,
}

impl ProjectSettingsBuilder {
    // Creation defaults are not a loaded JSON file (Preset.cpp:1735-1743).
    pub(crate) fn from_creation_defaults(
        fields: std::collections::BTreeMap<String, crate::project::raw_settings::RawConfigValue>,
    ) -> Result<Self, String> {
        let mut builder = Self::default();
        for (key, value) in fields {
            builder
                .deserialize_known_value(&key, value)
                .map_err(|error| error.to_string())?;
        }
        Ok(builder)
    }

    pub(crate) fn deserialize_known_field<'de, A>(
        &mut self,
        key: &str,
        map: &mut A,
    ) -> Result<bool, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        if PrinterOptionsBuilder::is_known_field(key) {
            self.printer.deserialize_known_field(key, map)
        } else if ProcessOptionsBuilder::is_known_field(key) {
            self.process.deserialize_known_field(key, map)
        } else if FilamentOptionsBuilder::is_known_field(key) {
            self.filament.deserialize_known_field(key, map)
        } else if ProjectRuntimeOptionsBuilder::is_known_field(key) {
            self.project.deserialize_known_field(key, map)
        } else if PresetMetadataBuilder::is_known_field(key) {
            self.metadata.deserialize_known_field(key, map)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn deserialize_known_value<'de, D>(
        &mut self,
        key: &str,
        deserializer: D,
    ) -> Result<bool, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        if PrinterOptionsBuilder::is_known_field(key) {
            self.printer.deserialize_known_value(key, deserializer)
        } else if ProcessOptionsBuilder::is_known_field(key) {
            self.process.deserialize_known_value(key, deserializer)
        } else if FilamentOptionsBuilder::is_known_field(key) {
            self.filament.deserialize_known_value(key, deserializer)
        } else if ProjectRuntimeOptionsBuilder::is_known_field(key) {
            self.project.deserialize_known_value(key, deserializer)
        } else if PresetMetadataBuilder::is_known_field(key) {
            self.metadata.deserialize_known_value(key, deserializer)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn validate_known_value<'de, D>(key: &str, deserializer: D) -> Result<bool, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        if PrinterOptionsBuilder::is_known_field(key) {
            PrinterOptionsBuilder::validate_known_value(key, deserializer)
        } else if ProcessOptionsBuilder::is_known_field(key) {
            ProcessOptionsBuilder::validate_known_value(key, deserializer)
        } else if FilamentOptionsBuilder::is_known_field(key) {
            FilamentOptionsBuilder::validate_known_value(key, deserializer)
        } else if ProjectRuntimeOptionsBuilder::is_known_field(key) {
            ProjectRuntimeOptionsBuilder::validate_known_value(key, deserializer)
        } else if PresetMetadataBuilder::is_known_field(key) {
            PresetMetadataBuilder::validate_known_value(key, deserializer)
        } else {
            Ok(false)
        }
    }

    pub(crate) fn schedule_json_effect(&mut self, effect: JsonDerivedEffect) {
        match (effect.target, effect.value) {
            ("support_style", "tree_hybrid") => self.derived_support_style = true,
            ("is_infill_first", "true") => self.derived_is_infill_first = true,
            _ => unreachable!("unreviewed typed legacy JSON effect"),
        }
    }

    pub(crate) fn apply_thumbnail_composite<E>(&mut self) -> Result<(), E>
    where
        E: serde::de::Error,
    {
        self.printer
            .normalize_present_thumbnails()
            .map_err(|error| {
                E::custom(format_args!(
                    "invalid Orca option thumbnails: {}",
                    crate::thumbnail_error_string(error)
                ))
            })
    }

    pub(crate) fn into_profile_parts(
        mut self,
    ) -> (
        PrinterOptionsBuilder,
        ProcessOptionsBuilder,
        FilamentOptionsBuilder,
        ProjectRuntimeOptionsBuilder,
    ) {
        self.apply_json_effects();
        (self.printer, self.process, self.filament, self.project)
    }

    fn apply_json_effects(&mut self) {
        if self.derived_support_style {
            self.process.apply_derived_support_style();
        }
        if self.derived_is_infill_first {
            self.process.apply_derived_is_infill_first();
        }
    }

    /// Writes the options this builder holds over `target`.
    pub(crate) fn apply_present(mut self, target: &mut ProjectSettings) {
        self.apply_json_effects();
        self.printer.apply_present(&mut target.printer);
        self.process.apply_present(&mut target.process);
        self.filament.apply_present(&mut target.filament);
        self.project.apply_present(&mut target.project);
    }

    pub(crate) fn resolve(mut self) -> ProjectSettings {
        self.apply_json_effects();
        ProjectSettings {
            printer: self.printer.resolve(),
            process: self.process.resolve(),
            filament: self.filament.resolve(),
            project: self.project.resolve(),
            metadata: self.metadata.resolve(),
        }
    }
}
