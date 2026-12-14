# Spiral mode bool wire normalization in exported settings

## Upstream boundary

`DynamicPrintConfig::normalize_fdm` applies the spiral branch when the `spiral_mode`
option's bool value is true (`PrintConfig.cpp:10376–10391`; identical body in
`normalize_fdm_1`, `PrintConfig.cpp:10454–10469`). The bool value comes from
`ConfigOptionBool::deserialize` (`Config.hpp:1927–1948`): the first comma-separated
segment, trimmed of whitespace, must be `1` (true) or `0` (false); anything else leaves
the value false. The same first-segment rule is what the typed slice route applies
through its boolean type.

## Ares boundary

The export route operates on the raw settings map in
`crates/ares-core/src/project/settings_export.rs`. Its spiral gate currently compares the
raw token text to `"1"` exactly, so a wire value such as `" 1"` (leading space, as
authored by hand-edited preset files) skips the spiral branch on export even though the
loaded bool is true: `wall_loops`, `alternate_extra_wall`, `top_shell_layers`,
`sparse_infill_density`, and both retract-on-layer-change lists keep their authored
values in the exported document while native applies the spiral overrides.

Included behaviour:

- The export spiral gate reads the token through the shared bool scalar rule
  (first comma segment, ASCII-whitespace trimmed, only `0`/`1` accepted), matching
  `ConfigOptionBool::deserialize`. Tokens the rule rejects (`"true"`, `"abc"`) remain
  non-spiral, as upstream.

Deferred behaviour:

- Load-time tolerance for invalid scalar tokens of other kinds is a separate boundary
  (`ConfigBase::load_from_json` per-key handling) and is not changed here.

## Verification

An export-settings comparison against the native binary mutates one project setting:
`spiral_mode` authored as `" 1"` with non-spiral values for the spiral-owned keys. The
exported documents must be byte-identical in both parity lanes.
