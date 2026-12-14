# Subdivided outer walls (Rust and JavaScript samples)

This sample uses the public `Perimeters` hook to print each outer wall
above the first layer as two half-height passes on the same XY outline. On a
0.20 mm layer with nominal top Z, the lower pass prints at Z minus 0.10 mm,
then the full-height inner wall prints at Z, then the upper pass prints at Z.
The first layer and nominal layer markers stay unchanged. Both outer passes
use ordinary extrusion for a 0.10 mm bead, without flow multipliers.

Use this capability only with the [E2E's prism](tests/fixture/mod.rs): one
vertical 10 × 10 × 2 mm object and placement, one tool and region, two closed
Classic walls in a single collection per layer, ten fixed 0.20 mm layers,
aligned seams and inner-before-outer order. The caller supplies compatible
settings, including disabled vase mode and top-surface-only wall reduction.
The hook checks the projected wall layout but cannot determine those settings,
wall closure or verticality from the projection. This is not a general print
setting and plugin-on output makes no OrcaSlicer parity claim.

The [E2E](tests/e2e.rs) registers `capability()` in a `PluginSliceSession` and
passes it through `SlicerContext` to `slice_project_plate_processed`. The project
selects the capability through its `plugins` and `slicing_pipeline_plugin`
entries; those settings do not install the code. Without an attached session,
or with the capability registered but unselected, the sample does not change
the export bytes.

## JavaScript attachment

[`subdivided.js`](subdivided.js) applies the same edits to the same prism.
Use [`declaration.json`](declaration.json) with the fixture's existing
capability selection. For a one-shot CLI slice, pass
`--ares-js-plugin subdivided.js` and `--ares-plugin-declaration
declaration.json`, using the paths to these files. The CLI expects the pinned
`ares-gcode-js-runner.wasm` beside the executable. In the browser, pass the
source and declaration text as `jsGCodePlugin: { source, declarationJson }`
to `sliceProject`. See the
[JavaScript subdivided specification](../../docs/architecture/plugin-p4-js-subdivided-walls.md).
The JavaScript and Rust samples produce byte-identical exports on the
fixture.

## Run locally

With the repository Rust toolchain and `cargo-nextest`, run the checks from the
repository root:

```sh
manifest=plugins/subdivided-outer-walls/Cargo.toml
cargo fmt --manifest-path "$manifest" --check
cargo clippy --manifest-path "$manifest" --locked --all-targets -- -D warnings
cargo nextest run --manifest-path "$manifest" --locked
```

Set `ARES_SUBDIVIDED_TEST_ARTIFACTS` to an absolute directory to retain the
projects, complete exports and parsed walls. The sample is outside the root
Cargo workspace and release graph. See the
[stage 1 specification](../../docs/architecture/plugin-p3-subdivided-outer-walls.md).
