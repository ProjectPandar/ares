#[path = "contouring_fixture/mod.rs"]
mod contouring_fixture;

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};

use ares_core::{
    DirectProjectSliceRequest, ExtrusionRole, GenerationMetadata, SliceError, SlicerContext,
    plugin::{
        CapabilityReference, ContouredPaths, HookEdit, HookInput, PluginCapability, PluginError,
        PluginOptions, PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate, slice_project_plate_to_sink,
};

use contouring_fixture::{Fixture, roof_project, sloped_roof};

const CONTOURING: SlicingPipelineStep = SlicingPipelineStep::Contouring;
const NAME: &str = "Test Contour Observer";
const UUID: &str = "58cb48b9-91b1-4e0a-b019-db3963eb4664";
const CAPABILITY: &str = "observe-contouring";
const SECOND: &str = "observe-contouring-second";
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

fn contouring_input(input: HookInput<'_>) -> ContouredPaths<'_> {
    match input {
        HookInput::Contouring(paths) => paths,
        HookInput::Step(event) if event.step == CONTOURING => {
            panic!("contouring observer received only a step event, not contoured toolpaths")
        }
        _ => panic!("observer received an unexpected hook input"),
    }
}

fn session(calls: &Rc<Cell<usize>>, expected_empty: bool) -> PluginSliceSession {
    let calls = Rc::clone(calls);
    PluginSliceSession::new(vec![capability(CAPABILITY, &[CONTOURING], move |input| {
        let view = contouring_input(input);
        assert_eq!(view.object, 0);
        if expected_empty {
            assert!(view.paths.is_empty());
        } else {
            assert_contoured_paths(&view);
        }
        calls.set(calls.get() + 1);
        HookEdit::Unchanged
    })])
}

fn assert_contoured_paths(view: &ContouredPaths<'_>) {
    assert!(view.coordinate_scale.is_finite() && view.coordinate_scale > 0.0);
    assert!(view.paths.iter().map(|path| path.layer).is_sorted());
    for role in [
        ExtrusionRole::ExternalPerimeter,
        ExtrusionRole::TopSolidInfill,
    ] {
        assert!(
            view.paths.iter().any(|path| path.role == role),
            "missing {role:?}"
        );
    }
    for path in view.paths {
        assert!(path.layer > 0 && path.print_z > 0.0 && path.layer_height > 0.0);
        assert_eq!(path.region, 0, "the fixture has one region");
        assert!(matches!(
            path.role,
            ExtrusionRole::ExternalPerimeter
                | ExtrusionRole::Perimeter
                | ExtrusionRole::TopSolidInfill
        ));
        assert!(path.height > 0.0 && path.width > 0.0 && path.mm3_per_mm > 0.0);
        assert!(path.points().len() >= 2);
        assert!(path.points().any(|[_, _, offset]| offset != 0));
    }
}

async fn slice(project: &[u8], context: SlicerContext<'_>) -> Vec<u8> {
    slice_project_plate(
        project,
        GenerationMetadata::default(),
        None,
        &Default::default(),
        context,
    )
    .await
    .unwrap()
}

fn has_nonplanar_extrusion(gcode: &[u8]) -> bool {
    nonplanar_moves(gcode).next().is_some()
}

fn nonplanar_moves(gcode: &[u8]) -> impl Iterator<Item = &str> {
    std::str::from_utf8(gcode).unwrap().lines().filter(|&line| {
        let command = line.split_once(';').map_or(line, |(command, _)| command);
        command.starts_with("G1 ")
            && (command.contains(" X") || command.contains(" Y"))
            && command.contains(" Z")
            && command
                .split_ascii_whitespace()
                .find_map(|word| word.strip_prefix('E'))
                .is_some_and(|value| value.parse::<f64>().unwrap() > 0.0)
    })
}

fn retain_bytes(case: &str, gcode: &[u8]) {
    if let Some(dir) = std::env::var_os("ARES_CONTOURING_PLUGIN_GCODE_DIR") {
        std::fs::write(PathBuf::from(dir).join(format!("{case}.gcode")), gcode).unwrap();
    }
}

#[tokio::test]
async fn contouring_observer_receives_toolpaths_from_the_sloped_roof() {
    let project = sloped_roof(true, true);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(has_nonplanar_extrusion(&unattached));
    retain_bytes("zaa-on-unattached", &unattached);

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls, false);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 1);
    assert!(
        unattached == attached,
        "Unchanged altered the sloped-roof export"
    );
    retain_bytes("zaa-on-contouring-unchanged", &attached);
}

#[tokio::test]
async fn skipped_contouring_stage_does_not_notify_a_selected_observer() {
    let project = sloped_roof(false, true);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(!has_nonplanar_extrusion(&unattached));
    retain_bytes("zaa-off-unattached", &unattached);

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls, false);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 0);
    assert!(
        unattached == attached,
        "skipped contouring changed the export"
    );
    retain_bytes("zaa-off-contouring-unchanged", &attached);
}

#[tokio::test]
async fn empty_contouring_selection_preserves_export_bytes() {
    for (enabled, case) in [(true, "zaa-on-empty"), (false, "zaa-off-empty")] {
        let project = sloped_roof(enabled, false);
        let unattached = slice(&project, SlicerContext::new(0)).await;
        assert_eq!(has_nonplanar_extrusion(&unattached), enabled);
        let calls = Rc::new(Cell::new(0));
        let mut hooks = session(&calls, false);
        let attached = slice(
            &project,
            SlicerContext::new(0).with_plugin_session(&mut hooks),
        )
        .await;
        assert_eq!(calls.get(), 0);
        assert!(
            unattached == attached,
            "empty contouring selection changed the export"
        );
        retain_bytes(case, &attached);
    }
}

#[tokio::test]
async fn completed_contouring_without_changed_paths_gets_an_empty_view() {
    let project = roof_project(Fixture::FirstLayerOnly, true, &[CAPABILITY]);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(!has_nonplanar_extrusion(&unattached));
    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls, true);
    let attached = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut hooks),
    )
    .await;
    assert_eq!(calls.get(), 1);
    assert!(
        unattached == attached,
        "empty contouring view changed export bytes"
    );
}

#[tokio::test]
async fn contouring_observers_follow_ironing_and_selection_order_once_per_print_object() {
    let project = roof_project(Fixture::SharedSloped, true, &[CAPABILITY, SECOND]);
    let baseline = slice(&project, SlicerContext::new(0)).await;
    retain_bytes("zaa-on-shared-with-ironing-baseline", &baseline);
    let nonplanar_x = || {
        nonplanar_moves(&baseline).filter_map(|line| {
            line.split_ascii_whitespace()
                .find_map(|word| word.strip_prefix('X'))
                .map(|x| x.parse::<f64>().unwrap())
        })
    };
    assert!(
        nonplanar_x().any(|x| (100.0..125.0).contains(&x)),
        "first instance did not print"
    );
    assert!(
        nonplanar_x().any(|x| (135.0..160.0).contains(&x)),
        "second instance did not print"
    );
    let seen = Rc::new(RefCell::new(Vec::new()));
    let first = Rc::clone(&seen);
    let second = Rc::clone(&seen);
    let mut hooks = PluginSliceSession::new(vec![
        capability(SECOND, &[CONTOURING], move |input| {
            second
                .borrow_mut()
                .push((CONTOURING, contouring_input(input).object, SECOND));
            HookEdit::Unchanged
        }),
        capability(CAPABILITY, &[IRONING, CONTOURING], move |input| {
            let (step, object) = match input {
                HookInput::Ironing(view) => (IRONING, view.object),
                input => (CONTOURING, contouring_input(input).object),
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
            (IRONING, 0, CAPABILITY),
            (CONTOURING, 0, CAPABILITY),
            (CONTOURING, 0, SECOND)
        ]
    );
    assert!(
        baseline == attached,
        "selected observers changed the print export"
    );
    retain_bytes("zaa-on-shared-with-ironing-unchanged", &attached);
}

#[tokio::test]
async fn contouring_rejects_an_edit_without_writing_gcode() {
    let mut hooks = PluginSliceSession::new(vec![capability(CAPABILITY, &[CONTOURING], |_| {
        HookEdit::ReplaceGCode(b"G90\n".to_vec())
    })]);
    let mut sink = Vec::new();
    let error = slice_project_plate_to_sink(
        sloped_roof(true, true),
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
            step: CONTOURING,
            error: PluginError::InvalidEdit(_),
            ..
        }
    ));
    assert!(sink.is_empty());
}
