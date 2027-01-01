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
    let mut raw = ProjectSettingsRaw::default();
    raw.extend(super::super::super::project_refresh::default_preset_fields(
        record.kind,
    )?);
    let mut hooks = super::super::VendorChainHooks {
        before: |_: &ProfileDocument, _: &mut ProjectSettingsRaw| Ok(()),
        after: |_: &ProfileDocument, authored: &mut ProjectSettingsRaw, _: &ProjectSettingsRaw| {
            if record.kind == ProfileKind::Machine {
                super::super::super::project_refresh::preset::normalize_authored_thumbnails(
                    authored,
                )?;
            }
            Ok(())
        },
        complete_levels: true,
    };
    let layers = catalog.resolved_layers_with_scope(position)?;
    super::super::resolve_vendor_chain(&layers, record.kind, &mut raw, &mut hooks)?;
    let layer_docs: Vec<std::borrow::Cow<'_, ProfileDocument>> =
        layers.into_iter().map(|(_, layer)| layer).collect();
    document.preserve_default_thumbnails = keeps_default_thumbnails(record.kind, &layer_docs);
    document.fields = raw.into_entries();
    document.legacy_normalized = true;
    Ok(document)
}
