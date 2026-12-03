# Complementary scarf ramp constructor trim

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`ExtrusionLoopSloped` first stores the detailed start ramp, then shortens
its complementary end ramp at `seg_length - seam_gap`
(`src/libslic3r/ExtrusionEntity.cpp:566–585`). It retains the first output of
`Polyline3::split_at_length` (`src/libslic3r/Polyline.cpp:901–945`). Later,
`GCode.cpp:8730–8731` calls `clip_slope(seam_gap)` on the constructed loop.
That operation uses `ExtrusionLoopSloped::clip_end` and
`Polyline3::clip_end` (`ExtrusionEntity.cpp:637–657`, `Polyline.cpp:692–718`),
which walk backward and use an additive displacement. These are two
separate cuts, even though both use the seam gap.

The Rust destination is the constructor step in `add_slope` in
`crates/ares-core/src/project_slice/gcode_emit/motion/scarf.rs:184–231`,
against Ares base `bbd2a441b3c680ebf338dc743fe8e4e7f2247d52`.
Its call to `clip_end_points` at this step is a temporary substitute for
Native's length split. Replace only that use; `clip_end_points` still owns
the later additive clip.

## Included behavior

- Operate on the detailed, unfitted `Point3` sequence after the start ramp
  has been stored. Only trim a ramp whose end ratio is approximately one
  when the seam gap is positive. Leave the start ramp unchanged. If the
  detailed path length is no greater than the gap, discard the complementary
  path as the constructor does.
- Otherwise retain the prefix at `seg_length - seam_gap`. Use the forward
  sum of 3D segment lengths for the detailed path and the forward scan for
  the split (`MultiPoint.cpp:442–449`, `Line.hpp:235`). Match the split's
  near-start and near-end checks in scaled units. For an interior cut,
  interpolate XYZ as `(1 - t) * a + t * b`, then truncate each component
  to the scaled integer coordinate (`Point.hpp:435–439`). If that point
  exactly matches a stored vertex, split at the first such vertex, as in
  `MultiPoint3::find_point` (`MultiPoint.cpp:637–643`); otherwise append the
  cut once to the retained prefix (`Polyline.cpp:766–786,932–943`). Do not
  construct the unused suffix or apply the ramp-to-flat snap rule here.
- Use the original detailed length and requested split distance for the end
  ratio update, not the measured length of the integer prefix. Keep the
  existing complementary extrusion mapping and path attributes.

Do not change the earlier [fitted ramp-to-flat split](scarf-fitted-ramp-split.md),
subdivision, the later additive end clip or front-clip distance, seam
selection, flow, speed, time estimates, or G-code formatting. Do not add
public APIs, a fit pass, or fixture-specific corrections. Changes to adaptive
profile generation are outside this slice.

## Observable regression and controls

Use the unsliced synthetic 6 mm oblique prism: stock-derived Bambu X1 Carbon
0.4 mm profile, fixed 0.2 mm layers, one Classic outer wall, arc fitting off,
and unconditional external scarf with a 10 mm ramp and four steps. The
following inputs differ only in the absolute `seam_gap` setting:

| Input | Seam gap (mm) | Baseline comparison in Official and Seeded |
| --- | ---: | --- |
| `tie-positive.3mf` | `0.10953439510696565` | Differs at the complementary ramp endpoint |
| `tie-negative.3mf` | `0.10903370306566608` | Equal |
| `tie-median.3mf` | `0.1450835300392429` | Equal |
| `gap-zero.3mf` | `0` | Equal |

Reuse `tie-positive.3mf` verbatim (SHA-256
`ab2418e572b2ddcfd33bdaf8b3540cb0ffc6f0924e4e1c54dc5b273af89e421d`).
In the prior paired run the first difference is on the complementary
outer-wall extrusion at Z0.4: Native emits `G1 X128.002 Y131.263 E.00069`,
where Ares emits `G1 X128.001 Y131.263 E.00069`. That X-only difference
repeats once on each of 29 scarf layers; all other bytes match after the
canonical generator banner is normalized. At Z6 both receive the same
constructor input. The constructor trim differs by one scaled X unit, and
the later clip preserves that difference: absolute X is `128.001500 mm`
versus `128.001499 mm` before formatting. These coordinates explain the
mismatch; they are not test expectations.

Run the pinned Native slicer and the public Ares CLI with the canonical
Official and Seeded environments. Confirm successful slices and active
linear scarf extrusion in the Native stream. Assert complete ordered G-code
equality with only the canonical generator banner normalized, including all
motion, extrusion, and M73 records. Do not compare private point sequences,
commit Native output, or mask any records. First demonstrate the mismatch
with the unchanged implementation in both lanes; the comparison must then
pass with the fix in both. Confirm the three input controls remain equal
and retain `voron_scarf_clip_end_displacement` and the fitted ramp-split
cases in focused parity. Check the wider scarf case set for regressions and
run the repository's formatting, workspace Clippy, and WASM checks before
submission.
