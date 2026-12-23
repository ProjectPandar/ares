use super::plain_labels::{
    PlainLoad, arranged_plates, filename_stem, fresh_volumes, identify_labels,
};
use super::*;

pub(crate) struct PlainEmbedded {
    pub settings: Option<crate::project::raw_settings::ProjectSettingsRaw>,
    pub bbl_family: bool,
    pub metadata: std::collections::BTreeMap<String, String>,
}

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
    if object.volumes().is_empty() {
        return Err(deferred("object has no mesh volumes"));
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

pub(crate) fn load(
    input: &[u8],
    filename: &str,
    options: PlainLoadOptions,
) -> Result<PlainLoad, SliceError> {
    if filename.to_ascii_lowercase().ends_with(".stl") {
        return stl(input, filename).map(|object| PlainLoad {
            objects: vec![object],
            embedded: None,
            mesh_resources: None,
            plates: Vec::new(),
        });
    }
    if !filename.to_ascii_lowercase().ends_with(".3mf") {
        return Err(deferred("expected an STL or a plain 3MF"));
    }
    plain(input, filename, options)
}

fn stl(input: &[u8], filename: &str) -> Result<Object, SliceError> {
    let (model, _) = crate::stl::load(input)?;
    let mut mesh = Mesh {
        name: filename.to_owned(),
        vertices: Vec::new(),
        triangles: Vec::with_capacity(model.triangles().len()),
        paint_color: FacetsAnnotation::default(),
        paint_supports: FacetsAnnotation::default(),
        paint_seam: FacetsAnnotation::default(),
        paint_fuzzy_skin: FacetsAnnotation::default(),
        use_f32_vertices: false,
        source_offset: [0.0; 3],
    };
    // ADMesh indexes the facets in encounter order (`stl_generate_shared_vertices`).
    let mut index = HashMap::new();
    for triangle in model.triangles() {
        mesh.triangles.push(triangle.vertices().map(|p| {
            let vertex = [p.x, p.y, p.z];
            let key = vertex.map(|value| if value == 0.0 { 0 } else { value.to_bits() });
            *index.entry(key).or_insert_with(|| {
                mesh.vertices.push(vertex);
                mesh.vertices.len() - 1
            })
        }));
    }
    mesh.center()?;
    let z = 0.0
        - mesh
            .vertices
            .iter()
            .map(|p| p[2])
            .fold(f32::INFINITY, f32::min);
    Ok(Object::unsliced(
        mesh,
        Instance::at([0.0, 0.0, f64::from(z)]),
        filename,
    ))
}

pub(crate) struct PreparedPlain {
    pub(crate) project: crate::Project,
    pub(crate) bbl_family: bool,
    pub(crate) published: bool,
    pub(crate) copy_count: usize,
    pub(crate) embedded: Option<PlainEmbedded>,
    pub(crate) settings_parse_error: Option<String>,
}

pub(crate) fn prepare_plain(input: &[u8], filename: &str) -> Result<PreparedPlain, SliceError> {
    let mut archive =
        ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
    // Members with no live importer branch fall into the final-else
    // skip (`bbs_3mf.cpp:2132-2134`); only sub-model parts under `3D/`
    // stay refused here (external component targets are a separate
    // slice, loaded through relationships upstream at `:1892`).
    if let Some(part) = archive.paths().find(|path| {
        path.as_str() != MODEL
            && path.as_str().starts_with("3D/")
            && path.as_str().to_ascii_lowercase().ends_with(".model")
    }) {
        return Err(deferred(&format!("archive member {}", part.as_str())));
    }
    let relationships = archive
        .read(&PackagePath::entry(b"_rels/.rels")?)
        .map_err(SliceError::model_read)?;
    let relationships: super::super::super::relationships::Relationships =
        quick_xml::de::from_reader(relationships.as_slice())
            .map_err(|err| SliceError::model_read(invalid(err.to_string())))?;
    if relationships
        .resolve_required(
            &PackagePath::root(),
            super::super::super::relationships::MODEL_RELATIONSHIP_TYPE,
        )
        .map_err(SliceError::model_read)?
        .as_str()
        != MODEL
    {
        return Err(deferred("expected one root model relationship"));
    }
    let model_bytes = archive
        .read(&PackagePath::entry(MODEL.as_bytes())?)
        .map_err(SliceError::model_read)?;
    // The shared model parse (`XmlRole::Model`) applies the `p:path`
    // literal-view mapping the loader reads (`bbs_3mf.cpp:327`,
    // `:4118-4134`); a bare reader parse would miss build-item paths.
    let doc: ModelDocument<Build<PlainBuildTransform>> =
        deserialize_xml(&model_bytes, XmlRole::Model).map_err(SliceError::model_read)?;
    doc.validate().map_err(SliceError::model_read)?;
    if doc.build.items.is_empty() {
        return Err(deferred("expected one build item"));
    }
    // Build items may repeat an object, name a component-only resource, and
    // leave resource objects unreferenced (`bbs_3mf.cpp:2140-2188`, `:3750-3755`,
    // `:4361-4392`); the loaded project supplies component expansion.
    let bbl_family = crate::project::load::is_bbl_family_metadata(&doc.metadata);
    let published = crate::project::load::is_published_3mf_metadata(&doc.metadata);
    let ground = !bbl_family;
    for item in &doc.build.items {
        if !doc
            .resources
            .objects
            .iter()
            .any(|object| object.id == item.object_id)
        {
            return Err(deferred("expected one object"));
        }
    }
    if doc.build.items.iter().any(|item| item.path.is_some()) {
        return Err(deferred("build item path"));
    }
    let metadata: std::collections::BTreeMap<String, String> = doc
        .metadata
        .iter()
        .map(|entry| (entry.name.clone(), entry.value.clone()))
        .collect();
    let embedded = if archive.paths().any(|path| path.as_str() == SETTINGS) {
        let bytes = archive.read(&PackagePath::entry(SETTINGS.as_bytes())?)?;
        // bbs_3mf.cpp:2806-2810: a failed load_from_json records the error
        // and returns; the caller at :2042-2044 continues with the config
        // as it stands (empty here, completed from defaults downstream at
        // OrcaSlicer.cpp:4255-4256). The recorded error is not observable
        // on this route (Native exits 0 silently), so the parse attempt
        // is abandoned and the empty config stands.
        let settings = crate::project::raw_settings::ProjectSettingsRaw::from_embedded_json(&bytes)
            .map_or_else(
                |_| crate::project::raw_settings::ProjectSettingsRaw::default(),
                |(settings, _)| settings,
            );
        Some(PlainEmbedded {
            settings: Some(settings),
            bbl_family,
            metadata,
        })
    } else if !metadata.is_empty() {
        // bbs_3mf.cpp:4171-4188: the root tags only set the bbl-family flag
        // (and, at :4255-4258, seed the writer's metadata map); with no
        // settings member at :2042 the loaded config stays empty.
        Some(PlainEmbedded {
            settings: None,
            bbl_family,
            metadata,
        })
    } else {
        None
    };
    // Geometry, name, source offset, and instance come from the project
    // loader (the saved route's loader), which centres in double
    // (`Model.cpp:2793-2808`) and folds the volume offset into the
    // instance (`bbs_3mf.cpp:2337-2358`).
    let mut project = crate::load_project(input)?;
    let settings_parse_error = project
        .documents()
        .project_settings_raw
        .embedded_parse_error()
        .map(str::to_owned);
    // Split multi-instance objects (`bbs_3mf.cpp:2140-2185`) before
    // conversion and arrangement.
    let copy_count = if ground
        && !published
        && project
            .objects()
            .iter()
            .any(|object| object.instances().len() > 1)
    {
        let mut roots: Vec<_> = project.objects().iter().collect();
        roots.sort_by_key(|object| object.id());
        let labels = identify_labels(&doc, &roots, ground);
        let xml_names = doc
            .resources
            .objects
            .iter()
            .map(|object| (object.id, object.name.clone()))
            .collect();
        project.split_multi_instance_objects(&filename_stem(filename), &xml_names, &labels)
    } else {
        0
    };
    Ok(PreparedPlain {
        project,
        bbl_family,
        published,
        copy_count,
        embedded,
        settings_parse_error,
    })
}

fn plain(input: &[u8], filename: &str, options: PlainLoadOptions) -> Result<PlainLoad, SliceError> {
    let PreparedPlain {
        mut project,
        bbl_family,
        published,
        copy_count,
        embedded,
        ..
    } = prepare_plain(input, filename)?;
    if options.repair {
        project.repair_volumes()?;
    }
    let ground = !bbl_family;
    // The CLI arrange outcome (`OrcaSlicer.cpp:5619`): `need_arrange`
    // starts true (`:1545`), is cleared for bbl-family first files
    // (`:1768`, the `ground` flag here) and by `--arrange 0`
    // (`:5052-5064`); with no count condition upstream, every
    // arrange-enabled ground input takes it, single instances too.
    let arrange_enabled = ground && !options.arrange_disabled;
    if options.orient {
        crate::plater::apply_cli_orientation(&mut project, None)?;
    }
    let fresh = fresh_volumes(project.objects(), copy_count);
    let (project, orders) = if arrange_enabled {
        crate::plater::arrange_cli_plain_project_with_order(
            project,
            options.allow_rotations,
            options.align_to_y_axis,
        )?
    } else {
        (project, std::collections::BTreeMap::new())
    };
    let mut loaded: Vec<_> = project.objects().iter().collect();
    loaded.sort_by_key(|object| object.id());
    if loaded.is_empty() {
        return Err(deferred("expected one object"));
    }
    let mut objects = Vec::with_capacity(loaded.len());
    for (position, loaded_object) in loaded.into_iter().enumerate() {
        let source = plain_loaded_object(loaded_object, ground && !published)?;
        let mut parts = Vec::with_capacity(source.volumes.len());
        for (index, volume) in source.volumes.iter().enumerate() {
            let mut part = model_part(volume);
            part.mesh.paint_seam = volume.mesh().seam_facets.clone();
            part.mesh.paint_fuzzy_skin = volume.mesh().fuzzy_skin_facets.clone();
            if fresh.contains(&(loaded_object.id(), index)) {
                part.mesh.source_offset = volume.local_mesh_center_shift();
            }
            part.source_file = filename.to_owned();
            part.source_object = position as i32;
            part.source_volume = index as i32;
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
        let instances = source
            .instances
            .into_iter()
            .map(|instance| Instance {
                transform: if ground {
                    PlainBuildTransform::ground(instance.transform, &parts)
                } else {
                    instance.transform
                },
                printable: instance.printable,
                assemble: None,
            })
            .collect();
        let mut object = Object {
            name: loaded_object.name().to_owned(),
            backup_id: None,
            instances,
            parts,
            metadata: cli_object_metadata(),
            auto_drop: true,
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
    let mesh_resources =
        super::super::MeshResources::for_plain(objects.iter().map(|(_, loaded, _)| *loaded));
    let mut indices = HashMap::with_capacity(objects.len());
    let mut sorted_objects = Vec::with_capacity(objects.len());
    for (_, loaded, object) in objects {
        indices.insert(loaded.id(), sorted_objects.len());
        sorted_objects.push(object);
    }
    Ok(PlainLoad {
        objects: sorted_objects,
        embedded,
        mesh_resources,
        plates: if arrange_enabled {
            arranged_plates(&project, &indices)
        } else {
            Vec::new()
        },
    })
}

impl Mesh {
    fn center(&mut self) -> Result<[f64; 3], SliceError> {
        let Some(&first) = self.vertices.first() else {
            return Err(invalid("empty mesh"));
        };
        if self.triangles.is_empty() {
            return Err(invalid("empty mesh"));
        }
        let mut offset = [0.0; 3];
        for (axis, offset) in offset.iter_mut().enumerate() {
            let (min, max) = self
                .vertices
                .iter()
                .fold((first[axis], first[axis]), |(min, max), p| {
                    (min.min(p[axis]), max.max(p[axis]))
                });
            let center = (min + max) * 0.5;
            for vertex in &mut self.vertices {
                vertex[axis] -= center;
            }
            *offset = f64::from(center);
        }
        Ok(offset)
    }
}
