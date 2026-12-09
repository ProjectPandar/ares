# Belt raft validation

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/Print.cpp:2144–2149` (`Print::validate`) rejects a belt
  project if any applied print object's effective `raft_layers` is
  positive. It returns `Raft is not compatible with belt printer mode.`
  This applies whether the value comes from the process or an object
  override and does not depend on `enable_support`.
- The raft check precedes draft shield (`Print.cpp:2150–2151`), the
  active belt brim compatibility check (`:2153–2160`), and the shared
  spiral copy-count rule (`:2323–2330`).
- `src/OrcaSlicer.cpp:7033` and `src/libslic3r/Utils.hpp:72` route a
  failed print validation to `CLI_VALIDATE_ERROR` (-51, shell exit 205),
  without emitting G-code.

## Rust destination

At `411987ca4`, `crates/ares-core/src/project_slice/belt.rs:152`
(`admit`) tests `options.raft_layers.0 != 0` as part of the support
admission condition. Line 156 maps this to the unsupported
`belt_printer: support` error rather than a print validation failure.
Check the resolved printable objects for positive raft layers at this
admission boundary, before the ordinary support checks, and return the
existing generic `SliceError::Validate` with the exact upstream message
and selected plate context. Remove raft from the unsupported support
condition. The checks for draft shield, active brim and spiral copy
count must remain later than raft validation.

This replaces only the existing raft refusal on that route. Ordinary
belt support admission, flat-bed raft generation and the brim/spiral
checks are unchanged. No raft geometry is added on belts.

## Public CLI parity

Use a synthetic X45 By Layer belt project with two printable copies of
one part. Keep ordinary support and brim off. Run the same project
variants against official and seeded Native and Ares.

| Case | Required result |
| --- | --- |
| Process `raft_layers=2` | Exit 205, `return_code: -51`, exact raft diagnostic, no G-code. |
| Process `raft_layers=0`, object `raft_layers=2` | Same raft rejection, using the applied object value. |
| `raft_layers=2` with spiral vase enabled and both copies printable | Same raft rejection; the spiral copy diagnostic must not appear. |
| `raft_layers=0`, draft shield disabled | Both succeed and emit `plate_1.gcode`; compare the whole ordered G-code with the existing comparator. |
| `raft_layers=0`, draft shield enabled | Exit 205/-51, exact draft-shield diagnostic, no G-code. |

Remove only the raft arm from the Ares-only support rejection in
`belt_print/normal_support.rs:136–159`; the Native-backed tests cover
its replacement behavior. Compare the broad belt, support and spiral
parity outcomes by test name against the base in both oracle modes.
