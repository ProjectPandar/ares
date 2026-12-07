# Reserved estimated printing time placeholder

## Upstream behavior

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` writes
`;_GP_ESTIMATED_PRINTING_TIME_PLACEHOLDER` in the BBL header and the
non-BBL footer (`src/libslic3r/GCode.cpp:4244,4951–4957`). The processor
expands the exact reserved line (`src/libslic3r/GCode/GCodeProcessor.cpp:1298–1327`).
It emits overall estimates first and preparation estimates second, including
Normal regardless of its enable flag and any additional enabled time mode.
BBL overall estimates report model time (total minus preparation) and total time;
non-BBL estimates report total time as `estimated printing time (normal mode) = …`.
Both use `estimated first layer printing time (normal mode) = …` for the Normal
preparation estimate. Automatic progress suppression does not suppress estimates.

Ares emits human-readable estimates with dummy times, then replaces lines
that start with the model or first-layer estimate prefix or exactly match the
non-BBL Normal `0s` line. This rewrites authored comments in those forms and
leaves the actual reserved tag unexpanded.

## Port boundary

Write the shared reserved tag in `gcode_emit/header.rs` and `gcode_emit/finish.rs`
in place of the two dummy estimate lines. Preserve the surrounding blanks,
filament and layer counts, and printer-family eligibility. In
`gcode_emit/processor/export_stream.rs`, expand only an exact match on the raw
line, before considering expanded text as a marker. Emit both Normal estimates
in source order using the existing family formatting and computed times. Ares's
estimator currently produces only Normal; this slice does not add a silent-mode
time model. Leave authored estimate-looking comments on the ordinary line path,
with no fallback match. Do not change time estimation, deferred inline `@…@`
substitutions, progress or stop-time records, or total-layer placeholder handling.

The standalone processor uses the same input contract. Its Native export replay
adapter reconstructs one reserved tag from the generated non-BBL footer pair,
not two dummy comments and not timing text earlier in the executable body.

## Parity cases

Use the full ordered CLI G-code comparison with the existing generator-only
normalization. Each authored case also checks Native's output between the
insertion markers so a non-executed template cannot pass the comparison.

- **BBL:** Saved H2C three-cube project with smooth timelapse and active Type1
  tower. The authored line is on layer 2 after `M9711` and before `SKIPPABLE_END`.
  The stock and exact non-BBL `1s` spelling match before the change. Literal
  model/total, first-layer `7s`, and Normal `0s` comments must survive; the exact
  reserved tag must expand into the same two estimate lines as the BBL header.
  Those four cases differ before the change.
- **Non-BBL:** Saved Ender-3 Klipper project from
  `tests/parity/klipper-separate-jerk-precision/exact-milli-control.3mf`. Insert
  the author text in machine-end G-code. The stock footer matches before the
  change. The Normal `0s` and first-layer `7s` comments must survive; the exact
  tag must expand to the same two estimates as the footer, using the non-BBL
  total-time format. Those three cases differ before the change.

The Native-first baseline measured **2 equal / 4 different** for H2C and
**1 equal / 3 different** for Ender-3 in each of Official and Seeded. All ten
cases must match after the port. The standalone processor replays must return
to byte equality after their generated footer pair is reconstructed as the tag.
