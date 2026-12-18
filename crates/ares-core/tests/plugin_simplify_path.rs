use crate::plugin_project;

use std::{cell::Cell, path::PathBuf, rc::Rc};

use ares_core::{
    ExtrusionRole, GenerationMetadata, ProcessedGCode, SlicerContext,
    gcode_processor::EMoveType,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed,
};
use plugin_project::{CAPABILITY, NAME, UUID};
use serde_json::json;

const SIMPLIFY: SlicingPipelineStep = SlicingPipelineStep::SimplifyPath;
const RAFT: &[u8] =
    include_bytes!("../../../tests/parity/normal-raft-interface-arcs/x1c-enabled.3mf");

#[derive(Default)]
struct Observations {
    calls: Cell<usize>,
    step_events: Cell<usize>,
}

struct ObserveSimplification(Rc<Observations>);

impl SlicingPipelineHook for ObserveSimplification {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        self.0.calls.set(self.0.calls.get() + 1);
        if let HookInput::Step(event) = input {
            assert_eq!(event.step, SIMPLIFY);
            assert_eq!(event.object, Some(0));
            self.0.step_events.set(self.0.step_events.get() + 1);
        }
        Ok(HookEdit::Unchanged)
    }
}

fn session(observed: &Rc<Observations>) -> PluginSliceSession {
    PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: NAME.to_owned(),
            uuid: UUID.to_owned(),
            capability: CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: vec![SIMPLIFY],
        hook: Box::new(ObserveSimplification(Rc::clone(observed))),
    }])
}

async fn slice(project: &[u8], context: SlicerContext<'_>) -> ProcessedGCode {
    slice_project_plate_processed(
        project,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        None,
        &Default::default(),
        context,
    )
    .await
    .unwrap()
}

fn retain_bytes(case: &str, gcode: &[u8]) {
    if let Some(dir) = std::env::var_os("ARES_SIMPLIFY_PATH_PLUGIN_GCODE_DIR") {
        std::fs::write(PathBuf::from(dir).join(format!("{case}.gcode")), gcode).unwrap();
    }
}

fn extrudes(output: &ProcessedGCode, role: ExtrusionRole) -> bool {
    output.result.moves.iter().any(|vertex| {
        !vertex.internal_only
            && vertex.move_type == EMoveType::Extrude
            && vertex.delta_extruder > 0.0
            && vertex.extrusion_role == role
    })
}

fn extrudes_raft_interface_with_arc(gcode: &[u8]) -> bool {
    let mut interface = false;
    std::str::from_utf8(gcode).unwrap().lines().any(|line| {
        if let Some(role) = line
            .strip_prefix("; FEATURE: ")
            .or_else(|| line.strip_prefix(";TYPE:"))
        {
            interface = role == "Support interface";
        }
        interface
            && line
                .strip_prefix("G2 ")
                .or_else(|| line.strip_prefix("G3 "))
                .is_some_and(|words| {
                    words
                        .split_ascii_whitespace()
                        .any(|word| word.starts_with('E'))
                })
    })
}

async fn expect_typed_observation(
    project: &[u8],
    case: &str,
    check_export: impl FnOnce(&ProcessedGCode),
) {
    let unattached = slice(project, SlicerContext::new(0)).await;
    assert!(
        extrudes(&unattached, ExtrusionRole::ExternalPerimeter),
        "object was not printed"
    );
    check_export(&unattached);
    retain_bytes(case, &unattached.gcode);

    let observed = Rc::new(Observations::default());
    let mut hooks = session(&observed);
    let attached = slice(
        project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(observed.calls.get(), 1, "one callback for the print object");
    assert!(
        attached.gcode == unattached.gcode,
        "observer changed G-code"
    );
    assert_eq!(
        observed.step_events.get(),
        0,
        "simplification observer received only a step event where simplified extrusion paths were expected"
    );
}

#[tokio::test]
async fn simplify_path_observer_receives_printed_wall_and_fill_paths() {
    let project = plugin_project::cube_with_selection(true);
    expect_typed_observation(&project, "cube-wall-fill", |output| {
        assert!(
            extrudes(output, ExtrusionRole::TopSolidInfill),
            "missing fill extrusion"
        );
        assert!(!extrudes(output, ExtrusionRole::SupportMaterial));
        assert!(!extrudes(output, ExtrusionRole::SupportMaterialInterface));
    })
    .await;
}

#[tokio::test]
async fn simplify_path_observer_receives_fitted_raft_interface_paths() {
    let project = plugin_project::with_settings(RAFT, |settings| {
        settings["slicing_pipeline_plugin"] = json!([CAPABILITY]);
        settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
    });
    expect_typed_observation(&project, "x1c-raft-interface-arcs", |output| {
        assert!(
            extrudes_raft_interface_with_arc(&output.gcode),
            "missing fitted raft interface extrusion"
        );
    })
    .await;
}

#[tokio::test]
async fn empty_simplify_path_selection_preserves_the_export() {
    let project = plugin_project::cube_with_selection(false);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    let observed = Rc::new(Observations::default());
    let mut hooks = session(&observed);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(observed.calls.get(), 0);
    assert!(
        attached.gcode == unattached.gcode,
        "empty selection changed G-code"
    );
    retain_bytes("cube-empty-selection", &unattached.gcode);
}
