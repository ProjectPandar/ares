use std::{
    io,
    path::{Path, PathBuf},
};

use crate::failure::{CliFailure, slice_error_to_failure};

pub(crate) fn substitutions(input: &[u8]) -> Vec<ares_core::ConfigSubstitution> {
    ares_core::project_config_substitutions(input).unwrap_or_default()
}

/// Splits one native coStrings CLI value (`Config.cpp:173-242` `unescape_strings_cstyle`).
pub(crate) fn split_native_list(value: &str) -> Vec<String> {
    ares_core::decode_string_vector(value)
        .unwrap_or_else(|_| value.split(';').map(str::to_owned).collect())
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
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    let (_, extension) = name.rsplit_once('.')?;
    (!extension.is_empty()).then(|| extension.to_owned())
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

/// The first STL input that cannot be read. Native loads the inputs one after
/// another and names that file (`OrcaSlicer.cpp:1999-2002`).
pub(crate) fn unreadable_stl(inputs: &[PathBuf]) -> Option<&Path> {
    inputs.iter().map(PathBuf::as_path).find(|input| {
        crate::input_extension(input).as_deref() == Some("stl")
            && std::fs::read(input)
                .is_ok_and(|bytes| ares_core::ImportedStl::read(&bytes, "input.stl").is_err())
    })
}
