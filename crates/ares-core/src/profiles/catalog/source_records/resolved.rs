use super::super::{Catalog, ProfileDocument, ProfileKind};
use super::{LoadedPresetSources, keeps_default_thumbnails};
use crate::{
    NativeRefreshFile, SliceError, SourceIdentity, project::raw_settings::ProjectSettingsRaw,
};

impl LoadedPresetSources {
    /// Resolves a typed explicit refresh file like `Preset::resolve_preset_config`
    /// (`OrcaSlicer.cpp:2121-2275`, `PresetBundle.cpp:556-650`): typed files
    /// without `inherits` keep their own values; inherited system files need a
    /// vendor-manifest binding, inherited user files a loaded user record.
    pub fn resolve_native_refresh_file(
        &self,
        direct: &NativeRefreshFile,
        identity: Option<&SourceIdentity>,
        source: &str,
    ) -> Result<NativeRefreshFile, SliceError> {
        if direct.inherits().is_empty() {
            return Ok(direct.clone());
        }
        let kind = direct.kind();
        let name = direct.name();
        let filament_id = direct.filament_id().to_owned();
        let resolved = if direct.from_system() {
            self.refresh_binding_position(kind, name, identity)
                .map(|position| {
                    binding_document(&self.catalog, position)
                        .and_then(|document| NativeRefreshFile::from_resolved_document(&document))
                })
                .transpose()?
        } else {
            self.loaded
                .iter()
                .find(|source| {
                    source.record.kind == kind
                        && source.record.document.name == name
                        && source.record.source_identity.as_ref() == identity
                })
                .map(|source| NativeRefreshFile::from_profile_document(&source.record.document))
                .transpose()?
        };
        match resolved {
            Some(file) => Ok(file.with_filament_id(filament_id)),
            None => Err(SliceError::PresetAdmission(crate::PresetAdmissionError {
                kind: match kind {
                    ProfileKind::Machine => "machine",
                    ProfileKind::Process => "process",
                    ProfileKind::Filament => "filament",
                }
                .to_owned(),
                source: source.to_owned(),
                reason: crate::PresetAdmissionReason::NotFound,
            })),
        }
    }

    fn refresh_binding_position(
        &self,
        kind: ProfileKind,
        name: &str,
        identity: Option<&SourceIdentity>,
    ) -> Option<usize> {
        let identity = identity?;
        self.bindings.iter().find_map(|(position, bound)| {
            let record = &self.catalog.records[*position];
            (*bound == *identity && record.kind == kind && record.document.name == name)
                .then_some(*position)
        })
    }
}

pub(super) fn binding_document(
    catalog: &Catalog,
    position: usize,
) -> Result<ProfileDocument, SliceError> {
    let record = &catalog.records[position];
    let mut document = record.document.clone();
    let layers = catalog.resolved_layers(position)?;
    document.preserve_default_thumbnails = keeps_default_thumbnails(record.kind, &layers);
    let mut raw = ProjectSettingsRaw::default();
    raw.extend(super::super::super::project_refresh::default_preset_fields(
        record.kind,
    )?);
    // PresetBundle.cpp:8424–8435 deserializes each vendor file before overlay.
    for layer in layers {
        let mut authored = ProjectSettingsRaw::default();
        authored.extend(layer.fields.clone());
        authored.handle_legacy();
        if record.kind == ProfileKind::Machine {
            // Each vendor JSON layer is loaded through DynamicPrintConfig::load_from_json
            // (`Config.cpp:1153`), whose handle_legacy_composite (`PrintConfig.cpp:10046-10069`)
            // reformats authored thumbnails. The default preset fields are not authored layers.
            super::super::super::project_refresh::preset::normalize_authored_thumbnails(
                &mut authored,
            )?;
        }
        if record.kind == ProfileKind::Filament {
            // PresetBundle.cpp:7839–7865: each authored filament layer replaces
            // nil vectors and extends defaults before the completed preset normalizes.
            super::super::super::preset_normalization::replace_nil_from_defaults(
                &mut authored,
                &raw,
            )?;
        }
        raw.extend_raw(&authored);
        if record.kind == ProfileKind::Filament {
            super::super::super::preset_normalization::extend_default_config_length(&mut raw)?;
        }
    }
    match record.kind {
        ProfileKind::Machine => {
            // PresetBundle.cpp:7839–7865 extends defaults, then normalizes the instantiated preset.
            super::super::super::preset_normalization::extend_default_config_length(&mut raw)?;
            super::super::super::preset_normalization::normalize_machine(&mut raw)?;
        }
        ProfileKind::Process => {
            super::super::super::preset_normalization::extend_default_config_length(&mut raw)?;
        }
        ProfileKind::Filament => {
            super::super::super::preset_normalization::normalize(&mut raw, ProfileKind::Filament)?;
        }
    }
    document.fields = raw.into_entries();
    document.legacy_normalized = true;
    Ok(document)
}
