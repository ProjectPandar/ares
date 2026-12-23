//! Host half of PresetBundle.cpp:614–650, 654–688 source-manifest loading.
use crate::{args::DirectSliceArgs, diagnostics::DiagnosticLog, failure::CliFailure};
use ares_core::{
    CliFilamentMaps, ConfigOverrides, LoadSettingsFile, LoadedPresetSources,
    PresetInheritanceSource, ProfileKind, SliceError, SourceIdentity, VendorManifest,
    preset_inheritance_source,
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

mod bundles;
mod export;
mod vendor;
pub(super) use export::{
    ExportPresets, read_filament_files, read_setting_files, read_stl_preset_files,
};

pub(crate) struct ReadPresetFile {
    pub label: String,
    pub json: String,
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

pub(crate) fn as_load_settings_files(files: &[ReadPresetFile]) -> Vec<LoadSettingsFile<'_>> {
    files
        .iter()
        .map(ReadPresetFile::as_load_settings_file)
        .collect()
}

pub(super) fn take_cli_config_overrides(args: &mut DirectSliceArgs) -> io::Result<ConfigOverrides> {
    let print = std::mem::take(&mut args.print_overrides);
    let maps = CliFilamentMaps {
        extruders: args.filament_map.take(),
        nozzles: args.filament_nozzle_map.take(),
        volumes: args.filament_volume_map.take(),
    };
    let invalid = |error| io::Error::new(io::ErrorKind::InvalidInput, error);
    let overrides = match args.selection {
        Some(plate) => ConfigOverrides::for_cli_filament_maps(plate != 0, maps),
        None => ConfigOverrides::for_cli_map_overlay(&maps).map_err(invalid)?,
    };
    let overrides = match args.nozzle_volume_type.take() {
        Some(types) => overrides
            .with_cli_nozzle_volume_type(types)
            .map_err(invalid)?,
        None => overrides,
    };
    // OrcaSlicer.cpp:1344-1350: a saved-project slice (--slice 0 or a
    // selected plate) runs with the filament switch flags off unless
    // they were given explicitly.
    let overrides = match args.selection {
        Some(_) => overrides
            .with_saved_switcher_flags_cleared()
            .map_err(invalid)?,
        None => overrides,
    };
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
        Some(list) => read_preset_files(&crate::split_native_list(list)),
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

fn read_preset_source(path: &Path) -> io::Result<(String, SourceIdentity)> {
    use std::io::Read;
    let mut file = fs::File::open(path)?;
    let identity = source_identity(&file)?;
    let mut json = String::new();
    file.read_to_string(&mut json)?;
    Ok((json, identity))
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

pub(super) fn load<'a>(
    datadir: Option<&Path>,
    files: impl Iterator<Item = LoadSettingsFile<'a>>,
) -> Result<LoadedPresetSources, Box<dyn std::error::Error>> {
    let mut sources = LoadedPresetSources::new();
    let mut users_loaded = false;
    let mut loaded = BTreeSet::new();
    for file in files {
        if file.json.is_empty() {
            continue;
        }
        let Ok(source) = preset_inheritance_source(file.json) else {
            continue;
        };
        match source {
            None => continue,
            Some(PresetInheritanceSource::User) => {
                if !users_loaded {
                    load_user_presets(datadir.unwrap_or(Path::new("")), file.label, &mut sources)?;
                    users_loaded = true;
                }
                continue;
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
            if id != library && vendor::exists(root, library) {
                vendor::add_vendor(&mut sources, &mut loaded, root, library)?;
            }
            // PresetBundle.cpp:618-647,689-722: a vendor manifest error is a
            // per-candidate failure in resolve_preset_config_type, not a
            // global load error.
            let _ = vendor::add_vendor(&mut sources, &mut loaded, root, id);
            break;
        }
    }
    Ok(sources)
}

fn load_user_presets(
    datadir: &Path,
    label: &str,
    sources: &mut LoadedPresetSources,
) -> Result<(), Box<dyn std::error::Error>> {
    let system = datadir.join("system");
    let paths = fs::read_dir(&system)
        .map_err(|error| export::directory_error(label, &system, error))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut stems = std::collections::BTreeMap::new();
    for path in paths {
        let ext = path.extension().and_then(|value| value.to_str());
        if !matches!(ext, Some("json" | "opc")) {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap()
            .to_owned();
        if ext == Some("json") || !stems.contains_key(&stem) {
            stems.insert(stem, ());
        }
    }
    let mut vendors: Vec<String> = stems.into_keys().collect();
    vendors.sort_by_key(|id| (id != "OrcaFilamentLibrary", id.clone()));
    let mut loaded = BTreeSet::new();
    for id in vendors {
        vendor::add_vendor(sources, &mut loaded, &system, &id)?;
    }
    let app_config = datadir.join("OrcaSlicer.conf");
    let user = if app_config.is_file() {
        let document = match serde_json::from_slice::<Value>(&fs::read(app_config)?) {
            Ok(document) => document,
            Err(error) => {
                eprintln!("Ignoring invalid app config during CLI preset resolution: {error}");
                Value::Null
            }
        };
        document
            .get("app")
            .and_then(|presets| presets.get("preset_folder"))
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .unwrap_or("default")
            .to_owned()
    } else {
        "default".to_owned()
    };
    // PresetBundle.cpp:1424 joins strings: without --datadir this is `/user`, not a relative path.
    let mut root = datadir.as_os_str().to_owned();
    root.push("/user");
    let root = PathBuf::from(root).join(user);
    bundles::load_user_bundles(&root, sources)?;
    for (kind, directory) in [
        (ProfileKind::Process, "process"),
        (ProfileKind::Filament, "filament"),
        (ProfileKind::Machine, "machine"),
    ] {
        let path = root.join(directory);
        if !path.is_dir() {
            continue;
        }
        load_user_directory(&path, kind, "", sources)?;
    }
    Ok(())
}

fn load_user_directory(
    directory: &Path,
    kind: ProfileKind,
    prefix: &str,
    sources: &mut LoadedPresetSources,
) -> Result<(), Box<dyn std::error::Error>> {
    let base = directory.join("base");
    if base.is_dir() {
        load_user_directory(&base, kind, prefix, sources)?;
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let Ok((json, identity)) = read_preset_source(&path) else {
            continue;
        };
        entries.push((
            format!("{prefix}{}", path.file_stem().unwrap().to_str().unwrap()),
            json,
            identity,
        ));
    }
    sources.add_user_directory(kind, &entries)?;
    Ok(())
}

/// Loads the collections, then checks the types in the order of the upstream file loops
/// (`OrcaSlicer.cpp:2233-2241,2430-2434`).
pub(super) fn sources_for_slice(
    datadir: Option<&Path>,
    (settings, filaments): (&[LoadSettingsFile<'_>], &[LoadSettingsFile<'_>]),
    log: Option<&mut DiagnosticLog>,
    output: &Path,
    #[cfg(target_os = "linux")] plate: u32,
) -> Result<LoadedPresetSources, CliFailure> {
    let slice_failure = |error| {
        crate::failure::slice_error_to_failure(
            error,
            output,
            #[cfg(target_os = "linux")]
            plate,
        )
    };
    let files = settings.iter().chain(filaments).copied();
    let sources = load(datadir, files.clone()).map_err(|error| match error.downcast() {
        Ok(error) => slice_failure(*error),
        Err(error) => CliFailure::config_file_error(
            #[cfg(target_os = "linux")]
            output,
            format!("{error}\n"),
        ),
    })?;
    for (index, file) in files.enumerate() {
        match file.config_type(&sources) {
            Err(error @ SliceError::PresetAdmission(_)) => return Err(slice_failure(error)),
            Ok(kind) if index >= settings.len() && kind != "filament" => {
                if let Some(log) = log {
                    log.unknown_config_type_in_filaments(&kind, file.label);
                }
                return Err(CliFailure::invalid_preset_file(output));
            }
            _ => {}
        }
    }
    Ok(sources)
}
