# Ordered X/Y transforms for unsliced STL export

## Upstream boundary

This slice ports the Native CLI transform-order boundary from OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`src/OrcaSlicer.cpp:8203–8206` parses CLI options into `opt_order`. The loop at
`:8221–8227` copies recognized transform keys to `m_transforms` in argv order.
The loop at `:4909–4910` processes that sequence. It applies `rotate`, `rotate_x`,
and `rotate_y` at `:5069–5084`, and applies `scale` at `:5142–5152`.

The Rust destination is the existing `ares-cli` route admission in
`crates/ares-cli/src/args/saved_transform.rs`. The existing imported-STL transform
seam already applies `CliSavedProjectTransform` values in sequence through
`ImportedStl::apply_cli_transform`.

## Included behavior

- Admit lone `--rotate-x` and lone `--rotate-y` on the unsliced single-STL
  `--export-3mf` route with loaded machine, process, and filament presets.
- Admit ordered sequences containing `--rotate-x`, `--rotate-y`, `--rotate`, and
  `--scale` on that same route.
- Preserve the parsed argv order and the existing route restrictions for arrange,
  grounding, unit conversion, refresh, multiple inputs, and sliced export.
- Preserve the existing single-flag diagnostics on routes that do not support the
  requested transform.
- Keep the Native-first whole-member and normalized-report parity comparisons.

## Deferred behavior

This slice does not change saved-project transforms, direct sliced STL routing,
arrangement, grounding, ensure-on-bed behavior, auto orientation, or transform
math. It does not add new transform types or alter repeated-key parsing. It does
not widen any route outside the unsliced single-STL export shape.

## Verification

The focused parity tests run Native before Ares in official and seeded lanes. They
cover omitted and lone Z rotation controls, lone X and Y rotation, X combined with
Z rotation in both orders, and X combined with scale in both orders. The controls
must retain complete normalized 3MF member and report equality. The transform cases
must produce Native pose changes and matching Ares output after implementation.
