use std::{
    cell::Cell,
    io::{Cursor, Read as _, Write as _},
    path::PathBuf,
    rc::Rc,
};

use ares_core::{
    GenerationMetadata, SlicerContext,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const CONTOURING: SlicingPipelineStep = SlicingPipelineStep::Contouring;
const NAME: &str = "Test Contour Observer";
const UUID: &str = "58cb48b9-91b1-4e0a-b019-db3963eb4664";
const CAPABILITY: &str = "observe-contouring";

struct ObserveContour(Rc<Cell<usize>>);

impl SlicingPipelineHook for ObserveContour {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        assert!(
            !matches!(input, HookInput::Step(event) if event.step == CONTOURING),
            "contouring observer received only a step event, not contoured toolpaths"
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
        steps: vec![CONTOURING],
        hook: Box::new(ObserveContour(Rc::clone(calls))),
    }])
}

fn sloped_roof(zaa: bool, selected: bool) -> Vec<u8> {
    let cube = include_bytes!("../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
    let mut input = ZipArchive::new(Cursor::new(cube)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        match member.name() {
            "3D/Objects/cube10.stl_1.model" => {
                // Same slope as the sloped-roof Native parity control: rise 2 mm over 10 mm.
                let mut model = String::from_utf8(bytes).unwrap();
                for (x, y, z) in [(0, 0, 5), (0, 10, 5), (10, 0, 7), (10, 10, 7)] {
                    model = model.replace(
                        &format!(r#"<vertex x="{x}" y="{y}" z="2"/>"#),
                        &format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#),
                    );
                }
                bytes = model.into_bytes();
            }
            "Metadata/project_settings.config" => {
                let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
                let selection: &[_] = if selected { &[CAPABILITY] } else { &[] };
                settings["slicing_pipeline_plugin"] = json!(selection);
                settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
                settings["print_plugin_config_overrides"] = json!("[]");
                settings["zaa_enabled"] = json!(if zaa { "1" } else { "0" });
                settings["wall_generator"] = json!("classic");
                settings["brim_type"] = json!("no_brim");
                settings["enable_support"] = json!("0");
                settings["enable_arc_fitting"] = json!("0");
                bytes = serde_json::to_vec(&settings).unwrap();
            }
            _ => {}
        }
        output
            .start_file(member.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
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
    std::str::from_utf8(gcode).unwrap().lines().any(|line| {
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
    let mut hooks = session(&calls);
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
}

#[tokio::test]
async fn skipped_contouring_stage_does_not_notify_a_selected_observer() {
    let project = sloped_roof(false, true);
    let unattached = slice(&project, SlicerContext::new(0)).await;
    assert!(!has_nonplanar_extrusion(&unattached));
    retain_bytes("zaa-off-unattached", &unattached);

    let calls = Rc::new(Cell::new(0));
    let mut hooks = session(&calls);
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
}

#[tokio::test]
async fn empty_contouring_selection_preserves_export_bytes() {
    for (enabled, case) in [(true, "zaa-on-empty"), (false, "zaa-off-empty")] {
        let project = sloped_roof(enabled, false);
        let unattached = slice(&project, SlicerContext::new(0)).await;
        assert_eq!(has_nonplanar_extrusion(&unattached), enabled);
        let calls = Rc::new(Cell::new(0));
        let mut hooks = session(&calls);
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
