use std::path::Path;
use std::sync::Arc;

use ares_core::{CliModel, CliModelLoad, ConfigOverrides, LoadSettingsRequest, SliceError};

use crate::{
    args::DirectSliceArgs,
    direct_stl::{clone_objects, repetitions, skip_objects},
    failure::CliFailure,
};

use super::super::{options::ExportSliceOptions, stl::PlateGate};
use super::{ModelOutput, SliceOutputs, SliceRun, export_sliced_models};

pub(crate) struct ModelRun<'a> {
    pub args: &'a mut DirectSliceArgs,
    pub inputs: &'a [(Arc<Vec<u8>>, &'a str)],
    pub admission: Option<&'a mut crate::first_3mf::Admission>,
    pub presets: (LoadSettingsRequest<'a>, &'a ConfigOverrides),
    pub placement: ares_core::Placement,
    pub orient: bool,
    pub technology: Result<(), CliFailure>,
    pub first_saved_multi: bool,
    pub outputs: SliceOutputs<'a>,
}

pub(crate) fn run_models(run: ModelRun<'_>) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let ModelRun {
        args,
        inputs,
        admission,
        presets: (presets, overrides),
        placement,
        orient,
        technology,
        first_saved_multi,
        outputs,
    } = run;
    let resources = crate::installed_resources::resolve(None)?;
    let catalog = crate::project_presets::sliced_export_catalog(&resources, None, None)?;
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            outputs.version_report,
            &mut args.diagnostics,
        ));
    }
    technology?;
    if args.uptodate {
        args.diagnostics
            .variant_misses(None, (presets.settings, presets.loaded_sources));
    }
    let ensure_on_bed = args.ensure_on_bed == Some(true);
    let skip = skip_objects::matches_fresh_stl(&args.skip_objects);
    let selection = args
        .selection
        .and_then(|plate| u32::try_from(plate).ok())
        .filter(|&plate| plate > 0);
    let system_catalog = if first_saved_multi {
        let source = match admission
            .as_deref()
            .and_then(|admission| admission.project())
        {
            Some(project) => match project.upward_source() {
                Ok(source) => source,
                Err(error) => return Ok(Err(error)),
            },
            None => None,
        };
        Some(crate::project_presets::load_system_catalog(
            &resources,
            args.datadir.as_deref(),
            source,
        )?)
    } else {
        None
    };
    let mut cli_models = Vec::with_capacity(inputs.len());
    for (index, (bytes, filename)) in inputs.iter().enumerate() {
        let clones = clone_objects::count(
            (&args.clone_objects, index),
            &mut args.diagnostics,
            outputs.version_report,
        )?;
        let slot = args
            .load_filament_ids
            .get(index)
            .copied()
            .filter(|&id| id > 0);
        let model = match CliModel::load(
            bytes,
            filename,
            CliModelLoad {
                first: index == 0,
                selection,
                ensure_on_bed,
                skip_fresh_stl: skip,
                slot,
                clones,
            },
        ) {
            Ok(model) => model,
            Err(error) => return Ok(Err(error)),
        };
        cli_models.push(model);
    }
    let bbl_like = matches!(
        cli_models.last(),
        Some(CliModel::Amf {
            use_inches: true,
            ..
        })
    );
    repetitions::admit_model(
        args,
        outputs.version_report,
        bbl_like && args.selection == Some(1),
    )?;
    let single_amf_inches = inputs.len() == 1
        && matches!(
            cli_models.first(),
            Some(CliModel::Amf {
                use_inches: true,
                ..
            })
        );
    let placement = if single_amf_inches && repetitions::active(args.repetitions) {
        ares_core::Placement::Arrange
    } else if single_amf_inches && !args.arrange.forced() {
        ares_core::Placement::None
    } else {
        placement
    };
    let SliceOutputs {
        sliced_plate,
        completed,
        upward_report,
        pipe,
        version_report,
        warnings,
    } = outputs;
    let metadata = args.model_metadata();
    let export_slicedata = args.slice_export_slicedata().map(Path::to_path_buf);
    let load_slicedata = args.slice_load_slicedata().map(Path::to_path_buf);
    let slice_options = ExportSliceOptions {
        actions: &args.project_actions,
        report: version_report,
        export_slicedata: export_slicedata.as_deref(),
        load_slicedata: load_slicedata.as_deref(),
        tab_slicedata: args.diagnostics.debug_level() >= 4,
        export_statistics: args.export_statistics,
        min_save: args.min_save,
        catalog: catalog.as_ref(),
        model_metadata: &metadata,
        pipe,
        cli_repetitions: args.repetitions.unwrap_or(1),
    };
    let gate = PlateGate {
        directory: args.outputdir.as_deref(),
        report: version_report,
        no_check: args.slice_no_check(),
        strict: args.strict_enabled(),
        allow_mix_temp: args.allow_mix_temp,
    };
    let result = export_sliced_models(SliceRun {
        filename: inputs[0].1,
        models: cli_models,
        presets,
        overrides,
        placement,
        orient,
        system_catalog: system_catalog.as_ref(),
        outputs: SliceOutputs {
            sliced_plate: &mut *sliced_plate,
            completed: &mut *completed,
            upward_report: &mut *upward_report,
            pipe,
            version_report,
            warnings: &mut *warnings,
        },
        arrange: &args.arrange,
        selection: args.selection,
        enable_timelapse: args.enable_timelapse,
        transforms: args.saved_transform.ordered(),
        ensure_on_bed,
        gate,
        options: slice_options,
        diagnostics: &mut args.diagnostics,
    })?;
    match result {
        Ok(ModelOutput::Sliced(bytes)) => Ok(Ok(bytes)),
        Ok(ModelOutput::Unselected) => {
            let refs: Vec<(&[u8], &str)> = inputs
                .iter()
                .map(|(bytes, filename)| (bytes.as_slice(), *filename))
                .collect();
            let project = match ares_core::CliUnsliced3mf::admit_many(&refs) {
                Ok(project) => project,
                Err(error) => return Ok(Err(error)),
            };
            let project = project
                .with_plate(selection)
                .with_min_save(args.min_save)
                .with_enable_timelapse(args.enable_timelapse)
                .with_model_metadata(&args.model_metadata())
                .with_object_options(
                    args.saved_transform.ordered().to_vec(),
                    args.ensure_on_bed == Some(true),
                );
            let source = match project.upward_source() {
                Ok(source) => source,
                Err(error) => return Ok(Err(error)),
            };
            let (refresh, catalog) = crate::native_refresh::load_whole_project(
                args,
                (project.is_bbl_family_3mf(), source),
                &presets,
                version_report,
            )?;
            *upward_report = crate::compatible_machine::export_upward(source, refresh.as_ref())?;
            let output = project.export_with_refresh_and_overrides(
                (presets, overrides),
                refresh.as_ref(),
                catalog.as_ref(),
                (
                    args.uptodate,
                    args.project_actions.skip_modified_gcodes,
                    crate::orientation::diagnostic(false),
                    (
                        false,
                        args.arrange.disabled(),
                        args.arrange.allow_rotations,
                        args.arrange.allow_multicolor_oneplate,
                        args.arrange.align_to_y_axis,
                    ),
                    None,
                ),
            );
            Ok(output)
        }
        Err(error) => Ok(Err(error)),
    }
}
