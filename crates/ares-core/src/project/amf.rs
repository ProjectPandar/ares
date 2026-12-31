//! AMF model import matching OrcaSlicer v2.5.0 `Format/AMF.cpp`.
//!
//! XML and ZIP-wrapped XML AMF files build centered `ProjectVolume`s with
//! compactified vertices, signed-volume orientation and constellation
//! instance transforms. See `docs/architecture/amf-import.md`.

use std::{
    fmt,
    io::{Cursor, Read},
};

use crate::ProjectObject;

mod context;
mod instance;
mod model;
mod xml;

const LOAD_FAILED: &str = "Loading of a model file failed.";
const EMPTY: &str = "The supplied file couldn't be read because it's empty.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AmfLoadError {
    diagnostic: Option<String>,
    empty: bool,
}

impl AmfLoadError {
    pub(crate) fn load() -> Self {
        Self {
            diagnostic: None,
            empty: false,
        }
    }

    pub(crate) fn empty() -> Self {
        Self {
            diagnostic: None,
            empty: true,
        }
    }

    pub(crate) fn parse(line: usize, detail: &str) -> Self {
        Self {
            diagnostic: Some(format!("AMF parser: Parse error at line {line}: {detail}")),
            empty: false,
        }
    }

    pub(crate) fn logged(diagnostic: impl Into<String>) -> Self {
        Self {
            diagnostic: Some(diagnostic.into()),
            empty: false,
        }
    }

    pub fn diagnostic(&self) -> Option<&str> {
        self.diagnostic.as_deref()
    }

    pub fn stderr_message(&self) -> &'static str {
        if self.empty { EMPTY } else { LOAD_FAILED }
    }
}

impl fmt::Display for AmfLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.stderr_message())
    }
}

impl std::error::Error for AmfLoadError {}

pub(super) fn load_error() -> AmfLoadError {
    AmfLoadError::load()
}

pub(super) fn empty_error() -> AmfLoadError {
    AmfLoadError::empty()
}

pub(super) fn parse_error(line: usize, detail: &str) -> AmfLoadError {
    AmfLoadError::parse(line, detail)
}

pub(crate) struct AmfRead {
    pub(crate) objects: Vec<ProjectObject>,
    pub(crate) use_inches: bool,
    pub(crate) import_extra_ids: u32,
}

/// `load_amf`: `.amf` input selects ZIP extraction when the file starts with
/// `PK`, otherwise parses XML. `Model::read_from_file` rejects an empty model.
pub(crate) fn read(input: &[u8], filename: &str) -> Result<AmfRead, AmfLoadError> {
    read_with_instances(input, filename, true)
}

/// `Model::read_from_file` with `LoadStrategy::LoadModel` (no default
/// instances): constellation instances are kept, plain objects stay empty
/// until `load_model_objects`.
pub(crate) fn read_for_model_file(input: &[u8], filename: &str) -> Result<AmfRead, AmfLoadError> {
    read_with_instances(input, filename, false)
}

fn read_with_instances(
    input: &[u8],
    filename: &str,
    add_default_instances: bool,
) -> Result<AmfRead, AmfLoadError> {
    let loaded = if input.starts_with(b"PK") {
        read_archive(input, filename, add_default_instances)?
    } else {
        xml::parse_xml(input, filename, add_default_instances)?
    };
    if loaded.objects.is_empty() {
        return Err(empty_error());
    }
    Ok(loaded)
}

/// `load_amf_archive` / `extract_model_from_archive`: the first entry whose
/// name ends with `.amf` (case-insensitive) is parsed; missing entries leave
/// an empty model, which `read` reports as empty.
fn read_archive(
    input: &[u8],
    filename: &str,
    add_default_instances: bool,
) -> Result<AmfRead, AmfLoadError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input))
        .map_err(|_| AmfLoadError::logged("Unable to init zip reader"))?;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(|_| load_error())?;
        if !file.name().to_ascii_lowercase().ends_with(".amf") {
            continue;
        }
        if file.size() == 0 {
            return Err(AmfLoadError::logged("Found invalid size"));
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|_| load_error())?;
        return xml::parse_xml(&bytes, filename, add_default_instances);
    }
    Ok(AmfRead {
        objects: Vec::new(),
        use_inches: false,
        import_extra_ids: 0,
    })
}
