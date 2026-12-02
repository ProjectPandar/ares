mod plugin_project;

use ares_core::{
    ConfigOverrides, GenerationMetadata, ProcessedGCode, SlicerContext,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed,
};

struct TypedPerimeterInput;

impl SlicingPipelineHook for TypedPerimeterInput {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::Perimeters(_) = input else {
            panic!("perimeters hook did not receive typed perimeter input");
        };
        Ok(HookEdit::Unchanged)
    }
}

async fn slice(input: &[u8], context: SlicerContext<'_>) -> ProcessedGCode {
    slice_project_plate_processed(
        input,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
    .unwrap()
}

fn registered(hook: impl SlicingPipelineHook + 'static) -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: vec![SlicingPipelineStep::Perimeters],
        hook: Box::new(hook),
    }
}

#[tokio::test]
async fn perimeter_hook_receives_typed_input() {
    let project = plugin_project::cube_with_selection(true);
    let mut session = PluginSliceSession::new(vec![registered(TypedPerimeterInput)]);
    let _ = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
}
