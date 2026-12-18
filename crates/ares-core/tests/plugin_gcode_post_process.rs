use crate::plugin_project;

use std::{cell::Cell, rc::Rc};

use ares_core::{
    CancelToken, ConfigOverrides, DirectProjectSliceRequest, GCodeSink, GenerationMetadata,
    ProcessedGCode, SliceError, SlicerContext, ThumbnailData,
    gcode_processor::EMoveType,
    plugin::{
        CapabilityReference, HookEdit, HookInput, PluginCapability, PluginError, PluginOptions,
        PluginSliceSession, SlicingPipelineHook, SlicingPipelineStep,
    },
    slice_project_plate_processed, slice_project_plate_processed_to_sink,
    slice_project_plate_to_sink, slice_project_plate_with_archive,
};
use serde_json::json;

const STEP: SlicingPipelineStep = SlicingPipelineStep::GCodePostProcess;
const SECOND: &str = "finish-export";
const FIRST_EDIT: &[u8] = b"; first edit\r\n";
const ADDED_MOVE: &str = "G1 X11 Y13 Z2.5 F600";
const LAST_EDIT: &[u8] = b"G90\r\nG1 X11 Y13 Z2.5 F600\r\nG4 S40";

struct FinalHook<F>(F);

impl<F: FnMut(&[u8]) -> Result<HookEdit, PluginError>> SlicingPipelineHook for FinalHook<F> {
    fn run(&mut self, input: HookInput<'_>, _: &PluginOptions) -> Result<HookEdit, PluginError> {
        let HookInput::GCodePostProcess(bytes) = input else {
            panic!("expected only the declared final-byte hook");
        };
        (self.0)(bytes)
    }
}

fn registered(
    name: &str,
    hook: impl FnMut(&[u8]) -> Result<HookEdit, PluginError> + 'static,
) -> PluginCapability {
    PluginCapability {
        reference: CapabilityReference {
            name: plugin_project::NAME.to_owned(),
            uuid: plugin_project::UUID.to_owned(),
            capability: name.to_owned(),
        },
        version: String::new(),
        options: vec![],
        steps: vec![STEP],
        hook: Box::new(FinalHook(hook)),
    }
}

fn two_selected_hooks() -> Vec<u8> {
    let (name, uuid, first) = (
        plugin_project::NAME,
        plugin_project::UUID,
        plugin_project::CAPABILITY,
    );
    plugin_project::cube_with_settings(|settings| {
        settings["thumbnails"] = json!("4x4/PNG");
        settings["slicing_pipeline_plugin"] = json!([first, SECOND]);
        settings["plugins"] = json!([
            format!("{name};{uuid};{first}"),
            format!("{name};{uuid};{SECOND}")
        ]);
    })
}

fn context_with_thumbnail<'a>() -> SlicerContext<'a> {
    let image = ThumbnailData::new(4, 4, [0, 120, 0, 255].repeat(16)).unwrap();
    SlicerContext::new(0).with_thumbnail_images(vec![image])
}

async fn processed(project: &[u8], context: SlicerContext<'_>) -> ProcessedGCode {
    slice_project_plate_processed(
        project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
    .unwrap()
}

fn first_edit(bytes: &[u8]) -> Result<HookEdit, PluginError> {
    Ok(HookEdit::ReplaceGCode([FIRST_EDIT, bytes].concat()))
}

#[tokio::test]
async fn unchanged_final_hook_keeps_bytes_and_slice_attributed_viewer_data() {
    let project = plugin_project::cube_with_selection(true);
    let baseline = processed(&project, SlicerContext::new(0)).await;
    assert!(!baseline.result.object_masses.is_empty());

    let called = Rc::new(Cell::new(false));
    let mut session = PluginSliceSession::new(vec![registered(plugin_project::CAPABILITY, {
        let called = Rc::clone(&called);
        move |_| {
            called.set(true);
            Ok(HookEdit::Unchanged)
        }
    })]);
    let output = processed(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;

    assert!(called.get());
    assert!(
        output.gcode == baseline.gcode,
        "unchanged hook altered export bytes"
    );
    assert!(
        output.result == baseline.result,
        "unchanged hook lost original viewer data"
    );
    assert_eq!(output.print_statistics, baseline.print_statistics);
}

#[tokio::test]
async fn final_hooks_publish_exact_bytes_and_reanalyze_moves_and_time() {
    let project = two_selected_hooks();
    let baseline = processed(&project, context_with_thumbnail()).await;
    let text = std::str::from_utf8(&baseline.gcode).unwrap();
    for marker in [
        "M73 P0 R",
        "; estimated printing time (normal mode) = ",
        "; thumbnail begin 4x4 ",
        "; CONFIG_BLOCK_START",
    ] {
        assert!(text.contains(marker), "fixture does not emit {marker}");
    }
    assert!(baseline.gcode.ends_with(b"\n"));
    let expected = [FIRST_EDIT, &baseline.gcode, LAST_EDIT].concat();

    // Register in the opposite order to the selection in the 3MF.
    let mut session = PluginSliceSession::new(vec![
        registered(SECOND, |bytes| {
            assert!(
                bytes.starts_with(FIRST_EDIT),
                "the first edit must be visible"
            );
            Ok(HookEdit::ReplaceGCode([bytes, LAST_EDIT].concat()))
        }),
        registered(plugin_project::CAPABILITY, first_edit),
    ]);
    let output = processed(
        &project,
        context_with_thumbnail().with_plugin_session(&mut session),
    )
    .await;
    assert!(
        output.gcode == expected,
        "published bytes differ from the replacement"
    );
    let line = std::str::from_utf8(&output.gcode)
        .unwrap()
        .lines()
        .position(|line| line == ADDED_MOVE)
        .unwrap()
        + 1;
    assert!(
        output.result.moves.iter().any(|vertex| {
            !vertex.internal_only
                && vertex.move_type == EMoveType::Travel
                && [11.0, 13.0, 2.5]
                    .iter()
                    .zip(vertex.position)
                    .all(|(target, value)| (target - value).abs() < 0.001)
                && vertex.gcode_id as usize == line
        }),
        "viewer did not locate the new move on its edited line"
    );
    assert!(
        output.result.print_statistics.normal_time
            >= baseline.result.print_statistics.normal_time + 39.9
    );
    assert!(output.result.object_masses.is_empty());

    let mut sink = Vec::new();
    let streamed = slice_project_plate_processed_to_sink(
        &project,
        DirectProjectSliceRequest {
            plate: None,
            overrides: &ConfigOverrides::default(),
            system_catalog: None,
        },
        GenerationMetadata::default(),
        context_with_thumbnail().with_plugin_session(&mut session),
        &mut sink,
    )
    .await
    .unwrap();
    assert!(
        sink == expected,
        "streamed bytes differ from the replacement"
    );
    assert_eq!(streamed.bytes_written, expected.len());
    assert!(
        streamed.result == output.result,
        "viewer data differs by output route"
    );
    assert_eq!(streamed.print_statistics, output.print_statistics);
}

#[derive(Default)]
struct SinkProbe(bool);

impl GCodeSink for SinkProbe {
    fn write_chunk(&mut self, _: &[u8]) -> Result<(), SliceError> {
        self.0 = true;
        Ok(())
    }

    fn flush(&mut self) -> Result<(), SliceError> {
        self.0 = true;
        Ok(())
    }

    fn reserve_hint(&mut self, _: usize) {
        self.0 = true;
    }
}

async fn rejected_output(
    cancel: CancelToken,
    second_hook: impl FnMut(&[u8]) -> Result<HookEdit, PluginError> + 'static,
) -> SliceError {
    let project = two_selected_hooks();
    let mut session = PluginSliceSession::new(vec![
        registered(plugin_project::CAPABILITY, first_edit),
        registered(SECOND, second_hook),
    ]);
    let mut sink = SinkProbe::default();
    let error = slice_project_plate_to_sink(
        project,
        DirectProjectSliceRequest {
            plate: None,
            overrides: &ConfigOverrides::default(),
            system_catalog: None,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0)
            .with_cancel_token(cancel)
            .with_plugin_session(&mut session),
        &mut sink,
    )
    .await
    .unwrap_err();
    assert!(
        !sink.0,
        "failed final hook started publishing to the caller"
    );
    error
}

#[tokio::test]
async fn invalid_final_replacement_does_not_publish_earlier_edits() {
    let error = rejected_output(CancelToken::new(), |bytes| {
        assert!(bytes.starts_with(FIRST_EDIT));
        Ok(HookEdit::ReplaceGCode(vec![0xff]))
    })
    .await;
    assert!(matches!(error, SliceError::Plugin {
        capability, step: STEP, error: PluginError::InvalidEdit(_),
    } if capability == SECOND));
}

#[tokio::test]
async fn cancellation_in_a_final_hook_does_not_publish_earlier_edits() {
    let cancel = CancelToken::new();
    let error = rejected_output(cancel.clone(), move |bytes| {
        assert!(bytes.starts_with(FIRST_EDIT));
        cancel.cancel();
        Ok(HookEdit::Unchanged)
    })
    .await;
    assert_eq!(error, SliceError::Canceled);
}

#[tokio::test]
async fn sliced_3mf_rejects_a_selected_final_hook_without_calling_it() {
    let project = plugin_project::cube_with_selection(true);
    let metadata = GenerationMetadata::default();
    let overrides = ConfigOverrides::default();
    let baseline = slice_project_plate_with_archive(
        &project,
        metadata,
        None,
        &overrides,
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    assert!(baseline.archive.is_some());

    let mut session = PluginSliceSession::new(vec![registered(plugin_project::CAPABILITY, |_| {
        panic!("sliced-3MF export must not invoke the final hook");
    })]);
    let error = slice_project_plate_with_archive(
        project,
        metadata,
        None,
        &overrides,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await
    .unwrap_err();
    assert!(
        matches!(error, SliceError::UnsupportedProjectFeature(feature) if feature.contains("GCodePostProcess"))
    );
}
