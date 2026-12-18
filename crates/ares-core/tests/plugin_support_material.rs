use crate::plugin_project;
#[path = "support_fixture/mod.rs"]
mod support_fixture;

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

use ares_core::{
    DirectProjectSliceRequest, ExtrusionRole, GenerationMetadata, ProcessedGCode, SliceError,
    SlicerContext,
    gcode_processor::EMoveType,
    plugin::{
        CapabilityReference, HookEdit, HookInput, InstalledSupport, PluginCapability, PluginError,
        PluginOptions, PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed, slice_project_plate_to_sink,
};
use serde_json::json;

use plugin_project::{CAPABILITY, NAME, UUID};

const SUPPORT: SlicingPipelineStep = SlicingPipelineStep::SupportMaterial;
const CONTOURING: SlicingPipelineStep = SlicingPipelineStep::Contouring;
const SECOND: &str = "observe-support-second";
const OVERHANG: &[u8] =
    include_bytes!("../../ares-cli/tests/organic_merge_affinity/overhang-organic.3mf");

struct Hook<F>(F);

impl<F: FnMut(HookInput<'_>) -> HookEdit> SlicingPipelineHook for Hook<F> {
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
            name: NAME.to_owned(),
            uuid: UUID.to_owned(),
            capability: id.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: steps.to_vec(),
        hook: Box::new(Hook(hook)),
    }
}

fn support_view(input: HookInput<'_>) -> InstalledSupport<'_> {
    match input {
        HookInput::SupportMaterial(view) => view,
        HookInput::Step(event) if event.step == SUPPORT => {
            panic!(
                "support observer received only a step event where installed support layers were expected"
            )
        }
        _ => panic!("observer received an unexpected hook input"),
    }
}

fn session(
    calls: &Rc<Cell<usize>>,
    check: impl Fn(&InstalledSupport<'_>) + 'static,
) -> PluginSliceSession {
    let calls = Rc::clone(calls);
    PluginSliceSession::new(vec![capability(CAPABILITY, &[SUPPORT], move |input| {
        let view = support_view(input);
        assert_eq!(view.object, 0);
        check(&view);
        calls.set(calls.get() + 1);
        HookEdit::Unchanged
    })])
}

#[derive(Clone, Copy)]
enum SupportStyle {
    Grid,
    Organic,
    Slim,
}

fn overhang(selected: bool, style: SupportStyle) -> Vec<u8> {
    let selection: &[_] = if selected { &[CAPABILITY] } else { &[] };
    plugin_project::with_settings(OVERHANG, |settings| {
        settings["slicing_pipeline_plugin"] = json!(selection);
        settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
        settings["print_plugin_config_overrides"] = json!("[]");
        match style {
            SupportStyle::Grid => {
                settings["support_type"] = json!("normal(auto)");
                settings["support_style"] = json!("grid");
            }
            SupportStyle::Organic => (),
            SupportStyle::Slim => settings["support_style"] = json!("tree_slim"),
        }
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

fn assert_installed_geometry(view: &InstalledSupport<'_>, style: SupportStyle) {
    assert!(view.coordinate_scale.is_finite() && view.coordinate_scale > 0.0);
    assert!(view.layers.iter().map(|layer| layer.id).is_sorted());
    assert!(view.layers.iter().map(|layer| layer.print_z).is_sorted());
    let has_slices = view.layers.iter().any(|layer| !layer.slices.is_empty());
    let has_islands = view
        .layers
        .iter()
        .any(|layer| !layer.support_islands.is_empty());
    match style {
        // SupportMaterial.cpp:570,602 and TreeSupport3D.cpp:3673,3701 both use
        // SupportCommon.cpp:2012–2033, which installs islands and paths.
        SupportStyle::Grid | SupportStyle::Organic => {
            assert!(has_islands);
            assert!(!has_slices);
        }
        // TreeSupport.cpp:2160–2167,2597–2607 fills lslices for skirt/brim layers.
        SupportStyle::Slim => {
            assert!(has_slices);
            assert!(!has_islands);
        }
    }
    for layer in view.layers {
        assert!(layer.print_z > 0.0 && layer.height > 0.0);
        for path in layer.paths {
            assert!(path.width > 0.0 && path.height > 0.0 && path.mm3_per_mm > 0.0);
            let mut points = path.points();
            let first = points.next().unwrap();
            assert!(points.any(|point| point[..2] != first[..2]));
        }
    }
}

fn has_path_role(view: &InstalledSupport<'_>, role: ExtrusionRole) -> bool {
    view.layers
        .iter()
        .flat_map(|layer| layer.paths)
        .any(|path| path.role == role)
}

async fn check_overhang(style: SupportStyle, case: &str) {
    let project = overhang(true, style);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(emits_support(&unattached), "the overhang must emit support");
    retain_bytes(case, &unattached.gcode);

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls, move |view| {
        assert_installed_geometry(view, style);
        assert!(has_path_role(view, ExtrusionRole::SupportMaterial));
        assert!(has_path_role(view, ExtrusionRole::SupportMaterialInterface));
    });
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
    retain_bytes(&format!("{case}-observed"), &attached.gcode);
}

#[tokio::test]
async fn support_observer_receives_installed_layers_from_the_overhang() {
    check_overhang(SupportStyle::Organic, "overhang-unattached").await;
}

#[tokio::test]
async fn support_observer_receives_normal_grid_layers() {
    check_overhang(SupportStyle::Grid, "normal-unattached").await;
}

#[tokio::test]
async fn support_observer_receives_classic_tree_slices() {
    check_overhang(SupportStyle::Slim, "slim-unattached").await;
}

#[tokio::test]
async fn empty_support_selection_preserves_supported_overhang_export() {
    let project = overhang(false, SupportStyle::Organic);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(emits_support(&unattached), "the overhang must emit support");

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls, |_| {
        panic!("empty selection called the support hook")
    });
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
    let mut hooks = session(&calls, |_| {
        panic!("empty selection called the support hook")
    });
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

#[tokio::test]
async fn completed_support_without_layers_gets_an_empty_view() {
    let project = plugin_project::cube_with_selection(true);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(!emits_support(&unattached));
    retain_bytes("cube-unattached", &unattached.gcode);
    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls, |view| assert!(view.layers.is_empty()));
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 1);
    assert!(
        unattached.gcode == attached.gcode,
        "the empty view changed G-code"
    );
    retain_bytes("cube-observed", &attached.gcode);
}

#[tokio::test]
async fn support_observers_follow_contouring_and_selection_order_once_per_print_object() {
    let project = support_fixture::shared_overhang();
    let baseline = slice(&project, SlicerContext::new(0)).await;
    for placement in [100.0..125.0, 145.0..170.0] {
        assert!(
            baseline.result.moves.iter().any(|vertex| {
                !vertex.internal_only
                    && vertex.extrusion_role == ExtrusionRole::SupportMaterial
                    && vertex.move_type == EMoveType::Extrude
                    && placement.contains(&vertex.position[0])
            }),
            "each placement must emit support"
        );
    }
    retain_bytes("shared-unattached", &baseline.gcode);

    let seen = Rc::new(RefCell::new(Vec::new()));
    let first = Rc::clone(&seen);
    let second = Rc::clone(&seen);
    let mut hooks = PluginSliceSession::new(vec![
        capability(SECOND, &[SUPPORT], move |input| {
            second
                .borrow_mut()
                .push((SUPPORT, support_view(input).object, SECOND));
            HookEdit::Unchanged
        }),
        capability(CAPABILITY, &[CONTOURING, SUPPORT], move |input| {
            let (step, object) = match input {
                HookInput::Contouring(view) => (CONTOURING, view.object),
                input => (SUPPORT, support_view(input).object),
            };
            first.borrow_mut().push((step, object, CAPABILITY));
            HookEdit::Unchanged
        }),
    ]);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(
        *seen.borrow(),
        [
            (CONTOURING, 0, CAPABILITY),
            (SUPPORT, 0, CAPABILITY),
            (SUPPORT, 0, SECOND)
        ]
    );
    assert!(
        baseline.gcode == attached.gcode,
        "selected observers changed G-code"
    );
    retain_bytes("shared-observed", &attached.gcode);
}

#[tokio::test]
async fn support_rejects_an_edit_without_writing_gcode() {
    let mut hooks = PluginSliceSession::new(vec![capability(CAPABILITY, &[SUPPORT], |_| {
        HookEdit::ReplaceGCode(b"G90\n".to_vec())
    })]);
    let mut sink = Vec::new();
    let error = slice_project_plate_to_sink(
        overhang(true, SupportStyle::Organic),
        DirectProjectSliceRequest {
            plate: None,
            overrides: &Default::default(),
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
            step: SUPPORT,
            error: PluginError::InvalidEdit(_),
            ..
        }
    ));
    assert!(sink.is_empty());
}
