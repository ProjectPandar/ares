use super::super::{ProfileKind, catalog::Catalog};
use super::{NativeRefreshPresets, preset};
use crate::{SliceError, project::raw_settings::ProjectSettingsRaw};

#[derive(Clone, Copy)]
pub(super) enum PresetLookup<'a> {
    Catalog {
        catalog: &'a Catalog,
        skip_modified_gcodes: bool,
    },
    CatalogHandle {
        catalog: &'a crate::PresetCatalogHandle,
        skip_modified_gcodes: bool,
    },
    Native {
        presets: &'a NativeRefreshPresets,
        skip_modified_gcodes: bool,
    },
}

impl<'a> PresetLookup<'a> {
    /// Whether `--uptodate-settings` named the machine config this refresh applies:
    /// upstream runs its printable-size admission once per supplied config, against that
    /// file (OrcaSlicer.cpp:2540,2545,2563-2600), and a bare `--uptodate` supplies none.
    pub(super) fn supplied_machine(self) -> bool {
        matches!(self, Self::Native { presets, .. } if presets.supplied_machine)
    }

    pub(super) fn skip_modified_gcodes(self) -> bool {
        match self {
            Self::Catalog {
                skip_modified_gcodes,
                ..
            }
            | Self::CatalogHandle {
                skip_modified_gcodes,
                ..
            }
            | Self::Native {
                skip_modified_gcodes,
                ..
            } => skip_modified_gcodes,
        }
    }

    pub(super) fn native_file_name(self, kind: ProfileKind, slot: usize) -> Option<&'a str> {
        match self {
            Self::Native { presets, .. } => presets.file(kind, slot).map(|file| file.name()),
            Self::Catalog { .. } | Self::CatalogHandle { .. } => None,
        }
    }

    pub(super) fn filament_replaced(self, slot: usize) -> bool {
        match self {
            Self::Native { presets, .. } => presets.filament_replaced(slot),
            Self::Catalog { .. } | Self::CatalogHandle { .. } => false,
        }
    }

    pub(super) fn filament_id(self, slot: usize) -> Option<&'a str> {
        match self {
            Self::Native { presets, .. } => presets.filament_id(slot),
            Self::Catalog { .. } | Self::CatalogHandle { .. } => None,
        }
    }

    pub(super) fn has_partial_filament_replacement(self, count: usize) -> bool {
        match self {
            Self::Native { presets, .. } => presets.has_partial_filament_replacement(count),
            Self::Catalog { .. } | Self::CatalogHandle { .. } => false,
        }
    }

    pub(super) fn native_file(self, kind: ProfileKind, slot: usize) -> Option<ProjectSettingsRaw> {
        match self {
            Self::Native { presets, .. } => presets.file(kind, slot).map(|file| file.raw.clone()),
            Self::Catalog { .. } | Self::CatalogHandle { .. } => None,
        }
    }

    pub(super) fn system(
        self,
        kind: ProfileKind,
        name: &str,
        slot: usize,
    ) -> Result<Option<ProjectSettingsRaw>, SliceError> {
        match self {
            Self::Catalog { catalog, .. } => preset::system_config(catalog, kind, name),
            Self::CatalogHandle { catalog, .. } => catalog.system_config(kind, name),
            Self::Native { presets, .. } => {
                if let Some(file) = presets.file(kind, slot) {
                    return Ok(Some(file.raw.clone()));
                }
                match presets.system_catalog.as_ref() {
                    Some(handle) => handle.system_config(kind, name),
                    None => Ok(None),
                }
            }
        }
    }
}
