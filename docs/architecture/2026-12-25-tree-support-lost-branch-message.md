# Tree support: the lost-branch message on stdout

## OrcaSlicer boundary

`src/libslic3r/Support/TreeSupport3D.cpp`, `increase_areas_one_layer`
(`:1828`):

- `:1969-1973`: an element that goes to the build plate, or that goes to
  the model and has no placeable area under its parent, gets the error
  case as the last entry of its settings order (`no_error == false`).
- `:2003-2008`: when the order reaches that entry, the influence area is
  grown from the parent area united with its own outline widened by
  0.005 mm, with 1.5 times the fast speed added.
- `:2022`: after `increase_single_area` returns, with or without a
  result, `tree_supports_show_error("Potentially lost branch!", true)` is
  called. The Boost log record before it (`:2009-2021`) is not stdout.
- `Support/TreeSupportCommon.hpp:611-613`: the printer is
  `printf("Error: %s, critical: %d\n", ...)`. The line is
  `Error: Potentially lost branch!, critical: 1`, once for every element
  that reaches the error case, without deduplication or a log level.

## Rust boundary

- `support_material/tree/organic/layer_growth.rs`, `increase_one`: the
  error case was computed and the state marked `lost`, but nothing was
  reported. It now reports `TreeSupportDiagnostic::PotentiallyLostBranch`
  right after `increase_single_area`, before the result is read.
- The route is the one of `NotPrecalculatedPlaceableAreas`
  (`docs/architecture/tree-support-placeable-areas-stdout.md`): core calls
  the callback of the `SlicerContext`, and `ares-cli/src/diagnostics.rs`
  prints the line. Both messages go through the same callback, so they
  keep the order in which they happen.

## Included and deferred

Included: the message of `:2022`.
Deferred: the other callers of `tree_supports_show_error`
(`TreeSupport3D.cpp:671`, `:856`, `:1016`, `:1766`, `:2540`, `:2573`,
`:2602`, `:2666`, `:2772`; `TreeModelVolumes.cpp:353`, `:376`, `:400`,
`:403`, `:444`). Upstream grows the elements of one layer in a
`tbb::parallel_for` (`:1843`), Ares in element order; the lines of one
layer are equal text, so their order cannot be seen.

Verification: `sweep_parity/large_models/tree_lost_branch_message.rs`
compares the complete output, stdout included, for `A_upsidedown.obj` on
the Creality K1 with `enable_support=1`, `support_type=tree(auto)` and
`tree_support_branch_diameter_angle=0`, where Native prints the line once.
