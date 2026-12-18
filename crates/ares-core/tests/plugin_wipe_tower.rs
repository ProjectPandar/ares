use crate::plugin_project;

use std::{cell::Cell, path::PathBuf, rc::Rc};

use ares_core::{
    GenerationMetadata, ProcessedGCode, SlicerContext,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed,
};
use plugin_project::{CAPABILITY, NAME, UUID};
use serde_json::json;

const TOWER: SlicingPipelineStep = SlicingPipelineStep::WipeTower;
const TOOLCHANGER: &[u8] =
    include_bytes!("../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf");

#[derive(Default)]
struct Observations {
    calls: Cell<usize>,
    step_events: Cell<usize>,
}

struct ObserveTower(Rc<Observations>);

impl SlicingPipelineHook for ObserveTower {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        self.0.calls.set(self.0.calls.get() + 1);
        if let HookInput::Step(event) = input {
            assert_eq!(event.step, TOWER);
            assert_eq!(event.object, None);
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
        steps: vec![TOWER],
        hook: Box::new(ObserveTower(Rc::clone(observed))),
    }])
}

fn toolchanger(tower: bool) -> Vec<u8> {
    plugin_project::with_settings(TOOLCHANGER, |settings| {
        settings["slicing_pipeline_plugin"] = json!([CAPABILITY]);
        settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
        settings["enable_prime_tower"] = json!(if tower { "1" } else { "0" });
    })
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
    if let Some(dir) = std::env::var_os("ARES_TOWER_PLUGIN_GCODE_DIR") {
        std::fs::write(PathBuf::from(dir).join(format!("{case}.gcode")), gcode).unwrap();
    }
}

async fn expect_typed_observation(has_tower: bool, case: &str) {
    let project = toolchanger(has_tower);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    let gcode = std::str::from_utf8(&unattached.gcode).unwrap();
    assert!(
        gcode.lines().any(|line| line == "T1"),
        "expected a tool change"
    );
    assert_eq!(gcode.contains(";TYPE:Prime tower\n"), has_tower);
    retain_bytes(case, &unattached.gcode);

    let observed = Rc::new(Observations::default());
    let mut hooks = session(&observed);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(observed.calls.get(), 1, "one callback per plate");
    assert!(
        attached.gcode == unattached.gcode,
        "observer changed G-code"
    );
    assert_eq!(
        observed.step_events.get(),
        0,
        "wipe tower observer received only a step event where completed tool order and optional tower data were expected"
    );
}

#[tokio::test]
async fn wipe_tower_observer_receives_materialized_multitool_result() {
    expect_typed_observation(true, "toolchanger-tower").await;
}

#[tokio::test]
async fn wipe_tower_observer_receives_tool_order_without_a_tower() {
    expect_typed_observation(false, "toolchanger-no-tower").await;
}

#[tokio::test]
async fn empty_wipe_tower_selection_preserves_the_export() {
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
