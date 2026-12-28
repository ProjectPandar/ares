use std::collections::BTreeSet;

use super::super::super::{PackagePath, Project, ProjectArchive};
use super::preview_index;
use crate::SliceError;
use crate::project::export::deferred;
use quick_xml::{Reader, events::Event};

// Unsliced CLI export reuses loaded plate previews (OrcaSlicer.cpp:7877-7915,
// :8081, :8383-8405): admit them and the inert cut record through the shared
// saved-assets loader. The small companion is regenerated from the primary
// and plate_1.json is slice-result metadata the unsliced writer omits.
// Members the unsliced writer never produces are dropped instead of
// refused: unknown members the importer skips (`bbs_3mf.cpp:2133`) and
// the stale sliced-package members only a sliced export writes
// (`saved_assets::is_saved_sliced_member`). Recognized auxiliary members
// reach the shared loader, which validates their paths and source order;
// upstream re-emits them from the extracted directory (`bbs_3mf.cpp:9136-9193`).
pub(in crate::project::export) fn unsliced_admitted<'a>(
    additional: impl Iterator<Item = &'a PackagePath>,
) -> Result<Vec<PackagePath>, SliceError> {
    let mut admitted = Vec::new();
    for path in additional {
        let name = path.as_str();
        if super::is_saved_sliced_member(name, 1) {
            continue;
        }
        if crate::project::load::is_member(name)
            || preview_index(name).is_some()
            || name.eq_ignore_ascii_case(crate::project::cut_information::PATH)
            || name.eq_ignore_ascii_case("Metadata/custom_gcode_per_layer.xml")
            || super::is_regenerated_metadata(name)
            || name.starts_with("Auxiliaries/")
        {
            admitted.push(path.clone());
        } else if name.starts_with("Auxiliaries") || name.ends_with(".model") {
            return Err(deferred("additional saved archive members"));
        }
    }
    Ok(admitted)
}

/// Drop split members the exporter does not write
/// (`bbs_3mf.cpp:1867-1953,5171-5209,6685`): model objects are
/// instantiated only from root-model build items, following
/// components, and splits are written only for live objects, so a
/// `.model` member no build item reaches never reappears. The
/// loader keeps the files it traversed per object; the file of
/// every volume is already excluded from the additional set. The
/// previously admitted empty split for a fully shared object
/// (`bbs_3mf.cpp:7360-7362,7657-7659`) is kept: it is dropped when
/// an imported reuse explains it, even if a component references
/// it. Every other additional member keeps its existing treatment.
pub(in crate::project::export) fn drop_unreachable_splits(
    archive: &mut ProjectArchive<'_>,
    project: &Project,
    additional: Vec<PackagePath>,
) -> Result<Vec<PackagePath>, SliceError> {
    // An object with no volumes keeps its own empty split file as a
    // writer-produced member (`bbs_3mf.cpp:7360-7362`), not an imported
    // component target; its loader record must not keep the member in the
    // additional set where the unsliced gate refuses it.
    let reachable: BTreeSet<&str> = project
        .objects()
        .iter()
        .filter(|object| !object.volumes().is_empty())
        .flat_map(|object| object.component_model_files().iter().map(String::as_str))
        .collect();
    let mut admitted = Vec::with_capacity(additional.len());
    for path in additional {
        let name = path.as_str();
        let explained = name.starts_with("3D/Objects/")
            && name.ends_with(".model")
            && has_no_mesh(&archive.read_member(&path)?)
            && explains(project, name);
        let unreachable = name.ends_with(".model") && !reachable.contains(name);
        if !explained && !unreachable {
            admitted.push(path);
        }
    }
    Ok(admitted)
}

fn has_no_mesh(bytes: &[u8]) -> bool {
    let Ok(normalized) =
        crate::project::xml::normalize_xml(bytes, crate::project::xml::XmlRole::Model)
    else {
        return false;
    };
    let mut reader = Reader::from_reader(normalized.as_ref());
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
