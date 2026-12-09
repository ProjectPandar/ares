# Observe ironing paths before simplification

## Source boundary

References are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/libslic3r/Print.cpp:3419–3423,3487–3496`, `Print::process`, dispatches `posIroning`
  for a print object after `ironing()` completes this pass, and before contouring. It does
  not dispatch for skipped or already-completed steps.
- `src/libslic3r/PrintObject.cpp:840–858`, `PrintObject::ironing()`, joins layer jobs before
  setting the step done. `src/libslic3r/Fill/Fill.cpp:1707–1714,1917–1925`,
  `Layer::make_ironing()`, appends region-owned `erIroning` collections with their generated
  order, path points, volumetric flow, bead width, and bead height.
- `src/slic3r/plugin/host/PluginHostSlicing.cpp:171–196,248–259` exposes path geometry and
  attributes read-only through the region's extrusion tree.

The [core seam specification](plugin-p1-core-seam.md#hook-placement-and-payloads)
identifies a read-only `Ironing` view after span generation and before local simplification.
[ARD-0112 decisions 1, 4, and 6](ard-0112-plugin-host.md#decisions) require one core
interface, deterministic selection order, and byte-identical inactive output. Its perimeter
extension does not authorize writes at `posIroning`; the proposed edits in the
[hook catalog](../plugin-system.md#slicing-steps) are outside this slice.

## Hook contract

Add `HookInput::Ironing` to `crates/ares-core/src/plugin.rs`. The input identifies one
recomputed print object and borrows the paths appended by its ironing step. It exposes
coordinate scale, nominal layer and region ownership, actual path points in the object-local
frame, ironing role, bead dimensions, and volume per length. Use the existing borrowed path
projection where possible. Preserve the generator's order and region assignment; do not
include ordinary infill, thin fill, walls, or support, even when generated on the same layer.

Invoke the hook serially in stable print-object order after the relevant layer jobs have joined,
and in configured capability order for each object. Placed copies of the same print object do
not get separate callbacks. A selected hook on a completed step receives an empty view if
there are no ironing paths; an unselected hook or a skipped step does not run. If `Infill` and
`Ironing` are both selected, all `Infill` callbacks precede `Ironing` callbacks.
`HookEdit::Unchanged` is the only accepted result. Any other edit, callback error, or
cancellation aborts the slice before G-code is published.

## Rust destination and inactive path

The existing `crates/ares-core/src/project_slice/fill_entities/finish.rs::layer` calls
`ironing::append_spans` and then `simplify::apply`. `fill_entities/ironing/spans.rs::append_spans`
appends to `LayerFillEntities.collections` and records region ownership in `collection_ranges`.
These structures represent the upstream layer-region extrusion collections. The generic
`Ironing` step event in `project_slice.rs::slice_plate_to_sink` is after both operations.
Replace it with a typed dispatch within `fill_entities.rs::prepare` at the completion of the
selected object's ironing work, before simplification and contouring. Use the appended
collection ranges to distinguish ironing from earlier fill; do not reconstruct geometry or
ownership from export text.

- With neither observer selected, retain the fused per-layer fill, ironing, and simplification
  path. In particular, a missing attachment or an empty selection does not split production.
- With only `Infill` selected, preserve its existing pre-ironing checkpoint and finish path.
- When `Ironing` is selected, reuse the joined fill result, dispatch `Infill` if selected,
  and use the existing ironing producer. After the ironing workers join, expose the new
  collection ranges, then run the existing simplification and downstream stages.

Check selection before tracking appended ranges or constructing a hook view. Do not walk or
copy geometry for an inactive hook. Normal fill scheduling, including the existing serial
Lightning and random-angle paths, stays unchanged. This slice does not change the ironing
algorithm, add a second generator, grant writes, add a hosted ABI, or retain checkpoints.

## Verification

- Commit a public-API runtime witness separately from implementation. Run
  `cargo test --no-run` and all-targets Clippy on the exact staged tree before each test
  commit. Execute the committed witness on the original dispatch: it must fail because
  the selected observer receives a generic `Ironing` event, not because the test fails
  to compile against a missing variant.
- Use an ironing-enabled project to verify region-owned, nonempty ironing paths, geometry
  and bead facts, absence of ordinary fill in the ironing view, and retained ironing in
  export. Exercise an empty recomputed ironing step, `Infill` before `Ironing`, shared
  placements and configured capability order. A mismatched edit must fail with no bytes
  written to the sink.
- Compare complete G-code bytes against the base with fixed generation metadata: a project
  naming plugins without an attachment, an attached empty selection, either observer alone
  returning `Unchanged`, and both observers returning `Unchanged`. Cover ironing enabled
  with ordinary fill and an existing serial fill pattern. Retain generated bytes and hashes
  outside the repository.
- Run plugin integration tests and strict official and seeded Native fill/ironing controls.
  If the shared `fill_entities` finish path changes, also run paired broad non-belt
  fill/solid/ironing checks on base and tip in each lane. Require identical selected case
  names and no pass-to-fail transition, with canonical flags, pinned resources, and fresh
  enum directories per run. Run formatting, both workspace Clippy modes, and the WASM
  target check. Active plugin output makes no OrcaSlicer parity claim.
