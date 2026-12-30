//! `Plater::export_stl`'s `get_save_file` name cleaning (`Plater.cpp:20322-20352`).
//! `get_export_file_path` suggested STL names (`Plater.cpp:10507-10553`) and
//! `ModelObject::get_export_filename` (`Model.cpp:2618-2636`).

use std::collections::BTreeSet;

use crate::{Project, ProjectObject};

use super::WindowStlTarget;
use super::selection::{self, Selection};

const MODEL_EXTENSIONS: &[&str] = &[
    ".gcode.3mf",
    ".zip.amf",
    ".stl",
    ".3mf",
    ".obj",
    ".step",
    ".stp",
    ".amf",
    ".xml",
    ".drc",
    ".ply",
    ".svg",
    ".oltp",
    ".gltf",
    ".glb",
    ".fbx",
    ".usd",
    ".usda",
    ".usdc",
    ".usdz",
    ".abc",
];

pub(super) fn cleaned_stem(name: &str) -> String {
    let mut base = name.to_owned();
    loop {
        base = base.trim_matches(|c| c == '.' || c == ' ').to_owned();
        let lower = base.to_ascii_lowercase();
        let Some(extension) = MODEL_EXTENSIONS
            .iter()
            .find(|extension| lower.ends_with(*extension))
        else {
            break;
        };
        base.truncate(base.len() - extension.len());
    }
    if base.is_empty() {
        "object".to_owned()
    } else {
        base
    }
}

/// Returns the name a successful native `store_stl`/`store_drc` creates in an
/// empty directory. A path separator makes `fopen` fail on the probe platform,
/// so no file exists and the name is skipped without occupying a collision slot.
pub(super) fn save_file_name_with_extension(
    name: &str,
    used: &mut BTreeSet<String>,
    extension: &str,
) -> Option<String> {
    let base = cleaned_stem(name);
    if base.contains('/') || base.contains('\0') {
        return None;
    }
    let mut candidate = format!("{base}.{extension}");
    let mut suffix = 1;
    while used.contains(&candidate) {
        candidate = format!("{base}({suffix}).{extension}");
        suffix += 1;
    }
    used.insert(candidate.clone());
    Some(candidate)
}

/// `Plater::priv::get_export_file_path(FT_STL)` (`Plater.cpp:10507-10553`)
/// through `get_export_file`'s `replace_extension("stl")`
/// (`Plater.cpp:10572-10578`), as the browser download filename.
pub(super) fn suggested_stl_name(
    project: &Project,
    project_filename: &str,
    targets: &[WindowStlTarget],
) -> String {
    let project_name = project_stem(project_filename);
    let object_idx = selection::single_selected_object(project, targets);
    let single_full = matches!(
        selection::classify(project, targets),
        Selection::SingleFullObject { .. }
    );
    let mut output = if object_idx.is_some_and(|index| index > 0) && single_full {
        object_export_filename(&project.objects()[object_idx.unwrap()], project_filename)
    } else {
        project_name.clone()
    };
    if output.is_empty() && project_name != "Untitled" {
        output = format!("{project_name}.3mf");
    }
    if output.is_empty() {
        if let Some(index) = object_idx {
            output = object_export_filename(&project.objects()[index], project_filename);
        }
        if output.is_empty() {
            output = first_printable_export_filename(project, project_filename);
        }
        if output.is_empty() && !project.objects().is_empty() {
            output = object_export_filename(&project.objects()[0], project_filename);
        }
        if output.is_empty() {
            output = "Untitled".to_owned();
        }
    }
    replace_extension(&output, "stl")
}

/// `Plater::priv::get_export_file_path(FT_DRC)` (`Plater.cpp:10507-10553`):
/// FT_DRC has no FT_STL single-object special case, so the project name (or
/// the generic selection/first-object fallback) wins; `get_export_file` then
/// replaces the extension with `.drc`.
pub(super) fn suggested_drc_name(
    project: &Project,
    project_filename: &str,
    targets: &[WindowStlTarget],
) -> String {
    let project_name = project_stem(project_filename);
    let object_idx = selection::single_selected_object(project, targets);
    let mut output = String::new();
    if output.is_empty() && project_name != "Untitled" {
        output = format!("{project_name}.3mf");
    }
    if output.is_empty() {
        if let Some(index) = object_idx {
            output = object_export_filename(&project.objects()[index], project_filename);
        }
        if output.is_empty() {
            output = first_printable_export_filename(project, project_filename);
        }
        if output.is_empty() && !project.objects().is_empty() {
            output = object_export_filename(&project.objects()[0], project_filename);
        }
        if output.is_empty() {
            output = "Untitled".to_owned();
        }
    }
    replace_extension(&output, "drc")
}

/// Native `m_project_name` after `load_files` is the opened path's stem
/// (`Plater.cpp:16749,19101,19124`); a fresh plater starts with `Untitled`.
fn project_stem(filename: &str) -> String {
    let name = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    if name.is_empty() {
        return "Untitled".to_owned();
    }
    let stem = match name.rfind('.') {
        Some(index) if index > 0 => &name[..index],
        _ => name,
    };
    if stem.is_empty() {
        "Untitled".to_owned()
    } else {
        stem.to_owned()
    }
}

/// `ModelObject::get_export_filename` (`Model.cpp:2618-2636`): `input_file`
/// is the loaded archive path, so its parent directory joined with `name`
/// reduces to the object name; an empty name keeps the archive path.
fn object_export_filename(object: &ProjectObject, project_filename: &str) -> String {
    if object.name().is_empty() {
        project_filename.to_owned()
    } else {
        object.name().to_owned()
    }
}

/// `Model::propose_export_file_name_and_path` (`Model.cpp:1080-1095`):
/// first object with a printable instance whose export filename is nonempty.
fn first_printable_export_filename(project: &Project, project_filename: &str) -> String {
    for object in project.objects() {
        if object
            .instances()
            .iter()
            .any(crate::ProjectInstance::printable)
        {
            let name = object_export_filename(object, project_filename);
            if !name.is_empty() {
                return name;
            }
        }
    }
    String::new()
}

/// `boost::filesystem::path::replace_extension` on the suggested path,
/// reduced to the filename the browser can save.
fn replace_extension(path: &str, extension: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let stem = match name.rfind('.') {
        Some(index) if index > 0 => &name[..index],
        _ => name,
    };
    format!("{stem}.{extension}")
}
