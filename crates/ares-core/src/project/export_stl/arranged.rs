use crate::project::StlUnit;
use crate::{
    ImportedStl, LoadSettingsRequest, LoadSettingsSliceRequest, Placement, SliceError, SlicedPlate,
};

use super::helpers::{leaf_name, unsupported, write_binary};
use super::{StlExport, geometry, repair_meshes};

pub(super) struct ArrangedExportOptions {
    pub(super) convert_unit: bool,
    pub(super) arrange: crate::CliArrangeMode,
    pub(super) orient: bool,
    pub(super) arrange_options: (bool, Option<bool>),
    pub(super) repair: bool,
}

fn clone_base_name(name: &str) -> &str {
    let Some((prefix, suffix)) = name.rsplit_once('_') else {
        return name;
    };
    if !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        prefix
    } else {
        name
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
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    input_paths: &[String],
    presets: LoadSettingsRequest<'a>,
    options: ArrangedExportOptions,
    (clones, filament_ids): (&[i32], &[i32]),
) -> Result<Vec<StlExport>, SliceError> {
    let ArrangedExportOptions {
        convert_unit,
        arrange,
        orient,
        arrange_options,
        repair,
    } = options;
    let inputs: Vec<(&[u8], &str)> = inputs.into_iter().collect();
    // OrcaSlicer.cpp:4040-4055 merges every model into one before
    // dispatch, so the convert_unit transform at :4961-4972 decides
    // the unit once over all objects (meters first, else inches).
    let volumes = if convert_unit {
        let mut volumes = Vec::with_capacity(inputs.len());
        for (input, filename) in &inputs {
            volumes.push(geometry::solid_volumes(input, filename)?);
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
    let mut objects = Vec::new();
    let mut models = Vec::with_capacity(inputs.len());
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
        let mut input_objects = geometry::load(input, filename, unit, false, None)?;
        let input_path = input_paths
            .get(index)
            .cloned()
            .unwrap_or_else(|| (*filename).to_owned());
        for mesh in &mut input_objects {
            mesh.input_file.clone_from(&input_path);
        }
        if input_objects.iter().any(|mesh| mesh.from_saved_project) {
            return Err(unsupported("saved STL export does not support arrangement"));
        }
        if repair {
            repair_meshes(&mut input_objects)?;
        }
        let slot = filament_ids.get(index).copied().filter(|&id| id > 0);
        let clone_count = clones.get(index).copied().unwrap_or(1).max(1);
        if is_stl {
            let mut model = ImportedStl::read(input, filename)?;
            if let Some(unit) = unit {
                model.convert_to_millimeters(unit);
            }
            if repair {
                let mesh = input_objects
                    .first()
                    .ok_or_else(|| unsupported("arranged STL export placement"))?;
                model.replace_volume_mesh(&mesh.vertices, &mesh.faces);
            }
            models.push(apply_cli_options(model, slot, clone_count));
        } else {
            for mesh in &input_objects {
                let model = geometry::orientation_model(mesh);
                models.push(apply_cli_options(model, slot, clone_count));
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
    let placements =
        crate::project_slice::arranged_instance_placements(models, request, arrange_options)?;
    let mut pool = objects;
    let mut used = vec![false; pool.len()];
    let matches = |mesh: &geometry::Mesh, name: &str| {
        mesh.name
            .strip_suffix(".stl")
            .unwrap_or(&mesh.name)
            .eq_ignore_ascii_case(name)
            || mesh.name.eq_ignore_ascii_case(name)
    };
    let mut artifacts = Vec::with_capacity(placements.len());
    for (index, placement) in placements.into_iter().enumerate() {
        let base = clone_base_name(&placement.name);
        let mesh_index = pool
            .iter()
            .enumerate()
            .position(|(index, mesh)| !used[index] && matches(mesh, &placement.name))
            .or_else(|| pool.iter().position(|mesh| matches(mesh, base)))
            .ok_or_else(|| unsupported("arranged STL export placement"))?;
        let first_use = !used[mesh_index];
        used[mesh_index] = true;
        let mesh = &mut pool[mesh_index];
        let mut vertices = Vec::new();
        let mut faces = Vec::new();
        for placed in &placement.instances {
            let part = if orient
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
