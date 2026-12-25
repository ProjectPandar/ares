use std::path::Path;

use ares_core::{CliSavedProjectTransform, GroundFace};
use clap::ArgMatches;

use super::{Cli, DirectSliceArgs, print_options};

fn parse_saved_float(value: &str) -> Result<f64, String> {
    ares_core::scalar_float_prefix(value)
        .and_then(|prefix| prefix.parse::<f64>().ok())
        .ok_or_else(|| format!("invalid floating-point value {value:?}"))
}

#[derive(clap::Args)]
pub(crate) struct SavedTransformArgs {
    /// Uniformly scale the volumes of a selected saved 3MF plate or a direct STL.
    #[arg(long, allow_hyphen_values = true, value_parser = parse_saved_float)]
    scale: Vec<f64>,
    /// Rotate the volumes of a selected saved 3MF plate or a direct STL around Z in degrees.
    #[arg(long, allow_hyphen_values = true, value_parser = parse_saved_float)]
    rotate: Vec<f64>,
    /// Rotate the volumes of a selected saved 3MF plate or a direct STL around X in degrees.
    #[arg(long, allow_hyphen_values = true, value_parser = parse_saved_float)]
    rotate_x: Vec<f64>,
    /// Rotate the volumes of a selected saved 3MF plate or a direct STL around Y in degrees.
    #[arg(long, allow_hyphen_values = true, value_parser = parse_saved_float)]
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

    pub(crate) fn take_ground_error(&mut self) -> Option<String> {
        self.ground_error.take()
    }

    /// `OrcaSlicer.cpp:5143-5148`: non-positive or non-finite `--scale` exits with `CLI_INVALID_PARAMS`.
    pub(crate) fn validate_scale(&self, _report: &Path) -> Result<(), crate::failure::CliFailure> {
        for transform in &self.ordered {
            if let CliSavedProjectTransform::Scale(ratio) = *transform {
                let ratio = ratio as f32;
                if !ratio.is_finite() || ratio <= 0.0 {
                    return Err(crate::failure::CliFailure::invalid_parameters(
                        #[cfg(target_os = "linux")]
                        _report,
                        String::new(),
                    ));
                }
            }
        }
        Ok(())
    }

    fn resolve_order(
        &mut self,
        matches: &ArgMatches,
        ground: Vec<(usize, Result<GroundFace, String>)>,
        convert_unit: bool,
    ) {
        use CliSavedProjectTransform::{ConvertUnit, Ground, RotateX, RotateY, RotateZ, Scale};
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
        indexed.sort_unstable_by_key(|&(_, position)| position);
        self.ordered = indexed
            .into_iter()
            .map(|(transform, _)| transform)
            .collect();
    }
}

impl DirectSliceArgs {
    pub(super) fn needs_slice_destination(&self) -> bool {
        let Some(plate) = self.selection else {
            return false;
        };
        if self.outputdir.is_some() || self.export_3mf.is_some() {
            return false;
        }
        if self.supports_single_loaded_stl_slice()
            && self.arrange.disabled()
            && !self.convert_unit
            && self.mtcpp.is_none()
        {
            return false;
        }
        let selected_project = plate >= 0
            && matches!(self.inputs.as_slice(), [input] if input.extension().is_some_and(|ext| ext == "3mf"));
        !selected_project || self.convert_unit || self.mtcpp.is_some() || self.arrange.requested()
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
    use CliSavedProjectTransform::{ConvertUnit, Ground, RotateX, RotateY, RotateZ, Scale};
    let args = &mut cli.direct;
    let saved_project_slice = supports_saved_slice(args);
    let inspect_route = args.inspected() || args.strict_only_route();
    if args.ensure_on_bed.is_some()
        && args.export_3mf.is_none()
        && !args.supports_single_loaded_stl_slice()
        && !supports_saved_slice(args)
        && !inspect_route
    {
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--ensure-on-bed requires one STL with loaded presets, --slice 0 and --outputdir",
        )
        .exit();
    }
    if cli.command.is_none()
        && args.export_3mf.is_none()
        && !args.export_stl
        && args.orient.is_some()
        && args.selection.is_none()
        && !(matches!(args.orient, Some(0 | 1)) && saved_project_slice)
        && !crate::direct_stl::orient::supports_slice_orientation(args)
        && !inspect_route
    {
        print_options::command()
            .mut_arg("orient", |arg| arg.requires("model_export"))
            .get_matches();
    }
    let ground = if saved_project_slice
        || inspect_route
        || (cli.command.is_none()
            && (args.supports_direct_stl_ground_route()
                || args.supports_unsliced_stl_export_ground_route()))
    {
        args.ground.saved_entries(matches)
    } else {
        Vec::new()
    };
    let single_3mf = matches!(
        args.inputs.as_slice(),
        [input] if input.extension().is_some_and(|ext| ext == "3mf")
    );
    let single_3mf_slice = single_3mf
        && args.selection.is_some_and(|plate| plate >= 0)
        && args.export_3mf.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
        && args.export_settings.is_none();
    let single_3mf_info = single_3mf && args.info;
    args.saved_transform.resolve_order(
        matches,
        ground,
        args.convert_unit
            && (saved_project_slice
                || inspect_route
                || single_3mf_slice
                || single_3mf_info
                || args.export_3mf.is_some()),
    );
    let transforms = args.saved_transform.ordered();
    if inspect_route || args.export_3mf.is_some() {
        return;
    }
    if transforms
        .iter()
        .all(|transform| matches!(transform, Ground(_)))
    {
        return;
    }
    let unsliced_stl_export = args.supports_unsliced_stl_export();
    let option = match transforms {
        [] => return,
        [Scale(_)] => "--scale",
        [RotateZ(_)] => "--rotate",
        [RotateX(_)] => "--rotate-x",
        [RotateY(_)] => "--rotate-y",
        [ConvertUnit] => "--convert-unit",
        transforms
            if unsliced_stl_export
                && transforms.len() >= 2
                && transforms.iter().all(transform_or_ground) =>
        {
            "--rotate and --scale"
        }
        transforms
            if transforms.len() >= 2
                && transforms
                    .iter()
                    .all(|transform| matches!(transform, Scale(_) | RotateZ(_) | Ground(_))) =>
        {
            "--rotate and --scale"
        }
        transforms
            if (unsliced_stl_export || args.supports_single_loaded_stl_slice())
                && transforms.len() >= 2
                && transforms.iter().all(transform_or_ground) =>
        {
            "--rotate and --scale"
        }
        transforms
            if saved_project_slice
                && transforms.iter().all(|transform| {
                    matches!(
                        transform,
                        Scale(_) | RotateX(_) | RotateY(_) | RotateZ(_) | Ground(_) | ConvertUnit
                    )
                }) =>
        {
            "--ground-face"
        }
        transforms
            if single_3mf_slice
                && transforms.iter().all(|transform| {
                    matches!(
                        transform,
                        Scale(_) | RotateX(_) | RotateY(_) | RotateZ(_) | Ground(_) | ConvertUnit
                    )
                }) =>
        {
            "--rotate and --scale"
        }
        _ => clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            "--rotate-x and --rotate-y cannot be combined with another volume transform",
        )
        .exit(),
    };
    if !saved_project_slice
        && !single_3mf_slice
        && !single_3mf_info
        && !args.export_stl
        && args.export_stls.is_none()
        && !supports_stl_transforms(args)
    {
        let saved = "a saved 3MF with --slice and --outputdir, without preset replacement, refresh, or export";
        let direct = "one STL with loaded presets, --slice 0 and --outputdir, without export, unit conversion, or ground-face selection";
        clap::Error::raw(
            clap::error::ErrorKind::ArgumentConflict,
            format!("{option} requires {saved}, or {direct}"),
        )
        .exit();
    }
}

impl DirectSliceArgs {
    pub(crate) fn saved_project_slice(&self) -> bool {
        supports_saved_slice(self)
    }

    pub(crate) fn supports_single_loaded_stl_slice(&self) -> bool {
        self.selection == Some(0)
            && matches!(self.inputs.as_slice(), [input] if crate::input_extension(input).as_deref() == Some("stl"))
            && self.load_settings.is_some()
            && self.load_filaments.is_some()
            && self.export_3mf.is_none()
            && self.export_settings.is_none()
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

    fn supports_unsliced_stl_export_ground_route(&self) -> bool {
        self.export_3mf.is_some()
            && !self.info
            && !self.export_stl
            && self.export_stls.is_none()
            && self.inspect_mesh.is_none()
            && self.inspect_paint.is_none()
            && matches!(self.inputs.as_slice(), [input]
                if crate::input_extension(input).as_deref() == Some("stl"))
            && (self.selection.is_none() || self.selection.is_some_and(|plate| plate > 1))
            && (self.arrange.disabled() || self.arrange.forced())
    }

    fn supports_unsliced_stl_export(&self) -> bool {
        self.selection.is_none()
            && matches!(self.inputs.as_slice(), [input] if crate::input_extension(input).as_deref() == Some("stl"))
            && self.export_3mf.is_some()
            && self.load_settings.is_some()
            && self.load_filaments.is_some()
            && self.arrange.disabled()
            && !matches!(self.orient, Some(1))
            && !self.convert_unit
            && !self.uptodate
            && self.export_settings.is_none()
    }
}

fn transform_or_ground(transform: &CliSavedProjectTransform) -> bool {
    matches!(
        transform,
        CliSavedProjectTransform::RotateX(_)
            | CliSavedProjectTransform::RotateY(_)
            | CliSavedProjectTransform::RotateZ(_)
            | CliSavedProjectTransform::Scale(_)
            | CliSavedProjectTransform::Ground(_)
    )
}

fn supports_stl_transforms(args: &DirectSliceArgs) -> bool {
    let unsliced_stl_export = args.supports_unsliced_stl_export()
        && args
            .saved_transform
            .ordered()
            .iter()
            .all(transform_or_ground);
    (args.supports_single_loaded_stl_slice() || unsliced_stl_export) && !args.convert_unit
}

pub(crate) fn supports_saved_slice(args: &DirectSliceArgs) -> bool {
    args.selection.is_some_and(|plate| plate >= 0)
        && matches!(args.inputs.as_slice(), [input] if input.extension().is_some_and(|ext| ext == "3mf"))
        && args.outputdir.is_some()
        && args.export_3mf.is_none()
        && args.export_settings.is_none()
        && args.load_settings.is_none()
        && args.load_filaments.is_none()
        && !args.uptodate
}
