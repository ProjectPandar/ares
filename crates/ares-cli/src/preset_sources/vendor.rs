use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

use ares_core::{LoadedPresetSources, VendorManifest};

pub(super) fn exists(root: &Path, id: &str) -> bool {
    root.join(format!("{id}.json")).is_file() || root.join(format!("{id}.opc")).is_file()
}

pub(super) fn add_vendor(
    sources: &mut LoadedPresetSources,
    loaded: &mut BTreeSet<PathBuf>,
    root: &Path,
    id: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let json_path = root.join(format!("{id}.json"));
    if json_path.is_file() {
        if !loaded.insert(json_path.clone()) {
            return Ok(());
        }
        let manifest = VendorManifest::parse(id, &fs::read(json_path)?)?;
        let vendor_dir = root.join(id);
        let files = manifest
            .sub_paths()
            .map(|sub_path| {
                let (bytes, identity) = super::read_file_with_identity(&vendor_dir.join(sub_path))?;
                Ok::<_, io::Error>((sub_path.to_owned(), bytes, identity))
            })
            .collect::<Result<Vec<_>, _>>()?;
        sources.add_vendor_manifest(
            manifest,
            files.iter().map(|(sub_path, bytes, identity)| {
                (sub_path.as_str(), bytes.as_slice(), identity.clone())
            }),
        )?;
        return Ok(());
    }
    let opc_path = root.join(format!("{id}.opc"));
    if opc_path.is_file() {
        if !loaded.insert(opc_path.clone()) {
            return Ok(());
        }
        let (bytes, identity) = super::read_file_with_identity(&opc_path)?;
        let _ = sources.add_vendor_cache(id, &bytes, identity);
    }
    Ok(())
}
