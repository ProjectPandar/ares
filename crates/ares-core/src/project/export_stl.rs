mod arranged;
mod geometry;
mod helpers;
mod repair;

use helpers::*;
pub(super) use repair::{
    Failure as RepairFailure, exact_cleanup_sliced as exact_cleanup_indexed_sliced,
};

use crate::project::{Project, ProjectVolumeType, StlUnit};
use crate::{ImportedStl, LoadSettingsRequest, SliceError};

/// One object produced by the Native CLI's binary STL action.
#[derive(Debug)]
pub struct StlExport {
    /// Native per-object filename, including the one-based index and extension.
    pub filename: String,
    pub bytes: Vec<u8>,
    /// The embedded-settings parse failure recorded by the plain loader.
    pub settings_parse_error: Option<String>,
}

/// CLI orientation, repair and arrangement options for arranged STL export.
#[derive(Clone, Copy, Debug)]
pub struct StlArrangeOptions {
    pub orient: bool,
    pub repair: bool,
    pub allow_rotations: bool,
    pub align_to_y_axis: Option<bool>,
}

/// Transform options for saved-project STL export.
#[derive(Clone, Copy, Debug, Default)]
pub struct SavedStlExportOptions {
    pub convert_unit: bool,
    pub repair: bool,
    pub orient: bool,
    pub arrange: bool,
    pub allow_rotations: bool,
    pub allow_multicolor_oneplate: Option<bool>,
}

/// Export the objects of one STL or plain 3MF as ordered binary STL artifacts.
/// `filename` is a source basename, not a path. This API performs no file I/O.
/// Explicit repair keeps an original volume if no shell survives.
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
    export_models(inputs, repair, false, orient, None)
}

/// Apply the explicit printer's bed geometry to saved projects before STL export.
pub fn export_stls_with_presets<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: &LoadSettingsRequest<'_>,
    repair: bool,
    orient: bool,
) -> Result<Vec<StlExport>, SliceError> {
    export_models(inputs, repair, false, orient, Some(presets))
}

/// Whether the input is a saved-project 3MF (its archive carries
/// `Metadata/model_settings.config`), as opposed to a plain 3MF or STL.
pub fn is_saved_project_input(input: &[u8], filename: &str) -> bool {
    geometry::is_saved_project(input, filename)
}

/// Whether the saved-project input contains an empty model.
pub fn saved_project_is_empty(input: &[u8], filename: &str) -> bool {
    geometry::is_empty_saved_project(input, filename)
}

/// Export one saved-project 3MF with its CLI transforms applied in upstream order.
pub fn export_saved_stl_project(
    input: &[u8],
    presets: Option<&LoadSettingsRequest<'_>>,
    input_path: &str,
    options: SavedStlExportOptions,
) -> Result<Vec<StlExport>, SliceError> {
    geometry::saved_export(input, presets, input_path, options)?
        .into_iter()
        .enumerate()
        .map(|(index, mesh)| {
            let filename = mesh.output_filename(index);
            let (vertices, faces) = mesh.placed_mesh();
            Ok(StlExport {
                filename,
                bytes: write_binary(&vertices, &faces)?,
                settings_parse_error: mesh.settings_parse_error,
            })
        })
        .collect()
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
    repair: bool,
    orient: bool,
) -> Result<Vec<StlExport>, SliceError> {
    export_models(inputs, repair, true, orient, None)
}

/// Export STL and plain 3MF inputs with the default arranged placement
/// applied, in arranged model order. Preset composition and bed inputs
/// come from the loaded presets exactly as on the direct slice route.
/// Anything else stays on the caller's raw route.
pub fn export_stls_arranged<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions,
) -> Result<Vec<StlExport>, SliceError> {
    arranged::export_stls_arranged_inner(
        inputs,
        &[],
        presets,
        arranged::ArrangedExportOptions {
            convert_unit: false,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
    )
}

/// Export STL and plain 3MF inputs with the default arranged placement
/// applied, in arranged model order, using each input's resolved source
/// path for empty-name fallback filenames. Preset composition and bed
/// inputs come from the loaded presets exactly as on the direct slice
/// route. Anything else stays on the caller's raw route.
pub fn export_stls_arranged_with_source_paths<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str, &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions,
) -> Result<Vec<StlExport>, SliceError> {
    let (inputs, source_paths): (Vec<(&[u8], &str)>, Vec<String>) = inputs
        .into_iter()
        .map(|(input, filename, source_path)| ((input, filename), source_path.to_owned()))
        .unzip();
    arranged::export_stls_arranged_inner(
        inputs,
        &source_paths,
        presets,
        arranged::ArrangedExportOptions {
            convert_unit: false,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
    )
}

/// Export STL inputs with inferred unit conversion applied before the
/// default arrange, in arranged model order. The unit is decided once
/// over every input and applied to both loaders on the inputs that
/// infer to it. Preset composition and bed inputs come from the loaded
/// presets exactly as on the direct slice route.
pub fn export_stls_arranged_with_unit_conversion<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    presets: LoadSettingsRequest<'a>,
    arrange: crate::CliArrangeMode,
    options: StlArrangeOptions,
) -> Result<Vec<StlExport>, SliceError> {
    arranged::export_stls_arranged_inner(
        inputs,
        &[],
        presets,
        arranged::ArrangedExportOptions {
            convert_unit: true,
            arrange,
            orient: options.orient,
            arrange_options: (options.allow_rotations, options.align_to_y_axis),
            repair: options.repair,
        },
    )
}

fn export_models<'a>(
    inputs: impl IntoIterator<Item = (&'a [u8], &'a str)>,
    repair: bool,
    convert_unit: bool,
    orient: bool,
    presets: Option<&LoadSettingsRequest<'_>>,
) -> Result<Vec<StlExport>, SliceError> {
    let inputs: Vec<(&[u8], &str)> = inputs.into_iter().collect();
    // OrcaSlicer.cpp:8332 loops over m_models, which :1724 leaves empty for
    // zero inputs, and returns true without exporting anything.
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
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
            let mut mesh = geometry::mesh_from_model(&model, filename, unit)?;
            let mut imported = ImportedStl::from_model(&model, solid_volume, filename);
            if let Some(unit) = unit {
                imported.convert_to_millimeters(unit);
            }
            if repair {
                repair_raw_mesh(&mut mesh.vertices, &mut mesh.faces)?;
                imported.replace_volume_mesh(&mesh.vertices, &mesh.faces);
            }
            objects.push(mesh);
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
            let mut meshes = geometry::load(input, filename, unit, false, None)?;
            if meshes.iter().any(|mesh| mesh.from_saved_project) {
                return Err(unsupported("saved STL export does not support orientation"));
            }
            if repair {
                repair_meshes(&mut meshes)?;
            }
            models.extend(meshes.iter().map(geometry::orientation_model));
            objects.extend(meshes);
        } else {
            objects.extend(geometry::load(input, filename, unit, repair, presets)?);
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
                let volume = object
                    .volumes()
                    .iter()
                    .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
                    .expect("cli STL project builds one model-part volume per object")
                    .transform()
                    .to_column_major();
                object
                    .instances()
                    .iter()
                    .map(|instance| (instance.transform().to_column_major(), volume))
                    .collect::<Vec<_>>()
            })
            .collect()
    } else {
        Vec::new()
    };
    objects
        .into_iter()
        .enumerate()
        .map(|(index, mut mesh)| {
            if repair && !orient && !mesh.from_saved_project {
                repair_raw_mesh(&mut mesh.vertices, &mut mesh.faces)?;
            }
            let filename = mesh.output_filename(index);
            let (vertices, faces) = if orient {
                let mut vertices = Vec::new();
                let mut faces = Vec::new();
                for &(instance, volume) in &orientations[index] {
                    let base = vertices.len();
                    vertices.extend(mesh.oriented_vertices(instance, volume));
                    faces.extend(mesh.faces.iter().map(|face| face.map(|i| i + base)));
                }
                (vertices, faces)
            } else {
                mesh.placed_mesh()
            };
            let bytes = write_binary(&vertices, &faces)?;
            Ok(StlExport {
                filename,
                bytes,
                settings_parse_error: mesh.settings_parse_error,
            })
        })
        .collect()
}

pub(super) fn repair_meshes(meshes: &mut [geometry::Mesh]) -> Result<(), SliceError> {
    for mesh in meshes {
        repair_raw_mesh(&mut mesh.vertices, &mut mesh.faces)?;
    }
    Ok(())
}

fn repair_raw_mesh(vertices: &mut Vec<Vertex>, faces: &mut Vec<Face>) -> Result<(), SliceError> {
    let original_faces = faces.clone();
    match repair::repair_volume(vertices, faces) {
        // OrcaSlicer.cpp:5246-5258 continues with the original volume.
        // Its warning is silent at the default log level.
        Err(repair::Failure::NoVolume) => return Ok(()),
        Err(repair::Failure::Unsupported(error)) => return Err(error),
        Ok(_) => {}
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
