use super::super::plain_labels::{PlainWriterMembers, fresh_volumes};
use super::*;

/// One retained build-item instance of a loaded plain object.
pub(crate) struct PlainLoadedInstance {
    pub(crate) transform: Transform3d,
    pub(crate) printable: bool,
    pub(crate) auto_drop: bool,
    pub(crate) instance_id: u32,
}

/// The component-expanded volumes and retained instances of one plain object.
pub(crate) struct PlainLoadedObject<'a> {
    pub(crate) volumes: &'a [crate::ProjectVolume],
    pub(crate) instances: Vec<PlainLoadedInstance>,
}

/// Read one loaded plain object without discarding repeated instances or
/// component-expanded volumes. BBL-family input keeps every build item on its
/// object (`bbs_3mf.cpp:2140-2188`, `:4361-4392`); the other-vendor route
/// splits multi-instance objects first and requests one instance per object.
pub(crate) fn plain_loaded_object(
    object: &crate::ProjectObject,
    require_single_instance: bool,
) -> Result<PlainLoadedObject<'_>, SliceError> {
    let instances = object.instances();
    if instances.is_empty() || (require_single_instance && instances.len() != 1) {
        return Err(deferred("expected one instance per object"));
    }
    Ok(PlainLoadedObject {
        volumes: object.volumes(),
        instances: instances
            .iter()
            .map(|instance| PlainLoadedInstance {
                transform: instance.transform(),
                printable: instance.printable(),
                auto_drop: instance.auto_drop(),
                instance_id: instance.instance_id(),
            })
            .collect(),
    })
}

pub(crate) struct PlainBuildInputs<'a> {
    pub(crate) filename: &'a str,
    pub(crate) ground: bool,
    pub(crate) published: bool,
    pub(crate) fresh: std::collections::BTreeSet<(u32, usize)>,
    pub(crate) embedded: Option<PlainEmbedded>,
    pub(crate) settings: Option<Vec<u8>>,
    pub(crate) arrange_enabled: bool,
    pub(crate) orders: std::collections::BTreeMap<(u32, u32), i32>,
    pub(crate) obj_offsets: bool,
    pub(crate) source_origins: Option<&'a [(String, i32)]>,
    pub(crate) saved_count: usize,
}

fn source_field(preserve: bool, provenance: i32, fallback: i32) -> i32 {
    if preserve && provenance >= 0 {
        provenance
    } else {
        fallback
    }
}

fn source_offset(volume: &crate::ProjectVolume, obj_offsets: bool) -> [f64; 3] {
    if let [Some(x), Some(y), Some(z)] = volume.source_provenance.offset {
        return [x, y, z];
    }
    if obj_offsets {
        let matrix = volume.transform().to_column_major();
        [matrix[12], matrix[13], matrix[14]]
    } else {
        volume.local_mesh_center_shift()
    }
}

pub(crate) fn build_plain_load(
    project: crate::Project,
    inputs: PlainBuildInputs<'_>,
) -> Result<PlainLoad, SliceError> {
    let PlainBuildInputs {
        filename,
        ground,
        published,
        fresh,
        embedded,
        settings,
        arrange_enabled,
        orders,
        obj_offsets,
        source_origins,
        saved_count,
    } = inputs;
    let project_presets = project.documents().project_presets.clone();
    let bbl_family = embedded.as_ref().is_some_and(|entry| entry.bbl_family)
        || project.documents().bbl_family_3mf;
    let mut loaded: Vec<_> = project.objects().iter().collect();
    loaded.sort_by_key(|object| object.id());
    if loaded.is_empty() {
        return Err(deferred("expected one object"));
    }
    let mut objects = Vec::with_capacity(loaded.len());
    let mut texture_members: Vec<(String, Vec<u8>)> = Vec::new();
    for (position, loaded_object) in loaded.into_iter().enumerate() {
        let saved_object = position < saved_count;
        let use_provenance = saved_object
            || loaded_object
                .source_model_path()
                .to_ascii_lowercase()
                .ends_with(".amf");
        let source = plain_loaded_object(
            loaded_object,
            ground && !published && !saved_object && !bbl_family,
        )?;
        let mut parts = Vec::with_capacity(source.volumes.len());
        for (index, volume) in source.volumes.iter().enumerate() {
            let mut part = model_part(volume);
            part.mesh.paint_seam = volume.mesh().seam_facets.clone();
            part.mesh.paint_fuzzy_skin = volume.mesh().fuzzy_skin_facets.clone();
            let id = volume
                .texture_displacement()
                .map(|texture| texture.native_volume_id())
                .unwrap_or_else(|| texture_volume_id(&project, loaded_object.id(), volume.id()));
            attach_texture_displacement(&mut part, volume, id, &mut texture_members);
            let amf_provenance_offset =
                use_provenance && volume.source_provenance.offset != [None, None, None];
            if fresh.contains(&(loaded_object.id(), index))
                || !volume.source_provenance.input_file.is_empty()
                || amf_provenance_offset
            {
                part.mesh.source_offset = source_offset(volume, obj_offsets);
            }
            part.metadata
                .extend(volume.source_provenance.unit_metadata());
            if use_provenance && !volume.source_provenance.input_file.is_empty() {
                part.source_file
                    .clone_from(&volume.source_provenance.input_file);
                part.source_object = volume.source_provenance.object_index;
                part.source_volume = volume.source_provenance.volume_index;
            } else {
                let (source_file, source_object) = source_origins
                    .and_then(|origins| origins.get(position))
                    .map_or_else(
                        || (filename.to_owned(), position as i32),
                        |(file, object)| (file.clone(), *object),
                    );
                part.source_file = source_file;
                let preserve = !volume.source_provenance.input_file.is_empty();
                part.source_object = source_field(
                    preserve,
                    volume.source_provenance.object_index,
                    source_object,
                );
                part.source_volume = source_field(
                    preserve,
                    volume.source_provenance.volume_index,
                    index as i32,
                );
            }
            parts.push(part);
        }
        let order = source
            .instances
            .first()
            .and_then(|instance| orders.get(&(loaded_object.id(), instance.instance_id)))
            .copied()
            .unwrap_or(i32::MAX);
        // The loader already folded the sole volume's offset into the instance
        // (bbs_3mf.cpp:2337-2358). Multiple parts retain their own translations.
        let auto_drop = source.instances.iter().all(|instance| instance.auto_drop);
        let instances = source
            .instances
            .into_iter()
            .map(|instance| Instance {
                transform: instance.transform,
                printable: instance.printable,
                assemble: None,
            })
            .collect();
        let single_amf = loaded_object.region_overrides().extruder.is_none()
            && loaded_object
                .source_model_path()
                .to_ascii_lowercase()
                .ends_with(".amf");
        let mut object = Object {
            name: loaded_object.name().to_owned(),
            backup_id: None,
            backup_id_floor: 0,
            creation_order: loaded_object.id(),
            instances,
            parts,
            metadata: if single_amf {
                Vec::new()
            } else {
                cli_object_metadata()
            },
            auto_drop,
        };
        if let Some(extruder) = loaded_object.region_overrides().extruder {
            object.metadata = vec![Metadata {
                key: "extruder".into(),
                value: extruder.0.to_string(),
            }];
        }
        objects.push((order, loaded_object, object));
    }
    // `rebuild_plates_after_arrangement` sorts by arrange order
    // (`PartPlate.cpp:8381`); the stable sort keeps loaded-id order for
    // objects the job did not arrange.
    objects.sort_by_key(|(order, _, _)| *order);
    let mesh_resources = crate::project::export::MeshResources::for_plain(
        objects.iter().map(|(_, loaded, _)| *loaded),
    );
    let mut indices = HashMap::with_capacity(objects.len());
    let mut sorted_objects = Vec::with_capacity(objects.len());
    for (_, loaded, object) in objects {
        indices.insert(loaded.id(), sorted_objects.len());
        sorted_objects.push(object);
    }
    let no_volumes = sorted_objects.iter().all(|object| object.parts.is_empty());
    let mut plates = if arrange_enabled || no_volumes || saved_count > 0 {
        arranged_plates(&project, &indices)
    } else {
        Vec::new()
    };
    if !arrange_enabled && project.cli_plate_records_cleared {
        plates = project
            .plates()
            .iter()
            .map(|_| crate::project::export::SavedPlate::plain(Vec::new()))
            .collect();
    }
    if no_volumes && plates.iter().all(|plate| plate.instances.is_empty()) {
        let instances = project
            .objects()
            .iter()
            .enumerate()
            .flat_map(|(index, object)| {
                object.instances().iter().map(move |instance| {
                    (
                        index,
                        instance.instance_id(),
                        instance
                            .loaded_label_id()
                            .filter(|&id| id > 0)
                            .unwrap_or_else(|| instance.labeled_id()),
                    )
                })
            })
            .collect::<Vec<_>>();
        if !instances.is_empty() {
            if let Some(plate) = plates.first_mut() {
                plate.instances = instances;
            } else {
                plates.push(crate::project::export::SavedPlate::plain(instances));
            }
        }
    }
    Ok(PlainLoad {
        objects: sorted_objects,
        embedded,
        settings,
        diagnostics: Vec::new(),
        mesh_resources,
        plates,
        project_presets,
        writer_members: PlainWriterMembers {
            texture_members,
            ..Default::default()
        },
    })
}

pub(in crate::project::export) struct FinishPlainLoad<'a> {
    pub(in crate::project::export) project: crate::Project,
    pub(in crate::project::export) filename: &'a str,
    pub(in crate::project::export) options: PlainLoadOptions<'a>,
    pub(in crate::project::export) presets: &'a crate::LoadSettingsRequest<'a>,
    pub(in crate::project::export) overrides: &'a crate::ConfigOverrides,
    pub(in crate::project::export) embedded: Option<PlainEmbedded>,
    pub(in crate::project::export) ground: bool,
    pub(in crate::project::export) published: bool,
    pub(in crate::project::export) fresh: Option<std::collections::BTreeSet<(u32, usize)>>,
    pub(in crate::project::export) obj_offsets: bool,
    pub(in crate::project::export) source_origins: Option<&'a [(String, i32)]>,
    pub(in crate::project::export) saved_count: usize,
    pub(in crate::project::export) ground_from: usize,
}

pub(in crate::project::export) fn finish_plain_load(
    inputs: FinishPlainLoad<'_>,
) -> Result<PlainLoad, SliceError> {
    let FinishPlainLoad {
        mut project,
        filename,
        options,
        presets,
        overrides,
        embedded,
        ground,
        published,
        fresh,
        obj_offsets,
        source_origins,
        saved_count,
        ground_from,
    } = inputs;
    project = compose_plain(project, filename, presets, overrides, options.uptodate)?;
    if presets.settings.is_empty()
        && presets.filaments.is_empty()
        && let Some(settings) = embedded.as_ref().and_then(|entry| entry.settings.clone())
    {
        project.apply_project_config(settings, overrides, false)?;
    }
    // OrcaSlicer.cpp:1969-1978 grounds the objects at load, before the transforms.
    let amf_grounded = filename.to_ascii_lowercase().ends_with(".amf")
        && embedded.is_none()
        && source_origins.is_none()
        && saved_count == 0;
    if ground && !amf_grounded {
        if ground_from == 0 {
            project.ensure_import_objects_on_bed();
        } else {
            let indices: Vec<usize> = (ground_from..project.objects().len()).collect();
            project.ensure_objects_on_bed(&indices);
        }
    }
    let plate = options.plate.filter(|_| project.documents().bbl_family_3mf);
    if !options.transforms.is_empty() {
        project.apply_cli_saved_transforms_checked(plate, options.transforms)?;
    }
    if !options
        .transforms
        .iter()
        .any(|transform| matches!(transform, crate::CliSavedProjectTransform::Repetitions(_)))
    {
        project.admit_cli_repetitions(options.repetitions, plate)?;
    }
    let arrange_enabled = !options.arrange_disabled
        && (options.arrange_forced || ground)
        && project
            .objects()
            .iter()
            .any(|object| !object.volumes().is_empty());
    if options.orient.is_some() {
        crate::plater::apply_cli_orientation(&mut project, None, options.orient)?;
    }
    let (mut project, orders) = if arrange_enabled {
        let overrides = crate::ConfigOverrides::default();
        let preparation = crate::options::flush_matrix::PreparationContext::capture(
            &project.documents().project_settings_raw,
            &overrides,
            project.documents().bbl_family_3mf,
        )?;
        crate::plater::arrange_cli_plain_project_with_order(
            project,
            crate::project::assembly::AssemblyArrangeOptions {
                allow_rotations: options.allow_rotations,
                align_to_y_axis: options.align_to_y_axis,
                allow_multicolor_oneplate: options.allow_multicolor_oneplate,
                ..Default::default()
            },
            Some((&preparation, &overrides)),
        )?
    } else {
        (project, std::collections::BTreeMap::new())
    };
    if options.ensure_on_bed {
        project.ensure_import_objects_on_bed();
    }
    let settings = composes_presets(filename, presets)
        .then(|| composed_settings(&project, overrides, options.uptodate))
        .transpose()?;
    let diagnostics = if embedded
        .as_ref()
        .is_some_and(|entry| entry.settings.is_some())
    {
        let raw = &project.documents().project_settings_raw;
        let preparation = crate::options::flush_matrix::PreparationContext::capture(
            raw,
            overrides,
            project.documents().bbl_family_3mf,
        )?;
        crate::options::flush_matrix::saved_project_palette_events(
            project.settings(),
            raw,
            &preparation,
            overrides,
            crate::project::MappingOutcome::default(),
        )?
    } else {
        Vec::new()
    };
    let fresh = fresh.unwrap_or_else(|| fresh_volumes(project.objects()));
    let writer_members = PlainWriterMembers::from_project(&project)?;
    if project.merged_saved_first {
        let mut saved = super::super::saved_model((&project, &project), filename, false, true)?;
        for object in &mut saved.objects {
            object.backup_id = None;
        }
        let mut plates = super::super::saved_plates(&project).unwrap_or_default();
        if !arrange_enabled && project.cli_plate_records_cleared {
            for plate in &mut plates {
                plate.instances.clear();
            }
        }
        let mesh_resources = crate::project::export::MeshResources::for_project(&project, true);
        let project_presets = project.documents().project_presets.clone();
        let mut writer_members = writer_members;
        writer_members.texture_members = saved.texture_members;
        return Ok(PlainLoad {
            objects: saved.objects,
            embedded,
            settings,
            diagnostics,
            mesh_resources,
            plates,
            project_presets,
            writer_members,
        });
    }
    let mut loaded = build_plain_load(
        project,
        PlainBuildInputs {
            filename,
            ground,
            published,
            fresh,
            embedded,
            settings,
            arrange_enabled,
            orders,
            obj_offsets,
            source_origins,
            saved_count,
        },
    )?;
    let texture_members = std::mem::take(&mut loaded.writer_members.texture_members);
    loaded.writer_members = writer_members;
    loaded.diagnostics = diagnostics;
    loaded.writer_members.texture_members = texture_members;
    Ok(loaded)
}
