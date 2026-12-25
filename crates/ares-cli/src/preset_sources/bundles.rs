use std::{fs, path::Path};

use ares_core::{LoadedPresetSources, ProfileKind, parse_bundle_metadata};

use super::user::load_user_directory;

const LOCAL_DIR: &str = "_local";
const SUBSCRIBED_DIR: &str = "_subscribed";
const BUNDLE_METADATA: &str = "bundle_metadata.json";

pub(super) fn load_user_bundles(
    user_root: &Path,
    sources: &mut LoadedPresetSources,
) -> Result<(), Box<dyn std::error::Error>> {
    for directory in [LOCAL_DIR, SUBSCRIBED_DIR] {
        let bundle_root = user_root.join(directory);
        if !bundle_root.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&bundle_root)? {
            let bundle = entry?.path();
            if !bundle.is_dir() {
                continue;
            }
            let Ok(bytes) = fs::read(bundle.join(BUNDLE_METADATA)) else {
                continue;
            };
            let Ok(metadata) = parse_bundle_metadata(&bytes) else {
                continue;
            };
            load_bundle(directory, &bundle, metadata.id(), sources)?;
        }
    }
    Ok(())
}

fn load_bundle(
    directory: &str,
    bundle: &Path,
    id: &str,
    sources: &mut LoadedPresetSources,
) -> Result<(), Box<dyn std::error::Error>> {
    let prefix = if id.is_empty() {
        String::new()
    } else {
        format!("{directory}/{id}/")
    };
    for (kind, subdir) in [
        (ProfileKind::Process, "process"),
        (ProfileKind::Filament, "filament"),
        (ProfileKind::Machine, "machine"),
    ] {
        let path = bundle.join(subdir);
        if path.is_dir() {
            load_user_directory(&path, kind, &prefix, sources)?;
        }
    }
    Ok(())
}
