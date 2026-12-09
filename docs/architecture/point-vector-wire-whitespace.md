# Point-vector wire whitespace

## Upstream owner

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Config.hpp:1619–1642`, defines `ConfigOptionPoints::deserialize`.
`src/libslic3r/Config.cpp:1007–1058` joins JSON string arrays for `coPoints`
with commas before handing them to that reader. The reader does not trim the
comma-delimited element. It splits each element at lowercase `x` and uses a
fresh `std::istringstream >> double` for each of the first two coordinates
(`Config.hpp:1628–1637`). Formatted extraction skips only classic C-locale
whitespace: space, horizontal tab, line feed, vertical tab, form feed, and
carriage return. A leading nonbreaking space (NBSP, U+00A0) is not skipped;
if there is no numeric prefix, that coordinate is zero. The other coordinate
is still read independently. Trailing nonnumeric text does not invalidate an
already extracted numeric prefix.

## Rust boundary

The [point-vector stream reader](point-vector-stream-deserialization.md)
implements the coordinate extraction in `Point2dList`. The registered
`OptionValueKind::Points` arm in
`crates/ares-core/src/options/model_config_deserialize/wire.rs` still uses
`split_flat`, which applies `str::trim` to each comma field. This removes
Unicode whitespace before the point reader can interpret it. The public
codec's `Points` arm in `crates/ares-core/src/options/decode.rs` also uses a
Unicode-trimming prefix helper for each coordinate.

For `Points` only:

- Preserve comma fields verbatim until coordinate extraction. Keep the
  existing delimiter semantics: empty wire has no elements, leading and
  interior empty fields are points, and a final delimiter does not add a
  field.
- Use classic C-locale whitespace for both coordinate reads in typed loading
  and in `decode_config_value_by_key`. Do not apply `str::trim` before those
  reads. Preserve the public codec's existing JSON shape and point encoding.
- Preserve the existing point reader's lowercase separator, prefix parsing,
  initialized zero, coordinate order, and rejection of extended-volume markers
  in typed loading. Do not change delimiter or marker handling in the codec.

## Verification

Use the stock Creality Ender-3 0.4 preset trio and placed cube via public
`--load-settings` and `--load-filaments`. Override only `start_end_points`,
registered as `coPoints` at `src/libslic3r/PrintConfig.cpp:5853`. Use one point
so it cannot drive the two-point filament-change path
(`src/libslic3r/GCode.cpp:332–335`).

| `start_end_points` JSON | Native footer | Purpose |
| --- | --- | --- |
| `["\u00a01.25\u00a0x0"]` | `0x0` | Leading NBSP blocks the first coordinate; prior Ares emitted `1.25x0`. |
| `[" 1.25 x 0 "]` | `1.25x0` | Classic space is still skipped; the ordinary point remains unchanged. |

The NBSP witness has already completed in both official and seeded Native
lanes with footer `0x0`. In the regression tests, compare complete ordered
G-code from both lanes, using only the existing generator-banner
normalization. Also pass the untrimmed wire through the public decode/encode
codec and compare its serialized points to the runtime Native footer, not a
stored golden. The NBSP comparisons must fail on the unchanged implementation
before the fix; the ASCII control and existing point-vector cases must remain
green. Register below an existing parity module; leave the parity root
unchanged.

## Deferred

Point-coordinate overflow and saturation, scalar `coPoint` and its `sscanf`
reader (`Config.hpp:1540–1590`), and `coPointsGroups` (`Config.hpp:1703–1773`)
are outside this slice. Do not change the shared `split_flat` behavior for
other kinds, other numeric-prefix consumers, typed point values, serializer
formatting, option metadata, or downstream point consumers.
