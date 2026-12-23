use std::{
    io,
    path::{Path, PathBuf},
};

use crate::failure::{CliFailure, slice_error_to_failure};

pub(crate) fn substitutions(input: &[u8]) -> Vec<ares_core::ConfigSubstitution> {
    ares_core::project_config_substitutions(input).unwrap_or_default()
}

/// Splits one native coStrings CLI value (`"a;b;c"`, `PrintConfig.cpp:10890-10901`).
pub(crate) fn split_native_list(value: &str) -> Vec<&str> {
    value.split(';').collect()
}

pub(crate) fn check_positional_project_version(
    input: &[u8],
    allow_newer_file: bool,
    report_path: &Path,
) -> Result<(), CliFailure> {
    // For routes without a shared project load, leave archive errors to the action's importer.
    if let Err(error @ ares_core::SliceError::FileVersionNotSupported) =
        ares_core::validate_project_version(input, allow_newer_file)
    {
        return Err(slice_error_to_failure(
            error,
            report_path,
            #[cfg(target_os = "linux")]
            0,
        ));
    }
    Ok(())
}

pub(crate) fn input_extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
}

const ASSIMP_IMPORT_REFUSAL: &str = "Assimp import pipeline is not ported; byte-exact geometry requires Triangulate, PreTransformVertices, SortByPType, and vertex merge/compaction";
const SVG_IMPORT_REFUSAL: &str = "NanoSVG/Clipper/OCCT import pipeline is not ported; byte-exact geometry requires NanoSVG curve flattening, Clipper offset/union, and OCCT prism tessellation";

pub(crate) fn unsupported_model_format(extension: &str) -> Option<ares_core::SliceError> {
    let (format, reason) = match extension {
        "glb" => ("glb", ASSIMP_IMPORT_REFUSAL),
        "gltf" => ("gltf", ASSIMP_IMPORT_REFUSAL),
        "fbx" => ("fbx", ASSIMP_IMPORT_REFUSAL),
        "svg" => ("svg", SVG_IMPORT_REFUSAL),
        _ => return None,
    };
    Some(ares_core::SliceError::UnsupportedModelFormat { format, reason })
}

pub(crate) fn is_cad_extension(extension: &str) -> bool {
    matches!(extension, "step" | "stp")
}

pub(crate) fn ensure_cad_bytes_match(
    extension: &str,
    bytes: &[u8],
    path: &Path,
    #[cfg(target_os = "linux")] output: &Path,
) -> Result<(), CliFailure> {
    let expected = match extension {
        "step" | "stp" => ares_core::InputFormat::Step,
        _ => return Ok(()),
    };
    if ares_core::InputFormat::detect(bytes) != expected {
        return Err(CliFailure::invalid_model_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        ));
    }
    Ok(())
}

pub(crate) fn ensure_supported_input(path: &Path) -> Result<(), io::Error> {
    match input_extension(path).as_deref() {
        Some("3mf" | "stl" | "step" | "stp") => Ok(()),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unsupported input extension: expected .3mf, .stl, .step, or .stp",
        )),
    }
}

/// Admit the first positional model in Native read order
/// (`OrcaSlicer.cpp:1724-1809`): parse the model, then apply the family and
/// normative checks. Used when more inputs follow so an earlier input's
/// error beats a later project's `-4`.
pub(crate) fn admit_leading_input(
    input: &[u8],
    filename: &str,
    input_path: &Path,
    (allow_newer_file, normative_check, sliced): (bool, bool, bool),
    (output, report, inputs): (&Path, &Path, &[PathBuf]),
) -> Result<(), CliFailure> {
    let extension = Path::new(filename)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    if extension.as_deref() == Some("3mf") && !sliced {
        check_positional_project_version(input, allow_newer_file, report)?;
    }
    let loaded = match extension.as_deref() {
        Some("3mf") if sliced => {
            ares_core::CliSavedSlicedProject::admit(input, allow_newer_file, normative_check)
                .map(|_| ())
        }
        Some("3mf") => {
            ares_core::CliUnsliced3mf::admit(input, filename, normative_check).map(|_| ())
        }
        Some("stl" | "oltp") => ares_core::ImportedStl::read(input, filename)
            .map(|_| ())
            .map_err(|error| ares_core::SliceError::ModelRead(Box::new(error))),
        _ => return Ok(()),
    };
    match loaded {
        Ok(()) => Ok(()),
        Err(ares_core::SliceError::ModelRead(_)) => Err(CliFailure::invalid_model_input(
            input_path,
            #[cfg(target_os = "linux")]
            report,
        )),
        Err(
            error @ (ares_core::SliceError::PostProcessNotSupported
            | ares_core::SliceError::FileVersionNotSupported),
        ) => Err(slice_error_to_failure(
            error,
            report,
            #[cfg(target_os = "linux")]
            0,
        )),
        Err(error) => Err(CliFailure::import_or_export_error(
            error,
            inputs,
            output,
            #[cfg(target_os = "linux")]
            report,
        )),
    }
}
