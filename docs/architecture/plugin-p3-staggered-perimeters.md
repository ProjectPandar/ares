# P3: Bounded Rust staggered-perimeters sample

This is the first Rust sample in the [P3 milestone](../plugin-system.md#status). It
follows [ARD-0112 decisions 1, 2, 6 and 7](ard-0112-plugin-host.md#decisions):
implement the public Rust hook, attach it explicitly, reuse typed perimeter edits,
and leave unattached output untouched. Plugin output makes no OrcaSlicer parity claim.

## Source and destination

The sample consumes the existing [P2 perimeter extension](plugin-p2-pos-perimeters.md).
In the pinned OrcaSlicer v2.5.0 source (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Print.cpp:3419–3451` fires `posPerimeters` after
`PrintObject::make_perimeters()`. Ares exposes that boundary through
`crates/ares-core/src/plugin.rs` and `project_slice/perimeter_plugin.rs`. The latter
projects one object's materialized perimeter paths and validates edits within their
existing collections. This sample adds a consumer in `plugins/staggered-perimeters/`,
not another generator or producer checkpoint. Nothing in core is replaced or extended.

The design reference is the unmerged alpha [OrcaSlicer PR 8181](https://github.com/OrcaSlicer/OrcaSlicer/pull/8181)
at `f3b0c40d703c2ba2f8df77c0e3df41c2b1eeaebd`. It is not an upstream parity source.
In that revision, `PerimeterGenerator.cpp`'s `traverse_extrusions` sets offsets and
flow multipliers on odd Arachne insets, `PerimeterGenerator::process_arachne` puts
odd after even, and `GCode.cpp`'s `GCode::_extrude` consumes the per-path Z and flow.
`traverse_extrusions` leaves the penultimate layer's odd walls at nominal Z while
reducing their flow. The sample uses these rules only for its controlled input and
preserves source order within each parity group. It does not port the PR's
configuration, GUI, generator, comparator, or writer changes.

## Attachment and eligibility

An opt-in example constructs the synthetic project and its known layer plan, selects
the sample capability in `slicing_pipeline_plugin` with the matching `plugins`
reference, and explicitly registers that Rust `PluginCapability` in a
`PluginSliceSession`. It passes the session through `SlicerContext` to
`slice_project_plate_processed`. The capability declares only
`SlicingPipelineStep::Perimeters` and edits only `HookInput::Perimeters` via
`HookEdit::ReplacePerimeters`. Opening the project or selecting the name alone
cannot attach code.

The example supports only its single vertical prism, one object and placement, one
region, and a single Arachne wall collection per nominal layer. Use equal first and
subsequent heights, a fixed schedule of at least five layers, and at least three
closed planar walls with known inset provenance. Disable adaptive layers,
single-wall reductions, overhang/bridge wall treatment, support/raft, spiral vase,
and contouring. The fixture's settings, geometry and declared plan supply
eligibility. This is not a plugin to attach to arbitrary projects.

The callback verifies that observed layer IDs, nominal path Z and indexed wall
entries agree with the declared fixture before requesting edits. `order` denotes
an entity's position **within** its existing collection; several paths of one
entity may share that position. Apply Z and flow changes to each affected path and
request a reorder at most once per entity. The single-collection precondition is
necessary: the public input cannot prove collection identity or generator family
for general projects. Do not infer top or penultimate layer from the largest path
layer ID, infer nominal height from bead height, or invent an inset for a path
without provenance. If the fixture cannot establish those facts or its expected
paths do not match the callback, fail instead of silently editing another shape.
If correctness requires a core change, stop and report the missing behavior.

## Edits

Let `h` be the declared layer height. Even insets keep their physical Z and flow.
In each collection, emit even walls before odd walls, preserving each group's
original relative order. Odd walls keep their XY geometry, bead height, role and
nominal layer; only their physical Z and boundary flow change:

| Nominal layer (one-based) | Odd wall physical Z | Odd wall flow relative to the unedited wall |
| --- | --- | --- |
| Second | nominal Z + `h / 2` | ×1.5 |
| Penultimate | nominal Z | ×0.5 |
| All others | nominal Z + `h / 2` | ×1 |

For five 0.20 mm layers, nominal markers and even walls remain at 0.20, 0.40,
0.60, 0.80 and 1.00 mm. Odd-wall extrusion occurs at 0.30, 0.50, 0.70, 0.80
and 1.10 mm in those same five groups. Do not duplicate paths, alter fill
boundaries, add slice planes, or insert or rewrite G-code text.

## Failing-first acceptance

- Freeze a tests-only public-API E2E witness before sample implementation. Generate
  the fixture from checked-in source and fixed settings and use deterministic
  generation metadata. Its unedited wall order must distinguish the expected
  reorder, and it must contain both boundary-flow layers and an ordinary interior
  layer. Establish that the public callback fires; then use the existing
  `Unchanged` response in the red leg so the verifier fails on un-staggered
  **emitted walls**, not on a missing module, invalid fixture, or failed slice.
  Commit the tests-only witness and verify the committed failure. The eventual
  sample supplies its capability to the same fixture and output verifier.
- Parse emitted wall moves by nominal layer, tracking modal Z and actual positive
  XY extrusion. Identify even and odd walls by the fixture's distinct nested XY
  outlines, not by the edit list or extrusion Z alone. Check even and odd Z,
  stable even-before-odd order, and odd extrusion per distance relative to the
  matched unedited wall at ×1.5, ×0.5 and ×1, allowing for G-code rounding.
  Require the same complete sequence of nominal layer markers in both exports.
  Distinguish the penultimate Z exception by its flow and order.
- Keep a passing no-plugin control that exports the identical input without an
  attached session at pinned main and at the candidate. Compare complete G-code
  bytes with the same generation metadata. Retain fixture bytes, effective
  settings, invocation, complete exports and hashes, and a parsed wall/layer
  summary. On the implemented sample, also compare selected bytes at CPU1 and
  CPU4. Selected-output assertions test sample behavior, not OrcaSlicer parity.

## Build and distribution boundary

Keep the sample and its opt-in test targets in a standalone source-only Cargo
package under `plugins/`, outside the root workspace. It may depend on the public
`ares-core` crate; no root package may depend on it. Leave the root manifest,
lockfile, Cargo/WASM build graph, CI release manifests, Pages inputs, and CLI
packaging unchanged. Do not publish the sample with CLI or Pages artifacts. Run
the sample checks explicitly; ordinary workspace/WASM checks and packaging must
not select its targets. Retain workspace/WASM static checks and compare package
and artifact selection against the pinned base. CI remains the full parity gate
for unmodified, plugin-free export.

The Linux Tier 1 CI leg gates the standalone package on formatting, all-target
Clippy with warnings denied, and the nextest E2E suite. Do not add sample checks
to the macOS or Windows legs or to release or Pages builds. Document these same
commands for local runs from the repository root:

```sh
manifest=plugins/staggered-perimeters/Cargo.toml
cargo fmt --manifest-path "$manifest" --check
cargo clippy --manifest-path "$manifest" --locked --all-targets -- -D warnings
cargo nextest run --manifest-path "$manifest" --locked
```

Deferred: SDK, JavaScript and hosted structured ABI, subdivision, arbitrary or
multiple objects, slopes, adaptive heights, preview changes, and project
embedding. This sample does not change any other hook or layer-emission code.
