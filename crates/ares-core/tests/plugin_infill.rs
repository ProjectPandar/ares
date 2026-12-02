mod plugin_project;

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
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed, slice_project_plate_to_sink,
};
use serde_json::json;

const INFILL: SlicingPipelineStep = SlicingPipelineStep::Infill;
const IRONING: SlicingPipelineStep = SlicingPipelineStep::Ironing;

struct Hook<F>(F);

impl<F> SlicingPipelineHook for Hook<F>
where
    F: FnMut(HookInput<'_>) -> HookEdit,
{
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        Ok((self.0)(input))
    }
}

fn session(
    steps: Vec<SlicingPipelineStep>,
    hook: impl FnMut(HookInput<'_>) -> HookEdit + 'static,
) -> PluginSliceSession {
    PluginSliceSession::new(vec![PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: plugin_project::CAPABILITY.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps,
        hook: Box::new(Hook(hook)),
    }])
}

fn project_bytes(selected: bool, pattern: &str) -> Vec<u8> {
    let (name, uuid, capability) = (
        plugin_project::NAME,
        plugin_project::UUID,
        plugin_project::CAPABILITY,
    );
    let selection: &[_] = if selected { &[capability] } else { &[] };
    plugin_project::cube_with_settings(|settings| {
        settings["slicing_pipeline_plugin"] = json!(selection);
        settings["plugins"] = json!([format!("{name};{uuid};{capability}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
        settings["sparse_infill_pattern"] = json!(pattern);
        settings["sparse_infill_density"] = json!("25%");
        settings["ironing_type"] = json!("top");
    })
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

#[tokio::test]
async fn infill_observer_receives_toolpaths_before_ironing() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let observed = Rc::clone(&seen);
    let mut hooks = session(vec![INFILL, IRONING], move |input| {
        let step = if let HookInput::Step(event) = input {
            assert_ne!(
                event.step, INFILL,
                "infill observer received only a step event, not generated toolpaths"
            );
            event.step
        } else {
            INFILL
        };
        observed.borrow_mut().push(step);
        HookEdit::Unchanged
    });
    let output = slice(
        &project_bytes(true, "grid"),
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(*seen.borrow(), [INFILL, IRONING]);
    assert!(emits(&output, ExtrusionRole::InternalInfill));
    assert!(emits(&output, ExtrusionRole::Ironing));
}

#[tokio::test]
async fn inactive_or_unchanged_infill_hooks_preserve_export_bytes() {
    for pattern in ["grid", "lightning"] {
        check_export_bytes(pattern).await;
    }
}

async fn check_export_bytes(pattern: &str) {
    let selected = project_bytes(true, pattern);
    let empty = project_bytes(false, pattern);
    let unattached = slice(&selected, SlicerContext::new(0)).await;
    let empty_unattached = slice(&empty, SlicerContext::new(0)).await;
    let calls = Rc::new(Cell::new(0));
    let hook_calls = Rc::clone(&calls);
    let mut hooks = session(vec![INFILL], move |_| {
        hook_calls.set(hook_calls.get() + 1);
        HookEdit::Unchanged
    });
    let empty_attached = slice(
        &empty,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 0, "empty selection invoked the hook");
    assert!(
        empty_attached.gcode == empty_unattached.gcode,
        "empty selection changed {pattern} export bytes"
    );
    let unchanged = slice(
        &selected,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(
        calls.get(),
        1,
        "selected observer did not see the print object"
    );
    assert!(
        unchanged.gcode == unattached.gcode,
        "unchanged observer changed {pattern} export bytes"
    );

    let Some(dir) = std::env::var_os("ARES_INFILL_PLUGIN_GCODE_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    for (name, output) in [
        ("unattached", unattached),
        ("empty-selection", empty_attached),
        ("unchanged", unchanged),
    ] {
        std::fs::write(dir.join(format!("{pattern}-{name}.gcode")), output.gcode).unwrap();
    }
}

#[tokio::test]
async fn infill_observer_cannot_replace_gcode() {
    let mut hooks = session(vec![INFILL], |_| HookEdit::ReplaceGCode(b"G90\n".to_vec()));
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
            step: INFILL,
            error: PluginError::InvalidEdit(_),
            ..
        }
    ));
    assert!(sink.is_empty());
}
