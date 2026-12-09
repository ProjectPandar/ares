use super::{
    super::{layers::Schedule, tool_ordering::LayerTools},
    Data,
    result::ToolChangeResult,
};
use crate::{
    ProcessPrintSequence, ProjectSettings, SliceError, SlicerContext,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
};

/// The completed wipe tower step for one plate.
pub struct ObservedWipeTower<'a> {
    layers: &'a [LayerTools],
    tower: Option<&'a Data>,
}

pub struct WipeTowerToolLayer<'a> {
    /// Nominal Z in millimeters.
    pub print_z: f64,
    /// Ordered zero-based filament IDs.
    pub tools: &'a [usize],
}

impl ObservedWipeTower<'_> {
    /// Print-wide tool order. Sequential completion without a tower has no layers.
    pub fn tool_layers(&self) -> impl ExactSizeIterator<Item = WipeTowerToolLayer<'_>> + '_ {
        self.layers.iter().map(|layer| WipeTowerToolLayer {
            print_z: layer.print_z,
            tools: &layer.extruders,
        })
    }

    pub fn tower(&self) -> Option<ConventionalWipeTower<'_>> {
        self.tower.map(ConventionalWipeTower)
    }
}

/// Materialized conventional tower results in producer order.
pub struct ConventionalWipeTower<'a>(&'a Data);

impl ConventionalWipeTower<'_> {
    pub fn priming(&self) -> impl ExactSizeIterator<Item = WipeTowerTransition<'_>> + '_ {
        self.0.priming.iter().map(WipeTowerTransition)
    }

    pub fn layers(
        &self,
    ) -> impl ExactSizeIterator<Item = impl ExactSizeIterator<Item = WipeTowerTransition<'_>> + '_> + '_
    {
        self.0
            .changes
            .iter()
            .map(|layer| layer.iter().map(WipeTowerTransition))
    }

    /// The stored purge result, which may be empty or go unused during export.
    pub fn final_purge(&self) -> Option<WipeTowerTransition<'_>> {
        self.0.final_purge.as_ref().map(WipeTowerTransition)
    }
}

/// A tool change, priming result, layer finish, or final purge from the tower writer.
pub struct WipeTowerTransition<'a>(&'a ToolChangeResult);

pub struct WipeTowerExtrusion {
    /// XY in millimeters in the writer's frame. Priming uses bed XY, and the
    /// remaining paths use tower-local XY before export placement.
    pub position: [f32; 2],
    /// Millimeters of extrusion width. Zero marks the start of a preview path.
    pub width: f32,
}

impl WipeTowerTransition<'_> {
    /// The writer's stored Z in millimeters.
    pub fn print_z(&self) -> f32 {
        self.0.print_z
    }

    /// The stored `(initial, resulting)` zero-based filament IDs.
    pub fn tools(&self) -> (usize, usize) {
        (self.0.initial_tool, self.0.new_tool)
    }

    pub fn extrusions(&self) -> impl ExactSizeIterator<Item = WipeTowerExtrusion> + '_ {
        self.0.extrusions.iter().map(|point| WipeTowerExtrusion {
            position: point.position,
            width: point.width,
        })
    }

    /// Ordered wipe XY in the same frame as the preview extrusions.
    pub fn wipe_path(&self) -> &[[f32; 2]] {
        &self.0.wipe_path
    }
}

pub(in crate::project_slice::gcode_emit) fn observe(
    schedule: &Schedule,
    settings: &ProjectSettings,
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let step = SlicingPipelineStep::WipeTower;
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    let tower = schedule.tower.as_ref();
    let layers = if tower.is_none()
        && settings.process.print.print_sequence == ProcessPrintSequence::ByObject
    {
        // Print.cpp:3620–3626 only installs the print-wide order for by-layer prints.
        &[]
    } else {
        schedule.tool_ordering.layers.as_slice()
    };
    context.run_plugin_step(step, |hook, options| {
        match hook.run(
            HookInput::WipeTower(ObservedWipeTower { layers, tower }),
            options,
        )? {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplaceSlices(_)
            | HookEdit::ReplacePreparedFill(_)
            | HookEdit::ReplacePerimeters(_)
            | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                "wipe tower observation does not accept edits",
            )),
        }
    })
}
