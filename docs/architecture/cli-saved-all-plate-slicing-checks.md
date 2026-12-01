# Saved-project `--slice 0` conflict and warning handling

## Source and destination

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`CLI::run` consumes `--no-check` in action order and passes its current value
to each selected print (`src/OrcaSlicer.cpp:6426–6446,6522–6540,6986–6988`).
`Print::process` checks paths between objects, optionally including a wipe tower,
only when checking is enabled (`src/libslic3r/Print.cpp:3946–3964`). The CLI
rejects a conflict before visiting slicing notifications
(`src/OrcaSlicer.cpp:7133–7138`). `GCode::collect_layers_to_print` produces the
critical empty-layer notification (`src/libslic3r/GCode.cpp:2457–2467`), which
the CLI consumes before writing the plate's G-code
(`src/OrcaSlicer.cpp:7141–7193`).

The Ares boundary is `crates/ares-cli/src/direct_project.rs` and its use of
`slice_plates.rs` for direct saved-project `--slice 0`. Use the existing
typed path check and the ordered consumer in `failure/slicing.rs`. Keep the
action's effective check state through the per-plate core call and the CLI
publication decision. Do not change how the core generates paths or warnings.

## Included

- A checked conflict takes precedence over notifications and reports `-101`
  (Linux exit `155`) on the failing one-based plate. Emit the conflict records
  to the diagnostic log. Do not emit warnings from that plate or publish its
  G-code after a conflict.
- When `--no-check` precedes `--slice`, skip the checker. Log critical
  empty-layer warnings in emission order without rejecting the plate. On
  success, retain the last eligible notification as its report warning.
  With checking enabled, the first fatal notification wins. An empty-layer
  rejection reports `-100` (Linux exit `156`), with its warning and zero triangles for
  the failed plate, and does not publish that plate's G-code.
- Use the [ordered slicing warning rules](cli-ordered-slicing-warnings.md),
  including the existing strict treatment of noncritical notifications. Write
  complete warning records to the diagnostic file, not stderr. Keep the
  [plate traversal and publication rules](cli-slice-all-plates.md), including
  precheck of all plates and retention of earlier published plates on a later
  processing failure.

## Deferred

Single-plate actions, direct STL, the `ares slice` subcommand, and archive
export are not changed. Do not add a producer for `SlicingGcodeOverlap` or
port unrelated diagnostics from preset loading, validation, or rendering.

## E2E

Use identical argv on Ares and both Native v2.5.0 lanes. Run the following
with and without `--no-check` in the shown position, once per fixture from
`tests/parity/mesh-edge-pairing/`:

```text
--debug 2 --logfile run.log --outputdir out [--no-check] --slice 0 <fixture>
```

| Fixture | Checked | `--no-check` before `--slice` |
| --- | --- | --- |
| `crossing-gaps.3mf` | Exit `155`, no G-code, conflict before warnings | Exit `0`, G-code, two critical log records |
| `odd-rotated.3mf` | Exit `156`, no G-code, empty-layer warning in log only | Exit `0`, G-code, one critical log record |

Compare both streams, file inventory, complete `result.json` with the existing
elapsed-time normalization, and any G-code with the existing producer-banner
normalization. Compare complete conflict and slicing-warning records in order,
including continuation lines and `no_check` values. These log assertions do
not require matching unrelated Native records.
