# CLI print-option scalar legacy normalization

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream boundary: `libslic3r/Config.cpp:1784-1918`
(`DynamicConfig::read_cli`), `Config.cpp:600-616`
(`ConfigBase::set_deserialize_nothrow`), and
`libslic3r/PrintConfig.cpp:9748-10040`
(`PrintConfigDef::handle_legacy`).

## Upstream boundary

`DynamicConfig::read_cli` dispatches each command-line print option by its
config type. Vector options (`Config.cpp:1873-1899`), `coBool`
(`Config.cpp:1900-1906`) and `coString` (`Config.cpp:1907-1909`) bypass
`handle_legacy`. Every other scalar reaches the final branch
(`Config.cpp:1910-1918`), which calls `set_deserialize_nothrow`. That call
runs `handle_legacy` on the raw key and value tokens before deserializing
(`Config.cpp:600-616`). Before that call, `read_cli` creates or reuses the
option with `this->option(opt_key, true)` (`Config.cpp:1865-1871`). When
`handle_legacy` clears `opt_key`, `Config.cpp:606-614` returns true without
deserializing: a cleared first occurrence leaves the inserted registry
default, while a cleared later occurrence leaves the existing value
unchanged. `PrintConfig.cpp:9809-9819` clears the key when a percentage value
is supplied for the absolute height, speed, and distance keys.

The scalar token rewrites therefore take effect before typed admission:

- `curr_bed_type=SuperTack Plate` becomes `Supertack Plate`
  (`PrintConfig.cpp:9751-9752`).
- Bool-like enum spellings become their canonical enum keys:
  `enable_power_loss_recovery` `1`/`true` -> `enable`, `0`/`false` ->
  `disable` (`:9882-9887`); `enable_arc_fitting` `1`/`true` -> `enabled`,
  `0`/`false` -> `disabled` (`:9889-9894`);
  `ensure_vertical_shell_thickness` `1` -> `ensure_all`, `0` ->
  `ensure_moderate` (`:9896-9902`).
- `timelapse_type=2` becomes `0` (`:9830-9833`);
  `support_type=normal|tree|hybrid(auto)` becomes
  `normal(manual)|tree(manual)|tree(auto)` (`:9834-9839`);
  `support_base_pattern=none` becomes `hollow` (`:9840-9841`);
  `draft_shield=limited` becomes `disabled` (`:9929-9931`);
  `filament_map_mode=Auto` becomes `Auto For Flush` (`:9938-9939`);
  `wall_direction=auto` becomes `ccw` (`:9983-9984`); the six pattern keys
  rewrite `zig-zag` -> `rectilinear` (`:9931-9937`).
- Legacy numeric spellings are rewritten before range validation:
  `tree_support_wall_count=-1` -> `0` (`:9842-9843`) and leading `-` on
  `ironing_angle` -> `0` (`:9925-9926`).
- `handle_legacy` also renames scalar keys and clears obsolete or
  percentage-bearing absolute entries (`:9809-9819`, `:9995-10040`).

## Ares boundary

`crates/ares-cli/src/args/print_options.rs` builds one clap parser per
registry `OptionValueKind`, then `resolve` serializes the matched scalars into
`ConfigOverrides::from_cli_json` and calls `failure::validate_cli_config`.
The enum parser rejects legacy spellings before `resolve`; numeric prefix
parsing and range validation reject legacy numeric tokens or values before
downstream raw project normalization. The existing scalar token table in
`crates/ares-core/src/options/legacy/token.rs` is currently reached only after
overrides are merged, which is too late for both gates.

## Included behavior

- Normalize raw CLI operands for the registry scalar kinds that reach the
  upstream `read_cli` else branch: `Float`, `FloatOrPercent`, `Percent`,
  `Int`, `Enum`, and `Point`. The decision comes from `OptionValueKind`, not a
  key or value allowlist. `Bool`, `String`, and vector kinds keep the existing
  direct-kind behavior.
- Run the existing `handle_legacy` scalar table over the raw
  `(key, operand)` before typed parsing and clap possible-value checking. The
  normalized value is then parsed by the existing kind parser: enum aliases
  are checked against the normalized enum keys, and numeric parsers consume
  the normalized token.
- Carry the normalized key with the parsed scalar value into `resolve`, so a
  table rename and the value rewrite reach `ConfigOverrides` under the same
  destination key.
- Preserve canonical values, existing bounds, and existing invalid-value
  rejection for inputs that remain invalid after normalization.
- When `handle_legacy` clears a scalar key (`Config.cpp:606-614`), no typed
  parse or validation runs for that occurrence. `resolve` applies the
  registry default when every occurrence is cleared, matching `read_cli`'s
  option insertion and later application to the loaded print config.
  `PrintConfig.cpp:9809-9819` clears the key when the value contains `%` for
  `initial_layer_print_height`, `initial_layer_speed`,
  `internal_solid_infill_speed`, `top_surface_speed`,
  `support_interface_speed`, `outer_wall_speed`, and
  `support_object_xy_distance`.
- Repeated scalar spellings are processed in argv order. The last non-cleared
  occurrence remains applied, including when a later occurrence is cleared;
  when every occurrence is cleared, the registry default applies.

## Deferred

- Legacy admission for Bool, String, and vector CLI kinds. The already
  accepted read-cli type split defines their direct-kind behavior.
- Parser diagnostics classes, saved-3MF loading, preset loading, and non-CLI
  override validation.

## Witnesses

Every witness compares complete output after the existing producer-banner
normalization against Native in both the official and seeded lanes, using
Native-resaved fixtures.

- All twelve reported scalar leads and their canonical footer values:
  `curr_bed_type=SuperTack Plate` -> `Supertack Plate`,
  `draft_shield=limited` -> `disabled`,
  `enable_arc_fitting=1` -> `enabled`,
  `enable_power_loss_recovery=1` -> `enable`,
  `ensure_vertical_shell_thickness=1` -> `ensure_all`,
  `filament_map_mode=Auto` -> `Auto For Flush`,
  `support_base_pattern=none` -> `hollow`,
  `support_type=tree` -> `tree(manual)`, `timelapse_type=2` -> `0`,
  `wall_direction=auto` -> `ccw`, `ironing_angle=-30` -> `0`, and
  `tree_support_wall_count=-1` -> `0`.
- Enum siblings: `enable_arc_fitting=true|false|0`,
  `enable_power_loss_recovery=true|false|0`,
  `ensure_vertical_shell_thickness=0`,
  `support_type=normal|hybrid(auto)`, and `zig-zag` on
  `sparse_infill_pattern`, `top_surface_pattern`, `bottom_surface_pattern`,
  `internal_solid_infill_pattern`, `ironing_pattern`, and
  `support_ironing_pattern`.
- Numeric siblings: `ironing_angle=-45|-0.5`, plus canonical in-bounds controls
  `ironing_angle=359` and `tree_support_wall_count=2`.
- Cross-model MK4 witnesses for `support_type=tree`,
  `ironing_angle=-30`, `enable_arc_fitting=1`, and
  `tree_support_wall_count=-1`.
- Percentage clear/drop witnesses: `initial_layer_print_height=50%` and
  `support_object_xy_distance=50%` produce Native's registry-default footer
  values (`0.2` and `0.35`) with whole normalized output matching Native,
  including key provenance when the loaded value differs; a later cleared
  repeated occurrence leaves an earlier scalar value applied.
- Both-reject controls (invalid enum spellings, vector legacy spellings,
  out-of-bounds numbers) keep their existing rejection classes and need no
  new assertions.
