# Defined Type1 return route for `print-bed-two-plates.3mf`

Date: 2026-12-17
Scope: `tests/parity/validation/print-bed-two-plates.3mf`, selector 2,
`Auto For Flush`, `Manual`, and `Auto For Match`.

## Decision

Set `prime_tower_skip_points` in
`tests/parity/validation/print-bed-two-plates.3mf` from string `"1"` to
string `"0"`. Keep every other archive member and byte of project settings
content unchanged. No production source changes: the accepted
[tower-return uninitialized-read decision](2026-10-30-tower-return-travel-uninitialized-read.md)
makes this an upstream-undefined boundary and requires the fixture to disable
perimeter-avoiding tower return when that route is not under test.

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:6992-7005` and
  `src/libslic3r/Print.hpp:1345-1347` select Type1 for Bambu Lab printers.
- `src/libslic3r/GCode.cpp:1226-1227` enables travel avoidance from
  `prime_tower_skip_points` for a Type1 toolchange on the same extruder.
- `src/libslic3r/GCode.cpp:1513-1524` takes the direct return branch when
  avoidance is off. With avoidance on, line 1521 declares `Vec3f
  gcode_last_pos;` without initialization, line 1522 parses the previous
  G-code into it, and lines 1523-1524 convert its X/Y components. The
  converted point is passed to the router at line 1538
  (`GCode.cpp:1528-1550`).
- `src/libslic3r/GCode/GCodeProcessor.cpp:4331-4393`
  (`get_last_position_from_gcode`) updates only axes named in parsed
  G0/G1/G2/G3 motion words. In the fixture's embedded X2D change script the
  executed no-toolchange branch ends with `G1 Y256 F18000` and contains no X
  motion word, so X remains uninitialized.
- `src/libslic3r/GCode.cpp:968-997` intersects the segment from that parsed
  start to the ray hit with the avoid box. The uninitialized X changes the
  intersection, route waypoint, travel distance and time estimate.
- `src/libslic3r/GCode/GCodeProcessor.cpp:1211-1245` formats M73 lines;
  `:1304-1313` writes the `; model printing time: ...; total estimated time:
  ...` line from `machine.time`; `:1446-1471` compares the
  `g1_times_cache` elapsed time with total machine time and inserts
  `M73 P<percent> R<remaining>` lines. Route-time changes therefore move
  both the estimate header and M73 placement.

The exact uninitialized X value is not an upstream contract. Repeated Native
runs can choose different return routes and remaining-time lines. There is no
Ares wrong writer-start term to correct: matching one uninitialized Native
sample would encode stack garbage, which the accepted decision forbids.

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/travel.rs:9-17`
  starts with `[0.0_f32; 3]` and scans the change script into it;
  `wipe_tower/last_position.rs:3-30` writes only axes found in parsed motion
  words, leaving an absent axis at zero.
- `type1/travel.rs:61-76` converts that defined start and calls
  `wipe_tower/route.rs:86` (`path_to_wipe_tower`). The router and time
  pipeline remain defined and deterministic.
- `crates/ares-core/src/project_slice/gcode_emit/processor.rs:219-248`
  records the move estimate and passes `estimate.total` into
  `export_stream::StreamPass`;
  `processor/export_stream.rs:82-104` writes the estimate header and
  `:142-154` writes `M73 P<percent> R<remaining>` from the defined stream.

No file under `crates/ares-core/src/` changes.

## Fixture repair

The existing Native-authored fixture has SHA-256
`a5aa1fafb4ed2daffa2a496f4e8853b559fe0710be09a13c77da03a13f653a07`.
Inside `Metadata/project_settings.config`, line 1198 is

```
	"prime_tower_skip_points": "1",
```

and becomes

```
	"prime_tower_skip_points": "0",
```

The repaired archive has SHA-256
`2cf8d751b35978b6dde2842f3a122124e1fc8df7eee66904d9aab7af304b8f6d`.
All 15 archive member names are unchanged, and decompressed member contents
are identical except one byte (`'1'` to `'0'`) in
`Metadata/project_settings.config`. Every Native-written model, preview,
plate, metadata and embedded change-script byte stays intact, following the
one-field fixture-repair form recorded in the accepted tower-return decision
(`Towerless fixture repair`). Synchronize the pinned digest in:

- `crates/ares-cli/tests/orca_parity/print_validation/bed_compatibility_native_controls.rs:52`;
- `docs/architecture/native-artifact-cleanup-plate-origin-spec.md` (`print-bed-two-plates.3mf`).

## Parity tests

Add two whole-stream tests to
`crates/ares-cli/tests/orca_parity/cli_filament_map_mode.rs`:

- `no_rack_bed_two_plates_auto_for_flush_whole_stream_matches_native`
- `no_rack_bed_two_plates_manual_whole_stream_matches_native`

Both select plate `2` with the fixture bytes embedded at compile time. The
shared helper runs the lane's Native executable and Ares with identical
arguments, requires exit 0 and exactly `plate_2.gcode` plus `result.json`, and
compares both the timing-normalized `result.json` value (`normalized_report`)
and the entire ordered G-code stream with
`golden::compare_ordered_bytes_generator_only`. The later comparison
normalizes only each engine's generator line; every motion, comment, estimate
header, M73 line and footer line remains ordered and byte-compared.

Before the fixture edit the two tests fail in both official and seeded lanes
on the current unset-X fixture while normalized reports match. After the
fixture edit the same tests pass in both lanes, covering the estimate header,
every M73 insertion point and the full move stream.

The existing fixture consumers remain controls:
`bed_compatibility_native_controls` (new hash),
`type1_plate_exit`, `belt_print::head_wrap`, `empty_selected_plate`,
`empty_selected_plate_controls`, `export_3mf_sliced::saved_plate_previews`,
`export_3mf_sliced::saved_stops`, `runner::active_tower_relocation`,
`runner::native_plate_origin_migration`, and
`multi_plate_instances_keep_global_coordinates`. Also recheck the sibling
table including `bed2-match-s2`, selector-1 rejection pairs, `-min` pairs and
`two-plates` pairs in both lanes. No product behavior changes.

A seeded Native run can differ from an official Native run by one second in
the estimate header on the unset-X fixture; that is a Native-side consequence
of the same undefined route consumed by the estimator, not an Ares timing
formula. After the fixture sets `prime_tower_skip_points` to `"0"`, both
Native lanes and Ares use the direct return branch and the full streams and
normalized reports match.
