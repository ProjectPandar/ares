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

#[path = "saved_inspection.rs"]
mod inspection;
#[path = "saved/instances.rs"]
mod instances;
use inspection::has_painted_triangles;

#[path = "saved/transform.rs"]
mod transform;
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
    archive: ProjectArchive<'_>,
    project: &crate::Project,
    source_filename: &str,
    full_cli_slice: bool,
    seed_unsliced_source_offsets: bool,
) -> Result<(SavedModel, SavedArchiveExtras), SliceError> {
    from_saved_selection(
        archive,
        (project, project),
        source_filename,
        full_cli_slice,
        seed_unsliced_source_offsets,
    )
}

pub(in crate::project::export) fn from_saved_selection(
    mut archive: ProjectArchive<'_>,
    (full_project, project): (&crate::Project, &crate::Project),
    source_filename: &str,
    full_cli_slice: bool,
    seed_unsliced_source_offsets: bool,
) -> Result<(SavedModel, SavedArchiveExtras), SliceError> {
    let offset_seeds = source_offsets::seeds(project, full_cli_slice, seed_unsliced_source_offsets);
    let paths: std::collections::BTreeSet<_> = full_project
        .objects()
        .iter()
        .flat_map(|object| object.volumes().iter().map(|part| part.source_model_path()))
        .collect();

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
            // Regenerated from loaded ranges on the sliced route
            // (`bbs_3mf.cpp:7994-8048`); other routes keep refusing it
            // as an additional member via `saved_assets::load`.
            && !(full_cli_slice && path.as_str() == "Metadata/layer_config_ranges.xml")
    });
    let additional: Vec<_> = additional.cloned().collect();
    // bbs_3mf.cpp:7360-7362,7657-7659: drop a fully shared object's empty
    // split member only when an imported reuse explains it.
    let additional =
        saved_assets::drop_explained_empty_splits(&mut archive, full_project, additional)?;
    let additional = if full_cli_slice {
        additional
    } else {
        saved_assets::unsliced_admitted(additional.iter())?
    };

    let extras = if additional.is_empty() {
        SavedArchiveExtras::default()
    } else {
        saved_assets::load(&mut archive, full_project, additional)?
    };
    for path in paths {
        let bytes = archive.read(&PackagePath::entry(path.as_bytes())?)?;
        if has_painted_triangles(&bytes, full_cli_slice)? {
            return Err(deferred("painted saved mesh"));
        }
    }
    let model_bytes = archive.read(&PackagePath::entry(MODEL.as_bytes())?)?;
    let doc: ModelDocument = quick_xml::de::from_reader(model_bytes.as_slice())
        .map_err(|err| invalid(err.to_string()))?;
    let documents = project.documents();
    let settings = &documents.model_settings.objects;
    // Model.cpp:747-760 (writer call at bbs_3mf.cpp:7354): objects
    // without a restored backup id take the next ids in full-project
    // order, also under plate selection.
    let mut fallback_backup_ids = std::collections::BTreeMap::new();
    {
        let mut next = full_project
            .objects()
            .iter()
            .filter_map(|object| object.backup_id)
            .max()
            .unwrap_or(0)
            .max(0)
            + 1;
        for object in full_project.objects() {
            if object.backup_id.is_none() {
                fallback_backup_ids.insert(object.id(), next);
                next += 1;
            }
        }
    }
    let objects = project
        .objects()
        .iter()
        .enumerate()
        .map(|(object_index, object)| {
            let instances = object.instances();
            if instances.is_empty() {
                return Err(deferred("expected one saved instance per object"));
            }
            let settings = settings
                .iter()
                .find(|entry| entry.id == object.id())
                .ok_or_else(|| deferred("expected saved object settings"))?;
            let fold_volume = transform::folded_volume_transform(object, full_cli_slice);
            let saved_instances = instances
                .iter()
                .map(|instance| {
                    instances::saved_instance(
                        instance,
                        (object, settings, full_cli_slice, fold_volume),
                    )
                })
                .collect::<Result<Vec<_>, SliceError>>()?;
            let mut options = settings.overrides.serialized_options()?;
            options.extend(settings.region_overrides.serialized_options()?);
            options.insert(
                "extruder".into(),
                object
                    .region_overrides()
                    .extruder
                    .map_or(1, |selector| selector.0)
                    .to_string(),
            );
            let mut parts: Vec<Part> = object
                .volumes()
                .iter()
                .enumerate()
                .map(|(volume_index, volume)| {
                    let occurrence = object.volumes()[..volume_index]
                        .iter()
                        .filter(|prior| prior.id() == volume.id())
                        .count();
                    let part_settings = settings
                        .parts
                        .iter()
                        .filter(|entry| entry.id == volume.id())
                        .nth(occurrence)
                        .ok_or_else(|| deferred("expected saved part settings"))?;
                    let mut part = saved_part(
                        volume,
                        part_settings,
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
                .collect::<Result<_, SliceError>>()?;
            // bbs_3mf.cpp:2337-2358: the folded single volume carries no
            // offset, and its matrix rebuilds from the folded transform
            // (bbs_3mf.cpp:8362-8375).
            if let Some(volume_transform) = fold_volume {
                let folded = volume_transform.without_translation();
                let source_transform = object.volumes()[0].source_transform();
                let part = &mut parts[0];
                part.transform = folded;
                part.matrix = folded.then(source_transform);
            }
            Ok(Object {
                name: object.name().to_owned(),
                backup_id: object
                    .backup_id
                    .filter(|_| documents.bbl_family_3mf)
                    .or_else(|| {
                        documents
                            .bbl_family_3mf
                            .then(|| fallback_backup_ids.get(&object.id()).copied())
                            .flatten()
                    }),
                instances: saved_instances,
                // bbs_3mf.cpp:8324-8326 writes each object's own config
                // keys with the typed values re-serialized, sorted.
                metadata: options
                    .into_iter()
                    .map(|(key, value)| Metadata { key, value })
                    .collect(),
                auto_drop: true,
                parts,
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
