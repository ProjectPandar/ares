mod geometry;
mod helpers;
mod repair;

pub(crate) use helpers::exact_cleanup_indexed_sliced;
use helpers::*;

use crate::project::{Project, ProjectVolumeType, StlUnit};
use crate::{
    ConfigOverrides, ImportedStl, LoadSettingsRequest, LoadSettingsSliceRequest, Placement,
    SliceError, SlicedPlate,
};

/// One object produced by the Native CLI's binary STL action.
#[derive(Debug)]
pub struct StlExport {
    /// Native per-object filename, including the one-based index and extension.
    pub filename: String,
    pub bytes: Vec<u8>,
}

/// Export the objects of one STL or plain 3MF as ordered binary STL artifacts.
/// `filename` is a source basename, not a path. This API performs no file I/O.
/// Explicit repair is limited to exact cleanup of a single convex shell per object.
/// Unsupported geometry or combinations are rejected without producing artifacts.
pub fn export_stl(
    input: &[u8],
    filename: &str,
    repair: bool,
) -> Result<Vec<StlExport>, SliceError> {
    export_stls([(input, filename)], repair, false)
}

/// Export the merged objects of positional STL and plain 3MF models, in input order.
/// Each input pairs its contents with its source basename. Orientation
/// (`--orient 1`) rotates volumes before writing and requires STL or
/// plain 3MF inputs.
pub fn export_stls<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    repair: bool,
    orient: bool,
) -> Result<Vec<StlExport>, SliceError> {
    export_models(inputs, repair, false, orient)
}

/// Whether the input is a saved-project 3MF (its archive carries
/// `Metadata/model_settings.config`), as opposed to a plain 3MF or STL.
pub fn is_saved_project_input(input: &[u8], filename: &str) -> bool {
    geometry::is_saved_project(input, filename)
}

/// Export the merged objects of positional STL models, applying the
/// inferred meter or inch conversion before writing. The unit is
/// decided once over every input: meter-scale inputs convert when any
/// input is meter-scale, otherwise imperial-scale inputs convert, and
/// an input above both thresholds is exported unchanged. Each input
/// pairs its contents with its source basename. Orientation
/// (`--orient 1`) applies after conversion, as upstream.
pub fn export_stls_with_unit_conversion<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    orient: bool,
) -> Result<Vec<StlExport>, SliceError> {
    export_models(inputs, false, true, orient)
}

/// Export STL and plain 3MF inputs with the default arranged placement
/// applied, in arranged model order. Preset composition and bed inputs
/// come from the loaded presets exactly as on the direct slice route.
/// Anything else stays on the caller's raw route.
pub fn export_stls_arranged<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: LoadSettingsRequest<'a>,
    orient: bool,
    arrange_options: (bool, Option<bool>),
) -> Result<Vec<StlExport>, SliceError> {
    export_stls_arranged_inner(inputs, presets, false, orient, arrange_options)
}

/// Export STL inputs with inferred unit conversion applied before the
/// default arrange, in arranged model order. The unit is decided once
/// over every input and applied to both loaders on the inputs that
/// infer to it. Preset composition and bed inputs come from the loaded
/// presets exactly as on the direct slice route.
pub fn export_stls_arranged_with_unit_conversion<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: LoadSettingsRequest<'a>,
    orient: bool,
    arrange_options: (bool, Option<bool>),
) -> Result<Vec<StlExport>, SliceError> {
    export_stls_arranged_inner(inputs, presets, true, orient, arrange_options)
}

fn export_stls_arranged_inner<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: LoadSettingsRequest<'a>,
    convert_unit: bool,
    orient: bool,
    arrange_options: (bool, Option<bool>),
) -> Result<Vec<StlExport>, SliceError> {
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
        let is_stl = extension.is_some_and(|ext| ext.eq_ignore_ascii_case("stl"));
        let is_plain = extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
        if !is_stl && !is_plain {
            return Err(unsupported(
                "arranged STL export requires STL or plain 3MF input",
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
        let input_objects = geometry::load(input, filename, unit)?;
        if input_objects.iter().any(|mesh| mesh.from_saved_project) {
            return Err(unsupported("saved STL export does not support arrangement"));
        }
        for mesh in &input_objects {
            mesh.require_translation_only()?;
        }
        if is_stl {
            let mut model = ImportedStl::read(input, filename)?;
            if let Some(unit) = unit {
                model.convert_to_millimeters(unit);
            }
            models.push(model);
        } else {
            models.extend(input_objects.iter().map(geometry::orientation_model));
        }
        objects.extend(input_objects);
    }
    let mut sliced_plate = SlicedPlate::default();
    let overrides = ConfigOverrides::default();
    let request = LoadSettingsSliceRequest {
        filename: inputs.first().map_or("", |(_, name)| name),
        catalog_json: None,
        loaded_sources: presets.loaded_sources,
        uptodate: false,
        settings: presets.settings,
        filaments: presets.filaments,
        plate: None,
        overrides: &overrides,
        placement: Placement::Arrange,
        orient,
        sliced_plate: &mut sliced_plate,
    };
    let placements =
        crate::project_slice::arranged_instance_placements(models, request, arrange_options)?;
    if placements.len() != objects.len() {
        return Err(unsupported("arranged STL export placement"));
    }
    let mut pool: Vec<Option<geometry::Mesh>> = objects.into_iter().map(Some).collect();
    let mut artifacts = Vec::with_capacity(placements.len());
    for (index, placement) in placements.into_iter().enumerate() {
        let mesh_index = pool
            .iter()
            .position(|mesh| {
                mesh.as_ref().is_some_and(|mesh| {
                    mesh.name
                        .strip_suffix(".stl")
                        .unwrap_or(&mesh.name)
                        .eq_ignore_ascii_case(&placement.name)
                        || mesh.name.eq_ignore_ascii_case(&placement.name)
                })
            })
            .ok_or_else(|| unsupported("arranged STL export placement"))?;
        let mesh = pool[mesh_index].take().expect("position checked above");
        let vertices = if orient || mesh.unit_converted || mesh.plain_item.is_some() {
            // Orientation rotates volumes, not instances
            // (`ModelObject::rotate`, `Model.cpp:1883-1894`): apply the
            // loaded volume transform under the instance matrix.
            mesh.oriented_vertices(placement.instance, placement.volume)
        } else {
            mesh.arranged_vertices(placement.instance)
        };
        let mut filename = format!("obj_{}_{}", index + 1, mesh.name);
        if !filename.ends_with(".stl") {
            filename.push_str(".stl");
        }
        let bytes = write_binary(&vertices, &mesh.faces)?;
        artifacts.push(StlExport { filename, bytes });
    }
    Ok(artifacts)
}

fn export_models<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    repair: bool,
    convert_unit: bool,
    orient: bool,
) -> Result<Vec<StlExport>, SliceError> {
    if orient && repair {
        return Err(unsupported("STL export orientation with repair"));
    }
    let inputs: Vec<(&[u8], &str)> = inputs.into_iter().collect();
    let mut objects = Vec::new();
    let mut models = Vec::new();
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
    for (index, (input, filename)) in inputs.iter().enumerate() {
        if !leaf_name(filename) {
            return Err(unsupported("STL export requires a safe source filename"));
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
        let extension = filename.rsplit_once('.').map(|(_, ext)| ext);
        let is_stl = extension.is_some_and(|ext| ext.eq_ignore_ascii_case("stl"));
        if orient && is_stl {
            // One parse feeds both the export mesh and the orientation
            // model, as upstream reads each STL once.
            let (model, solid_volume) = geometry::load_orient_model(input, filename)?;
            objects.push(geometry::mesh_from_model(&model, filename, unit)?);
            let mut imported = ImportedStl::from_model(&model, solid_volume, filename);
            if let Some(unit) = unit {
                imported.convert_to_millimeters(unit);
            }
            models.push(imported);
        } else if orient {
            if !extension.is_some_and(|ext| ext.eq_ignore_ascii_case("3mf")) {
                return Err(unsupported(
                    "STL export orientation requires STL or plain 3MF input",
                ));
            }
            // One plain parse feeds both the export meshes and the
            // plain-decomposition orientation models. The inferred unit
            // converts first (`OrcaSlicer.cpp:4961-4972` before `:5278`);
            // the plain instance offset stays unscaled in the loader.
            let meshes = geometry::load(input, filename, unit)?;
            if meshes.iter().any(|mesh| mesh.from_saved_project) {
                return Err(unsupported("saved STL export does not support orientation"));
            }
            for mesh in &meshes {
                mesh.require_translation_only()?;
            }
            models.extend(meshes.iter().map(geometry::orientation_model));
            objects.extend(meshes);
        } else {
            objects.extend(geometry::load(input, filename, unit)?);
        }
    }
    // Orientation rotates volumes, then recenters and grounds
    // (`orientation::orient`, `Model.cpp:1883-1921`): score the same
    // imported models the slice loader orients and reuse the arranged
    // route's volume-then-instance composition, with the raw instance
    // transform in place of the arranged one.
    let orientations = if orient {
        let mut project = Project::from_cli_stl_models(models);
        crate::plater::apply_cli_orientation(&mut project, None)?;
        project
            .objects()
            .iter()
            .map(|object| {
                let instance = object
                    .instances()
                    .first()
                    .expect("cli STL project builds one instance per object");
                let volume = object
                    .volumes()
                    .iter()
                    .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
                    .expect("cli STL project builds one model-part volume per object");
                (
                    instance.transform().to_column_major(),
                    volume.transform().to_column_major(),
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    objects
        .into_iter()
        .enumerate()
        .map(|(index, mut mesh)| {
            if repair {
                if mesh.from_saved_project {
                    return Err(unsupported("saved STL export does not support repair"));
                }
                repair_raw_mesh(&mut mesh.vertices, &mut mesh.faces)?;
            }
            let mut filename = format!("obj_{}_{}", index + 1, mesh.name);
            if !filename.ends_with(".stl") {
                filename.push_str(".stl");
            }
            let vertices = if orient {
                let (instance, volume) = orientations[index];
                mesh.oriented_vertices(instance, volume)
            } else {
                mesh.placed_vertices()
            };
            let bytes = write_binary(&vertices, &mesh.faces)?;
            Ok(StlExport { filename, bytes })
        })
        .collect()
}

/// Raw-route repair: the sliced entry (`exact_cleanup_sliced`), then
/// the two byte rules from the export path (see `weld_only_faces` and
/// the lone-patch `fill_hole` case below).
fn repair_raw_mesh(vertices: &mut Vec<Vertex>, faces: &mut Vec<Face>) -> Result<(), SliceError> {
    let original_faces = faces.clone();
    let provenance = repair::exact_cleanup_sliced(vertices, faces)?;
    // A lone patch face is upstream's `fill_hole` case: its
    // representative is the border halfedge itself
    // (`Euler_operations.h` fill_hole), one cyclic step
    // before the closing-halfedge rotation the sliced
    // entry applied. Multi-face patches keep that rotation.
    let mut patch = provenance.iter().filter(|group| group.is_empty());
    if patch.next().is_some() && patch.next().is_none() {
        let index = provenance
            .iter()
            .position(|group| group.is_empty())
            .expect("one empty provenance group");
        faces[index].rotate_left(1);
    }
    if let Some(cleaned) = weld_only_faces(vertices, &original_faces, faces) {
        *faces = cleaned;
    }
    Ok(())
}

/// The raw-route byte rule for a weld-only repair outcome: when the
/// sliced entry's only change to the original faces is cyclic
/// rotation per facet (same faces, same order, none dropped), Native
/// exports the unrotated cleaned faces — its import weld leaves the
/// mesh unmodified (`MeshRepair.cpp:1082`, `:1165`, `:1210`), so no
/// rebuilt-mesh rotation (`Euler_operations.h:843`) is ever written.
/// Any flip, fill, drop or reorder keeps the sliced entry's faces.
fn weld_only_faces(vertices: &[Vertex], original: &[Face], repaired: &[Face]) -> Option<Vec<Face>> {
    let merged = repair::merged_indices(vertices);
    let (cleaned, _) = repair::cleaned_faces(original, &merged).ok()?;
    if cleaned.len() != repaired.len() || cleaned.len() != original.len() {
        return None;
    }
    let coords = |face: &Face| [vertices[face[0]], vertices[face[1]], vertices[face[2]]];
    if cleaned.iter().zip(repaired).all(|(clean, out)| {
        let (c, o) = (coords(clean), coords(out));
        o == c || o == [c[1], c[2], c[0]] || o == [c[2], c[0], c[1]]
    }) {
        Some(cleaned)
    } else {
        None
    }
}
