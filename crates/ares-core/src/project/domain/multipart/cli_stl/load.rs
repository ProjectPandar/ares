use super::CliModel;
use crate::{SliceError, project::domain::ImportedStl};

/// One positional CLI model read (`OrcaSlicer.cpp:1728-1990`).
pub struct CliModelLoad {
    pub first: bool,
    pub selection: Option<u32>,
    pub ensure_on_bed: bool,
    pub skip_fresh_stl: bool,
    pub slot: Option<i32>,
    pub clones: u16,
}

impl CliModel {
    pub fn load_warnings(&self) -> &[String] {
        match self {
            Self::Plain(project, _) | Self::Saved(project) => &project.documents().load_warnings,
            Self::Prepared(prepared) => &prepared.load_warnings,
            _ => &[],
        }
    }

    pub fn load(input: &[u8], filename: &str, opts: CliModelLoad) -> Result<Self, SliceError> {
        let lower = filename.to_ascii_lowercase();
        let model = if lower.ends_with(".stl") || lower.ends_with(".oltp") {
            let stl = ImportedStl::read(input, filename)
                .map_err(|error| SliceError::ModelRead(Box::new(error)))?;
            let offset = stl.source_offset();
            Self::Stl(Box::new(
                stl.with_cli_source_offset(offset)
                    .with_cli_ensure_on_bed(opts.ensure_on_bed)
                    .with_cli_skip_fresh_stl(opts.skip_fresh_stl)
                    .with_cli_filament_slot(opts.slot)
                    .with_cli_clone_count(opts.clones),
            ))
        } else if lower.ends_with(".obj") {
            Self::obj(input, filename)?.with_cli_objects(opts.slot, opts.clones)
        } else if lower.ends_with(".amf") {
            let (model, _) = Self::amf(input, filename)?;
            model.with_cli_objects(opts.slot, opts.clones)
        } else if lower.ends_with(".drc") {
            Self::drc(input, filename)?.with_cli_objects(opts.slot, opts.clones)
        } else if lower.ends_with(".3mf") {
            Self::plain_3mf_selected(input, filename, opts.first, opts.selection)?
                .with_cli_objects(opts.slot, opts.clones)
        } else {
            return Err(SliceError::ModelRead(Box::new(SliceError::InvalidInput(
                "Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension."
                    .to_owned(),
            ))));
        };
        Ok(model)
    }
}
