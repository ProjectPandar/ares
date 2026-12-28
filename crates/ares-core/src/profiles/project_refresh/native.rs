use crate::{
    PresetCatalogHandle, ProfileKind, ProjectSettings, SliceError,
    profiles::catalog::ProfileDocument,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// A flattened Native refresh file. Unlike a resolved catalog record, an
/// absent option in this file is not a supplied collection default.
#[derive(Clone)]
pub struct NativeRefreshFile {
    kind: ProfileKind,
    name: String,
    filament_id: String,
    inherits: String,
    from_system: bool,
    pub(super) raw: ProjectSettingsRaw,
}

impl NativeRefreshFile {
    pub(in crate::profiles) fn from_profile_document(
        document: &ProfileDocument,
    ) -> Result<Self, SliceError> {
        let bytes = serde_json::to_vec(&document.values())
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        Self::from_json(&bytes)
    }

    pub(in crate::profiles) fn from_resolved_document(
        document: &ProfileDocument,
    ) -> Result<Self, SliceError> {
        let bytes = serde_json::to_vec(&document.values())
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        Self::from_json_inner(&bytes, false)
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, SliceError> {
        Self::from_json_inner(bytes, true)
    }

    fn from_json_inner(bytes: &[u8], normalize_thumbnails: bool) -> Result<Self, SliceError> {
        let bytes = crate::profiles::without_utf8_bom(bytes);
        let mut raw: ProjectSettingsRaw = serde_json::from_slice(bytes)
            .map_err(|error| SliceError::InvalidInput(format!("invalid preset file: {error}")))?;
        let text = |key| match raw.get(key) {
            Some(RawConfigValue::Text(text)) => text.as_str(),
            _ => "",
        };
        let kind = ProfileKind::parse(text("type"))?;
        let name = text("name").to_owned();
        let filament_id = text("filament_id").to_owned();
        let inherits = text("inherits").to_owned();
        let from_system = text("from") == "system";
        if name.is_empty() || !matches!(text("from"), "system" | "User" | "user") {
            return Err(SliceError::InvalidInput(
                "invalid preset name or source".into(),
            ));
        }
        raw.handle_legacy();
        // Config.cpp:941-1065 loads every PrintConfigDef option from a preset JSON file.
        let mut options = ProjectSettingsRaw::default();
        options.extend(
            raw.entries()
                .filter(|(key, _)| crate::option_definition(key).is_some())
                .map(|(key, value)| (key.clone(), value.clone())),
        );
        options
            .normalize_wire_vector_shapes()
            .map_err(SliceError::InvalidInput)?;
        if kind == ProfileKind::Machine && normalize_thumbnails {
            super::preset::normalize_authored_thumbnails(&mut options)?;
        }
        Ok(Self {
            kind,
            name,
            filament_id,
            inherits,
            from_system,
            raw: options,
        })
    }

    pub fn kind(&self) -> ProfileKind {
        self.kind
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn filament_id(&self) -> &str {
        &self.filament_id
    }

    pub fn inherits(&self) -> &str {
        &self.inherits
    }

    pub fn from_system(&self) -> bool {
        self.from_system
    }

    pub fn with_filament_id(mut self, filament_id: String) -> Self {
        self.filament_id = filament_id;
        self
    }

    pub(crate) fn upward_machines(&self) -> Vec<String> {
        super::preset::strings(&self.raw, "upward_compatible_machine")
    }
}

/// Native resource/file lookup results, in project filament slot order.
#[derive(Default)]
pub struct NativeRefreshPresets {
    pub machine: Option<NativeRefreshFile>,
    /// Set when `--uptodate-settings` named the machine config above: upstream keys its
    /// printable-size admission on a supplied config (OrcaSlicer.cpp:2540,2545,2563-2600).
    pub supplied_machine: bool,
    pub process: Option<NativeRefreshFile>,
    pub filaments: Vec<Option<NativeRefreshFile>>,
    /// Explicit `--load-filaments` slots are skipped by retained refresh.
    pub replaced_filaments: Vec<bool>,
    /// Direct `filament_id` from explicit `--uptodate-filaments` files.
    pub filament_ids: Vec<Option<String>>,
    pub system_catalog: Option<PresetCatalogHandle>,
}

impl NativeRefreshPresets {
    pub(super) fn file(&self, kind: ProfileKind, slot: usize) -> Option<&NativeRefreshFile> {
        match kind {
            ProfileKind::Machine => self.machine.as_ref(),
            ProfileKind::Process => self.process.as_ref(),
            ProfileKind::Filament => self.filaments.get(slot).and_then(Option::as_ref),
        }
    }

    pub(super) fn filament_replaced(&self, slot: usize) -> bool {
        self.replaced_filaments.get(slot).copied().unwrap_or(false)
    }

    pub(super) fn filament_id(&self, slot: usize) -> Option<&str> {
        self.filament_ids.get(slot).and_then(Option::as_deref)
    }

    pub(crate) fn has_partial_filament_replacement(&self, count: usize) -> bool {
        let replaced = self
            .replaced_filaments
            .iter()
            .take(count)
            .filter(|replaced| **replaced)
            .count();
        replaced != 0 && replaced < count
    }

    /// Mirrors the loaded-config option check in `compute_variant_index`
    /// (`OrcaSlicer.cpp:3056-3064`). Missing configs report both options absent.
    pub fn missing_variant_config(&self) -> (bool, bool) {
        let missing = |file: Option<&NativeRefreshFile>, variant: &str, id: &str| {
            file.is_none_or(|file| !file.raw.contains_key(variant) || !file.raw.contains_key(id))
        };
        (
            missing(
                self.machine.as_ref(),
                "printer_extruder_variant",
                "printer_extruder_id",
            ),
            missing(
                self.process.as_ref(),
                "print_extruder_variant",
                "print_extruder_id",
            ),
        )
    }
}

#[derive(Clone, Copy)]
pub(super) struct LoadedFilaments<'a> {
    pub(super) saved: &'a ProjectSettingsRaw,
    pub(super) settings: &'a ProjectSettings,
    explicit: &'a [ProjectSettingsRaw],
    indices: &'a [usize],
}

impl<'a> LoadedFilaments<'a> {
    fn explicit_at(self, slot: usize) -> Option<&'a ProjectSettingsRaw> {
        let index = if self.indices.is_empty() {
            slot
        } else {
            self.indices.binary_search(&slot).ok()?
        };
        self.explicit.get(index)
    }

    pub(super) fn apply_devices(
        self,
        result: &mut ProjectSettingsRaw,
        retained: &[Option<ProjectSettingsRaw>],
    ) -> Result<(), SliceError> {
        let configs = retained
            .iter()
            .enumerate()
            .map(|(slot, raw)| raw.as_ref().or_else(|| self.explicit_at(slot)));
        // OrcaSlicer.cpp:3815–3823: rebuild device vectors only when all slots resolve.
        if configs.clone().all(|config| config.is_some()) {
            super::set_filament_dev_options(result, configs, None)?;
        }
        Ok(())
    }
}

impl super::ProjectPresetRefresh<'_> {
    pub(crate) fn with_cli_uptodate(mut self, uptodate: bool) -> Self {
        self.policy = super::ProjectPresetPolicy::Cli { uptodate };
        self
    }

    pub(crate) fn refresh_after_filament_overlay(
        self,
        raw: ProjectSettingsRaw,
        saved: &ProjectSettingsRaw,
        settings: &ProjectSettings,
        (count, indices, explicit): (usize, &[usize], &[ProjectSettingsRaw]),
    ) -> Result<ProjectSettingsRaw, SliceError> {
        let lookup = self.lookup();
        if !lookup.has_partial_filament_replacement(count) {
            return Ok(raw);
        }
        let loaded = LoadedFilaments {
            saved,
            settings,
            explicit,
            indices,
        };
        let uptodate = matches!(
            self.policy,
            super::ProjectPresetPolicy::Cli { uptodate: true }
        );
        super::preset::refresh(
            lookup,
            &raw,
            uptodate,
            super::preset::RefreshScope::Filaments(Some(loaded)),
            (false, false),
        )
        .map(|(raw, _)| raw)
    }
}
