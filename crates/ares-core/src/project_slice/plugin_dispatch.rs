use crate::{
    SliceError, SlicerContext,
    plugin::{HookEdit, HookInput, PipelineStepEvent, SlicingPipelineStep},
};

pub(super) fn object_step(
    context: &mut SlicerContext<'_>,
    step: SlicingPipelineStep,
    object: usize,
) -> Result<(), SliceError> {
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    context.run_plugin_step(step, |hook, options| {
        match hook.run(
            HookInput::Step(PipelineStepEvent {
                step,
                object: Some(object),
            }),
            options,
        )? {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplaceSlices(_)
            | HookEdit::ReplacePreparedFill(_)
            | HookEdit::ReplacePerimeters(_)
            | HookEdit::ReplaceGCode(_) => Err(crate::plugin::PluginError::InvalidEdit(
                "read-only step does not accept edits",
            )),
        }
    })
}

pub(super) fn object_steps(
    context: &mut SlicerContext<'_>,
    steps: &[SlicingPipelineStep],
    count: usize,
) -> Result<(), SliceError> {
    if !steps.iter().any(|&step| context.uses_plugin_step(step)) {
        return Ok(());
    }
    for object in 0..count {
        for &step in steps {
            object_step(context, step, object)?;
        }
    }
    Ok(())
}

pub(super) fn object_steps_if(
    context: &mut SlicerContext<'_>,
    step: SlicingPipelineStep,
    count: usize,
    mut selected: impl FnMut(usize) -> bool,
) -> Result<(), SliceError> {
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    for object in 0..count {
        if selected(object) {
            object_step(context, step, object)?;
        }
    }
    Ok(())
}

pub(super) fn plate_step(
    context: &mut SlicerContext<'_>,
    step: SlicingPipelineStep,
) -> Result<(), SliceError> {
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    context.run_plugin_step(step, |hook, options| {
        match hook.run(
            HookInput::Step(PipelineStepEvent { step, object: None }),
            options,
        )? {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplaceSlices(_)
            | HookEdit::ReplacePreparedFill(_)
            | HookEdit::ReplacePerimeters(_)
            | HookEdit::ReplaceGCode(_) => Err(crate::plugin::PluginError::InvalidEdit(
                "read-only step does not accept edits",
            )),
        }
    })
}
