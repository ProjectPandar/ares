use crate::{
    ImportedStl, LoadSettingsRequest, LoadSettingsSliceRequest, Placement, SliceError, SlicedPlate,
};

use super::helpers::{leaf_name, unsupported, write_binary};
use super::{StlExport, geometry, repair_meshes};

pub(super) struct ArrangedExportOptions<'a> {
    pub(super) arrange: crate::CliArrangeMode,
    pub(super) orient: Option<crate::OrientationDiagnostic<'a>>,
    pub(super) arrange_options: (bool, Option<bool>),
    pub(super) repair: bool,
    pub(super) transforms: &'a [crate::CliSavedProjectTransform],
}

pub(super) enum ArrangedInput<'a> {
    Loaded {
        model: Box<ImportedStl>,
        filename: String,
    },
    Bytes {
        bytes: &'a [u8],
        filename: &'a str,
    },
}

impl ArrangedInput<'_> {
    fn filename(&self) -> &str {
        match self {
            Self::Loaded { filename, .. } => filename,
            Self::Bytes { filename, .. } => filename,
        }
    }
}

fn apply_cli_options(mut model: ImportedStl, slot: Option<i32>, clone_count: i32) -> ImportedStl {
    if let Some(slot) = slot {
        model = model.with_cli_filament_slot(Some(slot));
    }
    if clone_count > 1 {
        model = model.with_cli_clone_count(clone_count as u16);
    }
    model
}

pub(super) fn export_stls_arranged_inner<'a>(
    inputs: impl IntoIterator<Item = ArrangedInput<'a>>,
    input_paths: &[String],
    presets: LoadSettingsRequest<'a>,
    options: ArrangedExportOptions<'_>,
    (clones, filament_ids): (&[i32], &[i32]),
) -> Result<Vec<StlExport>, SliceError> {
    let ArrangedExportOptions {
        arrange,
        orient,
        arrange_options,
        repair,
        transforms,
    } = options;
    let inputs: Vec<ArrangedInput<'a>> = inputs.into_iter().collect();
    let first_filename = inputs
        .first()
        .map_or_else(String::new, |input| input.filename().to_owned());
    let mut objects = Vec::new();
    let mut mesh_slots = Vec::new();
    let mut models: Vec<crate::CliModel> = Vec::with_capacity(inputs.len());
    for (index, input) in inputs.into_iter().enumerate() {
        let filename = input.filename().to_owned();
        if !leaf_name(&filename) {
            return Err(unsupported("STL export requires a safe source filename"));
        }
        let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
        let is_stl = extension
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("oltp"));
        let is_plain = extension.is_some_and(|ext| {
            ext.eq_ignore_ascii_case("3mf")
                || ext.eq_ignore_ascii_case("obj")
                || ext.eq_ignore_ascii_case("amf")
                || ext.eq_ignore_ascii_case("drc")
        });
        if !is_stl && !is_plain {
            return Err(unsupported(
                "arranged STL export requires STL, 3MF, OBJ, AMF, or DRC input",
            ));
        }
        let input_path = input_paths
            .get(index)
            .cloned()
            .unwrap_or_else(|| filename.clone());
        let slot = filament_ids.get(index).copied().filter(|&id| id > 0);
        let clone_count = usize::try_from(clones.get(index).copied().unwrap_or(1).max(1))
            .expect("positive clone count");
        let first_mesh = objects.len();
        let (input_objects, mut new_models, slots) = match input {
            ArrangedInput::Loaded { model, .. } => loaded_arranged_input(
                *model,
                &filename,
                &input_path,
                (slot, clone_count, repair),
                (first_mesh, is_plain),
            )?,
            ArrangedInput::Bytes { bytes, .. } => bytes_arranged_input(
                bytes,
                &filename,
                &input_path,
                (slot, clone_count, repair),
                first_mesh,
            )?,
        };
        models.append(&mut new_models);
        mesh_slots.extend(slots);
        objects.extend(input_objects);
    }
    let arrange_enabled = match arrange {
        crate::CliArrangeMode::Force => true,
        crate::CliArrangeMode::Disable => false,
        crate::CliArrangeMode::Auto => objects.iter().any(|mesh| !mesh.bbl_family),
    };
    let mut sliced_plate = SlicedPlate::default();
    let overrides = presets.overrides;
    let request = LoadSettingsSliceRequest {
        filename: &first_filename,
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate: false,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides,
        placement: if arrange_enabled {
            Placement::Arrange
        } else {
            Placement::None
        },
        orient: orient.is_some(),
        sliced_plate: &mut sliced_plate,
    };
    let placements = crate::project_slice::arranged_instance_placements(
        models,
        request,
        arrange_options,
        orient,
        transforms,
    )?;
    let mut used = vec![false; objects.len()];
    let mut artifacts = Vec::with_capacity(placements.len());
    for (index, placement) in placements.into_iter().enumerate() {
        let mesh_index = mesh_slots
            .get(placement.source_index)
            .copied()
            .ok_or_else(|| unsupported("arranged STL export placement"))?;
        let first_use = !used[mesh_index];
        used[mesh_index] = true;
        let name = if placement.name.is_empty() {
            objects[mesh_index].input_file.as_str()
        } else {
            placement.name.as_str()
        };
        let mut filename = format!("obj_{}_{}", index + 1, name);
        if !filename.ends_with(".stl") {
            filename.push_str(".stl");
        }
        let bytes = write_binary(&placement.vertices, &placement.faces)?;
        artifacts.push(StlExport {
            filename,
            bytes,
            settings_parse_error: first_use
                .then(|| objects[mesh_index].settings_parse_error.take())
                .flatten(),
        });
    }
    Ok(artifacts)
}

type ArrangedInputResult =
    Result<(Vec<geometry::Mesh>, Vec<crate::CliModel>, Vec<usize>), SliceError>;

fn loaded_arranged_input(
    model: ImportedStl,
    filename: &str,
    input_path: &str,
    (slot, clone_count, repair): (Option<i32>, usize, bool),
    (first_mesh, _is_plain): (usize, bool),
) -> ArrangedInputResult {
    let mut model = apply_cli_options(model, slot, clone_count as i32);
    let mut input_objects = vec![geometry::load_imported_stl(&model, filename)?];
    for mesh in &mut input_objects {
        mesh.input_file = input_path.to_owned();
    }
    if repair {
        repair_meshes(&mut input_objects)?;
        let mesh = input_objects
            .first()
            .ok_or_else(|| unsupported("arranged STL export placement"))?;
        model.replace_volume_mesh(&mesh.vertices, &mesh.faces);
    }
    let slots = std::iter::repeat_n(first_mesh, clone_count).collect();
    Ok((
        input_objects,
        vec![crate::CliModel::Stl(Box::new(model))],
        slots,
    ))
}

fn bytes_arranged_input(
    bytes: &[u8],
    filename: &str,
    input_path: &str,
    (slot, clone_count, repair): (Option<i32>, usize, bool),
    first_mesh: usize,
) -> ArrangedInputResult {
    if geometry::is_saved_project(bytes, filename) {
        let project = crate::load_project(bytes).map_err(SliceError::model_read)?;
        let mut input_objects = geometry::saved_arranged_meshes(&project, input_path)?;
        if repair {
            repair_meshes(&mut input_objects)?;
        }
        let slots = (0..input_objects.len())
            .flat_map(|offset| std::iter::repeat_n(first_mesh + offset, clone_count))
            .collect();
        return Ok((
            input_objects,
            vec![crate::CliModel::Saved(Box::new(project))],
            slots,
        ));
    }
    let mut input_objects = geometry::load(bytes, filename, false, None)?;
    for mesh in &mut input_objects {
        mesh.input_file = input_path.to_owned();
    }
    if repair {
        repair_meshes(&mut input_objects)?;
    }
    let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
    let is_stl = extension
        .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("oltp"));
    if is_stl {
        let mut model = ImportedStl::read(bytes, filename)?;
        if repair {
            let mesh = input_objects
                .first()
                .ok_or_else(|| unsupported("arranged STL export placement"))?;
            model.replace_volume_mesh(&mesh.vertices, &mesh.faces);
        }
        let slots = std::iter::repeat_n(first_mesh, clone_count).collect();
        let model = apply_cli_options(model, slot, clone_count as i32);
        return Ok((
            input_objects,
            vec![crate::CliModel::Stl(Box::new(model))],
            slots,
        ));
    }
    let is_plain_3mf = extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
    let multi_volume_plain = is_plain_3mf
        && clone_count == 1
        && slot.is_none()
        && !repair
        && input_objects
            .iter()
            .any(|mesh| mesh.format.is_none() && !mesh.plain_instances.is_empty());
    let mut models = Vec::new();
    let mut slots = Vec::new();
    if multi_volume_plain {
        models.push(geometry::plain_cli_model(bytes, filename)?);
        for offset in 0..input_objects.len() {
            slots.extend(std::iter::repeat_n(first_mesh + offset, clone_count));
        }
    } else {
        for (offset, mesh) in input_objects.iter().enumerate() {
            let model = geometry::orientation_model(mesh);
            models.push(crate::CliModel::Stl(Box::new(apply_cli_options(
                model,
                slot,
                clone_count as i32,
            ))));
            slots.extend(std::iter::repeat_n(first_mesh + offset, clone_count));
        }
    }
    Ok((input_objects, models, slots))
}
