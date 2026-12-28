# Per-object skirt first-layer hull

## Upstream behavior

`Print::_make_skirt` builds skirt/brim groups from emitting object instances
plus obstacle-only items such as the wipe tower (`Print.cpp:4167-4232`).
Only emitting groups expand by `skirt_distance + skirt_loops * spacing` while
merging (`Print.cpp:4243-4288`). For each group that emits a skirt,
`append_skirt_loops_for_hull` appends the occupied hull offset by
`distance + spacing / 2` to `m_skirt_convex_hull`
(`Print.cpp:4115-4166,4415-4432`). With zero loops the loop body is skipped;
`distance` remains `skirt_distance - spacing / 2`, so the collected hull is
still offset by `skirt_distance` once per emitting group, and never around an
obstacle-only wipe tower.

`Print::finalize_first_layer_convex_hull` merges that collected skirt hull
with first-layer islands when no skirt/brim hull exists and appends the wipe
tower corners as raw corners (`Print.cpp:4649-4658`). `GCode.cpp:3925-3933`
publishes `first_layer_print_min/max/size` from this hull for placeholders
such as `G29 A ...`.

## Ares correction

Zero-loop per-object skirt planning must not regroup every hull (including
the wipe-tower obstacle) and offset those groups a second time. It uses the
already merged emitting group hull for each group, exactly like the
nonzero-loop path, and offsets that hull once by the skirt distance. The
wipe tower remains an obstacle for grouping and contributes only its raw
corners to the final first-layer hull.

## Witnesses

- `tests/parity/type1-zero-area-flat-ironing/zero-flat-off.3mf` with
  `skirt_loops=0`, `skirt_height=1`, `skirt_type=perobject`, by layer: the
  original `G29 A X11.7522 Y115 I123.248 J132.29` line was produced as
  `G29 A X9.75224 Y115 I125.248 J134.29` before the correction.
- The matrix covers `skirt_loops` 0/1, `skirt_height` 0/1, draft shield
  disabled/enabled, and by-layer/by-object print sequences, with a
  single-object fixture for the by-object cases.
