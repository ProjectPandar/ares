use crate::plugin_project;

use ares_core::{
    ConfigOverrides, ExtrusionRole, GenerationMetadata, ProcessedGCode, SlicerContext,
    gcode_processor::EMoveType,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, PreparedFillEdit, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed,
};

const TARGET_Z: f32 = 1.0;

struct RemoveFill;

impl SlicingPipelineHook for RemoveFill {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::PrepareInfill(input) = input else {
            panic!("only the declared hook may run");
        };
        let region = input
            .regions
            .iter()
            .find(|region| at_z(region.print_z as f32, TARGET_Z))
            .expect("the target layer is available before infill generation");
        assert!(!region.surfaces.is_empty());
        Ok(HookEdit::ReplacePreparedFill(vec![PreparedFillEdit {
            layer: region.layer,
            region: region.region,
            surfaces: Vec::new(),
        }]))
    }
}

fn at_z(z: f32, requested: f32) -> bool {
    (z - requested).abs() < 0.001
}

fn extrusions(output: &ProcessedGCode, role: ExtrusionRole, z: f32) -> usize {
    output
        .result
        .moves
        .iter()
        .filter(|vertex| {
            !vertex.internal_only
                && vertex.move_type == EMoveType::Extrude
                && vertex.extrusion_role == role
                && at_z(vertex.position[2], z)
        })
        .count()
}

async fn slice(input: &[u8], context: SlicerContext<'_>) -> ProcessedGCode {
    // Leave sparse fill between the shells of the 2 mm-high fixture.
    let overrides = ConfigOverrides::from_json(
        br#"{"bottom_shell_layers":"1","top_shell_layers":"1","top_shell_thickness":"0"}"#,
    )
    .unwrap();
    slice_project_plate_processed(
        input,
        GenerationMetadata::default(),
        None,
        &overrides,
        context,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn rust_plugin_edits_prepared_fill_before_toolpath_generation() {
    let project = plugin_project::cube_with_selection(true);
    let baseline = slice(&project, SlicerContext::new(0)).await;
    let mut session = PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: vec![SlicingPipelineStep::PrepareInfill],
        hook: Box::new(RemoveFill),
    }]);
    let edited = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;

    let fill = ExtrusionRole::InternalInfill;
    let wall = ExtrusionRole::ExternalPerimeter;
    assert!(extrusions(&baseline, fill, TARGET_Z) > 0);
    assert_eq!(extrusions(&edited, fill, TARGET_Z), 0);
    assert!(extrusions(&baseline, wall, TARGET_Z) > 0);
    assert_eq!(
        extrusions(&edited, wall, TARGET_Z),
        extrusions(&baseline, wall, TARGET_Z)
    );
    for z in [0.8, 1.2] {
        assert!(extrusions(&baseline, fill, z) > 0);
        assert_eq!(extrusions(&edited, fill, z), extrusions(&baseline, fill, z));
    }

    let empty = plugin_project::cube_with_selection(false);
    let unattached = slice(&empty, SlicerContext::new(0)).await;
    let attached = slice(
        &empty,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert!(
        attached.gcode == unattached.gcode,
        "empty selection changed output"
    );
}
