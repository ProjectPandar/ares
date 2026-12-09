mod plugin_perimeter_copies;
mod plugin_project;

use std::{cell::RefCell, rc::Rc};

use ares_core::{
    ConfigOverrides, ExtrusionRole, GenerationMetadata, ProcessedGCode, SlicerContext,
    gcode_processor::EMoveType,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PerimeterCopy, PerimeterEdit, PluginCapability,
        PluginError, PluginOptions, PluginSliceSession, PreparedPerimeters, SlicingPipelineHook,
        SlicingPipelineStep,
    },
    slice_project_plate_processed,
};

const STEP: SlicingPipelineStep = SlicingPipelineStep::Perimeters;

#[derive(Clone, Copy)]
struct Target {
    layer: usize,
    old_z: f64,
    new_z: f64,
    new_height: f32,
    old_flow: f64,
    new_flow: f64,
}

struct EditPerimeters {
    target: Rc<RefCell<Option<Target>>>,
}

impl SlicingPipelineHook for EditPerimeters {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::Perimeters(PreparedPerimeters { paths, .. }) = input else {
            panic!("only the declared hook may run");
        };
        assert!(paths.iter().any(|path| path.inset_index.is_some()));
        assert!(
            paths
                .iter()
                .any(|path| path.role == ExtrusionRole::ExternalPerimeter)
        );
        let path = paths
            .iter()
            .filter(|path| path.role == ExtrusionRole::ExternalPerimeter && path.order > 0)
            .max_by_key(|path| path.order)
            .expect("the fixture has ordered outer perimeter paths");
        let target = Target {
            layer: path.layer,
            old_z: path.z,
            new_z: path.z + 0.35,
            new_height: path.height * 1.25,
            old_flow: path.mm3_per_mm,
            new_flow: path.mm3_per_mm * 1.5,
        };
        *self.target.borrow_mut() = Some(target);
        Ok(HookEdit::ReplacePerimeters(vec![PerimeterEdit {
            id: path.id,
            z: Some(target.new_z),
            height: Some(target.new_height),
            flow_multiplier: Some(1.5),
            order: Some(0),
            duplicate: Some(PerimeterCopy {
                z: Some(target.new_z),
                height: Some(target.new_height),
                flow_multiplier: Some(1.5),
                order: path.order + 1,
            }),
        }]))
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

fn perimeter_moves(output: &ProcessedGCode, layer: usize) -> Vec<(f32, f32, f32, f32, f32)> {
    output
        .result
        .moves
        .iter()
        .filter(|vertex| {
            !vertex.internal_only
                && vertex.move_type == EMoveType::Extrude
                && vertex.extrusion_role == ExtrusionRole::ExternalPerimeter
                && vertex.layer_id == layer as u32
        })
        .map(|vertex| {
            (
                vertex.position[0],
                vertex.position[1],
                vertex.position[2],
                vertex.height,
                vertex.mm3_per_mm,
            )
        })
        .collect()
}

fn non_target_moves(output: &ProcessedGCode, layer: usize) -> Vec<([f32; 3], f32, f32, u32, bool)> {
    output
        .result
        .moves
        .iter()
        .filter(|vertex| vertex.move_type == EMoveType::Extrude && vertex.layer_id != layer as u32)
        .map(|vertex| {
            (
                vertex.position,
                vertex.height,
                vertex.mm3_per_mm,
                vertex.layer_id,
                vertex.internal_only,
            )
        })
        .collect()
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
        steps: vec![STEP],
        hook: Box::new(hook),
    }
}

#[tokio::test]
async fn rust_plugin_edits_perimeter_z_height_flow_order_and_one_copy() {
    let project = plugin_project::cube_with_selection(true);
    let baseline = slice(&project, SlicerContext::new(0)).await;
    let target = Rc::new(RefCell::new(None));
    let mut session = PluginSliceSession::new(vec![registered(EditPerimeters {
        target: Rc::clone(&target),
    })]);
    let edited = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    let target = target.borrow().expect("perimeter callback ran");
    let baseline_moves = perimeter_moves(&baseline, target.layer);
    let edited_moves = perimeter_moves(&edited, target.layer);
    assert!(!baseline_moves.is_empty());
    let baseline_xy: Vec<_> = baseline_moves
        .iter()
        .map(|(x, y, _, _, _)| (*x, *y))
        .collect();
    let edited_xy: Vec<_> = edited_moves
        .iter()
        .map(|(x, y, _, _, _)| (*x, *y))
        .collect();
    assert_eq!(
        edited_xy,
        [baseline_xy.as_slice(), baseline_xy.as_slice()].concat()
    );
    let mut expected = non_target_moves(&baseline, target.layer);
    let actual = non_target_moves(&edited, target.layer);
    assert_eq!(actual.len(), expected.len());
    for movement in actual {
        let index = expected
            .iter()
            .position(|candidate| *candidate == movement)
            .expect("non-target extrusion move changed");
        expected.swap_remove(index);
    }
    assert!(expected.is_empty());
    assert!(edited_moves.iter().any(|(_, _, z, height, flow)| {
        (*z - target.new_z as f32).abs() < 0.001
            && (*height - target.new_height).abs() < 0.001
            && *flow > target.old_flow as f32
    }));
    assert!(target.old_z < target.new_z);
    assert!(target.old_flow < target.new_flow);
    assert!(edited_moves.iter().all(|(_, _, z, _, _)| {
        (*z - target.new_z as f32).abs() < 0.001 || (*z - target.old_z as f32).abs() < 0.001
    }));
}

#[tokio::test]
async fn invalid_perimeter_edit_is_rejected_at_the_hook_boundary() {
    struct InvalidEdit;

    impl SlicingPipelineHook for InvalidEdit {
        fn run(
            &mut self,
            input: HookInput<'_>,
            _: &PluginOptions,
        ) -> Result<HookEdit, PluginError> {
            let input = match input {
                HookInput::Perimeters(input) => input,
                _ => panic!("only the declared hook may run"),
            };
            Ok(HookEdit::ReplacePerimeters(vec![PerimeterEdit {
                id: input.paths[0].id,
                z: None,
                height: Some(0.0),
                flow_multiplier: None,
                order: None,
                duplicate: None,
            }]))
        }
    }

    let project = plugin_project::cube_with_selection(true);
    let mut session = PluginSliceSession::new(vec![registered(InvalidEdit)]);
    let result = slice_project_plate_processed(
        &project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert!(matches!(
        result,
        Err(ares_core::SliceError::Plugin {
            capability,
            step: STEP,
            error: PluginError::InvalidEdit(_),
        }) if capability == plugin_project::CAPABILITY
    ));
}
