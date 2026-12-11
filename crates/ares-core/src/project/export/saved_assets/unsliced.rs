use super::super::super::{PackagePath, Project, ProjectArchive};
use super::{PREVIEW_REFERENCES, SMALL_PREVIEW};
use crate::SliceError;
use crate::project::export::deferred;
use quick_xml::{Reader, events::Event};

// Unsliced CLI export reuses loaded plate previews (OrcaSlicer.cpp:7877-7915,
// :8081, :8383-8405): admit them and the inert cut record through the shared
// saved-assets loader. The small companion is regenerated from the primary
// and plate_1.json is slice-result metadata the unsliced writer omits.
pub(in crate::project::export) fn unsliced_admitted<'a>(
    additional: impl Iterator<Item = &'a PackagePath>,
) -> Result<Vec<PackagePath>, SliceError> {
    let mut admitted = Vec::new();
    for path in additional {
        let name = path.as_str();
        if name == SMALL_PREVIEW || name == "Metadata/plate_1.json" {
            continue;
        }
        if PREVIEW_REFERENCES.iter().any(|(_, entry)| *entry == name)
            || name == crate::project::cut_information::PATH
        {
            admitted.push(path.clone());
        } else {
            return Err(deferred("additional saved archive members"));
        }
    }
    Ok(admitted)
}

/// Drop the empty split member upstream writes for a fully shared object
/// (`bbs_3mf.cpp:7360-7362,7657-7659`): it is admitted only when the member
/// has no mesh definitions and an imported reuse in the project explains it.
/// Every other additional member keeps its existing treatment.
pub(in crate::project::export) fn drop_explained_empty_splits(
    archive: &mut ProjectArchive<'_>,
    project: &Project,
    additional: Vec<PackagePath>,
) -> Result<Vec<PackagePath>, SliceError> {
    let mut admitted = Vec::with_capacity(additional.len());
    for path in additional {
        let name = path.as_str();
        let explained = name.starts_with("3D/Objects/")
            && name.ends_with(".model")
            && has_no_mesh(&archive.read(&path)?)
            && explains(project, name);
        if !explained {
            admitted.push(path);
        }
    }
    Ok(admitted)
}

fn has_no_mesh(bytes: &[u8]) -> bool {
    let mut reader = Reader::from_reader(bytes);
    loop {
        match reader.read_event() {
            Ok(Event::Start(element) | Event::Empty(element)) => {
                if matches!(element.local_name().as_ref(), b"object" | b"mesh") {
                    return false;
                }
            }
            Ok(Event::Eof) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
}

fn explains(project: &Project, name: &str) -> bool {
    project.objects().iter().enumerate().any(|(index, object)| {
        // The empty member is the object's own split file
        // (`bbs_3mf.cpp:7360-7362`): `<name>_<backup id>.model`. A shared
        // object's UUID carries the `-71cb` suffix, which the importer does
        // not read as a backup id (`xml/model.rs:32`), so without a restored
        // id any numeric suffix for this object name matches.
        let stem = format!("3D/Objects/{}_", object.name());
        let suffix = name
            .strip_prefix(&stem)
            .and_then(|rest| rest.strip_suffix(".model"));
        let named = suffix.is_some_and(|suffix| {
            !suffix.is_empty()
                && suffix.bytes().all(|byte| byte.is_ascii_digit())
                && object
                    .backup_id
                    .is_none_or(|backup| backup.to_string() == suffix)
        });
        named
            && !object.volumes().is_empty()
            && object.volumes().iter().all(|volume| {
                volume.source_model_path() != name
                    && project.objects()[..index]
                        .iter()
                        .flat_map(|owner| owner.volumes())
                        .any(|owner| owner.mesh_sharing_key() == volume.mesh_sharing_key())
            })
    })
}
