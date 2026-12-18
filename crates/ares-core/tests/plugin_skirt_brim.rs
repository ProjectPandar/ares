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

const SKIRT_BRIM: SlicingPipelineStep = SlicingPipelineStep::SkirtBrim;
const MULTICOPY: &[u8] =
    include_bytes!("../../../tests/parity/byobject-perobject-multi-copy-brim/perobject-brim.3mf");

#[derive(Default)]
struct Observations {
    calls: Cell<usize>,
    step_events: Cell<usize>,
}

struct ObserveSkirtBrim(Rc<Observations>);

impl SlicingPipelineHook for ObserveSkirtBrim {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        self.0.calls.set(self.0.calls.get() + 1);
        if let HookInput::Step(event) = input {
            assert_eq!(event.step, SKIRT_BRIM);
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
        steps: vec![SKIRT_BRIM],
        hook: Box::new(ObserveSkirtBrim(Rc::clone(observed))),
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
    if let Some(dir) = std::env::var_os("ARES_SKIRT_BRIM_PLUGIN_GCODE_DIR") {
        std::fs::write(PathBuf::from(dir).join(format!("{case}.gcode")), gcode).unwrap();
    }
}

async fn expect_typed_observation(project: &[u8], adhesion: bool, case: &str) {
    let unattached = slice(project, SlicerContext::new(0)).await;
    let has_extrusion = |role| {
        unattached.result.moves.iter().any(|vertex| {
            !vertex.internal_only
                && vertex.move_type == EMoveType::Extrude
                && vertex.delta_extruder > 0.0
                && vertex.extrusion_role == role
        })
    };
    assert!(
        has_extrusion(ExtrusionRole::ExternalPerimeter),
        "object was not printed"
    );
    assert_eq!(
        has_extrusion(ExtrusionRole::Skirt),
        adhesion,
        "skirt extrusion"
    );
    assert_eq!(
        has_extrusion(ExtrusionRole::Brim),
        adhesion,
        "brim extrusion"
    );
    retain_bytes(case, &unattached.gcode);

    let observed = Rc::new(Observations::default());
    let mut hooks = session(&observed);
    let attached = slice(
        project,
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
        "skirt and brim observer received only a step event where completed adhesion paths and the first-layer hull were expected"
    );
}

#[tokio::test]
async fn skirt_brim_observer_receives_grouped_adhesion_paths() {
    let project = plugin_project::with_settings(MULTICOPY, |settings| {
        settings["slicing_pipeline_plugin"] = json!([CAPABILITY]);
        settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
    });
    expect_typed_observation(&project, true, "multicopy-perobject-brim").await;
}

#[tokio::test]
async fn skirt_brim_observer_receives_empty_adhesion_for_printed_cube() {
    let project = plugin_project::cube_with_selection(true);
    expect_typed_observation(&project, false, "cube-no-adhesion").await;
}

#[tokio::test]
async fn empty_skirt_brim_selection_preserves_the_export() {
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
