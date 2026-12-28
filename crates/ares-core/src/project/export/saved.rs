use super::super::super::{
    ArchiveLimits, PackagePath, ProjectArchive,
    model_settings::{Metadata, ObjectSettings},
    model_xml::ModelDocument,
    relationships::{
        COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE, COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE,
        MODEL_RELATIONSHIP_TYPE, Relationships,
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
    let (project, _) = crate::project::load_project_with_preparation(
        input,
        &crate::ConfigOverrides::default(),
        source_filename,
    )?;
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
        let name = path.as_str();
        !paths
            .iter()
            .any(|source| source.eq_ignore_ascii_case(name))
            && !is_loaded_member(name)
            && !(full_cli_slice && saved_assets::is_saved_sliced_member(name, 1))
            // Regenerated from loaded ranges on the sliced route
            // (`bbs_3mf.cpp:7994-8048`); other routes keep refusing it
            // as an additional member via `saved_assets::load`.
            && !(full_cli_slice && name.eq_ignore_ascii_case("Metadata/layer_config_ranges.xml"))
            && !(name.starts_with("3D/") && name.ends_with(".svg"))
    });
    let additional: Vec<_> = additional.cloned().collect();
    // bbs_3mf.cpp:1867-1953,6685,7360-7362: drop split members no build
    // item reaches, plus the explained empty shared split.
    let additional = saved_assets::drop_unreachable_splits(&mut archive, full_project, additional)?;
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
        let bytes = archive.read(&PackagePath::entry(path.as_bytes()))?;
        if has_painted_triangles(&bytes)? {
            return Err(deferred("painted saved mesh"));
        }
    }
    let root = PackagePath::root();
    let root_rels: Relationships = deserialize_xml(
        &archive.read(&PackagePath::entry(b"_rels/.rels"))?,
        XmlRole::Relationships,
    )?;
    let model_path = root_rels.resolve_required(&root, MODEL_RELATIONSHIP_TYPE)?;
    let model_bytes = archive.read(&model_path)?;
    let doc: ModelDocument =
        crate::project::xml::deserialize_xml(&model_bytes, crate::project::xml::XmlRole::Model)?;
    let documents = project.documents();
    let settings = &documents.model_settings.objects;
    let mut synthesized: std::collections::BTreeMap<u32, ObjectSettings> = settings
        .iter()
        .cloned()
        .map(|entry| (entry.id, entry))
        .collect();
    let mut synthesized_ids = std::collections::BTreeSet::new();
    for object in project.objects() {
        synthesized.entry(object.id()).or_insert_with(|| {
            synthesized_ids.insert(object.id());
            ObjectSettings {
                id: object.id(),
                auto_drop: None,
                name: object.name().to_owned(),
                module: object.module().to_owned(),
                overrides: object.object_overrides().clone(),
                region_overrides: object.region_overrides().clone(),
                options: Vec::new(),
                substitutions: Vec::new(),
                parts: Vec::new(),
            }
        });
    }
    // Model.cpp:747-760 (import `bbs_3mf.cpp:4405`, writer `:7354`): restored
    // backup IDs raise `next_object_backup_id` across the full imported model,
    // while lazy fallback IDs are assigned only to the exported selection.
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
        for object in project.objects() {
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
            let settings = synthesized
                .get(&object.id())
                .ok_or_else(|| deferred("expected saved object settings"))?;
            let synthesized = synthesized_ids.contains(&object.id());
            let saved_instances = instances
                .iter()
                .map(|instance| {
                    instances::saved_instance(instance, (object, settings), synthesized)
                })
                .collect::<Result<Vec<_>, SliceError>>()?;
            let mut options = settings.overrides.serialized_options()?;
            options.extend(settings.region_overrides.serialized_options()?);
            for entry in &settings.options {
                options
                    .entry(entry.key.clone())
                    .or_insert_with(|| entry.value.clone());
            }
            options.insert(
                "extruder".into(),
                object
                    .region_overrides()
                    .extruder
                    .map_or(1, |selector| selector.0)
                    .to_string(),
            );
            let parts: Vec<Part> = object
                .volumes()
                .iter()
                .enumerate()
                .map(|(volume_index, volume)| {
                    let mut part = saved_part(
                        volume,
                        full_cli_slice,
                        offset_seeds.contains(&(object.id(), volume.id())),
                    )?;
                    if !full_cli_slice && let Some(settings) = settings.parts.get(volume_index) {
                        part.mesh_stat = settings.mesh_stat.clone();
                    }
                    project_source_provenance(
                        &mut part,
                        source_filename,
                        object_index,
                        volume_index,
                    );
                    Ok(part)
                })
                .collect::<Result<_, SliceError>>()?;
            Ok(Object {
                name: object.name().to_owned(),
                creation_order: 0,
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
                // bbs_3mf.cpp:4502 reads the object flag and :8313 writes it back.
                auto_drop: instances.first().map_or_else(
                    || settings.auto_drop.as_deref().is_none_or(|v| v != "0"),
                    crate::ProjectInstance::auto_drop,
                ),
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
            metadata: documents.model_metadata.clone(),
            thumbnails,
            cut_information: crate::project::cut_information::write(project.objects())?,
            cli_loaded_object_id: project.cli_loaded_object_id,
            saved_plate_count: documents.model_settings.plates.len() as u32,
        },
        extras,
    ))
}

fn is_loaded_member(name: &str) -> bool {
    [
        MODEL,
        "3D/_rels/3dmodel.model.rels",
        "_rels/.rels",
        "[Content_Types].xml",
        "Metadata/project_settings.config",
        "Metadata/model_settings.config",
        "Metadata/slice_info.config",
        "Metadata/filament_sequence.json",
        "Metadata/layer_heights_profile.txt",
        "Metadata/brim_ear_points.txt",
    ]
    .iter()
    .any(|known| name.eq_ignore_ascii_case(known))
}

/// bbs_3mf.cpp:5160-5165,1967-1970: the root relationships' last cover
/// thumbnails fill the absent `Thumbnail_*` model metadata items.
fn cover_thumbnails(
    archive: &mut ProjectArchive<'_>,
    thumbnails: &mut Vec<Metadata>,
) -> Result<(), SliceError> {
    let path = PackagePath::entry(b"_rels/.rels");
    if archive.locate(&path).is_none() {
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
