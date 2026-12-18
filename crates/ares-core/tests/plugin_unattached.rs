use crate::plugin_project;

use ares_core::{
    ConfigOverrides, DirectProjectSliceRequest, GenerationMetadata, SlicerContext,
    slice_project_plate, slice_project_plate_to_sink,
};

#[tokio::test]
async fn unattached_slice_ignores_plugin_keys_without_changing_gcode() {
    let project = plugin_project::cube_with_selection(true);
    let overrides = ConfigOverrides::default();
    let metadata = GenerationMetadata::default();
    let buffered = slice_project_plate(&project, metadata, None, &overrides, SlicerContext::new(0))
        .await
        .unwrap();
    assert!(!buffered.is_empty());

    let mut sink = Vec::new();
    let streamed = slice_project_plate_to_sink(
        project,
        DirectProjectSliceRequest {
            plate: None,
            overrides: &overrides,
            system_catalog: None,
        },
        metadata,
        SlicerContext::new(0),
        &mut sink,
    )
    .await
    .unwrap();
    assert_eq!(streamed.bytes_written, buffered.len());
    assert!(
        sink == buffered,
        "unattached output differs by export route"
    );

    // Run the same test before and after adding the hook seam and compare these bytes.
    if let Some(path) = std::env::var_os("ARES_UNATTACHED_PLUGIN_GCODE") {
        std::fs::write(path, &buffered).unwrap();
    }
}
