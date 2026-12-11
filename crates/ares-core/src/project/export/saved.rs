use super::super::super::{
    ArchiveLimits, PackagePath, ProjectArchive,
    model_settings::{Metadata, PartSettings},
    model_xml::ModelDocument,
};
use super::super::saved_assets::{self, SavedArchiveExtras};
use super::{MODEL, cli_object_metadata, deferred, invalid, source_offsets};
use super::{Mesh, Object, Part, SavedModel};
use crate::SliceError;

#[path = "saved/instances.rs"]
mod instances;

#[path = "saved/transform.rs"]
mod transform;

fn has_painted_triangles(model: &[u8], full_cli_slice: bool) -> Result<bool, SliceError> {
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
        // bbs_3mf.cpp:355-363 names the paint attributes. Support paint
        // is carried through the sliced package; other paint stays refused.
        for attribute in element.attributes() {
            let attribute = attribute.map_err(|err| invalid(err.to_string()))?;
            let local = attribute.key.local_name();
            let name: &[u8] = local.as_ref();
            if name == b"paint_supports" && full_cli_slice {
                continue;
            }
            if name.starts_with(b"paint_") && !attribute.value.is_empty() {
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
        let mut additional = archive.paths().filter(|path| {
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
                )
                && !(full_cli_slice && saved_assets::is_saved_sliced_member(path.as_str(), 1))
        });
        if full_cli_slice {
            additional.cloned().collect::<Vec<_>>()
        } else if additional.next().is_some() {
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
        if has_painted_triangles(&bytes, full_cli_slice)? {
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
                        (object, settings, full_cli_slice, full_bambu_cli_slice),
                    )
                })
                .collect::<Result<Vec<_>, SliceError>>()?;
            Ok(Object {
                name: object.name().to_owned(),
                backup_id: object.backup_id.filter(|_| documents.bbl_family_3mf),
                instances: saved_instances,
                metadata: if full_bambu_cli_slice {
                    vec![Metadata {
                        key: "extruder".into(),
                        value: object
                            .region_overrides()
                            .extruder
                            .map_or(1, |selector| selector.0)
                            .to_string(),
                    }]
                } else {
                    cli_object_metadata()
                },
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
    Ok((
        SavedModel {
            objects,
            orca_version: doc
                .metadata
                .iter()
                .rev()
                .find(|m| m.name == "OrcaSlicer")
                .map(|m| m.value.clone()),
            thumbnails: doc
                .metadata
                .iter()
                .filter(|m| m.name.starts_with("Thumbnail_"))
                .map(|m| Metadata {
                    key: m.name.clone(),
                    value: m.value.clone(),
                })
                .collect(),
        },
        extras,
    ))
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

fn saved_part(
    volume: &crate::ProjectVolume,
    settings: &[PartSettings],
    full_cli_slice: bool,
    seed_source_offsets: bool,
) -> Result<Part, SliceError> {
    let part = settings
        .iter()
        .find(|entry| entry.id == volume.id())
        .ok_or_else(|| deferred("expected saved part settings"))?;
    if volume.volume_type() != crate::ProjectVolumeType::ModelPart
        && !(full_cli_slice
            && matches!(
                volume.volume_type(),
                crate::ProjectVolumeType::ParameterModifier
                    | crate::ProjectVolumeType::NegativeVolume
                    | crate::ProjectVolumeType::SupportEnforcer
                    | crate::ProjectVolumeType::SupportBlocker
            ))
    {
        return Err(deferred("expected ordinary model parts"));
    }
    let mut saved = model_part(volume);
    if matches!(
        volume.volume_type(),
        crate::ProjectVolumeType::ParameterModifier
            | crate::ProjectVolumeType::NegativeVolume
            | crate::ProjectVolumeType::SupportEnforcer
            | crate::ProjectVolumeType::SupportBlocker
    ) {
        saved.metadata.extend(part.options.iter().cloned());
        if full_cli_slice {
            saved.mesh_stat = Some(volume.mesh().repair_statistics().clone());
        }
        return Ok(saved);
    }
    let source = &part.source_provenance;
    if seed_source_offsets && (full_cli_slice || !source.input_file.is_empty()) {
        saved.mesh.source_offset = volume.local_mesh_center_shift();
    }
    saved.apply_loaded_source(source);
    if full_cli_slice {
        saved.mesh_stat = Some(volume.mesh().repair_statistics().clone());
    }
    Ok(saved)
}

pub(in crate::project::export) fn model_part(volume: &crate::ProjectVolume) -> Part {
    Part {
        volume_type: volume.volume_type(),
        mesh: Mesh {
            name: volume.name().to_owned(),
            vertices: volume
                .mesh()
                .vertices()
                .iter()
                .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                .collect(),
            triangles: volume
                .mesh()
                .triangles()
                .iter()
                .map(|tri| tri.map(|i| i as usize))
                .collect(),
            paint_supports: volume
                .mesh()
                .supported_facets
                .mapping
                .iter()
                .map(|&(triangle, _)| {
                    (
                        triangle,
                        volume.mesh().supported_facets.triangle_as_string(triangle),
                    )
                })
                .collect(),
            use_f32_vertices: false,
            source_offset: [0.0; 3],
        },
        transform: volume.transform(),
        matrix: volume.transform().then(volume.source_transform()),
        source_file: String::new(),
        source_object: -1,
        source_volume: -1,
        precise_source_offsets: false,
        metadata: Vec::new(),
        mesh_stat: None,
    }
}
