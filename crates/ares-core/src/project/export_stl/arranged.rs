use crate::{
    ImportedStl, LoadSettingsRequest, LoadSettingsSliceRequest, Placement, SliceError, SlicedPlate,
};

use super::helpers::{leaf_name, unsupported, write_binary};
use super::{StlExport, geometry, repair_meshes};

pub(super) struct ArrangedExportOptions<'a> {
    pub(super) arrange: crate::CliArrangeMode,
    pub(super) orient: bool,
    pub(super) arrange_options: (bool, Option<bool>),
    pub(super) repair: bool,
    pub(super) transforms: &'a [crate::CliSavedProjectTransform],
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
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    input_paths: &[String],
    presets: LoadSettingsRequest<'a>,
    options: ArrangedExportOptions<'a>,
    (clones, filament_ids): (&[i32], &[i32]),
) -> Result<Vec<StlExport>, SliceError> {
    let ArrangedExportOptions {
        arrange,
        orient,
        arrange_options,
        repair,
        transforms,
    } = options;
    let inputs: Vec<(&[u8], &str)> = inputs.into_iter().collect();
    let mut objects = Vec::new();
    let mut mesh_slots = Vec::new();
    let mut models: Vec<crate::CliModel> = Vec::with_capacity(inputs.len());
    for (index, (input, filename)) in inputs.iter().enumerate() {
        if !leaf_name(filename) {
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
            .unwrap_or_else(|| (*filename).to_owned());
        let slot = filament_ids.get(index).copied().filter(|&id| id > 0);
        let clone_count = usize::try_from(clones.get(index).copied().unwrap_or(1).max(1))
            .expect("positive clone count");
        let first_mesh = objects.len();
        if geometry::is_saved_project(input, filename) {
            let project = crate::load_project(input).map_err(SliceError::model_read)?;
            let mut input_objects = geometry::saved_arranged_meshes(&project, &input_path)?;
            if repair {
                repair_meshes(&mut input_objects)?;
            }
            for offset in 0..input_objects.len() {
                mesh_slots.extend(std::iter::repeat_n(first_mesh + offset, clone_count));
            }
            objects.extend(input_objects);
            models.push(crate::CliModel::Saved(Box::new(project)));
            continue;
        }
        let mut input_objects = geometry::load(input, filename, false, None)?;
        for mesh in &mut input_objects {
            mesh.input_file.clone_from(&input_path);
        }
        if repair {
            repair_meshes(&mut input_objects)?;
        }
        if is_stl {
            let mut model = ImportedStl::read(input, filename)?;
            if repair {
                let mesh = input_objects
                    .first()
                    .ok_or_else(|| unsupported("arranged STL export placement"))?;
                model.replace_volume_mesh(&mesh.vertices, &mesh.faces);
            }
            models.push(crate::CliModel::Stl(Box::new(apply_cli_options(
                model,
                slot,
                clone_count as i32,
            ))));
            mesh_slots.extend(std::iter::repeat_n(first_mesh, clone_count));
            objects.extend(input_objects);
            continue;
        }
        let is_plain_3mf = extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
        let multi_volume_plain = is_plain_3mf
            && clone_count == 1
            && slot.is_none()
            && !repair
            && input_objects
                .iter()
                .any(|mesh| mesh.format.is_none() && !mesh.plain_instances.is_empty());
        if multi_volume_plain {
            models.push(geometry::plain_cli_model(input, filename)?);
            for offset in 0..input_objects.len() {
                mesh_slots.extend(std::iter::repeat_n(first_mesh + offset, clone_count));
            }
        } else {
            for (offset, mesh) in input_objects.iter().enumerate() {
                let model = geometry::orientation_model(mesh);
                models.push(crate::CliModel::Stl(Box::new(apply_cli_options(
                    model,
                    slot,
                    clone_count as i32,
                ))));
                mesh_slots.extend(std::iter::repeat_n(first_mesh + offset, clone_count));
            }
        }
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
        filename: inputs.first().map_or("", |(_, name)| name),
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
        orient,
        sliced_plate: &mut sliced_plate,
    };
    let placements = crate::project_slice::arranged_instance_placements(
        models,
        request,
        arrange_options,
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
        let mut filename = format!("obj_{}_{}", index + 1, placement.name);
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
