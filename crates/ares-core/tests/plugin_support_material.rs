mod plugin_project;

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
use serde_json::json;

const SUPPORT: SlicingPipelineStep = SlicingPipelineStep::SupportMaterial;
const OVERHANG: &[u8] =
    include_bytes!("../../ares-cli/tests/organic_merge_affinity/overhang-organic.3mf");

struct ObserveSupport(Rc<Cell<usize>>);

impl SlicingPipelineHook for ObserveSupport {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        assert!(
            !matches!(input, HookInput::Step(event) if event.step == SUPPORT),
            "support observer received only a step event where installed support layers were expected"
        );
        self.0.set(self.0.get() + 1);
        Ok(HookEdit::Unchanged)
    }
}

fn session(calls: &Rc<Cell<usize>>) -> PluginSliceSession {
    PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: vec![SUPPORT],
        hook: Box::new(ObserveSupport(Rc::clone(calls))),
    }])
}

fn overhang(selected: bool) -> Vec<u8> {
    let (name, uuid, capability) = (
        plugin_project::NAME,
        plugin_project::UUID,
        plugin_project::CAPABILITY,
    );
    let selection: &[_] = if selected { &[capability] } else { &[] };
    plugin_project::with_settings(OVERHANG, |settings| {
        settings["slicing_pipeline_plugin"] = json!(selection);
        settings["plugins"] = json!([format!("{name};{uuid};{capability}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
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

fn emits_support(output: &ProcessedGCode) -> bool {
    output.result.moves.iter().any(|vertex| {
        !vertex.internal_only
            && vertex.move_type == EMoveType::Extrude
            && matches!(
                vertex.extrusion_role,
                ExtrusionRole::SupportMaterial | ExtrusionRole::SupportMaterialInterface
            )
    })
}

fn retain_bytes(case: &str, gcode: &[u8]) {
    if let Some(dir) = std::env::var_os("ARES_SUPPORT_PLUGIN_GCODE_DIR") {
        std::fs::write(PathBuf::from(dir).join(format!("{case}.gcode")), gcode).unwrap();
    }
}

#[tokio::test]
async fn support_observer_receives_installed_layers_from_the_overhang() {
    let project = overhang(true);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(emits_support(&unattached), "the overhang must emit support");
    retain_bytes("overhang-unattached", &unattached.gcode);

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 1);
    assert!(
        unattached.gcode == attached.gcode,
        "the observer changed G-code"
    );
}

#[tokio::test]
async fn empty_support_selection_preserves_supported_overhang_export() {
    let project = overhang(false);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(emits_support(&unattached), "the overhang must emit support");

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 0);
    assert!(
        unattached.gcode == attached.gcode,
        "empty selection changed G-code"
    );
    retain_bytes("overhang-empty", &attached.gcode);
}

#[tokio::test]
async fn empty_support_selection_preserves_export_without_support() {
    let project = plugin_project::cube_with_selection(false);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(
        !emits_support(&unattached),
        "the cube must print without support"
    );

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 0);
    assert!(
        unattached.gcode == attached.gcode,
        "empty selection changed G-code"
    );
    retain_bytes("cube-empty", &attached.gcode);
}
