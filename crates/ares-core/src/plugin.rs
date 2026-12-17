//! Caller-supplied slicing pipeline hooks (`Print.hpp:132–138,1061–1064`).

mod options;

use std::fmt;

use crate::{CancelToken, ProjectSettings, SliceError, project::raw_settings::RawConfigValue};

pub use options::{
    PluginOption, PluginOptionKind, PluginOptionScope, PluginOptionValue, PluginOptions,
};

pub use crate::geometry::{ExPolygon, Point, Polygon};
pub use crate::project_slice::gcode_emit::{
    ConventionalWipeTower, ObservedWipeTower, WipeTowerExtrusion, WipeTowerToolLayer,
    WipeTowerTransition,
};
pub use crate::project_slice::gcode_emit::{
    ObservedBrim, ObservedSkirtBrim, SimplifiedArc, SimplifiedExtrusions, SimplifiedFit,
    SimplifiedLayer, SimplifiedPath, SkirtBrimGroup,
};
pub use crate::project_slice::{
    ContouredPath, ContouredPaths, CurledExtrusions, CurledLayer, CurledLine, DetectedOverhangs,
    GeneratedInfill, GeneratedIroning, InfillPath, InstalledSupport, LiftOverhangLayer,
    RegionSurfaceKind as FillSurfaceKind, SupportLayerView, SupportPath,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum SlicingPipelineStep {
    Slice,
    Perimeters,
    EstimateCurledExtrusions,
    PrepareInfill,
    Infill,
    Ironing,
    Contouring,
    SupportMaterial,
    DetectOverhangsForLift,
    SimplifyPath,
    WipeTower,
    SkirtBrim,
    GCodePostProcess,
}

#[non_exhaustive]
pub enum HookInput<'a> {
    Slice(SliceInput<'a>),
    Step(PipelineStepEvent),
    PrepareInfill(PreparedInfill<'a>),
    Perimeters(PreparedPerimeters<'a>),
    Infill(GeneratedInfill<'a>),
    Ironing(GeneratedIroning<'a>),
    Contouring(ContouredPaths<'a>),
    SupportMaterial(InstalledSupport<'a>),
    EstimateCurledExtrusions(CurledExtrusions<'a>),
    DetectOverhangsForLift(DetectedOverhangs<'a>),
    WipeTower(ObservedWipeTower<'a>),
    SkirtBrim(ObservedSkirtBrim<'a>),
    SimplifyPath(SimplifiedExtrusions<'a>),
    /// Complete finalized G-code for the current plate.
    GCodePostProcess(&'a [u8]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PipelineStepEvent {
    pub step: SlicingPipelineStep,
    pub object: Option<usize>,
}

pub struct SliceInput<'a> {
    pub object: usize,
    pub coordinate_scale: f64,
    pub regions: &'a [SliceRegion],
}

pub struct SliceRegion {
    pub layer: usize,
    pub region: usize,
    pub print_z: f64,
    pub slice_z: f64,
    pub height: f64,
    pub polygons: Vec<ExPolygon>,
}

pub struct SliceEdit {
    pub layer: usize,
    pub region: usize,
    pub polygons: Vec<ExPolygon>,
}

#[non_exhaustive]
pub enum HookEdit {
    Unchanged,
    ReplaceSlices(Vec<SliceEdit>),
    ReplacePreparedFill(Vec<PreparedFillEdit>),
    ReplacePerimeters(Vec<PerimeterEdit>),
    /// Replace the complete export with UTF-8 G-code bytes.
    ReplaceGCode(Vec<u8>),
}

pub struct PreparedInfill<'a> {
    /// Print object index in this slice, shared by its placed instances.
    pub object: usize,
    /// Millimeters per integer coordinate unit in this object's frame.
    pub coordinate_scale: f64,
    pub regions: &'a [PreparedFillRegion<'a>],
}

pub struct PreparedFillRegion<'a> {
    pub layer: usize,
    pub region: usize,
    pub print_z: f64,
    pub slice_z: f64,
    pub height: f64,
    pub surfaces: Vec<FillSurface<&'a ExPolygon>>,
}

pub struct FillSurface<Geometry = ExPolygon> {
    pub kind: FillSurfaceKind,
    pub geometry: Geometry,
    /// Combined bead height in millimeters, or the nominal layer height if unset.
    pub thickness: Option<f64>,
    pub thickness_layers: u16,
    /// Bridge direction in radians; `None` uses the usual automatic direction.
    pub bridge_angle: Option<f64>,
}

pub struct PreparedFillEdit {
    pub layer: usize,
    pub region: usize,
    pub surfaces: Vec<FillSurface>,
}

pub struct PreparedPerimeters<'a> {
    pub object: usize,
    pub coordinate_scale: f64,
    pub paths: &'a [PerimeterPath],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerimeterPath {
    pub id: usize,
    pub layer: usize,
    pub region: usize,
    pub role: crate::ExtrusionRole,
    pub inset_index: Option<u32>,
    pub z: f64,
    pub height: f32,
    pub mm3_per_mm: f64,
    pub order: usize,
}

pub struct PerimeterEdit {
    pub id: usize,
    pub z: Option<f64>,
    pub height: Option<f32>,
    pub flow_multiplier: Option<f64>,
    pub order: Option<usize>,
    pub duplicate: Option<PerimeterCopy>,
}

/// Independent overrides on a copy of the path as supplied to the hook.
pub struct PerimeterCopy {
    pub z: Option<f64>,
    pub height: Option<f32>,
    pub flow_multiplier: Option<f64>,
    /// Zero-based position in the resulting collection, including the copy.
    pub order: usize,
}

pub trait SlicingPipelineHook {
    fn run(
        &mut self,
        input: HookInput<'_>,
        options: &PluginOptions,
    ) -> Result<HookEdit, PluginError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum PluginError {
    Execution(String),
    InvalidEdit(&'static str),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Execution(message) => f.write_str(message),
            Self::InvalidEdit(message) => write!(f, "invalid hook edit: {message}"),
        }
    }
}

impl std::error::Error for PluginError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapabilityReference {
    pub name: String,
    pub uuid: String,
    pub capability: String,
}

impl CapabilityReference {
    fn matches_manifest_entry(&self, entry: &RawConfigValue) -> bool {
        let RawConfigValue::Text(entry) = entry else {
            return false;
        };
        let mut fields = entry.split(';');
        fields.next() == Some(&self.name)
            && fields.next() == Some(&self.uuid)
            && fields.next() == Some(&self.capability)
            && fields.next().is_none()
    }
}

pub struct PluginCapability {
    pub reference: CapabilityReference,
    /// Exact version matched against `plugin_version` in preset overrides.
    pub version: String,
    pub options: Vec<PluginOption>,
    pub steps: Vec<SlicingPipelineStep>,
    pub hook: Box<dyn SlicingPipelineHook>,
}

/// An explicitly attached registry of Rust hooks. Opening a project does not run hooks.
pub struct PluginSliceSession {
    capabilities: Vec<PluginCapability>,
    selected: Vec<(usize, PluginOptions)>,
}

impl PluginSliceSession {
    #[must_use]
    pub const fn new(capabilities: Vec<PluginCapability>) -> Self {
        Self {
            capabilities,
            selected: Vec::new(),
        }
    }

    pub(crate) fn select(
        &mut self,
        settings: &ProjectSettings,
        manifest: Option<&RawConfigValue>,
    ) -> Result<(), SliceError> {
        self.selected.clear();
        let names = &settings.process.print.slicing_pipeline_plugin.0;
        if names.is_empty() {
            return Ok(());
        }
        let Some(RawConfigValue::List(manifest)) = manifest else {
            return Err(SliceError::InvalidInput(
                "slicing pipeline plugins require a plugin manifest".to_owned(),
            ));
        };
        let mut override_documents = Default::default();
        for name in names {
            let mut matching = self
                .capabilities
                .iter()
                .enumerate()
                .filter(|(_, capability)| {
                    let reference = &capability.reference;
                    reference.capability == *name
                        && manifest
                            .iter()
                            .any(|entry| reference.matches_manifest_entry(entry))
                });
            let Some((index, capability)) = matching.next() else {
                return Err(SliceError::InvalidInput(format!(
                    "selected slicing pipeline capability '{name}' is not attached"
                )));
            };
            if matching.next().is_some() {
                return Err(SliceError::InvalidInput(format!(
                    "selected slicing pipeline capability '{name}' is ambiguous"
                )));
            }
            let resolved = options::resolve(capability, settings, &mut override_documents)?;
            self.selected.push((index, resolved));
        }
        Ok(())
    }

    pub(crate) fn uses(&self, step: SlicingPipelineStep) -> bool {
        self.selected
            .iter()
            .any(|&(index, _)| self.capabilities[index].steps.contains(&step))
    }

    pub(crate) fn declares(&self, step: SlicingPipelineStep) -> bool {
        self.capabilities
            .iter()
            .any(|capability| capability.steps.contains(&step))
    }

    pub(crate) fn reuses_shared_clone_geometry(&self) -> bool {
        const PRE_EXPANSION_OBJECT_HOOKS: [SlicingPipelineStep; 7] = [
            SlicingPipelineStep::Slice,
            SlicingPipelineStep::Perimeters,
            SlicingPipelineStep::PrepareInfill,
            SlicingPipelineStep::Infill,
            SlicingPipelineStep::Ironing,
            SlicingPipelineStep::Contouring,
            SlicingPipelineStep::SupportMaterial,
        ];
        !PRE_EXPANSION_OBJECT_HOOKS
            .iter()
            .any(|&step| self.declares(step))
    }

    pub(crate) fn run_step(
        &mut self,
        step: SlicingPipelineStep,
        cancel: &CancelToken,
        mut run: impl FnMut(&mut dyn SlicingPipelineHook, &PluginOptions) -> Result<(), PluginError>,
    ) -> Result<(), SliceError> {
        for (index, options) in &self.selected {
            let capability = &mut self.capabilities[*index];
            if capability.steps.contains(&step) {
                cancel.check()?;
                let result = run(capability.hook.as_mut(), options);
                cancel.check()?;
                result.map_err(|error| SliceError::Plugin {
                    capability: capability.reference.capability.clone(),
                    step,
                    error,
                })?;
            }
        }
        Ok(())
    }
}
