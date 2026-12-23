use super::{super::store::kind_name, LoadedPresetSources, Scope};
use crate::{PresetAdmissionReason, ProfileKind, SourceIdentity};

impl LoadedPresetSources {
    /// `PresetBundle.cpp:689-722` (`resolve_preset_config_type`): the only collection that
    /// loaded this file names its type.
    pub(in crate::profiles) fn file_kind(
        &self,
        system: bool,
        identity: &SourceIdentity,
    ) -> Result<&'static str, PresetAdmissionReason> {
        let mut resolved = None;
        // PresetBundle.hpp:704-708 (`types_list`).
        for kind in [
            ProfileKind::Machine,
            ProfileKind::Process,
            ProfileKind::Filament,
        ] {
            let loaded = self.loaded.iter().filter(|source| {
                source.record.kind == kind
                    && matches!(source.record.scope, Scope::Vendor(_)) == system
                    && source.record.source_identity.as_ref() == Some(identity)
            });
            let vendor = self.bindings.iter().filter(|(position, bound)| {
                system && self.catalog.records[*position].kind == kind && bound == identity
            });
            match loaded.count() + vendor.count() {
                0 => {}
                1 if resolved.is_none() => resolved = Some(kind),
                1 => return Err(PresetAdmissionReason::TypeAmbiguous),
                _ => return Err(PresetAdmissionReason::Ambiguous),
            }
        }
        resolved
            .map(kind_name)
            .ok_or(PresetAdmissionReason::TypeUnresolved)
    }
}
