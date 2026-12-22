# Adaptive volumetric speed fit: option-family specification

## Upstream ownership and boundary

This slice ports the `filament_adaptive_volumetric_speed` /
`volumetric_speed_coefficients` fitted cap in OrcaSlicer `libslic3r`.

- `src/libslic3r/PrintConfig.hpp:1733-1734` declares
  `filament_adaptive_volumetric_speed` as `ConfigOptionBoolsNullable` and
  `volumetric_speed_coefficients` as `ConfigOptionStrings`.
- `src/libslic3r/PrintConfig.cpp:3281-3293` defines the nullable bool (default
  `false`) and the string vector (default `""`).
- `src/libslic3r/PrintConfig.cpp:2056-2066` defines `internal_bridge_speed` as
  nullable `coFloatsOrPercents` with `ratio_over = "bridge_speed"` and metadata
  `min = 1`. The range-validation type switch at
  `src/libslic3r/PrintConfig.cpp:12618-12656` has no `coFloatsOrPercents` arm, so
  `internal_bridge_speed` accepts `"0"` and `"0%"` even though ordinary
  `coFloats` role speeds set to zero are rejected by their `min = 1` metadata.
  That admitted zero speed is the reachable upstream autospeed context.
- `src/libslic3r/GCode.cpp:9180-9199` (`GCode::calc_max_volumetric_speed`)
  splits the coefficient string with `std::getline` on the literal character
  `' '`: empty input yields no tokens, a final delimiter yields no extra empty
  token, and leading, trailing, or repeated spaces inside the string yield
  empty tokens. Each token is converted with `std::stod`, which skips leading
  C-locale whitespace and parses the longest numeric prefix (`"1.5abc"` ->
  `1.5`). Conversion failures (`invalid_argument`/`out_of_range`) are caught,
  the token is skipped, and `std::cerr << "Transformation failed: " << token
  << std::endl;` is written at `:9190`. Exactly six parsed values are
  required. A non-six vector or an all-zero vector returns
  `std::numeric_limits<double>::max()`; otherwise the function evaluates,
  with `x = layer_height` and `y = line_width`,
  `c0*x*x + c1*y*y + c2*x*y + c3*x + c4*y + c5` in that order.
- `src/libslic3r/GCode.cpp:9569-9577` (`GCode::_extrude_piece`) starts with the
  selected filament's raw `filament_max_volumetric_speed`. If
  `filament_adaptive_volumetric_speed` is enabled, it computes the fitted value
  from `path.height`, `path.width`, and the selected filament's
  `volumetric_speed_coefficients`, then replaces the local maximum with
  `std::min(raw_max, fitted)`. Only `if (speed == 0)` consumes that local
  maximum (`speed = local_max / _mm3_per_mm`).
- The explicit-speed cap at `src/libslic3r/GCode.cpp:9647-9650`, the
  resonance-avoidance recap at `:9662-9667`, and the overhang reference
  fallback at `:9700-9704` read raw `FILAMENT_CONFIG`/`NOZZLE_CONFIG` values,
  not the fitted local. The fitted cap therefore belongs only to the zero-speed
  autospeed branch.
- `src/libslic3r/Config.hpp:1955-1992` stores nullable bool vectors as
  `unsigned char`, with nil value 255. The const `get_at` (`:1992`) maps any
  non-zero byte to `true`. The non-const `get_at` (`:1986-1989`) reinterpret-casts
  the storage to `bool&`; that mechanism is not ported. Explicit `0`/`1` values
  are resolved directly, and nil follows the const nonzero semantic already used
  by Ares nullable-bool vectors.

## Ares destinations

- Option declarations, typed values, defaults, metadata, and profile/project
  selection already live in
  `crates/ares-core/src/options/registry/definitions/table/pre_middle_filament.rs`,
  `.../tail_terminal_suffix.rs`, `options/filament_options/gcode_source.rs`,
  `options/gcode_fields.rs`, and `options/project_variants/filament.rs`; this
  slice reuses them without adding a parallel option model.
- `crates/ares-core/src/project_slice/gcode_emit/motion/options.rs`
  (`MotionOptions`) carries the resolved enable flag and coefficient string.
  `motion/options/build/fields/assemble.rs` resolves both from
  `gcode` at the current filament index with the same first-slot fallback used
  for other filament options.
- `crates/ares-core/src/project_slice/gcode_emit/motion/adaptive_volumetric.rs`
  ports `GCode::calc_max_volumetric_speed` with literal-space `std::getline`
  token sequencing (empty interior tokens included; no extra empty token after
  a final delimiter) and the shared C-locale `scalar_float_prefix` helper for
  prefix parsing (`"1.5abc"` -> `1.5`). Empty and unparsable tokens are
  skipped. `motion/features.rs` uses `min(raw_max, fitted)` when enabled, and
  only in its existing `base == 0.0` autospeed fallback before first-layer and
  slowdown-layer handling.
- Process-stderr diagnostics gap: upstream writes
  `Transformation failed: <token>\n` to `std::cerr` at `GCode.cpp:9190` before
  skipping a failed token; Native emits that line to process stderr and not to
  a logfile. Ares has no process-stderr channel from G-code generation. The
  existing typed `GCodeDiagnostic` callback
  (`SlicerContext::with_gcode_diagnostic`, `InvalidTool`/`HybridNozzle`) feeds
  the CLI `DiagnosticLog`, which writes only its configured
  `00000.log`/`--logfile`. Therefore Ares preserves the parsed values and
  complete G-code bytes but does not emit the upstream
  `Transformation failed: <token>\n` stderr line.
- `motion/path.rs` explicit-speed volumetric capping and `motion/overhang.rs`
  reference-speed computations keep using raw `max_volumetric_speed`.
  `motion/extrusion.rs` continues to provide
  `effective_flow_at_emission` for the existing `_mm3_per_mm` denominator.

## Included and deferred behavior

Included: selected-filament enable/coefficient resolution with first-slot
fallback; explicit `false`/`true` enable values and existing nullable-bool
nonzero semantics; literal-space `std::getline` token sequencing including
empty input, interior empty tokens from repeated spaces, and no trailing token
after a final delimiter; C-locale finite-decimal prefix parsing via
`scalar_float_prefix` (`"1.5abc"` -> `1.5`, leading whitespace skipped);
skipped empty and unparsable tokens; six-token and all-zero sentinels; the
cited polynomial evaluation order; `min(raw_max, fitted)` with `std::min`'s
raw-on-failure branch; consumption only when the resolved speed is zero;
admitted zero speeds from `internal_bridge_speed` `"0"`/`"0%"`; unchanged raw
limits for explicit speed caps, resonance avoidance, overhang reference
speeds, and all non-zero-speed paths; and the documented stderr gap for
skipped tokens.

Deferred: process-stderr emission of `Transformation failed: <token>\n` (no
G-code-generation stderr channel in Ares; complete G-code parity is preserved);
exact remaining `std::stod` edge semantics outside finite-decimal prefix
parsing (hexadecimal floats, digitless exponents, subnormal/underflow range
errors, overflow distinctions, and non-finite `inf`/`nan` tokens); non-finite
or negative fitted-speed behavior; direct JSON nil/nullable-inheritance
witnesses; the upstream non-const `bool&` reinterpret-cast mechanism;
arbitrary coefficient strings; multiple filaments, regions, or tool changes
beyond existing assembler selection; first-layer-only, raft, scarf,
variable-width, or arc-specific fits; and performance claims.

## Shipped-profile inventory (v2.5.0 resources)

A scan of all 14,964 JSON files under `resources/` found 260 files defining
`volumetric_speed_coefficients` (445 entries, eight distinct strings): 420
entries are the `"0 0 0 0 0 0"` default, nine are explicit `""`, and 16 entries
across six Bambu TPU H2S profiles are non-default six-number decimal
polynomials. None of the 16 non-default strings contains a malformed,
suffixed, prefixed, doubled-space, or outer-whitespace token. In total, 162
files define `filament_adaptive_volumetric_speed` (161 of the 260
coefficient-defining files and one other profile). That other profile,
`Meltingplot/filament/Extrudr PLA NX2 Matt.json`, is the only one that enables
the flag (`["1"]`) and defines no `volumetric_speed_coefficients`; the 161
overlapping files all leave it disabled. No shipped profile combines an enabled
adaptive flag with a coefficient definition.
