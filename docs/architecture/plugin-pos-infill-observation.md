# Observe generated infill before ironing

## Source boundary

References are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/libslic3r/Print.cpp:3419–3423,3466–3496`, `Print::process`, invokes `posInfill`
  after an object's infill step completes in this pass, before the separate ironing pass.
  It does not invoke the hook for a skipped or already-completed object step.
- `src/libslic3r/PrintObject.cpp:813–857`, `PrintObject::infill()` and `ironing()`, joins
  layer workers before completing each step. `src/libslic3r/Fill/Fill.cpp:1353–1365,1520–1543`,
  `Layer::make_fills()`, populates the region's fills and appends its thin-fill entries.
- `src/slic3r/plugin/host/PluginHostSlicing.cpp:171–196,248–259` exposes the `LayerRegion::fills`
  extrusion tree read-only, including path vertices and bead dimensions.

[The core seam specification](plugin-p1-core-seam.md#hook-placement-and-payloads) defines
`Infill` as a read-only projection. This slice implements that contract under ARD-0112
[decisions 1, 4 and 6](ard-0112-plugin-host.md#decisions): one core interface, deterministic
selection order, and unchanged output without plugins. Decision 7 covers perimeter edits
only; writable infill discussed in the [hook catalog](../plugin-system.md#slicing-steps)
is not part of this slice.

## Public hook and firing order

Add a read-only `HookInput::Infill` variant in `crates/ares-core/src/plugin.rs`. It borrows
one completed print object's fill result for the duration of the callback. The projection
identifies the print object, coordinate scale, nominal layers and owning regions, and exposes
their ordinary and thin fill toolpaths. The paths provide points, role and bead dimensions
with volume per length where defined. Variable-width attributes remain variable; the view
does not synthesize a constant cross-section. The points are in the same object-local
coordinate frame as the other core geometry hooks. No wall, ironing, or support paths are
included. No private prepared record is exposed.

Dispatch once per recomputed print object, not once per placement, after its fill workers
have joined. Invoke selected capabilities serially in configured selection order and visit
objects in stable order. Complete the infill callbacks before the ironing pass. Keep
`Ironing` as the existing step event after ironing completes; do not add a second `Infill`
event. An unselected or undeclared `Infill` hook does not run. `HookEdit::Unchanged` is the
only accepted result; any other edit is invalid for this input. Callback failure, invalid
edit or cancellation stops the slice without publishing G-code.

## Rust destination and inactive path

- `crates/ares-core/src/project_slice/fill_entities/generate.rs`,
  `generate_layer_with_active`, currently fills `LayerFillEntities.collections` and its
  region ranges, then calls `ironing::append_spans` and local simplification in the same
  layer call. `fill_entities.rs::prepare` joins those results and transfers the separately
  stored thin fills from the retained perimeter records. `LayerFillEntities` and those
  records are the existing representation of the upstream layer-region fill result.
- At `crates/ares-core/src/project_slice.rs::slice_plate_to_sink`, replace the generic
  post-generation `Infill` event with a fill-only checkpoint in `fill_entities.rs::prepare`
  for the selected hook. The selected path joins the fill work before dispatch and then
  runs the same ironing and simplification code. Project both the normal collections and
  the relevant thin-fill records without moving, regenerating or reclassifying either to
  serve the hook. Keep the Lightning and random-angle fill scheduling rules intact.
- Preserve the fused per-layer production path when `Infill` is not selected, including
  when no session is attached or the selection is empty. The step guard runs before any
  hook view is built; the inactive path does not walk or copy fill geometry for a hook.
  The downstream result, contouring and export stay on the existing path. A selected hook
  returning `Unchanged` also leaves the output bytes unchanged.

The new boundary does not add a second fill generator, mutable infill operations, a typed
`Ironing` hook, a hosted WASM/JS ABI, or cached checkpoint retention and hot reload.

## Verification

- Start with a separate public-API end-to-end test commit. Compile the exact test tree with
  `cargo test --no-run` and check it with Clippy before each test commit. Execute the first
  witness against the event-only implementation: the slice must reach the callback and
  fail at runtime because `posInfill` still supplies a generic step event. Merely failing
  to compile against the old API does not demonstrate the missing behavior.
- Use a synthetic project with ordinary infill and enabled ironing. The selected observer
  sees generated infill geometry and bead facts by object, layer and region, with no
  ironing paths; the export still contains ironing. Use a thin-fill case to verify region
  ownership and retained variable-width data. Exercise multiple print objects and a shared
  placement to confirm callback cardinality, configured capability order and the split
  between infill and ironing. A mismatched edit must fail before any bytes reach the sink.
- Compare full Ares G-code bytes with fixed generation metadata before and after the
  change. Include a project naming plugins without attachment, an empty selection with an
  attached session, and a selected observer returning `Unchanged`. Cover both ironing
  and a serial fill case (Lightning or a random-angle template). Retain the byte comparison
  and hashes from generated outputs, not committed output fixtures.
- Run the existing focused infill and ironing parity controls against the pinned Native CLI
  in official and seeded modes, with the canonical reference flags and no skipped required
  Native comparisons. Run the plugin integration tests, workspace formatting and Clippy,
  and the `wasm32-unknown-unknown` check for `ares-core` and `ares-wasm`. Active plugin
  output makes no OrcaSlicer parity claim.
