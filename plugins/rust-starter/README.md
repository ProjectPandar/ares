# Rust plugin starter

The starter appends one comment to a plate's final G-code. The print-scoped
integer option `tag` supplies the number. Its default is 1 and its allowed
values are 1 through 9. The [source](src/lib.rs) declares the option, retrieves
its resolved value in the callback and returns the edited bytes.

## Select the capability

Set these fields in the 3MF's `Metadata/project_settings.config`. The optional
override is a JSON array stored as a string. Use `"[]"` to keep the default.
The UUID, capability and version in the override match the Rust declaration.

```json
{
  "plugins": ["Ares Rust Starter;25d3a2e0-84b9-4f9e-b447-dc3602adeec1;ares-rust-starter"],
  "slicing_pipeline_plugin": ["ares-rust-starter"],
  "print_plugin_config_overrides": "[{\"plugin_key\":\"25d3a2e0-84b9-4f9e-b447-dc3602adeec1\",\"capability\":\"ares-rust-starter\",\"capability_type\":\"slicing-pipeline\",\"plugin_version\":\"0.0.0\",\"cap_config\":{\"tag\":7}}]"
}
```

## Attach it in a Rust caller

Add the starter and `ares-core` as path dependencies. Register the capability
and pass the session in your slice call. The [end-to-end test](tests/e2e.rs)
uses this attachment and checks the export with and without selection.

```rust
use ares_core::{
    ConfigOverrides, GenerationMetadata, SliceError, SlicerContext,
    plugin::PluginSliceSession, slice_project_plate_processed,
};

async fn export(project: &[u8]) -> Result<Vec<u8>, SliceError> {
    let mut session = PluginSliceSession::new(vec![ares_plugin_rust_starter::capability()]);
    let result = slice_project_plate_processed(
        project,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0).with_plugin_session(&mut session),
    )
    .await?;
    Ok(result.gcode)
}
```

The override above produces `; ares-rust-starter tag=7` on the final line.
Keep the capability registered and set `slicing_pipeline_plugin` to `[]` to
slice with the ordinary export path. To write your own hook, edit the
capability reference, declared options and callback in the starter source
and match the project fields to the declaration.

## Run the example tests

From the repository root, using the pinned Rust toolchain and `cargo-nextest`,
run the same package checks as the Linux Tier 1 job.

```sh
manifest=plugins/rust-starter/Cargo.toml
cargo fmt --manifest-path "$manifest" --check
cargo clippy --manifest-path "$manifest" --locked --all-targets -- -D warnings
cargo nextest run --manifest-path "$manifest" --locked
```

Set `ARES_RUST_STARTER_TEST_ARTIFACTS` to an absolute directory to keep the
input projects and complete G-code exports from the tests.

For structured perimeter edits, see [staggered perimeters](../staggered-perimeters/README.md)
and [subdivided outer walls](../subdivided-outer-walls/README.md).
For JavaScript's final G-code hook, see the [CLI and Worker attachment guide](../../docs/architecture/plugin-js-meta.md).
