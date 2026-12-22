# Placeholder empty, inactive-branch types and FloatOrPercent ratio resolution

Upstream: OrcaSlicer v2.5.0, commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## `empty(vector)` (`PlaceholderParser.cpp:1829-1840,2497,2333`)

`empty` is a zero-argument-result keyword whose grammar is `empty(` variable_reference `)`.
The `is_vector_empty` action:

- does nothing while `ctx->skipping()` (inactive ternary branch);
- otherwise throws `parameter of empty() is not a vector variable` at the
  `variable_reference` range when the reference has an index (`opt.has_index()`) or
  resolves to a non-vector option;
- otherwise produces `true` iff the vector's size is zero.

Ares parses the reference identifier and optional index expression, ignores
evaluation results in suppressed branches, rejects active indexed or scalar
arguments with the same message and identifier offset, and returns the boolean
emptiness. `empty` remains in `FUNCTION_KEYWORDS` so unknown-name parsing stays
unchanged. `size()` is the analogous existing action.

## `TYPE_EMPTY` / suppressed branches (`PlaceholderParser.cpp:314-317,2333,2477-2499`)

Upstream expressions start as `TYPE_EMPTY`; actions skipped inside an inactive
ternary branch produce no value or failure, and operator/function type checks
ignore `TYPE_EMPTY`. Ares already represents this with `Parser.suppressed: u32`:
each inactive ternary branch is parsed with the counter incremented, evaluation
errors are suppressed, and the resulting dummy operand is discarded when the
other branch is selected. `empty` follows the same rule: an inactive branch
accepts any parsed reference shape and its bad scalar/index argument does not
raise. Grammar failures remain grammar failures, as in upstream. No persistent
`TYPE_EMPTY` value is needed because Ares evaluates only the selected branch's
operand and discards inactive statement-list entries.

## `FloatOrPercent` storage and `ratio_over` metadata

Upstream `ConfigOptionFloatOrPercent` keeps `value` and `percent`
(`Config.hpp:47-55,1337,1362`). Ares config values previously parsed these
options through the untyped list path, losing the `%` tag as soon as the config
block was read. They now parse to `Value::Percent(v)` (or `Value::Number(v)`
when no `%` suffix), and `FloatsOrPercents` vectors keep element-level percent
tags. Registry kinds drive parsing; legacy `[name]` expansion serializes
`Value::Percent` back with `%`.

`ConfigOptionDef::ratio_over` has 38 assignments in `PrintConfig.cpp`; the same
mappings are exposed by `options::registry::option_ratio_over` (including the
indirect `infill_anchor_max` -> `sparse_infill_line_width`).

## Scalar resolution (`PlaceholderParser.cpp:1170-1232`)

`scalar_variable_to_expr` for `coFloatOrPercent`:

1. If the option key ends in `line_width`, resolve through
   `Flow::extrusion_width`.
2. If `percent` is false, emit the raw number.
3. Otherwise start at `value * 0.01` and repeatedly follow `ratio_over`.
   A missing or empty parent dependency throws
   `FloatOrPercent variable failed to resolve the "ratio_over" dependencies`
   at the variable reference.
4. A parent key ending in `line_width` multiplies by
   `Flow::extrusion_width(parent)` and stops.
5. A `coFloat` parent multiplies and stops; a `coFloatOrPercent` parent
   multiplies and, if percent, converts to ratio and continues upward.
6. Other parent types (including vectors) are not multiplied in the scalar
   path; resolution continues to the parent's `ratio_over` and eventually
   fails if no scalar/line-width terminal exists.

## Vector element resolution (`PlaceholderParser.cpp:1233-1325`)

`vector_element_to_expr` first throws `Indexing an empty vector variable`
for an empty vector. A bare `coFloatsOrPercents` reference selects index 0 for
one-element vectors and the current extruder otherwise; an indexed reference
uses the effective index (negative or out-of-range -> first element) and
throws the nil-element message for nullable nil. Percent elements resolve
like scalar values, except vector parents are also supported:

- `coFloats` / `coFloatsNullable` multiply by the parent element at index 0
  when its size is one, else at the originating element index, and stop;
- `coFloatsOrPercents` does the same, stopping for a non-percent parent and
  multiplying `parent.value * 0.01` for a percent parent before continuing up.

The originating element index is retained through `Ares` indexing rather than
being replaced by the current extruder. Unsupported bare vector kinds still
throw `Referencing a vector variable when scalar is expected`.

## Line-width graph (`Flow.cpp:27-116`)

`Flow::extrusion_width`:

- reads `nozzle_diameter` as the configured extruder element, rounding through
  `float` as upstream does;
- for `bridge_line_width`, returns a positive percent-derived or absolute
  value, otherwise falls back to `internal_solid_infill_line_width` and
  recurses;
- for a zero width, falls back to `line_width`;
- returns the nozzle-relative percent value when percent;
- when still zero, returns `auto_extrusion_width(role)` where perimeter,
  external perimeter, solid infill and infill roles use `1.125 * nozzle`,
  while support material/interface/transition and top-solid-infill use the
  nozzle diameter;
- otherwise returns the literal value.

Missing required options throw
`Failed to calculate line width of <key>. Cannot get value of "<dependency>".`.

## Ares destinations

- `crates/ares-core/src/project_slice/gcode_emit/value.rs` and
  `value/parse.rs`: percent-tagged values and config-block parsing.
- `crates/ares-core/src/options/registry.rs` and
  `options/registry/definitions.rs`: registry `ratio_over` metadata.
- `crates/ares-core/src/project_slice/gcode_emit/value/ratio.rs`: scalar,
  vector-element and line-width resolution.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/variable.rs`:
  reference resolution and retained element index.
- `crates/ares-core/src/project_slice/gcode_emit/expression/parser/call.rs`:
  `empty(vector)` and suppressed-branch behavior.

## Deferred / not included

- `VM104`/`VM109`, stealth/skippable time, and processor exclusion-volume
  conflict tracking remain outside this chain (stealth is deferred as
  unobservable; exclusion-volume conflict tracking is handed off to W11).
- Macro-block inactive statement lists are parsed structurally but not
  evaluated by Ares; only expression-level `TYPE_EMPTY` observable behavior is
  in scope.
- Error text localization and i18n catalogs are not ported.
