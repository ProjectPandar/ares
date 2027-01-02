use std::{
    fs,
    path::{Path, PathBuf},
};

/// Resolves an OBJ `mtllib` entry: an existing path wins, otherwise the path is
/// relative to the OBJ directory (`Format/OBJ.cpp:51-79`).
fn mtl_path(obj_path: &Path, mtl_name: &str) -> PathBuf {
    let candidate = Path::new(mtl_name);
    if candidate.exists() {
        candidate.to_path_buf()
    } else {
        obj_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from(mtl_name), |parent| parent.join(mtl_name))
    }
}

pub(crate) fn resolve_obj_mtl(obj_path: &Path, mtl_name: &str) -> ares_core::MtlLookup {
    let path = mtl_path(obj_path, mtl_name);
    if !path.exists() {
        return ares_core::MtlLookup::Missing;
    }
    match fs::read(path) {
        Ok(bytes) => ares_core::MtlLookup::Readable(bytes),
        Err(_) => ares_core::MtlLookup::Unreadable,
    }
}

pub(crate) fn resolve_obj_mtl_logged(
    obj_path: &Path,
    mtl_name: &str,
    log: &mut crate::diagnostics::DiagnosticLog,
) -> ares_core::MtlLookup {
    let lookup = resolve_obj_mtl(obj_path, mtl_name);
    if matches!(lookup, ares_core::MtlLookup::Missing) {
        let path = mtl_path(obj_path, mtl_name);
        log.error(format_args!(
            "load_obj: failed to load mtl_path:{}",
            path.display()
        ));
    }
    lookup
}
