use std::sync::Arc;

use crate::gcode_processor::CustomGCodeItem;
use crate::plugin::{PluginCapability, PluginSliceSession, SlicingPipelineStep};
use crate::project::raw_settings::RawConfigValue;
use crate::{
    CliPresetProject, ConfigOverrides, GenerationMetadata, PresetCatalogHandle, ProcessedGCode,
    ProjectSettings, SliceError, SlicedPlate, SlicerContext, UpwardMachineInput,
};

use super::gcode_emit::{FinalAnalysis, final_gcode_replacement};
use super::{
    CliProjectSliceRequest, CliUpwardMachine, DirectProjectSliceRequest,
    slice_project_plate_processed_validated_with_custom_gcodes,
};

#[derive(Default)]
pub(crate) struct ExportCapture {
    pub(crate) selection: Option<(Box<ProjectSettings>, Option<RawConfigValue>)>,
    pub(super) analysis: Option<FinalAnalysis>,
}

struct PristineExport {
    overrides: ConfigOverrides,
    selection: (Box<ProjectSettings>, Option<RawConfigValue>),
    analysis: FinalAnalysis,
    output: ProcessedGCode,
    had_moves: bool,
    custom_gcodes: Vec<CustomGCodeItem>,
}

pub struct ResidentProjectOutput {
    pub output: ProcessedGCode,
    pub custom_gcodes: Vec<CustomGCodeItem>,
    pub reused_export: bool,
}

enum SliceRoute {
    Direct,
    SavedCli { machine_full: Option<Vec<u8>> },
}

/// Retains the completed export before the final G-code hook for one project and plate.
pub struct ResidentProjectSlice {
    input: Arc<Vec<u8>>,
    plate: Option<u32>,
    catalog: Option<PresetCatalogHandle>,
    route: SliceRoute,
    max_export_bytes: usize,
    plugins: PluginSliceSession,
    checkpoint: Option<PristineExport>,
    preloaded_cli: Option<CliPresetProject>,
    filename: String,
}

impl ResidentProjectSlice {
    #[must_use]
    pub fn new(
        input: impl Into<Arc<Vec<u8>>>,
        plate: Option<u32>,
        catalog: Option<PresetCatalogHandle>,
        max_export_bytes: usize,
    ) -> Self {
        Self {
            input: input.into(),
            plate,
            catalog,
            route: SliceRoute::Direct,
            max_export_bytes,
            plugins: PluginSliceSession::new(Vec::new()),
            checkpoint: None,
            preloaded_cli: None,
            filename: String::new(),
        }
    }

    /// Reuse the session-start CLI admission project for the first slice; later
    /// slices reopen the input under the same filename.
    #[must_use]
    pub fn with_preloaded_cli(mut self, project: CliPresetProject, filename: String) -> Self {
        self.preloaded_cli = Some(project);
        self.filename = filename;
        self
    }

    /// Uses the saved-project loader and frozen resources of the embedded CLI route.
    #[must_use]
    pub fn new_saved_cli(
        input: impl Into<Arc<Vec<u8>>>,
        plate: Option<u32>,
        catalog: Option<PresetCatalogHandle>,
        machine_full: Option<Vec<u8>>,
        max_export_bytes: usize,
    ) -> Self {
        Self {
            route: SliceRoute::SavedCli { machine_full },
            ..Self::new(input, plate, catalog, max_export_bytes)
        }
    }

    pub fn replace_final_hook(
        &mut self,
        capability: Option<PluginCapability>,
    ) -> Result<(), SliceError> {
        if capability
            .as_ref()
            .is_some_and(|plugin| plugin.steps != [SlicingPipelineStep::GCodePostProcess])
        {
            return Err(SliceError::InvalidInput(
                "resident project slices support only the final G-code hook".into(),
            ));
        }
        self.plugins = PluginSliceSession::new(capability.into_iter().collect());
        Ok(())
    }

    pub async fn slice(
        &mut self,
        overrides: ConfigOverrides,
    ) -> Result<ResidentProjectOutput, SliceError> {
        self.slice_and_publish(overrides, Ok).await
    }

    /// Publishes a completed slice before committing its reusable export.
    pub async fn slice_and_publish<T, E: From<SliceError>>(
        &mut self,
        overrides: ConfigOverrides,
        publish: impl FnOnce(ResidentProjectOutput) -> Result<T, E>,
    ) -> Result<T, E> {
        if let Some(checkpoint) = self
            .checkpoint
            .as_ref()
            .filter(|export| export.overrides == overrides)
        {
            let (settings, manifest) = &checkpoint.selection;
            self.plugins.select(settings, manifest.as_ref())?;
            return publish(checkpoint.reused_output(&mut self.plugins)?);
        }

        let mut capture = ExportCapture::default();
        let context = SlicerContext::new(0)
            .with_plugin_session(&mut self.plugins)
            .with_export_capture(&mut capture);
        let metadata = GenerationMetadata::default();
        let (output, custom_gcodes) = match &self.route {
            SliceRoute::Direct => {
                slice_project_plate_processed_validated_with_custom_gcodes(
                    self.input.as_slice(),
                    DirectProjectSliceRequest {
                        plate: self.plate,
                        overrides: &overrides,
                        system_catalog: self.catalog.as_ref(),
                    },
                    metadata,
                    context,
                )
                .await?
            }
            SliceRoute::SavedCli { machine_full } => {
                let mut admitted = match self.preloaded_cli.take() {
                    Some(project) => project,
                    None => CliPresetProject::open(Arc::clone(&self.input), false, &self.filename)?,
                };
                admitted.check_post_process(&context)?;
                let source = admitted.take_upward_source()?;
                let output = admitted.slice_project(
                    CliProjectSliceRequest {
                        plate: self.plate,
                        overrides: &overrides,
                        record_moves: false,
                        orient: false,
                        upward: CliUpwardMachine {
                            source,
                            input: UpwardMachineInput::FetchOriginal(machine_full.as_deref()),
                            report: &mut Vec::new(),
                        },
                        sliced_plate: &mut SlicedPlate::default(),
                    },
                    metadata,
                    (self.catalog.as_ref(), None),
                    context,
                )?;
                (output, Vec::new())
            }
        };

        let mut output = output;
        let moves = std::mem::take(&mut output.result.moves);
        let had_moves = !moves.is_empty();
        let mut candidate = PristineExport {
            overrides,
            selection: capture
                .selection
                .expect("resident slice resolves selection"),
            analysis: capture
                .analysis
                .expect("resident slice captures final analysis inputs"),
            output,
            had_moves,
            custom_gcodes,
        };
        if candidate.output.gcode.len() <= self.max_export_bytes {
            let published = if let Some(replaced) = candidate.replacement(&mut self.plugins)? {
                replaced
            } else {
                let mut out = candidate.output.clone();
                out.result.moves = moves;
                out
            };
            let result = publish(ResidentProjectOutput {
                output: published,
                custom_gcodes: candidate.custom_gcodes.clone(),
                reused_export: false,
            })?;
            self.checkpoint = Some(candidate);
            Ok(result)
        } else {
            let replacement = candidate.replacement(&mut self.plugins)?;
            candidate.output.result.moves = moves;
            let result = publish(ResidentProjectOutput {
                output: replacement.unwrap_or(candidate.output),
                custom_gcodes: candidate.custom_gcodes,
                reused_export: false,
            })?;
            self.checkpoint = None;
            Ok(result)
        }
    }
}

impl PristineExport {
    fn replacement(
        &self,
        plugins: &mut PluginSliceSession,
    ) -> Result<Option<ProcessedGCode>, SliceError> {
        let mut context = SlicerContext::new(0).with_plugin_session(plugins);
        let replacement = final_gcode_replacement(&self.output.gcode, &mut context)?;
        Ok(replacement.map(|text| {
            let mut output = self.analysis.process(text);
            output.warnings.clone_from(&self.output.warnings);
            output
                .validation_warnings
                .clone_from(&self.output.validation_warnings);
            output
        }))
    }

    fn reused_output(
        &self,
        plugins: &mut PluginSliceSession,
    ) -> Result<ResidentProjectOutput, SliceError> {
        let output = if let Some(replaced) = self.replacement(plugins)? {
            replaced
        } else if self.had_moves {
            let text = String::from_utf8(self.output.gcode.clone())
                .expect("pristine emitted G-code is valid UTF-8");
            let rebuilt = self.analysis.process(text);
            let mut out = self.output.clone();
            out.result.moves = rebuilt.result.moves;
            out
        } else {
            self.output.clone()
        };
        Ok(ResidentProjectOutput {
            output,
            custom_gcodes: self.custom_gcodes.clone(),
            reused_export: true,
        })
    }
}
