use crate::plugin_project;

use std::sync::{Arc, Mutex};

use ares_core::{
    GenerationMetadata, SlicerContext,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate,
};

type Events = Arc<Mutex<Vec<(SlicingPipelineStep, Option<usize>)>>>;

struct Observe {
    events: Events,
}

struct RemoveSlice;

impl SlicingPipelineHook for RemoveSlice {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::Slice(input) = input else {
            return Ok(HookEdit::Unchanged);
        };
        let region = input
            .regions
            .iter()
            .find(|region| region.layer > 0 && !region.polygons.is_empty())
            .expect("the fixture has a sliced region");
        Ok(HookEdit::ReplaceSlices(vec![
            ares_core::plugin::SliceEdit {
                layer: region.layer,
                region: region.region,
                polygons: Vec::new(),
            },
        ]))
    }
}

impl SlicingPipelineHook for Observe {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let event = match input {
            HookInput::Step(event) => (event.step, event.object),
            HookInput::PrepareInfill(input) => {
                (SlicingPipelineStep::PrepareInfill, Some(input.object))
            }
            HookInput::Slice(input) => (SlicingPipelineStep::Slice, Some(input.object)),
            HookInput::Perimeters(input) => (SlicingPipelineStep::Perimeters, Some(input.object)),
            _ => panic!("unexpected plugin input"),
        };
        self.events.lock().unwrap().push(event);
        Ok(HookEdit::Unchanged)
    }
}

#[tokio::test]
async fn plugin_replaces_a_slice_before_wall_generation() {
    let project = plugin_project::cube_with_selection(true);
    let baseline = slice_project_plate(
        &project,
        GenerationMetadata::default(),
        None,
        &Default::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    let mut session = PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: vec![SlicingPipelineStep::Slice],
        hook: Box::new(RemoveSlice),
    }]);
    let edited = slice_project_plate(
        &project,
        GenerationMetadata::default(),
        None,
        &Default::default(),
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await
    .unwrap();
    assert_ne!(edited, baseline);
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
        version: String::new(),
        options: vec![],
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
            (SlicingPipelineStep::Slice, Some(0)),
            (SlicingPipelineStep::Perimeters, Some(0)),
            (SlicingPipelineStep::PrepareInfill, Some(0)),
        ]
    );
}
