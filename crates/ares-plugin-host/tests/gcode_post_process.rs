#![cfg(not(target_arch = "wasm32"))]

mod project;

use ares_core::{
    ConfigOverrides, DirectProjectSliceRequest, GenerationMetadata, SliceError, SlicerContext,
    plugin::{PluginError, PluginSliceSession, SlicingPipelineStep},
    slice_project_plate, slice_project_plate_to_sink,
};
use ares_plugin_host::load_gcode_plugin;

const APPEND: &str = include_str!("fixtures/append_scoped_comment.wat");
const LOOP: &str = "(loop $forever (br $forever)) unreachable";

#[tokio::test]
async fn wasm_plugin_appends_comment_from_resolved_scoped_options() {
    let project = project::cube();
    let mut session = load_session(APPEND);
    let baseline = slice(&project, SlicerContext::new(0)).await;
    let actual = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    let expected = [baseline.as_slice(), b"\n; scoped options received\n"].concat();
    assert!(actual == expected, "unexpected replacement G-code");
}

#[tokio::test]
async fn a_guest_trap_leaves_the_export_sink_untouched() {
    assert_slice_error(
        &guest("i32.const 1024", "unreachable"),
        "WASM plugin trapped",
    )
    .await;
}

#[tokio::test]
async fn a_looping_guest_exhausts_fuel_without_publishing_gcode() {
    assert_slice_error(&guest("i32.const 1024", LOOP), "WASM plugin fuel exhausted").await;
}

#[tokio::test]
async fn a_looping_allocator_exhausts_fuel_without_publishing_gcode() {
    assert_slice_error(&guest(LOOP, "i64.const -1"), "WASM plugin fuel exhausted").await;
}

#[tokio::test]
async fn an_out_of_bounds_replacement_leaves_the_export_sink_untouched() {
    assert_slice_error(
        &guest("i32.const 1024", "i64.const 0xffffffff00000001"),
        "WASM plugin replacement range is out of bounds",
    )
    .await;
}

#[tokio::test]
async fn guest_memory_cannot_grow_beyond_the_host_limit() {
    let wasm = guest(
        "i32.const 1025 memory.grow i32.const -1 i32.ne if unreachable end i32.const 1024",
        "i64.const -1",
    );
    let mut session = load_session(&wasm);
    let project = project::cube();
    let baseline = slice(&project, SlicerContext::new(0)).await;
    let actual = slice(
        &project,
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await;
    assert!(
        actual == baseline,
        "guest should return the unchanged export"
    );
}

#[test]
fn guest_imports_and_start_functions_are_rejected_at_load() {
    let plain = guest("i32.const 1024", "i64.const -1");
    for forbidden in [
        r#" (import "external" "clock" (func))"#,
        " (func $start unreachable) (start $start)",
    ] {
        let wat = format!(
            "(module{forbidden}{}",
            plain.strip_prefix("(module").unwrap()
        );
        let wasm = wat::parse_str(wat).unwrap();
        assert!(load_gcode_plugin(&wasm, project::declaration()).is_err());
    }
}

fn guest(alloc: &str, hook: &str) -> String {
    format!(
        r#"(module
            (memory (export "memory") 16)
            (func (export "ares_alloc_v1") (param i32) (result i32) {alloc})
            (func (export "ares_gcode_post_process_v1") (param i32 i32 i32 i32) (result i64) {hook}))"#,
    )
}

fn load_session(wat: &str) -> PluginSliceSession {
    let wasm = wat::parse_str(wat).unwrap();
    PluginSliceSession::new(vec![
        load_gcode_plugin(&wasm, project::declaration()).unwrap(),
    ])
}

async fn slice(project: &[u8], context: SlicerContext<'_>) -> Vec<u8> {
    slice_project_plate(
        project,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
    .unwrap()
}

async fn assert_slice_error(wat: &str, message: &str) {
    let mut session = load_session(wat);
    let mut sink = Vec::new();
    let result = slice_project_plate_to_sink(
        project::cube(),
        DirectProjectSliceRequest {
            plate: None,
            overrides: &ConfigOverrides::default(),
            system_catalog: None,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0).with_plugin_session(&mut session),
        &mut sink,
    )
    .await;
    assert!(matches!(
        result,
        Err(SliceError::Plugin {
            capability,
            step: SlicingPipelineStep::GCodePostProcess,
            error: PluginError::Execution(reason),
        }) if capability == project::CAPABILITY && reason == message
    ));
    assert!(sink.is_empty());
}
