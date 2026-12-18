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

const DETECT: SlicingPipelineStep = SlicingPipelineStep::DetectOverhangsForLift;
const P1S: &[u8] = include_bytes!("../../../tests/parity/auto-lift-query-frame/project.3mf");

#[derive(Default)]
struct Observations {
    calls: Cell<usize>,
    step_events: Cell<usize>,
}

struct ObserveLift(Rc<Observations>);

impl SlicingPipelineHook for ObserveLift {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        self.0.calls.set(self.0.calls.get() + 1);
        if matches!(input, HookInput::Step(event) if event.step == DETECT) {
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
        steps: vec![DETECT],
        hook: Box::new(ObserveLift(Rc::clone(observed))),
    }])
}

fn p1s(lift: &str) -> Vec<u8> {
    plugin_project::with_settings(P1S, |settings| {
        settings["slicing_pipeline_plugin"] = json!([CAPABILITY]);
        settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
        settings["z_hop_types"] = json!([lift, lift]);
    })
}

async fn slice(project: &[u8], context: SlicerContext<'_>) -> ProcessedGCode {
    slice_project_plate_processed(
        project,
        GenerationMetadata::default(),
        None,
        &Default::default(),
        context,
    )
    .await
    .unwrap()
}

fn has_spiral_lift(gcode: &[u8]) -> bool {
    let gcode = std::str::from_utf8(gcode).unwrap();
    gcode
        .lines()
        .zip(gcode.lines().skip(1))
        .any(|(plane, line)| {
            let words = line.split_ascii_whitespace();
            plane.split(';').next().unwrap().trim() == "G17"
                && words.clone().next() == Some("G3")
                && ['Z', 'I', 'J', 'P', 'F']
                    .into_iter()
                    .all(|axis| words.clone().any(|word| word.starts_with(axis)))
                && !words.clone().any(|word| word.starts_with('E'))
        })
}

fn retain_bytes(case: &str, gcode: &[u8]) {
    if let Some(dir) = std::env::var_os("ARES_LIFT_PLUGIN_GCODE_DIR") {
        std::fs::write(PathBuf::from(dir).join(format!("{case}.gcode")), gcode).unwrap();
    }
}

async fn expect_typed_observation(lift: &str, spiral_lift: bool, case: &str) {
    let project = p1s(lift);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert_eq!(has_spiral_lift(&unattached.gcode), spiral_lift, "{lift}");
    retain_bytes(case, &unattached.gcode);

    let observed = Rc::new(Observations::default());
    let mut hooks = session(&observed);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(observed.calls.get(), 2, "one callback per P1S print object");
    assert!(
        attached.gcode == unattached.gcode,
        "observer changed G-code"
    );
    assert_eq!(
        observed.step_events.get(),
        0,
        "lift observer received only a step event where detected overhang polygons were expected"
    );
}

#[tokio::test]
async fn lift_observer_receives_detected_overhangs_with_auto_hop() {
    expect_typed_observation("Auto Lift", true, "p1s-auto-hop").await;
}

#[tokio::test]
async fn lift_observer_receives_detected_overhangs_without_auto_hop() {
    expect_typed_observation("Normal Lift", false, "p1s-normal-hop").await;
}

#[tokio::test]
async fn empty_lift_selection_preserves_the_export() {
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
    retain_bytes("cube-empty-selection", &attached.gcode);
}
