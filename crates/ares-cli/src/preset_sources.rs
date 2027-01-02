//! Host half of PresetBundle.cpp:614–650, 654–688 source-manifest loading.
use crate::{args::DirectSliceArgs, failure::CliFailure};
use ares_core::{
    CliFilamentMaps, ConfigOverrides, LoadSettingsFile, SourceIdentity, VendorManifest,
};
use std::{fs, io, path::Path};

mod app_config;
mod log;
pub(crate) use log::log_preset_option_failure;
mod bundles;
mod cache;
mod export;
mod mtl;
mod resolve;
mod user;
mod vendor;
use cache::read_preset_source;
pub(super) use export::{
    ExportPresets, PresetReadContext, read_filament_files, read_setting_files,
    read_stl_preset_files,
};
pub(crate) use mtl::{resolve_obj_mtl, resolve_obj_mtl_logged};
pub(super) use resolve::{load, sources_for_slice};

pub(crate) struct ReadPresetFile {
    pub label: String,
    pub json: String,
    pub original_json: String,
    pub source_identity: Option<SourceIdentity>,
}

impl ReadPresetFile {
    pub(crate) fn as_load_settings_file(&self) -> LoadSettingsFile<'_> {
        LoadSettingsFile {
            label: &self.label,
            json: &self.json,
            source_identity: self.source_identity.as_ref(),
        }
    }
}

/// `OrcaSlicer.cpp:2226-2245`: a typed User file with a nonempty `inherits`
/// resolves against its JSON type's collection, which does not contain the
/// directory-loaded file when the types disagree.
pub(super) fn typed_user_inherited(json: &str) -> bool {
    let Ok(value) = ares_core::parse_preset_json(json) else {
        return false;
    };
    let user = value
        .get("from")
        .and_then(|value| value.as_str())
        .is_some_and(|from| matches!(from, "User" | "user"));
    let inherits = value
        .get("inherits")
        .and_then(|value| value.as_str())
        .is_some_and(|name| !name.is_empty());
    let explicit_type = value
        .get("type")
        .and_then(|value| value.as_str())
        .is_some_and(|kind| !kind.is_empty());
    user && inherits && explicit_type
}

pub(super) fn user_preset_not_found(
    #[cfg(target_os = "linux")] report: &std::path::Path,
    label: &str,
) -> crate::failure::CliFailure {
    crate::failure::CliFailure::config_file_error(
        #[cfg(target_os = "linux")]
        report,
        format!(
            "operator(): can not resolve preset {label}: Preset was not found in the loaded bundle\n"
        ),
    )
}

pub(crate) fn as_load_settings_files(files: &[ReadPresetFile]) -> Vec<LoadSettingsFile<'_>> {
    files
        .iter()
        .map(|file| LoadSettingsFile {
            label: &file.label,
            json: &file.original_json,
            source_identity: file.source_identity.as_ref(),
        })
        .collect()
}

pub(crate) fn has_named_machine(
    settings: &[ares_core::LoadSettingsFile<'_>],
    sources: &ares_core::LoadedPresetSources,
) -> bool {
    settings.iter().any(|file| {
        if file.json.is_empty() || file.config_type(sources).ok().as_deref() != Some("machine") {
            return false;
        }
        serde_json::from_str::<serde_json::Value>(file.json)
            .ok()
            .and_then(|value| value.get("name")?.as_str().map(str::to_owned))
            .is_some_and(|name| !name.is_empty())
    })
}

pub(super) fn take_cli_config_overrides(args: &mut DirectSliceArgs) -> io::Result<ConfigOverrides> {
    let print = args.print_overrides.clone();
    let flatten = |maps: Option<&Vec<crate::args::CliIntMap>>| {
        maps.map(|items| {
            items
                .iter()
                .flat_map(|item| item.values.iter().copied())
                .collect()
        })
    };
    let maps = CliFilamentMaps {
        extruders: flatten(args.filament_map.as_ref()),
        nozzles: flatten(args.filament_nozzle_map.as_ref()),
        volumes: flatten(args.filament_volume_map.as_ref()),
    };
    let invalid = |error| io::Error::new(io::ErrorKind::InvalidInput, error);
    let overrides = match args.selection {
        Some(plate) => ConfigOverrides::for_cli_filament_maps(plate != 0, maps),
        None => ConfigOverrides::for_cli_map_overlay(&maps).map_err(invalid)?,
    };
    let overrides = match args.nozzle_volume_type.as_ref() {
        Some(types) => {
            let joined = types
                .iter()
                .flat_map(|operand| operand.split_terminator(',').map(str::trim))
                .collect::<Vec<_>>()
                .join(",");
            overrides
                .with_cli_nozzle_volume_type(joined)
                .map_err(invalid)?
        }
        None => overrides,
    };
    // OrcaSlicer.cpp:1344-1350: the CLI defaults the filament switch flags
    // off unless they were given explicitly, on every route including
    // saved-project settings and 3MF export.
    let overrides = overrides
        .with_saved_switcher_flags_cleared()
        .map_err(invalid)?;
    Ok(overrides.with_cli_print_overrides(print))
}

pub(super) fn apply_default_filament(
    labels: &mut Option<Vec<String>>,
    enabled: bool,
    output: &Path,
) -> Result<(), CliFailure> {
    let Some(labels) = labels.as_deref_mut().filter(|_| enabled) else {
        return Ok(());
    };
    if !labels.iter().any(String::is_empty) {
        return Ok(());
    }
    let first = labels
        .iter()
        .find(|label| !label.is_empty())
        .ok_or_else(|| CliFailure::invalid_preset_file(output))?
        .clone();
    for label in labels.iter_mut().filter(|label| label.is_empty()) {
        label.clone_from(&first);
    }
    Ok(())
}

pub(crate) fn read_preset_list(value: Option<&str>) -> Result<Vec<ReadPresetFile>, CliFailure> {
    match value {
        Some(list) => {
            let labels = crate::split_native_list(list);
            read_preset_files(&labels)
        }
        None => Ok(Vec::new()),
    }
}

pub(super) fn borrow_preset_labels(labels: &[String]) -> Vec<&str> {
    labels.iter().map(String::as_str).collect()
}

fn source_identity(file: &fs::File) -> io::Result<SourceIdentity> {
    let mut bytes = Vec::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let metadata = file.metadata()?;
        bytes.extend_from_slice(&metadata.dev().to_le_bytes());
        bytes.extend_from_slice(&metadata.ino().to_le_bytes());
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle},
        };
        let mut information = std::mem::MaybeUninit::<BY_HANDLE_FILE_INFORMATION>::uninit();
        // SAFETY: the open File owns a live handle and the output allocation is writable.
        let success = unsafe {
            GetFileInformationByHandle(file.as_raw_handle() as HANDLE, information.as_mut_ptr())
        };
        if success == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a successful GetFileInformationByHandle initializes the output.
        let information = unsafe { information.assume_init() };
        bytes.extend_from_slice(&information.dwVolumeSerialNumber.to_le_bytes());
        let file_index =
            (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow);
        bytes.extend_from_slice(&file_index.to_le_bytes());
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = file;
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "preset source identity is unsupported on this host",
        ));
    }
    Ok(SourceIdentity::from_host_bytes(bytes.into_boxed_slice()))
}

fn read_file_with_identity(path: &Path) -> io::Result<(Vec<u8>, SourceIdentity)> {
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let identity = source_identity(&file)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok((bytes, identity))
}

/// Reads all vendor sub-path files referenced by `manifest` under `root/<id>/`.
pub(crate) fn read_vendor_files(
    root: &Path,
    manifest: &VendorManifest,
) -> io::Result<Vec<(String, Vec<u8>)>> {
    let vendor_dir = root.join(manifest.id());
    manifest
        .sub_paths()
        .map(|sub_path| {
            let bytes = fs::read(vendor_dir.join(sub_path))?;
            Ok((sub_path.to_owned(), bytes))
        })
        .collect()
}

/// Reads the referenced preset files, keeping the path for upstream error
/// text (`Loading setting file "x" failed: ...`, `OrcaSlicer.cpp:2021-2023`).
/// Empty labels stay empty (dropped list slots).
pub(super) fn read_preset_files(
    labels: &[impl AsRef<str>],
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    labels
        .iter()
        .map(|label| {
            let label = label.as_ref();
            ReadPresetFile::read(label).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("Loading setting file \"{label}\" failed: {error}"),
                )
                .into()
            })
        })
        .collect()
}
