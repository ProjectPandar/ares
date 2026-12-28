use super::super::{project_settings::unsliced_stl_settings, write_project_settings_raw};
use super::plain_labels::{PlainLoad, arranged_plates};
use super::*;

mod build;
mod cli_input;
pub(super) use build::FinishPlainLoad;
pub(super) use build::finish_plain_load;
pub(crate) use build::plain_loaded_object;
use cli_input::cli_input;

pub(crate) struct PlainEmbedded {
    pub settings: Option<crate::project::raw_settings::ProjectSettingsRaw>,
    pub bbl_family: bool,
    pub metadata: std::collections::BTreeMap<String, String>,
}

pub(crate) fn load_with_presets(
    input: &[u8],
    filename: &str,
    options: PlainLoadOptions<'_>,
    presets: &crate::LoadSettingsRequest<'_>,
    overrides: &crate::ConfigOverrides,
) -> Result<PlainLoad, SliceError> {
    if filename.to_ascii_lowercase().ends_with(".stl") {
        let model = crate::Project::from_stl_objects("", Vec::new());
        let project = compose_plain(model, filename, presets, overrides, options.uptodate)?;
        let settings = composed_settings(&project, overrides, options.uptodate)?;
        return stl(input, filename).map(|object| PlainLoad {
            objects: vec![object],
            settings: Some(settings),
            embedded: None,
            mesh_resources: None,
            plates: Vec::new(),
            project_presets: Vec::new(),
            writer_members: super::plain_labels::PlainWriterMembers::default(),
        });
    }
    if filename.to_ascii_lowercase().ends_with(".obj") {
        return obj(input, filename, options, presets, overrides);
    }
    if filename.to_ascii_lowercase().ends_with(".amf") {
        return amf(input, filename, options, presets, overrides);
    }
    if filename.to_ascii_lowercase().ends_with(".drc") {
        return drc(input, filename, options, presets, overrides);
    }
    if !filename.to_ascii_lowercase().ends_with(".3mf") {
        return Err(super::unsupported_cli_format());
    }
    plain(input, filename, options, presets, overrides)
}

/// Apply the preset files to a loaded model. A 3MF without them keeps the
/// configuration it was loaded with.
pub(super) fn compose_plain(
    project: crate::Project,
    filename: &str,
    presets: &crate::LoadSettingsRequest<'_>,
    overrides: &crate::ConfigOverrides,
    uptodate: bool,
) -> Result<crate::Project, SliceError> {
    if !composes_presets(filename, presets) {
        return Ok(project);
    }
    let request = crate::LoadSettingsSliceRequest {
        filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement: crate::profiles::Placement::None,
        orient: false,
        sliced_plate: &mut Default::default(),
    };
    crate::profiles::entry::load_settings::compose_project_for_model(&project, request, Ok)
}

pub(super) fn composes_presets(filename: &str, presets: &crate::LoadSettingsRequest<'_>) -> bool {
    !presets.settings.is_empty()
        || !presets.filaments.is_empty()
        || !filename.to_ascii_lowercase().ends_with(".3mf")
}

/// `Metadata/project_settings.config` of a project composed from preset files
/// (`OrcaSlicer.cpp:3849-4023,4226-4283`).
pub(super) fn composed_settings(
    project: &crate::Project,
    overrides: &crate::ConfigOverrides,
    uptodate: bool,
) -> Result<Vec<u8>, SliceError> {
    project
        .settings()
        .validate_loaded_config(&project.documents().project_settings_raw, true)?;
    write_project_settings_raw(&unsliced_stl_settings(project, uptodate, overrides)?)
}

fn stl(input: &[u8], filename: &str) -> Result<Object, SliceError> {
    let loaded = crate::stl::load(input)?;
    if loaded.has_non_finite_vertex() {
        return Err(SliceError::NonFiniteStlGeometry);
    }
    let mut mesh = Mesh {
        name: filename.to_owned(),
        vertices: loaded.vertices,
        triangles: loaded
            .triangles
            .iter()
            .map(|face| face.map(|index| index as usize))
            .collect(),
        paint_color: FacetsAnnotation::default(),
        paint_supports: FacetsAnnotation::default(),
        paint_seam: FacetsAnnotation::default(),
        paint_fuzzy_skin: FacetsAnnotation::default(),
        use_f32_vertices: false,
        source_offset: [0.0; 3],
        loaded: None,
    };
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
    pub(crate) embedded: Option<PlainEmbedded>,
    pub(crate) settings_parse_error: Option<String>,
    pub(crate) has_model_settings: bool,
}
pub(crate) fn prepare_plain(
    input: &[u8],
    filename: &str,
    plate: Option<u32>,
) -> Result<PreparedPlain, SliceError> {
    let mut archive =
        ProjectArchive::open(input, ArchiveLimits::PROJECT).map_err(SliceError::model_read)?;
    let has_model_settings = archive
        .locate(&PackagePath::entry(b"Metadata/model_settings.config")?)
        .is_some();
    let relationships = archive
        .read(&PackagePath::entry(b"_rels/.rels")?)
        .map_err(SliceError::model_read)?;
    let relationships: super::super::super::relationships::Relationships =
        crate::project::xml::deserialize_xml(
            &relationships,
            crate::project::xml::XmlRole::Relationships,
        )
        .map_err(SliceError::model_read)?;
    let root = PackagePath::root();
    let model_path = relationships
        .resolve_required(
            &root,
            super::super::super::relationships::MODEL_RELATIONSHIP_TYPE,
        )
        .map_err(SliceError::model_read)?;
    let model_bytes = archive.read(&model_path).map_err(SliceError::model_read)?;
    // The shared model parse (`XmlRole::Model`) applies the `p:path`
    // literal-view mapping the loader reads (`bbs_3mf.cpp:327`,
    // `:4118-4134`); a bare reader parse would miss build-item paths.
    let doc: ModelDocument<Build<PlainBuildTransform>> =
        deserialize_xml(&model_bytes, XmlRole::Model).map_err(SliceError::model_read)?;
    doc.validate().map_err(SliceError::model_read)?;
    if doc.build.items.is_empty() {
        return Err(SliceError::model_read(invalid("expected one build item")));
    }
    // Build items may repeat an object, name a component-only resource, and
    // leave resource objects unreferenced (`bbs_3mf.cpp:2140-2188`, `:3750-3755`,
    // `:4361-4392`); the loaded project supplies component expansion.
    let bbl_family = crate::project::load::is_bbl_family_metadata(&doc.metadata);
    let published = crate::project::load::is_published_3mf_metadata(&doc.metadata);
    let root_model = PackagePath::entry(MODEL.as_bytes()).map_err(SliceError::model_read)?;
    for item in &doc.build.items {
        if let Some(path) = item.path.as_deref() {
            if root_model.resolve(path).map_err(SliceError::model_read)? == root_model {
                return Err(SliceError::model_read(invalid("build item path")));
            }
            continue;
        }
        if !doc
            .resources
            .objects
            .iter()
            .any(|object| object.id == item.object_id)
        {
            return Err(SliceError::model_read(invalid("expected one object")));
        }
    }
    let metadata: std::collections::BTreeMap<String, String> = doc
        .metadata
        .iter()
        .map(|entry| (entry.name.clone(), entry.value.clone()))
        .collect();
    let embedded = if let Some(bytes) = crate::project::load::read_optional(&mut archive, SETTINGS)?
    {
        // bbs_3mf.cpp:2806-2810: a failed load_from_json records the error
        // and returns; the caller at :2042-2044 continues with the config
        // as it stands (empty here, completed from defaults downstream at
        // OrcaSlicer.cpp:4255-4256). The recorded error is not observable
        // on this route (Native exits 0 silently), so the parse attempt
        // is abandoned and the empty config stands.
        let mut settings =
            match crate::project::raw_settings::ProjectSettingsRaw::from_embedded_json(&bytes) {
                Ok((settings, _)) => settings,
                Err(crate::options::json_deserialize::EmbeddedLoadError::Refusal(message)) => {
                    return Err(SliceError::InvalidInput(message));
                }
                Err(_) => crate::project::raw_settings::ProjectSettingsRaw::default(),
            };
        if bbl_family {
            crate::project::load::initialize_bbl_family_defaults(&mut settings);
        }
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
    let (mut project, _) = crate::project::load_project_with_preparation(
        input,
        &crate::ConfigOverrides::default(),
        filename,
    )?;
    if project.has_plate_records
        && let Some(plate) = plate.filter(|&plate| plate > 0)
    {
        project.prepare_import_scope(Some(plate));
    }
    let settings_parse_error = project
        .documents()
        .project_settings_raw
        .embedded_parse_error()
        .map(str::to_owned);
    Ok(PreparedPlain {
        project,
        bbl_family,
        published,
        embedded,
        settings_parse_error,
        has_model_settings,
    })
}

fn obj(
    input: &[u8],
    filename: &str,
    options: PlainLoadOptions<'_>,
    presets: &crate::LoadSettingsRequest<'_>,
    overrides: &crate::ConfigOverrides,
) -> Result<PlainLoad, SliceError> {
    let model = cli_input(crate::CliModel::obj(input, filename)?, &options, 0);
    let project = crate::Project::from_cli_models(vec![model]);
    finish_plain_load(FinishPlainLoad {
        project,
        filename,
        options,
        presets,
        overrides,
        embedded: None,
        ground: true,
        published: false,
        fresh: None,
        obj_offsets: true,
        source_origins: None,
        saved_count: 0,
        ground_from: 0,
    })
}

fn amf(
    input: &[u8],
    filename: &str,
    options: PlainLoadOptions<'_>,
    presets: &crate::LoadSettingsRequest<'_>,
    overrides: &crate::ConfigOverrides,
) -> Result<PlainLoad, SliceError> {
    let (model, _) = crate::CliModel::amf(input, filename)?;
    let model = cli_input(model, &options, 0);
    let project = crate::Project::from_cli_models(vec![model]);
    finish_plain_load(FinishPlainLoad {
        project,
        filename,
        options,
        presets,
        overrides,
        embedded: None,
        ground: true,
        published: false,
        fresh: None,
        obj_offsets: true,
        source_origins: None,
        saved_count: 0,
        ground_from: 0,
    })
}

fn drc(
    input: &[u8],
    filename: &str,
    options: PlainLoadOptions<'_>,
    presets: &crate::LoadSettingsRequest<'_>,
    overrides: &crate::ConfigOverrides,
) -> Result<PlainLoad, SliceError> {
    let model = cli_input(crate::CliModel::drc(input, filename)?, &options, 0);
    let project = crate::Project::from_cli_models(vec![model]);
    finish_plain_load(FinishPlainLoad {
        project,
        filename,
        options,
        presets,
        overrides,
        embedded: None,
        ground: true,
        published: false,
        fresh: None,
        obj_offsets: true,
        source_origins: None,
        saved_count: 0,
        ground_from: 0,
    })
}

fn plain(
    input: &[u8],
    filename: &str,
    options: PlainLoadOptions<'_>,
    presets: &crate::LoadSettingsRequest<'_>,
    overrides: &crate::ConfigOverrides,
) -> Result<PlainLoad, SliceError> {
    let PreparedPlain {
        project,
        bbl_family,
        published,
        embedded,
        ..
    } = prepare_plain(input, filename, options.plate)?;
    finish_plain_load(FinishPlainLoad {
        project,
        filename,
        options,
        presets,
        overrides,
        embedded,
        ground: !bbl_family,
        published,
        fresh: None,
        obj_offsets: false,
        source_origins: None,
        saved_count: 0,
        ground_from: 0,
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
            let center = (f64::from(min) + f64::from(max)) * 0.5;
            let shift = center as f32;
            for vertex in &mut self.vertices {
                vertex[axis] -= shift;
            }
            *offset = center;
        }
        Ok(offset)
    }
}
