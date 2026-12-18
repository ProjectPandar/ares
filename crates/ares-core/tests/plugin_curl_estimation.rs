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

const CURL: SlicingPipelineStep = SlicingPipelineStep::EstimateCurledExtrusions;
const MK4: &[u8] = include_bytes!("../../../tests/parity/mk4-curl-lifecycle/witness.3mf");

struct ObserveCurl(Rc<Cell<usize>>);

impl SlicingPipelineHook for ObserveCurl {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        assert!(
            !matches!(input, HookInput::Step(event) if event.step == CURL),
            "curl observer received only a step event where curled lines were expected"
        );
        self.0.set(self.0.get() + 1);
        Ok(HookEdit::Unchanged)
    }
}

fn session(calls: &Rc<Cell<usize>>) -> PluginSliceSession {
    PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: NAME.to_owned(),
            uuid: UUID.to_owned(),
            capability: CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: vec![CURL],
        hook: Box::new(ObserveCurl(Rc::clone(calls))),
    }])
}

fn mk4(selected: bool, curl_slowdown: bool, overhang_speed: bool) -> Vec<u8> {
    let selection: &[_] = if selected { &[CAPABILITY] } else { &[] };
    plugin_project::with_settings(MK4, |settings| {
        settings["slicing_pipeline_plugin"] = json!(selection);
        settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
        settings["slowdown_for_curled_perimeters"] = json!(if curl_slowdown { "1" } else { "0" });
        settings["enable_overhang_speed"] = json!(if overhang_speed { "1" } else { "0" });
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

fn outer_wall_feedrates(output: &ProcessedGCode) -> Vec<f32> {
    output
        .result
        .moves
        .iter()
        .filter(|vertex| {
            !vertex.internal_only
                && vertex.move_type == EMoveType::Extrude
                && vertex.extrusion_role == ExtrusionRole::ExternalPerimeter
                && vertex.position[2] > 0.3
        })
        .map(|vertex| vertex.feedrate)
        .collect()
}

fn retain_bytes(case: &str, gcode: &[u8]) {
    if let Some(dir) = std::env::var_os("ARES_CURL_PLUGIN_GCODE_DIR") {
        std::fs::write(PathBuf::from(dir).join(format!("{case}.gcode")), gcode).unwrap();
    }
}

#[tokio::test]
async fn curl_observer_receives_estimates_from_the_mk4_print() {
    let project = mk4(true, true, true);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    let no_slowdown = slice(&mk4(true, false, true), SlicerContext::new(0)).await;
    let speeds = outer_wall_feedrates(&unattached);
    let no_slowdown_speeds = outer_wall_feedrates(&no_slowdown);
    assert!(!speeds.is_empty() && !no_slowdown_speeds.is_empty());
    assert!(
        speeds != no_slowdown_speeds,
        "the MK4 fixture must exercise curl-dependent outer-wall speeds"
    );
    retain_bytes("mk4-unattached", &unattached.gcode);
    retain_bytes("mk4-no-curl-slowdown", &no_slowdown.gcode);

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 1);
    assert!(
        attached.gcode == unattached.gcode,
        "the curl observer changed G-code"
    );
}

#[tokio::test]
async fn empty_curl_selection_preserves_the_export() {
    for (case, project) in [
        ("mk4-empty-selection", mk4(false, true, true)),
        (
            "cube-empty-selection",
            plugin_project::cube_with_selection(false),
        ),
    ] {
        let unattached = slice(&project, SlicerContext::new(0)).await;
        let calls = Rc::new(Cell::new(0));
        let mut hooks = session(&calls);
        let attached = slice(
            &project,
            SlicerContext::new(0).with_plugin_session(&mut hooks),
        )
        .await;
        assert_eq!(calls.get(), 0);
        assert!(
            attached.gcode == unattached.gcode,
            "empty selection changed {case} G-code"
        );
        retain_bytes(case, &attached.gcode);
    }
}

#[tokio::test]
async fn disabled_overhang_estimation_skips_the_selected_curl_observer() {
    let project = mk4(true, true, false);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 0);
    assert!(
        attached.gcode == unattached.gcode,
        "skipped estimation changed G-code"
    );
    retain_bytes("mk4-disabled-estimation", &attached.gcode);
}
