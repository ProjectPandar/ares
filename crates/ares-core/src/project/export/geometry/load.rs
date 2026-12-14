use super::*;

pub(crate) struct PlainEmbedded {
    pub settings: Option<crate::project::raw_settings::ProjectSettingsRaw>,
    pub bbl_family: bool,
    pub metadata: std::collections::BTreeMap<String, String>,
}

pub(crate) fn load(
    input: &[u8],
    filename: &str,
    allow_rotations: bool,
    align_to_y_axis: Option<bool>,
) -> Result<(Vec<Object>, Option<PlainEmbedded>), SliceError> {
    if filename.to_ascii_lowercase().ends_with(".stl") {
        return stl(input, filename).map(|object| (vec![object], None));
    }
    if !filename.to_ascii_lowercase().ends_with(".3mf") {
        return Err(deferred("expected an STL or a plain 3MF"));
    }
    plain(input, filename, allow_rotations, align_to_y_axis)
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

fn plain(
    input: &[u8],
    filename: &str,
    allow_rotations: bool,
    align_to_y_axis: Option<bool>,
) -> Result<(Vec<Object>, Option<PlainEmbedded>), SliceError> {
    let mut archive = ProjectArchive::open(input, ArchiveLimits::PROJECT)?;
    // bbs_3mf.cpp:227-228,2038-2041: the Slic3r_PE members have no live
    // importer branch and fall into the final-else skip at :2132-2134;
    // admit the names and never read their contents.
    if let Some(part) = archive.paths().find(|path| {
        !matches!(
            path.as_str(),
            MODEL
                | SETTINGS
                | "Metadata/Slic3r_PE.config"
                | "Metadata/Slic3r_PE_model.config"
                | "_rels/.rels"
                | "[Content_Types].xml"
        )
    }) {
        return Err(deferred(&format!("archive member {}", part.as_str())));
    }
    let relationships = archive.read(&PackagePath::entry(b"_rels/.rels")?)?;
    let relationships: super::super::super::relationships::Relationships =
        quick_xml::de::from_reader(relationships.as_slice())
            .map_err(|err| invalid(err.to_string()))?;
    if relationships.relationships.len() != 1
        || relationships
            .resolve_required(
                &PackagePath::root(),
                super::super::super::relationships::MODEL_RELATIONSHIP_TYPE,
            )?
            .as_str()
            != MODEL
    {
        return Err(deferred("expected one root model relationship"));
    }
    let model_bytes = archive.read(&PackagePath::entry(MODEL.as_bytes())?)?;
    // The shared model parse (`XmlRole::Model`) applies the `p:path`
    // literal-view mapping the loader reads (`bbs_3mf.cpp:327`,
    // `:4118-4134`); a bare reader parse would miss build-item paths.
    let doc: ModelDocument<Build<PlainBuildTransform>> =
        deserialize_xml(&model_bytes, XmlRole::Model)?;
    doc.validate()?;
    if doc.build.items.is_empty() {
        return Err(deferred("expected one build item"));
    }
    // One build item per mesh object, in build order (the plain
    // decomposition admission the STL-export plain loader ports).
    // Components and repeated items refuse.
    let mut pairs = Vec::with_capacity(doc.build.items.len());
    let mut used = std::collections::HashSet::new();
    for item in &doc.build.items {
        let Some(object) = doc
            .resources
            .objects
            .iter()
            .find(|object| object.id == item.object_id)
        else {
            return Err(deferred("expected one object"));
        };
        if !used.insert(item.object_id) {
            return Err(deferred("expected one object"));
        }
        pairs.push((object, item));
    }
    if pairs.len() != doc.resources.objects.len() {
        return Err(deferred("expected one object"));
    }
    let multi = pairs.len() > 1;
    for (object, _) in &pairs {
        if object.mesh.is_none() {
            return Err(deferred("object components"));
        }
    }
    if !doc.required_extensions.is_empty()
        || doc
            .metadata
            .iter()
            .any(|entry| !matches!(entry.name.as_str(), "Application" | "OrcaSlicer"))
        || !doc.resources.color_groups.is_empty()
        || pairs.iter().any(|(object, item)| {
            let geometry = object.mesh.as_ref().expect("mesh checked above");
            object.pid != 0
                || object.object_type != super::super::super::model_xml::ModelObjectType::Model
                || item.path.is_some()
                || !item.printable
                || geometry.triangles.triangles.iter().any(|tri| {
                    tri.paint_supports != Default::default()
                        || tri.paint_color != Default::default()
                        || tri.paint_fuzzy_skin != Default::default()
                        || !tri.face_property.is_empty()
                })
        })
    {
        return Err(deferred("advanced model metadata or facet properties"));
    }
    let metadata: std::collections::BTreeMap<String, String> = doc
        .metadata
        .iter()
        .map(|entry| (entry.name.clone(), entry.value.clone()))
        .collect();
    let bbl_family = crate::project::load::is_bbl_family_metadata(&doc.metadata);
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
    let project = crate::load_project(input)?;
    let ground = !embedded
        .as_ref()
        .is_some_and(|embedded| embedded.bbl_family);
    // Several non-bbl objects take the CLI arrange outcome
    // (`OrcaSlicer.cpp:5619`): run the loaded project through the
    // existing plain-project arrange and read transforms and arrange
    // order from its result.
    let (project, orders) = if multi && ground {
        crate::plater::arrange_cli_plain_project_with_order(
            project,
            allow_rotations,
            align_to_y_axis,
        )?
    } else {
        (project, std::collections::BTreeMap::new())
    };
    let mut loaded: Vec<_> = project.objects().iter().collect();
    loaded.sort_by_key(|object| object.id());
    if loaded.len() != pairs.len() {
        return Err(deferred("expected one object"));
    }
    let mut objects = Vec::with_capacity(loaded.len());
    for (position, loaded_object) in loaded.iter().enumerate() {
        let [volume] = loaded_object.volumes() else {
            return Err(deferred("expected one object"));
        };
        let [instance] = loaded_object.instances() else {
            return Err(deferred("expected one object"));
        };
        let name = loaded_object.name();
        if name.contains(['/', '\\', '\0']) {
            return Err(deferred("object name cannot be used as a package path"));
        }
        let mesh = Mesh {
            name: name.to_owned(),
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
            paint_color: FacetsAnnotation::default(),
            paint_supports: FacetsAnnotation::default(),
            paint_seam: FacetsAnnotation::default(),
            paint_fuzzy_skin: FacetsAnnotation::default(),
            use_f32_vertices: true,
            source_offset: volume.local_mesh_center_shift(),
        };
        // The shared build-item parse already applied `_apply_transform`
        // (`bbs_3mf.cpp:4464-4472`) and the loader fold (`:2337-2358`)
        // transferred the volume offset; composing instance and volume
        // transforms covers folded and unfolded volumes alike.
        let merged = instance.transform().then(volume.transform());
        let transform = if ground {
            super::build_transform::PlainBuildTransform::ground(merged, &mesh)
        } else {
            merged
        };
        let order = orders
            .get(&(loaded_object.id(), instance.instance_id()))
            .copied()
            .unwrap_or(i32::MAX);
        let mut object = Object::unsliced(mesh, Instance::from_transform(transform), filename);
        object.parts[0].source_object = position as i32;
        objects.push((order, object));
    }
    // `rebuild_plates_after_arrangement` sorts by arrange order
    // (`PartPlate.cpp:8381`); the stable sort keeps loaded-id order for
    // objects the job did not arrange.
    objects.sort_by_key(|(order, _)| *order);
    Ok((
        objects.into_iter().map(|(_, object)| object).collect(),
        embedded,
    ))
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
