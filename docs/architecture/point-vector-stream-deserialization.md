# Point-vector stream deserialization

## Upstream owner

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Config.hpp:1619–1642`, defines `ConfigOptionPoints::deserialize`.
`PrintConfig.cpp:2911` registers `extruder_offset` as `coPoints`. The JSON
loader dispatches the option through the normal `set_deserialize` path
(`Config.cpp:985–987,1007–1058`), so a JSON string array is joined into the
same comma-separated wire consumed by `ConfigOptionPoints`.

Each comma-delimited element is initialized as `(0, 0)`. The element is then
split on lowercase `x`; each of the first two resulting coordinate strings is
passed to a fresh `std::istringstream` and extracted as a `double`. The
extraction is a numeric prefix read, not a whole-token parse. Native's
serializer emits lowercase `x` (`Config.hpp:1592–1601`).

`ConfigOptionPoint::deserialize` (`Config.hpp:1540–1590`) is a separate
`sscanf` implementation that requires both coordinates and accepts either a
comma or lowercase `x`; it is not part of this slice. `ConfigOptionPointsGroups`
(`Config.hpp:1703–1773`) has a similar inner loop but a distinct `#`-group wire
kind. There is no nullable `coPoints` alias in the cited upstream definitions.
Do not broaden this change to scalar points, point groups, or unrelated option
kinds.

## Rust boundary

The destination is the existing `Point2dList` implementation in
`crates/ares-core/src/options/config_types/point.rs`. Its sequence
`Deserialize` implementation (`:61–86`) calls `parse_vector_point` (`:152–157`)
for each JSON array element. The registered model-config wire dispatch reaches
this type at `crates/ares-core/src/options/model_config_deserialize/wire.rs:223`.

Replace only the strict element interpretation in this `Point2dList` path with
the defined `ConfigOptionPoints` behavior. Preserve the dedicated rejection of
extended volume markers (`|`, `;`, and `..`) before point parsing. Do not change
`Point2d`'s scalar parser, `Point2dGroups`, serialization, finite-coordinate
validation on typed values, or any caller that is unrelated to `OptionValueKind::Points`.

## Defined extraction behavior

The implementation must preserve the initialized-zero point and the two
prefix extractions described by `ConfigOptionPoints::deserialize`:

- Commas separate point elements. A lowercase `x` separates the first and
  second coordinate within an element. Uppercase `X` is not a separator.
- A missing second coordinate leaves `y = 0`. Thus `"12.5"` produces
  `(12.5, 0)`, while `"0X0"` reads `0` as the first coordinate and leaves the
  second coordinate at zero; the `X0` suffix is not interpreted as `y`.
- Each coordinate extraction consumes only the numeric prefix. For example,
  `"1.25x-0.5tail"` produces `(1.25, -0.5)`. A third lowercase `x` is not
  read because the upstream loop extracts at most two coordinates.
- An empty input has no elements. An empty element created by a leading or
  interior comma remains the initialized `(0, 0)` point. A trailing comma does
  not create an additional element under the upstream `std::getline` loop.
- If a coordinate stream cannot extract a numeric prefix, the initialized
  coordinate remains zero. Do not add whole-token parsing, require a second
  coordinate, recognize uppercase separators, or invent fallback behavior for
  inputs outside the behavior defined by the cited loop. Reject extended
  volume syntax before this loop as Native does for this option.

## Verification

Use the public CLI with the stock Bambu Lab P2S 0.2 nozzle machine preset,
its stock process and filament presets, and the standard cube input. Its
inherited `extruder_offset` value is `["0X0"]`; Native accepts it and emits
`extruder_offset = 0x0`, while the current Ares point-vector parser rejects
it. Compare the complete ordered output in both the official and seeded Native
lanes, normalizing only the existing generator identity/date line.

Use a stock Creality K1 0.4 nozzle machine preset with its stock process and
filament presets as the control; its `extruder_offset` is already lowercase
`"0x0"` and currently matches Native. The affected P2S witness and this
control must each match the complete Native file in both lanes after the
change. The public regression should additionally exercise the defined
missing-y, prefix-suffix, lowercase-separator, uppercase-`X`, and empty-token
cases through the registered `OptionValueKind::Points` boundary without
requiring any undefined Native behavior.
