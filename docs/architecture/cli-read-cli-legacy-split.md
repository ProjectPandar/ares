# CLI print-option read_cli legacy split

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream boundary: `libslic3r/Config.cpp:1784-1918`
(`DynamicConfig::read_cli`), `Config.cpp:600-616`
(`ConfigBase::set_deserialize_nothrow`), and `OrcaSlicer.cpp:1352-1353,
4157-4226, 6924-6932` (`m_extra_config.apply`).

## Upstream type split

`DynamicConfig::read_cli` dispatches a command-line value by the config
option's type before storing it:

- Every vector option (`opt_base->is_vector()`, `Config.cpp:1873-1899`)
  deserializes the value directly through the vector option. It never calls
  `handle_legacy`.
- `coBool` (`Config.cpp:1900-1906`) deserializes directly and never calls
  `handle_legacy`.
- `coString` (`Config.cpp:1907-1909`) stores the value directly and never
  calls `handle_legacy`.
- Every other scalar type reaches the else branch
  (`Config.cpp:1910-1918`), which calls `set_deserialize_nothrow`. That call
  runs `handle_legacy` on the key and value before deserializing them
  (`Config.cpp:600-616`).

The values land in `m_extra_config` during `CLI::setup` and are applied to the
loaded print/plate configuration later (`OrcaSlicer.cpp:1352-1353,4157-4226,
6924-6932`). Applying that extra config does not run `handle_legacy` again.
Consequently a CLI value for a Bool, String or vector option keeps its typed
key and serialized value, including an obsolete key or a legacy spelling. A
CLI value for any other scalar option is still renamed, rewritten or dropped
by `handle_legacy` at `read_cli` time.

## Ares boundary

The CLI print-option adapter builds `ConfigOverrides` through
`ConfigOverrides::from_cli_json` and applies those entries to the raw project
settings map. The raw map is then passed through `ProjectSettingsRaw`'s
`handle_legacy`/`handle_legacy_after_merge` normalization in the project-slice,
preset-refresh, STL, imported-3MF and archive routes. Running that
normalization over the merged map applies the scalar `set_deserialize` rule to
every override, so it drops obsolete Bool/String/vector CLI keys and rewrites
direct String/vector values. The raw loaded-config path, by contrast, must keep
running `handle_legacy` on its own entries so saved 3MF obsolete keys and
legacy values continue to normalize.

## Included behavior

- Record which entries came from CLI print options (`from_cli_json`, including
  entries merged by `with_cli_print_overrides`). Do not mark JSON/API
  overrides or dedicated CLI maps, nozzle-volume-type, and saved-switcher
  flags added by other constructors.
- During every post-override raw legacy normalization, leave a CLI print-option
  entry untouched (key and value, and no derived rewrite) when its registry
  `OptionValueKind` is `Bool`, `String`, or any vector kind
  (`json_deserialize::is_vector`: Percents/PercentsNullable, Bools/
  BoolsNullable, Enums/EnumsNullable, Floats/FloatsNullable, FloatsOrPercents,
  Ints/IntsNullable, Strings, Points, PointsGroups). This is a type split, not
  a key allowlist.
- CLI entries of scalar kinds (`Float`, `FloatOrPercent`, `Percent`, `Int`,
  `Enum`, `Point`) keep the existing `handle_legacy` path. Non-CLI overrides
  and baseline project/preset/saved-config entries keep exactly their existing
  legacy handling.
- Preserved direct CLI entries take precedence over baseline normalization and
  derived bookkeeping entries, matching the upstream order where
  `m_extra_config` is applied after the loaded config.
- The split applies wherever CLI overrides are merged before legacy
  normalization, including the plate assembly-settings replay that extends a
  raw map with the CLI overrides while applying no new dirty-column edits.

## Deferred

Scalar CLI spellings that Native accepts only after `handle_legacy` (for
example enum or integer legacy values) and scalar range-error cases are
tracked separately as TODO 155. This slice does not change CLI operand
admission, parser diagnostics, or failed-command behavior. It does not alter
saved 3MF config loading, preset loading, or non-CLI override validation.

## Witnesses

Use the Native-resaved saved-project slice route in both official and seeded
lanes, comparing complete output under the existing producer-banner
normalization:

- `--tree-support-with-infill=1`, `--tree-support-with-infill=0` and bare
  `--tree-support-with-infill` must each keep the option in the config block
  with Native's `1`/`0` token.
- `--layer-height=0.25 --tree-support-with-infill=1` must apply the scalar
  override and keep the Bool override, showing the split is not a blanket
  override bypass.
- `--filament-type=ASA-Aero` is the String/vector witness: the config block
  must keep `ASA-Aero` instead of the legacy `ASA-AERO` rewrite if the split
  reaches that branch; the report states explicitly if it does not.
- A saved 3MF whose embedded config carries an obsolete key still drops that
  key on both engines, because the baseline load path is unchanged.
