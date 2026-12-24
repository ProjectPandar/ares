use crate::project::StlUnit;
use crate::{
    ImportedStl, LoadSettingsRequest, LoadSettingsSliceRequest, Placement, SliceError, SlicedPlate,
};

use super::helpers::{leaf_name, unsupported, write_binary};
use super::{StlExport, geometry, repair_meshes};

pub(super) struct ArrangedExportOptions<'a> {
    pub(super) convert_unit: bool,
    pub(super) arrange: crate::CliArrangeMode,
    pub(super) orient: Option<crate::OrientationDiagnostic<'a>>,
    pub(super) arrange_options: (bool, Option<bool>),
    pub(super) repair: bool,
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
        convert_unit,
        arrange,
        orient,
        arrange_options,
        repair,
    } = options;
    let inputs: Vec<ArrangedInput<'a>> = inputs.into_iter().collect();
    // OrcaSlicer.cpp:4040-4055 merges every model into one before
    // dispatch, so the convert_unit transform at :4961-4972 decides
    // the unit once over all objects (meters first, else inches).
    let volumes = if convert_unit {
        let mut volumes = Vec::with_capacity(inputs.len());
        for input in &inputs {
            match input {
                ArrangedInput::Loaded { model, .. } => {
                    volumes.push(model.solid_volume().into_iter().collect::<Vec<_>>());
                }
                ArrangedInput::Bytes { bytes, filename } => {
                    volumes.push(geometry::solid_volumes(bytes, filename)?);
                }
            }
        }
        Some(volumes)
    } else {
        None
    };
    // Upstream decides the mode over every object of the model
    // (Model.cpp:978-1028): any object below the meter threshold
    // is meters, else any below the inch threshold is imperial.
    let merged_unit = volumes.as_ref().and_then(|volumes| {
        StlUnit::infer_from_solid_volumes(&volumes.iter().flatten().copied().collect::<Vec<_>>())
    });
    let first_filename = inputs
        .first()
        .map(|input| input.filename().to_owned())
        .unwrap_or_default();
    let mut objects = Vec::new();
    let mut mesh_slots = Vec::new();
    let mut models = Vec::with_capacity(inputs.len());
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
        let unit = match (convert_unit, merged_unit) {
            (true, Some(unit))
                if StlUnit::infer_from_solid_volumes(
                    &volumes.as_ref().expect("collected above")[index],
                ) == Some(unit) =>
            {
                Some(unit)
            }
            _ => None,
        };
        let input_path = input_paths
            .get(index)
            .cloned()
            .unwrap_or_else(|| filename.clone());
        let slot = filament_ids.get(index).copied().filter(|&id| id > 0);
        let clone_count = usize::try_from(clones.get(index).copied().unwrap_or(1).max(1))
            .expect("positive clone count");
        let first_mesh = objects.len();
        let first_model = models.len();
        let mut input_objects = match input {
            ArrangedInput::Loaded { model, .. } => {
                let mut model = apply_cli_options(*model, slot, clone_count as i32);
                let mut objects = vec![geometry::load_imported_stl(&model, &filename, unit)?];
                for mesh in &mut objects {
                    mesh.input_file.clone_from(&input_path);
                }
                if repair {
                    repair_meshes(&mut objects)?;
                }
                if let Some(unit) = unit {
                    model.convert_to_millimeters(unit);
                }
                if repair {
                    let mesh = objects
                        .first()
                        .ok_or_else(|| unsupported("arranged STL export placement"))?;
                    model.replace_volume_mesh(&mesh.vertices, &mesh.faces);
                }
                models.push(model);
                objects
            }
            ArrangedInput::Bytes { bytes, .. } => {
                let (objects, mut new_models) = load_bytes_input(
                    (bytes, &filename, &input_path),
                    (unit, repair),
                    (is_stl, slot, clone_count as i32),
                )?;
                models.append(&mut new_models);
                objects
            }
        };
        for mesh in &mut input_objects {
            mesh.input_file.clone_from(&input_path);
        }
        if input_objects.iter().any(|mesh| mesh.from_saved_project) {
            return Err(unsupported("saved STL export does not support arrangement"));
        }
        let added = models.len() - first_model;
        if added == 1 {
            mesh_slots.extend(std::iter::repeat_n(first_mesh, clone_count));
        } else {
            for offset in 0..added {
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
        let mesh = &mut objects[mesh_index];
        let mut vertices = Vec::new();
        let mut faces = Vec::new();
        for placed in &placement.instances {
            let part = if orient.is_some()
                || mesh.unit_converted
                || !mesh.plain_instances.is_empty()
                || mesh.format.is_some()
            {
                // Orientation rotates volumes, not instances
                // (`ModelObject::rotate`, `Model.cpp:1883-1894`): apply the
                // loaded volume transform under the instance matrix.
                mesh.oriented_vertices(placed.instance, placed.volume)
            } else {
                mesh.arranged_vertices(placed.instance)
            };
            let base = vertices.len();
            vertices.extend(part);
            faces.extend(mesh.faces.iter().map(|face| face.map(|index| index + base)));
        }
        let mut filename = format!("obj_{}_{}", index + 1, placement.name);
        if !filename.ends_with(".stl") {
            filename.push_str(".stl");
        }
        let bytes = write_binary(&vertices, &faces)?;
        artifacts.push(StlExport {
            filename,
            bytes,
            settings_parse_error: first_use
                .then(|| mesh.settings_parse_error.take())
                .flatten(),
        });
    }
    Ok(artifacts)
}

fn load_bytes_input(
    (bytes, filename, input_path): (&[u8], &str, &str),
    (unit, repair): (Option<StlUnit>, bool),
    (is_stl, slot, clone_count): (bool, Option<i32>, i32),
) -> Result<(Vec<geometry::Mesh>, Vec<ImportedStl>), SliceError> {
    let mut objects = geometry::load(bytes, filename, unit, false, None)?;
    for mesh in &mut objects {
        mesh.input_file = input_path.to_owned();
    }
    if objects.iter().any(|mesh| mesh.from_saved_project) {
        return Err(unsupported("saved STL export does not support arrangement"));
    }
    if repair {
        repair_meshes(&mut objects)?;
    }
    if !is_stl {
        let models = objects
            .iter()
            .map(geometry::orientation_model)
            .map(|model| apply_cli_options(model, slot, clone_count))
            .collect();
        return Ok((objects, models));
    }
    let mut model = ImportedStl::read(bytes, filename)?;
    if let Some(unit) = unit {
        model.convert_to_millimeters(unit);
    }
    if repair {
        let mesh = objects
            .first()
            .ok_or_else(|| unsupported("arranged STL export placement"))?;
        model.replace_volume_mesh(&mesh.vertices, &mesh.faces);
    }
    Ok((objects, vec![apply_cli_options(model, slot, clone_count)]))
}
