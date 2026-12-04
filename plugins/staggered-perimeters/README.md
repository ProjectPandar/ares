# Staggered perimeters (Rust and JavaScript samples)

This sample implements the public Rust `Perimeters` hook. It moves the odd
wall after both even walls, raises it by half a layer except on the penultimate
layer, and adjusts emitted flow on the second (×1.5) and penultimate (×0.5)
layers. The nominal layers do not change. Raising a planar wall does not
change its extrusion volume unless the sample sets a flow multiplier.

Use this capability only with the E2E's vertical 10-by-10-by-1 mm prism: one
object and placement, one Arachne collection of three planar walls per layer,
and five 0.20 mm layers including the first. The caller supplies that geometry
and those settings; the hook cannot infer general eligibility from its input.
This is not a generic print setting or a parity implementation of the unmerged
alpha OrcaSlicer PR 8181.

The [E2E](tests/e2e.rs) generates the project with the matching `plugins` and
`slicing_pipeline_plugin` entries, explicitly registers `capability()` in a
`PluginSliceSession`, and passes that session via `SlicerContext` to
`slice_project_plate_processed`. Selecting the name in a project does not
install the capability. With the registration but no selection, the complete
G-code bytes match the export without a session.

## JavaScript attachment

[`staggered.js`](staggered.js) applies the same edits to the same prism. Use
[`declaration.json`](declaration.json) with the fixture's existing capability
selection. For a one-shot CLI slice, pass `--ares-js-plugin staggered.js`
and `--ares-plugin-declaration declaration.json`, using the paths to these
files. The CLI expects the pinned `ares-gcode-js-runner.wasm` beside the
executable. In the browser, pass the source and declaration text as
`jsGCodePlugin: { source, declarationJson }` to `sliceProject`. See the
[JavaScript perimeter contract](../../docs/architecture/plugin-p4-js-perimeters.md).

## Run locally

With the repository Rust toolchain and `cargo-nextest`, run the same commands
as the Linux Tier 1 non-parity job from the repository root:

```sh
manifest=plugins/staggered-perimeters/Cargo.toml
cargo fmt --manifest-path "$manifest" --check
cargo clippy --manifest-path "$manifest" --locked --all-targets -- -D warnings
cargo nextest run --manifest-path "$manifest" --locked
```

Set `ARES_STAGGERED_TEST_ARTIFACTS` to an absolute directory before the nextest
command to keep the generated projects, complete exports and parsed wall/layer
summary. The sample is outside the root Cargo workspace and is not shipped with
the CLI or Pages. See the [P3 specification](../../docs/architecture/plugin-p3-staggered-perimeters.md).
