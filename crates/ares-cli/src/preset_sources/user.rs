//! Host half of `PresetBundle.cpp:890-910, 3440-3495`: loading system vendors
//! and user preset directories for user-preset inheritance resolution.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use ares_core::{LoadedPresetSources, ProfileKind};

use super::{app_config, bundles, export, read_preset_source, vendor};

pub(super) fn load_user_presets(
    datadir: &Path,
    label: &str,
    sources: &mut LoadedPresetSources,
) -> Result<(), Box<dyn std::error::Error>> {
    let system = datadir.join("system");
    let paths = fs::read_dir(&system)
        .map_err(|error| export::directory_error(label, &system, error))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut stems = BTreeMap::new();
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
    let mut bundle = LoadedPresetSources::new();
    let mut loaded = BTreeSet::new();
    let mut cumulative_errors = String::new();
    let mut error_count = 0usize;
    for id in vendors {
        match vendor::add_vendor(&mut bundle, &mut loaded, &system, &id) {
            Ok(count) => error_count += count,
            Err(error) if error.escapes => {
                return Err(Box::new(vendor::escaping_failure(error, label)));
            }
            Err(error) => {
                cumulative_errors.push_str(&error.formatted());
                cumulative_errors.push('\n');
            }
        }
    }
    if !cumulative_errors.is_empty() {
        return Err(Box::new(vendor::cumulative_failure(
            &cumulative_errors,
            label,
        )));
    }
    if error_count != 0 {
        return Err(Box::new(vendor::error_count_failure(error_count, label)));
    }
    let user = app_config::preset_folder(datadir)?;
    // PresetBundle.cpp:1424 joins strings: without --datadir this is `/user`, not a relative path.
    let mut root = datadir.as_os_str().to_owned();
    root.push("/user");
    let root = PathBuf::from(root).join(user);
    bundles::load_user_bundles(&root, &mut bundle)?;
    for (kind, directory) in [
        (ProfileKind::Process, "process"),
        (ProfileKind::Filament, "filament"),
        (ProfileKind::Machine, "machine"),
    ] {
        let path = root.join(directory);
        if !path.is_dir() {
            continue;
        }
        load_user_directory(&path, kind, "", &mut bundle)?;
    }
    sources.extend_loaded(bundle);
    Ok(())
}

pub(super) fn load_user_directory(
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
