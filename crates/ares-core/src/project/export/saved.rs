use super::super::super::{
    ArchiveLimits, PackagePath, ProjectArchive,
    model_settings::Metadata,
    model_xml::ModelDocument,
    relationships::{
        COVER_THUMBNAIL_MIDDLE_RELATIONSHIP_TYPE, COVER_THUMBNAIL_SMALL_RELATIONSHIP_TYPE,
        MODEL_RELATIONSHIP_TYPE, Relationships,
    },
    xml::{XmlRole, deserialize_xml},
};

use super::super::saved_assets::{self, SavedArchiveExtras};
use super::SavedModel;
use super::{MODEL, deferred, invalid};
use crate::SliceError;

#[path = "saved_inspection.rs"]
mod inspection;
#[path = "saved/instances.rs"]
mod instances;
use inspection::has_painted_triangles;

#[path = "saved/objects.rs"]
mod objects;
#[path = "saved/transform.rs"]
mod transform;
pub(in crate::project::export) use objects::saved_model;
pub(in crate::project::export) fn saved_extras_from_input(
    input: &[u8],
    project: &crate::Project,
) -> Result<SavedArchiveExtras, SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    let paths: std::collections::BTreeSet<_> = project
        .objects()
        .iter()
        .flat_map(|object| object.volumes().iter().map(|part| part.source_model_path()))
        .collect();
    let additional = archive
        .paths()
        .filter(|path| {
            let name = path.as_str();
            !paths.iter().any(|source| source.eq_ignore_ascii_case(name))
                && !is_loaded_member(name)
                && !(name.starts_with("3D/") && name.ends_with(".svg"))
        })
        .cloned()
        .collect();
    let additional = saved_assets::drop_unreachable_splits(&mut archive, project, additional)?;
    let additional = saved_assets::unsliced_admitted(additional.iter())?;
    if additional.is_empty() {
        return Ok(SavedArchiveExtras::default());
    }
    saved_assets::load(&mut archive, project, additional)
}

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
    let extras = saved_assets::load(&mut archive, full_project, additional)?;
    for path in paths {
        let bytes = archive.read(&PackagePath::entry(path.as_bytes()))?;
        if has_painted_triangles(&bytes)? {
            return Err(deferred("painted saved mesh"));
        }
    }
    let root = PackagePath::root();
    let root_rels: Relationships = deserialize_xml(
        &archive.read_relationship(&PackagePath::entry(b"_rels/.rels"))?,
        XmlRole::Relationships,
    )?;
    let model_path = root_rels.resolve_required(&root, MODEL_RELATIONSHIP_TYPE)?;
    let model_bytes = archive.read(&model_path)?;
    let doc: ModelDocument =
        crate::project::xml::deserialize_xml(&model_bytes, crate::project::xml::XmlRole::Model)?;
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
    let mut model = saved_model(
        (full_project, project),
        source_filename,
        full_cli_slice,
        seed_unsliced_source_offsets,
    )?;
    model.thumbnails = thumbnails;
    Ok((model, extras))
}

/// The highest id that the build items of all plates restore (`bbs_3mf.cpp:4400-4406`).
pub(in crate::project::export) fn backup_id_floor(project: &crate::Project) -> i64 {
    if !project.documents().bbl_family_3mf {
        return 0;
    }
    let ids = project
        .objects()
        .iter()
        .filter_map(|object| object.backup_id);
    ids.max().unwrap_or(0).max(0).into()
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
