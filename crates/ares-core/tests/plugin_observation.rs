mod plugin_project;

use std::sync::{Arc, Mutex};

use ares_core::{
    GenerationMetadata, SlicerContext,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate,
};

struct Observe {
    events: Arc<Mutex<Vec<(SlicingPipelineStep, Option<usize>)>>>,
}

impl SlicingPipelineHook for Observe {
    fn run(&mut self, input: HookInput<'_>) -> Result<HookEdit, PluginError> {
        let event = match input {
            HookInput::Step(event) => (event.step, event.object),
            HookInput::PrepareInfill(input) => {
                (SlicingPipelineStep::PrepareInfill, Some(input.object))
            }
            HookInput::Slice(_) => (SlicingPipelineStep::Slice, None),
        };
        self.events.lock().unwrap().push(event);
        Ok(HookEdit::Unchanged)
    }
}

#[tokio::test]
async fn plugin_observes_declared_steps_in_producer_order() {
    let project = plugin_project::cube_with_selection(true);
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut session = PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        steps: vec![
            SlicingPipelineStep::Slice,
            SlicingPipelineStep::Perimeters,
            SlicingPipelineStep::PrepareInfill,
        ],
        hook: Box::new(Observe {
            events: Arc::clone(&events),
        }),
    }]);

    slice_project_plate(
        &project,
        GenerationMetadata::default(),
        None,
        &Default::default(),
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await
    .unwrap();

    assert_eq!(
        *events.lock().unwrap(),
        vec![
            (SlicingPipelineStep::Slice, None),
            (SlicingPipelineStep::Perimeters, Some(0)),
            (SlicingPipelineStep::PrepareInfill, Some(0)),
        ]
    );
}
