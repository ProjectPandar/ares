//! Per-file preset collection resolution (`OrcaSlicer.cpp:2233-2241,2430-2434`),
//! so each file resolves before its substitution warnings are emitted (`:2263`).

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use ares_core::{
    LoadSettingsFile, LoadedPresetSources, PresetInheritanceSource, SliceError,
    preset_inheritance_source,
};

use super::{user, vendor};
use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

pub(crate) struct PresetResolver<'a> {
    datadir: Option<&'a Path>,
    sources: LoadedPresetSources,
    users_loaded: bool,
    bundle_loaded: bool,
    loaded: BTreeSet<PathBuf>,
    #[cfg(target_os = "linux")]
    plate: u32,
}

impl<'a> PresetResolver<'a> {
    pub(crate) fn new(datadir: Option<&'a Path>) -> Self {
        Self {
            datadir,
            sources: LoadedPresetSources::new(),
            users_loaded: false,
            bundle_loaded: false,
            loaded: BTreeSet::new(),
            #[cfg(target_os = "linux")]
            plate: 0,
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn with_plate(mut self, plate: u32) -> Self {
        self.plate = plate;
        self
    }

    pub(crate) fn into_sources(self) -> LoadedPresetSources {
        self.sources
    }

    pub(crate) fn take_sources(&mut self) -> LoadedPresetSources {
        std::mem::take(&mut self.sources)
    }

    pub(crate) fn resolve_file(
        &mut self,
        file: LoadSettingsFile<'_>,
        output: &Path,
    ) -> Result<Option<String>, CliFailure> {
        #[cfg(target_os = "linux")]
        let plate = self.plate;
        let slice_failure = |error| {
            crate::failure::slice_error_to_failure(
                error,
                output,
                #[cfg(target_os = "linux")]
                plate,
            )
        };
        self.load_file(file)
            .map_err(|error| match error.downcast() {
                Ok(error) => slice_failure(*error),
                Err(error) => CliFailure::config_file_error(
                    #[cfg(target_os = "linux")]
                    output,
                    format!("{error}\n"),
                ),
            })?;
        if file.json.is_empty() {
            return Ok(None);
        }
        match file.config_type(&self.sources) {
            Err(
                error @ (SliceError::PresetAdmission(_)
                | SliceError::UnsupportedPresetSource { .. }),
            ) => Err(slice_failure(error)),
            Ok(kind) => Ok(Some(kind)),
            Err(_) => Ok(None),
        }
    }

    fn load_file(&mut self, file: LoadSettingsFile<'_>) -> Result<(), Box<dyn std::error::Error>> {
        if file.json.is_empty() {
            return Ok(());
        }
        if !self.bundle_loaded {
            self.bundle_loaded = true;
            if let Some(datadir) = self.datadir {
                load_bundle_model_ids(datadir, &mut self.sources);
            }
        }
        let Ok(mut source) = preset_inheritance_source(file.json) else {
            return Ok(());
        };
        if matches!(source, Some(PresetInheritanceSource::User))
            && inside_vendor_bundle(file.label)?
        {
            source = Some(PresetInheritanceSource::System);
        }
        match source {
            None => return Ok(()),
            Some(PresetInheritanceSource::User) => {
                if !self.users_loaded {
                    user::load_user_presets(
                        self.datadir.unwrap_or(Path::new("")),
                        file.label,
                        &mut self.sources,
                    )?;
                    self.users_loaded = true;
                }
                return Ok(());
            }
            Some(PresetInheritanceSource::System) => {}
        }
        let mut source = PathBuf::new();
        for component in std::path::absolute(file.label)?.components() {
            match component {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    source.pop();
                }
                component => source.push(component),
            }
        }
        for vendor_dir in source.parent().into_iter().flat_map(Path::ancestors) {
            let Some(id) = vendor_dir.file_name().and_then(|id| id.to_str()) else {
                continue;
            };
            let Some(root) = vendor_dir.parent() else {
                continue;
            };
            if !vendor::exists(root, id) {
                continue;
            }
            let library = "OrcaFilamentLibrary";
            let typed_inherits = vendor::has_type_and_inherits(file.json);
            if id != library && vendor::exists(root, library) {
                load_system_vendor(
                    &mut self.sources,
                    &mut self.loaded,
                    root,
                    library,
                    (
                        typed_inherits,
                        file.label,
                        "OrcaFilamentLibrary contains invalid presets",
                    ),
                )?;
            }
            load_system_vendor(
                &mut self.sources,
                &mut self.loaded,
                root,
                id,
                (
                    typed_inherits,
                    file.label,
                    "Vendor bundle contains invalid presets",
                ),
            )?;
            if let Some(identity) = file.source_identity {
                self.sources.mark_source_manifest(identity);
            }
            break;
        }
        Ok(())
    }
}

fn inside_vendor_bundle(label: &str) -> std::io::Result<bool> {
    let source = std::path::absolute(label)?;
    for vendor_dir in source.parent().into_iter().flat_map(Path::ancestors) {
        let Some(id) = vendor_dir.file_name().and_then(|id| id.to_str()) else {
            continue;
        };
        let Some(root) = vendor_dir.parent() else {
            continue;
        };
        if vendor::exists(root, id) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn load_bundle_model_ids(datadir: &Path, sources: &mut LoadedPresetSources) {
    let system = datadir.join("system");
    let Ok(entries) = std::fs::read_dir(&system) else {
        return;
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut model_ids = Vec::new();
    for path in paths {
        let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };
        let Some(list) = manifest
            .get("machine_model_list")
            .and_then(serde_json::Value::as_array)
        else {
            continue;
        };
        let vendor_dir = system.join(id);
        for model in list {
            let Some(sub_path) = model.get("sub_path").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(vendor_dir.join(sub_path)) else {
                continue;
            };
            let Ok(model) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
                continue;
            };
            let (Some(name), Some(model_id)) = (
                model.get("name").and_then(serde_json::Value::as_str),
                model.get("model_id").and_then(serde_json::Value::as_str),
            ) else {
                continue;
            };
            model_ids.push((name.to_owned(), model_id.to_owned()));
        }
    }
    sources.set_bundle_model_ids(model_ids);
}

fn load_system_vendor(
    sources: &mut LoadedPresetSources,
    loaded: &mut BTreeSet<PathBuf>,
    root: &Path,
    id: &str,
    (typed_inherits, label, invalid_message): (bool, &str, &str),
) -> Result<(), Box<dyn std::error::Error>> {
    match vendor::add_vendor(sources, loaded, root, id) {
        Ok(errors) if errors != 0 && typed_inherits => {
            Err(Box::new(vendor::system_message(invalid_message, label)))
        }
        Err(error) if typed_inherits => Err(Box::new(vendor::system_failure(error, label))),
        _ => Ok(()),
    }
}

pub(crate) fn load<'a>(
    datadir: Option<&Path>,
    files: impl Iterator<Item = LoadSettingsFile<'a>>,
) -> Result<LoadedPresetSources, Box<dyn std::error::Error>> {
    let mut resolver = PresetResolver::new(datadir);
    for file in files {
        resolver.load_file(file)?;
    }
    Ok(resolver.into_sources())
}

/// Loads the collections, then checks the types in the order of the upstream file loops
/// (`OrcaSlicer.cpp:2233-2241,2430-2434`).
pub(crate) fn sources_for_slice(
    datadir: Option<&Path>,
    (settings, filaments): (&[LoadSettingsFile<'_>], &[LoadSettingsFile<'_>]),
    log: Option<&mut DiagnosticLog>,
    output: &Path,
    #[cfg(target_os = "linux")] plate: u32,
) -> Result<LoadedPresetSources, CliFailure> {
    let mut resolver = PresetResolver::new(datadir);
    #[cfg(target_os = "linux")]
    {
        resolver = resolver.with_plate(plate);
    }
    let mut log = log;
    for (index, file) in settings.iter().chain(filaments).copied().enumerate() {
        let kind = resolver.resolve_file(file, output)?;
        if index >= settings.len()
            && let Some(kind) = kind
            && kind != "filament"
        {
            if super::typed_user_inherited(file.json) {
                return Err(super::user_preset_not_found(
                    #[cfg(target_os = "linux")]
                    output,
                    file.label,
                ));
            }
            if let Some(log) = log.as_deref_mut() {
                log.unknown_config_type_in_filaments(&kind, file.label);
            }
            return Err(CliFailure::invalid_preset_file(output));
        }
    }
    Ok(resolver.into_sources())
}
