use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use ares_core::{PresetCatalogHandle, VendorManifest};

use super::LIBRARY;

pub(super) fn select_paths(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.retain(|path| {
        matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("json" | "opc")
        )
    });
    paths.sort_by_key(|path| {
        (
            path.file_stem().map(|stem| stem.to_os_string()),
            path.extension() != Some(OsStr::new("json")),
            path.clone(),
        )
    });
    paths.dedup_by(|a, b| a.file_stem() == b.file_stem());
    // PresetBundle.cpp:3450–3474 installs the base bundle before dependent vendors.
    if let Some(index) = paths
        .iter()
        .position(|path| path.file_stem().is_some_and(|stem| stem == LIBRARY))
    {
        paths[..=index].rotate_right(1);
    }
    paths
}

pub(super) fn manifest_for_path(
    id: &str,
    path: &Path,
) -> io::Result<Option<(VendorManifest, Option<Vec<u8>>)>> {
    if path.extension().and_then(|ext| ext.to_str()) == Some("opc") {
        let bytes = fs::read(path)?;
        let manifest = VendorManifest::parse_cache(id, &bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        Ok(Some((manifest, Some(bytes))))
    } else {
        let bytes = fs::read(path)?;
        let manifest = VendorManifest::parse_optional(id, &bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        Ok(manifest.map(|manifest| (manifest, None)))
    }
}

pub(super) fn installed(root: &Path, id: &str) -> bool {
    root.join(format!("{id}.json")).is_file() || root.join(format!("{id}.opc")).is_file()
}

// PresetBundle.cpp:654–688,724–758 loads the optional base from the same
// root. A present but unreadable bundle leaves the embedded values intact.
pub(super) fn load_local_vendor(root: &Path, id: &str) -> io::Result<PresetCatalogHandle> {
    let mut catalog = PresetCatalogHandle::new();
    if id != LIBRARY && installed(root, LIBRARY) {
        load_local_vendor_file(&mut catalog, root, LIBRARY)?;
    }
    load_local_vendor_file(&mut catalog, root, id)?;
    Ok(catalog)
}

fn load_local_vendor_file(
    catalog: &mut PresetCatalogHandle,
    root: &Path,
    id: &str,
) -> io::Result<()> {
    let json = root.join(format!("{id}.json"));
    if json.is_file() {
        let bytes = fs::read(&json)?;
        let manifest = VendorManifest::parse(id, &bytes).map_err(io::Error::other)?;
        let files = crate::preset_sources::read_vendor_files(root, &manifest)?;
        catalog
            .add_vendor_manifest(
                manifest,
                files
                    .iter()
                    .map(|(sub_path, bytes)| (sub_path.as_str(), bytes.as_slice())),
            )
            .map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid vendor {id} profile JSON: {error}"),
                )
            })?;
        return Ok(());
    }
    let opc = root.join(format!("{id}.opc"));
    if opc.is_file() {
        let bytes = fs::read(&opc)?;
        catalog
            .add_vendor_cache(id, &bytes)
            .map_err(io::Error::other)?;
    }
    Ok(())
}

pub(super) fn add_lazy_manifest(
    catalog: &mut PresetCatalogHandle,
    root: &Path,
    manifest: VendorManifest,
) {
    let vendor_dir = root.join(manifest.id());
    let id = manifest.id().to_owned();
    catalog.add_lazy_vendor_manifest(manifest, move |sub_path| {
        fs::read(vendor_dir.join(sub_path))
            .map_err(|error| format!("cannot read vendor {id} profile ({sub_path}): {error}"))
    });
}
