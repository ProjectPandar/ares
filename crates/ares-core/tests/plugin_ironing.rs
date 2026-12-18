use crate::plugin_project;

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

use ares_core::{
    ConfigOverrides, DirectProjectSliceRequest, ExtrusionRole, GenerationMetadata, ProcessedGCode,
    SliceError, SlicerContext,
    gcode_processor::EMoveType,
    plugin::{
        CapabilityReference, GeneratedIroning, HookEdit, HookInput, PluginCapability, PluginError,
        PluginOptions, PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed, slice_project_plate_to_sink,
};
use serde_json::{Value, json};

const INFILL: SlicingPipelineStep = SlicingPipelineStep::Infill;
const IRONING: SlicingPipelineStep = SlicingPipelineStep::Ironing;
const FIRST: &str = plugin_project::CAPABILITY;
const SECOND: &str = "observe-ironing";

type Observation = (SlicingPipelineStep, usize, &'static str);
type Observations = Rc<RefCell<Vec<Observation>>>;

struct Hook<F>(F);

impl<F> SlicingPipelineHook for Hook<F>
where
    F: FnMut(HookInput<'_>) -> HookEdit,
{
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        Ok((self.0)(input))
    }
}

fn capability(
    id: &str,
    steps: &[SlicingPipelineStep],
    hook: impl FnMut(HookInput<'_>) -> HookEdit + 'static,
) -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: id.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: steps.to_vec(),
        hook: Box::new(Hook(hook)),
    }
}

fn settings(settings: &mut Value, selection: &[&str], pattern: &str, ironing: &str) {
    let (name, uuid) = (plugin_project::NAME, plugin_project::UUID);
    settings["slicing_pipeline_plugin"] = json!(selection);
    settings["plugins"] = json!([
        format!("{name};{uuid};{FIRST}"),
        format!("{name};{uuid};{SECOND}")
    ]);
    settings["print_plugin_config_overrides"] = json!("[]");
    settings["sparse_infill_pattern"] = json!(pattern);
    settings["sparse_infill_density"] = json!("25%");
    settings["ironing_type"] = json!(ironing);
}

fn cube(selection: &[&str], pattern: &str, ironing: &str) -> Vec<u8> {
    plugin_project::cube_with_settings(|project| settings(project, selection, pattern, ironing))
}

fn overrides() -> ConfigOverrides {
    ConfigOverrides::from_json(
        br#"{"bottom_shell_layers":"1","top_shell_layers":"1","top_shell_thickness":"0"}"#,
    )
    .unwrap()
}

async fn slice(input: &[u8], context: SlicerContext<'_>) -> ProcessedGCode {
    slice_project_plate_processed(
        input,
        GenerationMetadata::default(),
        None,
        &overrides(),
        context,
    )
    .await
    .unwrap()
}

fn emits(output: &ProcessedGCode, role: ExtrusionRole) -> bool {
    output.result.moves.iter().any(|vertex| {
        !vertex.internal_only
            && vertex.move_type == EMoveType::Extrude
            && vertex.extrusion_role == role
    })
}

fn assert_ironing_paths(input: &GeneratedIroning<'_>) {
    assert!(input.coordinate_scale.is_finite() && input.coordinate_scale > 0.0);
    assert!(!input.paths.is_empty());
    assert!(input.paths.iter().map(|path| path.layer).is_sorted());
    for path in input.paths {
        assert_eq!(path.region, 0, "the fixture has one region per object");
        assert_eq!(path.role, ExtrusionRole::Ironing);
        assert!(path.print_z > 0.0 && path.layer_height > 0.0);
        assert!(path.width > 0.0 && path.height > 0.0 && path.mm3_per_mm > 0.0);
        let mut points = path.points();
        let first = points.next().unwrap();
        assert!(points.any(|point| point != first));
    }
}

fn record_order(
    id: &'static str,
    steps: &[SlicingPipelineStep],
    expect_paths: bool,
    seen: Observations,
) -> PluginCapability {
    capability(id, steps, move |input| {
        let (step, object) = match input {
            HookInput::Infill(input) => (INFILL, input.object),
            HookInput::Ironing(input) => {
                if expect_paths {
                    assert_ironing_paths(&input);
                } else {
                    assert!(input.paths.is_empty());
                }
                (IRONING, input.object)
            }
            HookInput::Step(event) if event.step == IRONING => {
                panic!("ironing observer received only a step event, not generated toolpaths")
            }
            _ => panic!("observer received an unexpected hook input"),
        };
        seen.borrow_mut().push((step, object, id));
        HookEdit::Unchanged
    })
}

#[tokio::test]
async fn ironing_observers_receive_toolpaths_after_infill_in_selection_order() {
    let project = plugin_project::with_settings(
        include_bytes!("../../../tests/parity/multi-instance-brim/control.3mf"),
        |project| settings(project, &[FIRST, SECOND], "grid", "top"),
    );
    let seen = Observations::default();
    let mut hooks = PluginSliceSession::new(vec![
        record_order(SECOND, &[IRONING], true, Rc::clone(&seen)),
        record_order(FIRST, &[INFILL, IRONING], true, Rc::clone(&seen)),
    ]);
    let output = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(
        *seen.borrow(),
        [
            (INFILL, 0, FIRST),
            (INFILL, 1, FIRST),
            (IRONING, 0, FIRST),
            (IRONING, 0, SECOND),
            (IRONING, 1, FIRST),
            (IRONING, 1, SECOND),
        ]
    );
    assert!(emits(&output, ExtrusionRole::InternalInfill));
    assert!(emits(&output, ExtrusionRole::Ironing));
}

#[tokio::test]
async fn ironing_observer_gets_a_view_even_when_no_paths_are_generated() {
    let seen = Observations::default();
    let mut hooks = PluginSliceSession::new(vec![record_order(
        FIRST,
        &[IRONING],
        false,
        Rc::clone(&seen),
    )]);
    let output = slice(
        &cube(&[FIRST], "grid", "no ironing"),
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(*seen.borrow(), [(IRONING, 0, FIRST)]);
    assert!(emits(&output, ExtrusionRole::InternalInfill));
    assert!(!emits(&output, ExtrusionRole::Ironing));
}

#[tokio::test]
async fn ironing_observer_rejects_an_edit_without_writing_any_gcode() {
    let mut hooks = PluginSliceSession::new(vec![capability(FIRST, &[IRONING], |_| {
        HookEdit::ReplaceGCode(b"G90\n".to_vec())
    })]);
    let mut sink = Vec::new();
    let error = slice_project_plate_to_sink(
        plugin_project::cube_with_selection(true),
        DirectProjectSliceRequest {
            plate: None,
            overrides: &overrides(),
            system_catalog: None,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0).with_plugin_session(&mut hooks),
        &mut sink,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        error,
        SliceError::Plugin {
            step: IRONING,
            error: PluginError::InvalidEdit(_),
            ..
        }
    ));
    assert!(sink.is_empty());
}

async fn unchanged_bytes(
    project: &[u8],
    steps: &[SlicingPipelineStep],
    expected_calls: usize,
) -> Vec<u8> {
    let calls = Rc::new(Cell::new(0));
    let observed = Rc::clone(&calls);
    let observer = capability(FIRST, steps, move |_| {
        observed.set(observed.get() + 1);
        HookEdit::Unchanged
    });
    let mut hooks = PluginSliceSession::new(vec![observer]);
    let output = slice(
        project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), expected_calls);
    output.gcode
}

fn retain_bytes(pattern: &str, case: &str, gcode: &[u8]) {
    if let Some(dir) = std::env::var_os("ARES_IRONING_PLUGIN_GCODE_DIR") {
        std::fs::write(
            PathBuf::from(dir).join(format!("{pattern}-{case}.gcode")),
            gcode,
        )
        .unwrap();
    }
}

async fn check_byte_identity(pattern: &str) {
    let selected = cube(&[FIRST], pattern, "top");
    let empty = cube(&[], pattern, "top");
    let unattached = slice(&selected, SlicerContext::new(0)).await;
    assert!(emits(&unattached, ExtrusionRole::Ironing));
    retain_bytes(pattern, "unattached", &unattached.gcode);

    let empty_unattached = slice(&empty, SlicerContext::new(0)).await;
    let empty_attached = unchanged_bytes(&empty, &[INFILL, IRONING], 0).await;
    assert!(
        empty_unattached.gcode == empty_attached,
        "empty selection changed {pattern} G-code"
    );
    retain_bytes(pattern, "empty-selection", &empty_attached);

    for (case, steps) in [
        ("infill-unchanged", &[INFILL][..]),
        ("ironing-unchanged", &[IRONING][..]),
        ("both-unchanged", &[INFILL, IRONING][..]),
    ] {
        let attached = unchanged_bytes(&selected, steps, steps.len()).await;
        assert!(
            unattached.gcode == attached,
            "{case} changed {pattern} G-code"
        );
        retain_bytes(pattern, case, &attached);
    }
}

#[tokio::test]
async fn inactive_or_unchanged_ironing_observers_preserve_export_bytes() {
    for pattern in ["grid", "lightning"] {
        check_byte_identity(pattern).await;
    }
}
