use super::*;

pub(crate) struct PlainEmbedded {
    pub settings: Option<crate::project::raw_settings::ProjectSettingsRaw>,
    pub bbl_family: bool,
    pub metadata: std::collections::BTreeMap<String, String>,
}

pub(crate) fn load(
    input: &[u8],
    filename: &str,
) -> Result<(Object, Option<PlainEmbedded>), SliceError> {
    if filename.to_ascii_lowercase().ends_with(".stl") {
        return stl(input, filename).map(|object| (object, None));
    }
    if !filename.to_ascii_lowercase().ends_with(".3mf") {
        return Err(deferred("expected an STL or a plain 3MF"));
    }
    plain(input, filename)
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

fn plain(input: &[u8], filename: &str) -> Result<(Object, Option<PlainEmbedded>), SliceError> {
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
    let doc: ModelDocument<Build<PlainBuildTransform>> =
        quick_xml::de::from_reader(model_bytes.as_slice())
            .map_err(|err| invalid(err.to_string()))?;
    doc.validate()?;
    let [object] = doc.resources.objects.as_slice() else {
        return Err(deferred("expected one object"));
    };
    let [item] = doc.build.items.as_slice() else {
        return Err(deferred("expected one build item"));
    };
    let Some(geometry) = &object.mesh else {
        return Err(deferred("object components"));
    };
    if !doc.required_extensions.is_empty()
        || doc
            .metadata
            .iter()
            .any(|entry| !matches!(entry.name.as_str(), "Application" | "OrcaSlicer"))
        || !doc.resources.color_groups.is_empty()
        || object.pid != 0
        || object.object_type != super::super::super::model_xml::ModelObjectType::Model
        || item.object_id != object.id
        || item.path.is_some()
        || !item.printable
        || geometry.triangles.triangles.iter().any(|tri| {
            tri.paint_supports != Default::default()
                || tri.paint_color != Default::default()
                || tri.paint_fuzzy_skin != Default::default()
                || !tri.face_property.is_empty()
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
    let factor = doc.unit.millimeter_factor();
    // bbs_3mf.cpp:2304 names an unnamed object "Object_" + (model_object_idx + 1);
    // the index is 0 here (:3914, :4388) because this route admits one object.
    let name = if object.name.is_empty() {
        "Object_1"
    } else {
        &object.name
    };
    if name.contains(['/', '\\', '\0']) {
        return Err(deferred("object name cannot be used as a package path"));
    }
    let mut mesh = Mesh {
        name: name.to_owned(),
        vertices: geometry
            .vertices
            .vertices
            .iter()
            .map(|p| [p.x * factor, p.y * factor, p.z * factor])
            .collect(),
        triangles: geometry
            .triangles
            .triangles
            .iter()
            .map(|tri| [tri.v1 as usize, tri.v2 as usize, tri.v3 as usize])
            .collect(),
        paint_color: FacetsAnnotation::default(),
        paint_supports: FacetsAnnotation::default(),
        paint_seam: FacetsAnnotation::default(),
        paint_fuzzy_skin: FacetsAnnotation::default(),
        use_f32_vertices: false,
        source_offset: [0.0; 3],
    };
    indexed_winding::flip_if_negative(&mesh.vertices, &mut mesh.triangles, std::convert::identity);
    mesh.source_offset = mesh.center()?;
    let ground = !embedded
        .as_ref()
        .is_some_and(|embedded| embedded.bbl_family);
    let transform = item.transform.place(&mesh, ground);
    Ok((
        Object::unsliced(mesh, Instance::from_transform(transform), filename),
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
