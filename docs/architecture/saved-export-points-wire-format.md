# Points wire format on the project-settings writers

## Boundary

Upstream, `ConfigOptionPoints` (`Config.hpp:1592-1650`) round-trips
every points value through its typed form: `deserialize` (`:1619`)
reads each coordinate with stream extraction (whitespace-skipping,
prefix parsing, zero on failure), and `vserialize` (`:1604-1617`)
reformats each point as `x`x`y`. Stored tokens therefore never reach
`save_to_json` verbatim: a trailing space in a stored or preset entry
(`"0x256 "`) cannot survive, because the composition itself carried the
value as points, not text. The same holds for point groups
(`ConfigOptionPointsGroups`, one comma-joined string per group).

Ares writers for the project-settings document pass stored list entries
through as text in two places, and both share the gap for every
points-kind key (`printable_area`, `bed_exclude_area`,
`extruder_offset`, `head_wrap_detect_zone`, `start_end_points`,
`wrapping_exclude_area`, and the point-group keys):

- `project/export/project_settings.rs` (`wire_element`): list entries
  and decoded vector entries are emitted unchanged; the single-point
  kind only swaps `x` for `,`;
- `project/settings_export.rs` (`element`): the single-point kind
  already re-formats through the typed point, but points and point
  groups pass through.

The typed config-export writer already serializes through the typed
point types and needs nothing.

Ares destination: one shared canonicalization helper beside the typed
point parser (`options/config_types/point.rs`), applying the upstream
lenient coordinate read and the canonical `x`x`y` format. Both writers
above route points, point groups and the single-point kind through it
— one fix at the shared writer layer, not per key. Empty and `nil`
tokens keep their current passthrough.

## Included

- Canonical points/point-group/single-point text at both raw writers.
- Witnesses on a single-nozzle saved project with in-test edits adding
  trailing spaces to stored entries of `printable_area`,
  `bed_exclude_area` and `extruder_offset`: Native writes the trimmed
  canonical entries, Ares must match. (The multi-nozzle corpus input
  whose system preset carries the trailing space reaches this writer
  once the single-nozzle refusal slice lands; the writer fix covers it
  unchanged.)

## Deferred

- The single-nozzle refusal on the saved route (separate slice).
- Strictness differences for non-numeric garbage coordinates beyond
  the upstream lenient read (zero on failure, prefix parse).

## Verification

Native-resaved corpus inputs, plain `--export-3mf` on both binaries, both
parity lanes, comparing `Metadata/project_settings.config`:

- the edited witnesses above: the touched keys equal Native's
  canonical entries;
- guards (zero pass-to-fail against the base): the export cohorts on
  this route (filament layout, preset groups, system fill, spiral).
