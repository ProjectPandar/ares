use super::super::super::{
    ArchiveLimits, PackagePath, ProjectArchive,
    model_settings::Metadata,
    model_xml::ModelDocument,
    relationships::{
        COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE, COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE,
        Relationships,
    },
    xml::{XmlRole, deserialize_xml},
};
use super::super::saved_assets::{self, SavedArchiveExtras};
use super::saved_part::saved_part;
use super::{MODEL, deferred, invalid, source_offsets};
use super::{Object, Part, SavedModel};
use crate::SliceError;

#[path = "saved/instances.rs"]
mod instances;

#[path = "saved/transform.rs"]
mod transform;

fn has_painted_triangles(model: &[u8]) -> Result<bool, SliceError> {
    use quick_xml::events::Event;

    let mut reader = quick_xml::Reader::from_reader(model);
    loop {
        let element = match reader
            .read_event()
            .map_err(|err| invalid(err.to_string()))?
        {
            Event::Start(element) | Event::Empty(element) => element,
            Event::Eof => return Ok(false),
            _ => continue,
        };
        if element.local_name().as_ref() != b"triangle" {
            continue;
        }
        // bbs_3mf.cpp:355–363: the writer does not preserve paint attributes.
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|err| invalid(err.to_string()))?;
            if attribute.key.local_name().as_ref().starts_with(b"paint_")
                && !attribute.value.is_empty()
            {
                return Ok(true);
            }
        }
    }
}
pub(crate) fn load_saved(input: &[u8], source_filename: &str) -> Result<SavedModel, SliceError> {
    let project = crate::load_project(input)?;
    from_saved_project(
        ProjectArchive::open(input, ArchiveLimits::PROJECT)?,
        &project,
        source_filename,
        false,
    )
}

pub(crate) fn from_saved_project(
    archive: ProjectArchive<'_>,
    project: &crate::Project,
    source_filename: &str,
    seed_unsliced_source_offsets: bool,
) -> Result<SavedModel, SliceError> {
    from_saved_project_with_extras(
        archive,
        project,
        source_filename,
        false,
        seed_unsliced_source_offsets,
    )
    .map(|(model, _)| model)
}

pub(in crate::project::export) fn from_saved_project_with_extras(
    mut archive: ProjectArchive<'_>,
    project: &crate::Project,
    source_filename: &str,
    full_cli_slice: bool,
    seed_unsliced_source_offsets: bool,
) -> Result<(SavedModel, SavedArchiveExtras), SliceError> {
    let full_bambu_cli_slice = full_cli_slice && project.documents().bbl_family_3mf;
    let offset_seeds = source_offsets::seeds(project, full_cli_slice, seed_unsliced_source_offsets);
    let paths: std::collections::BTreeSet<_> = project
        .objects()
        .iter()
        .flat_map(|object| object.volumes().iter().map(|part| part.source_model_path()))
        .collect();

    let additional = {
        let additional = archive.paths().filter(|path| {
            !paths.contains(path.as_str())
                && !matches!(
                    path.as_str(),
                    MODEL
                        | "3D/_rels/3dmodel.model.rels"
                        | "_rels/.rels"
                        | "[Content_Types].xml"
                        | "Metadata/project_settings.config"
                        | "Metadata/model_settings.config"
                        | "Metadata/slice_info.config"
                        | "Metadata/filament_sequence.json"
                        | "Metadata/layer_heights_profile.txt"
                        | "Metadata/brim_ear_points.txt"
                )
                && !(full_cli_slice && saved_assets::is_saved_sliced_member(path.as_str(), 1))
        });
        let additional: Vec<_> = additional.cloned().collect();
        // bbs_3mf.cpp:7360-7362,7657-7659: drop a fully shared object's empty
        // split member only when an imported reuse explains it.
        let additional =
            saved_assets::drop_explained_empty_splits(&mut archive, project, additional)?;
        if full_cli_slice {
            additional
        } else if !additional.is_empty() {
            return Err(deferred("additional saved archive members"));
        } else {
            Vec::new()
        }
    };
    let extras = if additional.is_empty() {
        SavedArchiveExtras::default()
    } else {
        saved_assets::load(&mut archive, project, additional)?
    };
    for path in paths {
        let bytes = archive.read(&PackagePath::entry(path.as_bytes())?)?;
        if has_painted_triangles(&bytes)? {
            return Err(deferred("painted saved mesh"));
        }
    }
    let model_bytes = archive.read(&PackagePath::entry(MODEL.as_bytes())?)?;
    let doc: ModelDocument = quick_xml::de::from_reader(model_bytes.as_slice())
        .map_err(|err| invalid(err.to_string()))?;
    let documents = project.documents();
    let settings = &documents.model_settings.objects;
    let objects = project
        .objects()
        .iter()
        .enumerate()
        .map(|(object_index, object)| {
            let instances = object.instances();
            if instances.is_empty() || (instances.len() > 1 && !full_cli_slice) {
                return Err(deferred("expected one saved instance per object"));
            }
            let settings = settings
                .iter()
                .find(|entry| entry.id == object.id())
                .ok_or_else(|| deferred("expected saved object settings"))?;
            let saved_instances = instances
                .iter()
                .map(|instance| {
                    instances::saved_instance(
                        instance,
                        (
                            object,
                            settings,
                            instances.len(),
                            full_cli_slice,
                            full_bambu_cli_slice,
                        ),
                    )
                })
                .collect::<Result<Vec<_>, SliceError>>()?;
            Ok(Object {
                name: object.name().to_owned(),
                backup_id: object.backup_id.filter(|_| documents.bbl_family_3mf),
                instances: saved_instances,
                // bbs_3mf.cpp:8328-8340 writes each object's own config keys.
                metadata: vec![Metadata {
                    key: "extruder".into(),
                    value: object
                        .region_overrides()
                        .extruder
                        .map_or(1, |selector| selector.0)
                        .to_string(),
                }],
                auto_drop: true,
                parts: object
                    .volumes()
                    .iter()
                    .enumerate()
                    .map(|(volume_index, volume)| {
                        let mut part = saved_part(
                            volume,
                            &settings.parts,
                            full_cli_slice,
                            offset_seeds.contains(&volume.id()),
                        )?;
                        project_source_provenance(
                            &mut part,
                            source_filename,
                            object_index,
                            volume_index,
                        );
                        Ok(part)
                    })
                    .collect::<Result<_, SliceError>>()?,
            })
        })
        .collect::<Result<_, SliceError>>()?;
    let mut thumbnails: Vec<Metadata> = doc
        .metadata
        .iter()
        .filter(|m| m.name.starts_with("Thumbnail_"))
        .map(|m| Metadata {
            key: m.name.clone(),
            value: m.value.clone(),
        })
        .collect();
    cover_thumbnails(&mut archive, &mut thumbnails)?;
    Ok((
        SavedModel {
            objects,
            orca_version: doc
                .metadata
                .iter()
                .rev()
                .find(|m| m.name == "OrcaSlicer")
                .map(|m| m.value.clone()),
            thumbnails,
        },
        extras,
    ))
}

/// bbs_3mf.cpp:5160-5165,1967-1970: the root relationships' last cover
/// thumbnails fill the absent `Thumbnail_*` model metadata items.
fn cover_thumbnails(
    archive: &mut ProjectArchive<'_>,
    thumbnails: &mut Vec<Metadata>,
) -> Result<(), SliceError> {
    let path = PackagePath::entry(b"_rels/.rels")?;
    if !archive.paths().any(|candidate| candidate == &path) {
        return Ok(());
    }
    let bytes = archive.read(&path)?;
    let relationships: Relationships = deserialize_xml(&bytes, XmlRole::Relationships)?;
    for (key, kind) in [
        ("Thumbnail_Middle", COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE),
        ("Thumbnail_Small", COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE),
    ] {
        if thumbnails.iter().any(|item| item.key == key) {
            continue;
        }
        if let Some(cover) = relationships
            .relationships
            .iter()
            .rfind(|relationship| relationship.relationship_type == kind)
            && !cover.target.is_empty()
        {
            thumbnails.push(Metadata {
                key: key.to_owned(),
                value: cover.target.clone(),
            });
        }
    }
    Ok(())
}

fn project_source_provenance(
    part: &mut Part,
    filename: &str,
    object_index: usize,
    volume_index: usize,
) {
    if part.volume_type != crate::ProjectVolumeType::ModelPart {
        return;
    }
    // bbs_3mf.cpp:2360–2374 fills only unset indices on fallback.
    if part.source_file.is_empty() {
        part.source_file = filename.to_owned();
        if part.source_object == -1 {
            part.source_object = object_index as i32;
        }
        if part.source_volume == -1 {
            part.source_volume = volume_index as i32;
        }
    } else {
        part.strip_source_directory();
    }
}
