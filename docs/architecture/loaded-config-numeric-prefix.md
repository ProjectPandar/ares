# Loaded and preset numeric values use Config.hpp prefix extraction

## Upstream boundary

Upstream `ConfigOption*::deserialize` reads numeric option text with C++
`std::istringstream` extraction, so a valid numeric prefix is accepted even when
non-numeric suffix text follows it:

- `ConfigOptionFloat::deserialize` (`src/libslic3r/Config.hpp:844-858`) streams
  `double` from the raw string; a successful prefix wins and a failed extraction
  rejects.
- `ConfigOptionFloatsTempl::deserialize` (`:932-958`) splits on commas and reads
  each trimmed element with the same `double` stream prefix.
- `ConfigOptionInt::deserialize` (`:1018-1050`) streams a signed 32-bit `int`
  prefix; no digit, overflow, or extraction failure rejects.
- `ConfigOptionPercent::deserialize` (`:1237-1273`) uses the float stream read
  and ignores an optional `%` suffix.
- `ConfigOptionFloatOrPercent::deserialize` (`:1371-1391`) reads the float prefix
  and sets `percent` when `%` occurs anywhere in the raw string.

Consequences: `"2,5"` deserializes as `2` (comma begins the ignored suffix), and
`"4\n"` deserializes as `4` (trailing whitespace is suffix text). A malformed
token with no numeric prefix, or an overflowing token whose stream sets failbit,
still rejects.

## Ares destination

Ares already has the matching scanners in `options/decode/prefix.rs`
(`scalar_float_prefix`, `scalar_int_prefix`, `cxx_float_prefix_c_locale`). The
loaded/preset-value paths that still used strict whole-string `parse` were:

- `options/validation/loaded.rs` `parse_element` (range validation of raw loaded
  config values).
- `options/validation/helpers.rs` `scalar_f64` and `scalar_i64` (semantic
  validation of loaded `SliceOptions` values), plus `options/parsing.rs`
  `parse_single_number` for numeric vectors.
- `options/validation/extrusion_width.rs` `parse_float_or_percent_text`.
- `options/project_fdm_normalization.rs` `global_extruder` and
  `options/project_fdm_normalization/raw_store.rs` token readers.
- `options/config_export/full_config.rs` float echo formatting and
  `options/config_export/writer.rs` initial-layer-height footer formatting.
- `options/legacy/sla.rs` legacy correction token reads and
  `options/project_variants/filament_maps.rs` multiple-nozzle predicate.

## Included

- Loaded project/preset numeric strings use the existing Config.hpp prefix
  scanners for scalar floats, comma-split float vectors, percentages,
  float-or-percent values, and signed integers.
- Malformed tokens with no valid prefix and overflowing tokens continue to
  report the existing invalid-value diagnostics; no new diagnostics are added.
- CLI scalar operand parsing continues to use the strict existing prefix
  operand parsers in `args/print_options/operands.rs` and is not loosened to
  accept tokens Native rejects.

## Deferred

No change to range-bound validation arithmetic, typed config serialization
formatting, geometry/G-code emission, mixed-components ratio grammar, or CLI
argument grammar. Only the loaded/preset numeric-token boundary is ported.
