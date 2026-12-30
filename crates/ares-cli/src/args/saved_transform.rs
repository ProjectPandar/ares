use std::path::Path;

use ares_core::{CliSavedProjectTransform, GroundFace};
use clap::ArgMatches;

use super::{Cli, DirectSliceArgs, parse_cli_float};

#[derive(clap::Args)]
pub(crate) struct SavedTransformArgs {
    /// Uniformly scale the volumes of a selected saved 3MF plate or a direct STL.
    #[arg(long, value_parser = parse_cli_float)]
    scale: Vec<f64>,
    /// Rotate the volumes of a selected saved 3MF plate or a direct STL around Z in degrees.
    #[arg(long, value_parser = parse_cli_float)]
    rotate: Vec<f64>,
    /// Rotate the volumes of a selected saved 3MF plate or a direct STL around X in degrees.
    #[arg(long, value_parser = parse_cli_float)]
    rotate_x: Vec<f64>,
    /// Rotate the volumes of a selected saved 3MF plate or a direct STL around Y in degrees.
    #[arg(long, value_parser = parse_cli_float)]
    rotate_y: Vec<f64>,
    #[arg(skip)]
    ordered: Vec<CliSavedProjectTransform>,
    #[arg(skip)]
    ground_error: Option<String>,
}

impl SavedTransformArgs {
    pub(crate) fn ordered(&self) -> &[CliSavedProjectTransform] {
        &self.ordered
    }

    pub(crate) fn any_specified(&self) -> bool {
        !self.scale.is_empty()
            || !self.rotate.is_empty()
            || !self.rotate_x.is_empty()
            || !self.rotate_y.is_empty()
    }

    pub(crate) fn present_flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        if !self.scale.is_empty() {
            flags.push("scale");
        }
        if !self.rotate.is_empty() {
            flags.push("rotate");
        }
        if !self.rotate_x.is_empty() {
            flags.push("rotate-x");
        }
        if !self.rotate_y.is_empty() {
            flags.push("rotate-y");
        }
        flags
    }

    pub(crate) fn take_ground_error(&mut self) -> Option<String> {
        self.ground_error.take()
    }

    pub(crate) fn invalid_scale_ratio(&self) -> Option<f32> {
        self.ordered.iter().find_map(|transform| {
            let CliSavedProjectTransform::Scale(ratio) = *transform else {
                return None;
            };
            let ratio = ratio as f32;
            (!ratio.is_finite() || ratio <= 0.0).then_some(ratio)
        })
    }

    /// `OrcaSlicer.cpp:5143-5148`: non-positive or non-finite `--scale` exits with `CLI_INVALID_PARAMS`.
    pub(crate) fn validate_scale(
        &self,
        _report: &std::path::Path,
    ) -> Result<(), crate::failure::CliFailure> {
        if self.invalid_scale_ratio().is_some() {
            return Err(crate::failure::CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                _report,
                String::new(),
            ));
        }
        Ok(())
    }

    fn resolve_order(
        &mut self,
        matches: &ArgMatches,
        ground: Vec<(usize, Result<GroundFace, String>)>,
        (convert_unit, assemble, repair, orient): (bool, bool, bool, Option<u8>),
    ) {
        use CliSavedProjectTransform::{
            Assemble, ConvertUnit, Ground, Orient, Repair, RotateX, RotateY, RotateZ, Scale,
        };
        // Config.cpp:1865–1872,1910–1917 keeps the first key position and the last scalar.
        let mut indexed: Vec<_> = [
            ("scale", self.scale.last().copied().map(Scale)),
            ("rotate", self.rotate.last().copied().map(RotateZ)),
            ("rotate_x", self.rotate_x.last().copied().map(RotateX)),
            ("rotate_y", self.rotate_y.last().copied().map(RotateY)),
        ]
        .into_iter()
        .filter_map(|(key, value)| value.zip(matches.index_of(key)))
        .collect();
        for (position, entry) in ground {
            match entry {
                Ok(face) => indexed.push((Ground(face), position)),
                Err(message) => self.ground_error = Some(message),
            }
        }
        if convert_unit && let Some(position) = matches.index_of("convert_unit") {
            indexed.push((ConvertUnit, position));
        }
        if assemble && let Some(position) = matches.index_of("assemble") {
            indexed.push((Assemble, position));
        }
        if repair && let Some(position) = matches.index_of("repair") {
            indexed.push((Repair, position));
        }
        if let Some(mode) = orient
            && let Some(position) = matches.index_of("orient")
        {
            indexed.push((Orient(mode == 1), position));
        }
        indexed.sort_unstable_by_key(|&(_, position)| position);
        self.ordered = indexed
            .into_iter()
            .map(|(transform, _)| transform)
            .collect();
    }
}

impl DirectSliceArgs {
    pub(crate) fn model_metadata(&self) -> Vec<(String, String)> {
        // OrcaSlicer.cpp:8062-8067 with bbs_3mf.cpp:7285-7299: under a
        // non-empty makerlab name, the MakerLab pair enters the writer map
        // ahead of the metadata pairs, so the existing sorted merge below
        // gives it the upstream position, two-stage escape, and override
        // order. A version supplied alone assigns nothing.
        let makerlab = match self.makerlab_name.as_deref() {
            Some(name) if !name.is_empty() => {
                let mut pair = vec![("MakerLab".to_owned(), name.to_owned())];
                if let Some(version) = self
                    .makerlab_version
                    .as_deref()
                    .filter(|version| !version.is_empty())
                {
                    pair.push(("MakerLabVersion".to_owned(), version.to_owned()));
                }
                pair
            }
            _ => Vec::new(),
        };
        makerlab
            .into_iter()
            .chain(
                self.metadata_name
                    .iter()
                    .cloned()
                    .zip(self.metadata_value.iter().cloned()),
            )
            .collect()
    }

    pub(crate) fn reject_metadata_mismatch(&mut self) {
        if self.metadata_name.len() == self.metadata_value.len() {
            return;
        }
        self.diagnostics.error(format_args!(
            "metadata_name should be the same size with metadata_value"
        ));
        let output = self.outputdir.as_deref().unwrap_or(Path::new("."));
        let report = output.join("result.json");
        #[cfg(not(target_os = "linux"))]
        let _ = &report;
        crate::failure::CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            &report,
            String::new(),
        )
        .report(
            #[cfg(target_os = "linux")]
            self.strict_enabled(),
        );
    }
}

pub(super) fn resolve_route(cli: &mut Cli, matches: &ArgMatches) {
    let args = &mut cli.direct;
    let ground = if cli.command.is_none() {
        args.ground.saved_entries(matches)
    } else {
        Vec::new()
    };
    args.saved_transform.resolve_order(
        matches,
        ground,
        (
            cli.command.is_none() && args.convert_unit,
            cli.command.is_none() && args.assemble,
            cli.command.is_none() && args.repair == Some(true),
            cli.command.is_none().then_some(args.orient).flatten(),
        ),
    );
}

impl DirectSliceArgs {
    pub(crate) fn saved_project_slice(&self) -> bool {
        supports_saved_slice(self)
    }

    pub(crate) fn supports_direct_stl_ground_route(&self) -> bool {
        self.export_3mf.is_none()
            && !self.export_stl
            && self.export_stls.is_none()
            && self.inspect_mesh.is_none()
            && self.inspect_paint.is_none()
            && !(self.info && self.selection.is_none())
            && self
                .inputs
                .iter()
                .any(|path| crate::input_extension(path).as_deref() == Some("stl"))
    }
}

pub(crate) fn supports_saved_slice(args: &DirectSliceArgs) -> bool {
    args.selection.is_some_and(|plate| plate >= 0)
        && matches!(args.inputs.as_slice(), [input] if crate::input_extension(input).as_deref() == Some("3mf"))
        && args.outputdir.is_some()
        && args.export_3mf.is_none()
        && args.export_settings.is_none()
        && args.load_settings.is_none()
        && args.load_filaments.is_none()
        && !args.uptodate
}
