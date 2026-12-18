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
        CapabilityReference, GeneratedInfill, HookEdit, HookInput, InfillPath, PluginCapability,
        PluginError, PluginOptions, PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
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
    PluginSliceSession::new(vec![capability(plugin_project::CAPABILITY, steps, hook)])
}

fn capability(
    id: &str,
    steps: Vec<SlicingPipelineStep>,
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
        steps,
        hook: Box::new(Hook(hook)),
    }
}

fn select(settings: &mut serde_json::Value, selection: &[&str], available: &[&str]) {
    let (name, uuid) = (plugin_project::NAME, plugin_project::UUID);
    settings["slicing_pipeline_plugin"] = json!(selection);
    settings["plugins"] = json!(
        available
            .iter()
            .map(|id| format!("{name};{uuid};{id}"))
            .collect::<Vec<_>>()
    );
    settings["print_plugin_config_overrides"] = json!("[]");
}

fn project_bytes(selected: bool, pattern: &str) -> Vec<u8> {
    let available = [plugin_project::CAPABILITY];
    let selection: &[_] = if selected { &available } else { &[] };
    plugin_project::cube_with_settings(|settings| {
        select(settings, selection, &available);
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
        let step = match input {
            HookInput::Infill(input) => {
                assert_eq!(input.object, 0);
                assert_infill_paths(&input);
                assert!(
                    input
                        .paths
                        .iter()
                        .any(|path| path.role == ExtrusionRole::InternalInfill)
                );
                INFILL
            }
            HookInput::Ironing(_) => IRONING,
            _ => panic!("infill observer received no generated toolpaths"),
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

fn assert_infill_paths(input: &GeneratedInfill<'_>) {
    assert!(input.coordinate_scale.is_finite() && input.coordinate_scale > 0.0);
    assert!(!input.paths.is_empty());
    for path in input.paths {
        assert_ne!(path.role, ExtrusionRole::Ironing);
        assert!(path.print_z > 0.0 && path.layer_height > 0.0);
        assert!(path.width > 0.0 && path.height > 0.0 && path.mm3_per_mm > 0.0);
        let mut points = path.points();
        let first = points.next().unwrap();
        assert!(points.any(|point| point != first));
    }
}

#[tokio::test]
async fn infill_hook_runs_in_selection_order_per_print_object_not_per_placement() {
    const FIRST: &str = "first-fill";
    const SECOND: &str = "second-fill";
    let project = plugin_project::with_settings(
        include_bytes!("../../../tests/parity/multi-instance-brim/control.3mf"),
        |settings| select(settings, &[FIRST, SECOND], &[FIRST, SECOND]),
    );
    let seen = Rc::new(RefCell::new(Vec::new()));
    let later = Rc::clone(&seen);
    let earlier = Rc::clone(&seen);
    let mut hooks = PluginSliceSession::new(vec![
        capability(SECOND, vec![INFILL], move |input| {
            let HookInput::Infill(input) = input else {
                panic!("second observer received no infill view");
            };
            later.borrow_mut().push((INFILL, input.object, SECOND));
            HookEdit::Unchanged
        }),
        capability(FIRST, vec![INFILL, IRONING], move |input| {
            let (step, object) = match input {
                HookInput::Infill(input) => (INFILL, input.object),
                HookInput::Ironing(input) => (IRONING, input.object),
                _ => panic!("first observer received an unexpected step"),
            };
            earlier.borrow_mut().push((step, object, FIRST));
            HookEdit::Unchanged
        }),
    ]);
    slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(
        *seen.borrow(),
        [
            (INFILL, 0, FIRST),
            (INFILL, 0, SECOND),
            (INFILL, 1, FIRST),
            (INFILL, 1, SECOND),
            (IRONING, 0, FIRST),
            (IRONING, 1, FIRST),
        ]
    );
}

#[tokio::test]
async fn infill_observer_sees_region_owned_thin_fill_paths() {
    let ids = [plugin_project::CAPABILITY];
    let project = plugin_project::with_settings(
        include_bytes!("../../../tests/parity/gated-role-flow/gap-unit.3mf"),
        |settings| select(settings, &ids, &ids),
    );
    let mut hooks = session(vec![INFILL], |input| {
        let HookInput::Infill(input) = input else {
            panic!("observer received no generated toolpaths");
        };
        let mut gap_paths = input
            .paths
            .iter()
            .filter(|path| path.role == ExtrusionRole::GapFill);
        let has_gap = gap_paths.clone().any(|path| path.points().len() > 1);
        assert!(has_gap, "observer did not receive the thin fill");
        assert!(gap_paths.all(valid_gap_bead));
        HookEdit::Unchanged
    });
    let output = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert!(emits(&output, ExtrusionRole::GapFill));
}

fn valid_gap_bead(path: &InfillPath<'_>) -> bool {
    path.region == 0 && path.width > 0.0 && path.height > 0.0 && path.mm3_per_mm > 0.0
}

#[tokio::test]
async fn inactive_or_unchanged_infill_hooks_preserve_export_bytes() {
    for pattern in ["grid", "lightning"] {
        check_export_bytes(pattern).await;
    }
}

#[tokio::test]
async fn shared_clone_observers_preserve_export_bytes_per_print_object() {
    let available = [plugin_project::CAPABILITY];
    let project = |selected: bool| {
        let selection: &[_] = if selected { &available } else { &[] };
        plugin_project::with_settings(
            include_bytes!("../../../tests/parity/multi-instance-brim/control.3mf"),
            |settings| select(settings, selection, &available),
        )
    };
    let selected = project(true);
    let empty = project(false);
    let unattached = slice(&selected, SlicerContext::new(0)).await;
    let empty_unattached = slice(&empty, SlicerContext::new(0)).await;
    let seen = Rc::new(RefCell::new(Vec::new()));
    let observed = Rc::clone(&seen);
    let mut hooks = session(vec![INFILL, IRONING], move |input| {
        let (step, object) = match input {
            HookInput::Infill(input) => (INFILL, input.object),
            HookInput::Ironing(input) => (IRONING, input.object),
            _ => panic!("observer received an unexpected step"),
        };
        observed.borrow_mut().push((step, object));
        HookEdit::Unchanged
    });
    let empty_attached = slice(
        &empty,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert!(seen.borrow().is_empty(), "empty selection invoked a hook");
    assert!(
        empty_attached.gcode == empty_unattached.gcode,
        "empty selection changed shared-clone export bytes"
    );
    let attached = slice(
        &selected,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(
        *seen.borrow(),
        [(INFILL, 0), (INFILL, 1), (IRONING, 0), (IRONING, 1)]
    );
    assert!(
        attached.gcode == unattached.gcode,
        "unchanged observer changed shared-clone export bytes"
    );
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
