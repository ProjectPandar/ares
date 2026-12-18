# ARD: Empty point and enum vector CLI operands

## Upstream boundary

`src/libslic3r/Config.hpp:1574-1660` implements `ConfigOptionPoints::deserialize`.
Unless `append` is true it clears `values`, then loops over
`std::getline(is, point_str, ',')` (`:1628-1643`). An empty operand produces no
iterations and returns true with an empty vector. `ConfigOptionPoints::is_nil`
returns false (`:1589`), so an empty points vector still serializes as an empty
token.

`src/libslic3r/Config.hpp:2262-2298` implements
`ConfigOptionEnumsGenericTempl::deserialize`. It clears `values` on first use and
splits comma-separated items through `std::getline` (`:2267-2289`). An empty
operand produces an empty vector and returns true. The enum vector inherits
`ConfigOptionIntsTempl::is_nil` (`:1084-1086`), where an empty vector is nil, so
the footer omits the empty enum line.

`src/libslic3r/Config.cpp:1849-1916` consumes the next argv token for vector
options when no attached value is present, including an empty token. In
`DynamicConfig::read_cli` the first occurrence clears stored defaults
(`:1873-1876`) and passes every operand to `deserialize(vector_value, true)`
(`:1882-1899`). Empty point and enum operands therefore replace stored defaults
with an empty vector; repeated non-empty operands contribute their elements as
before.

This is not the empty `FloatsOrPercents` case. `ConfigOptionFloatsOrPercents`
leaves a local parsed value uninitialized when an empty token is encountered,
so its output comes from C++ undefined behavior and the CLI keeps rejecting a
wholly empty `FloatsOrPercents` operand. The point and enum loops have zero
iterations and are fully defined during deserialization.

## Downstream empty-vector reads

The accepted empty vectors reach a small number of downstream indexed reads. A
saved project whose pre-override value differs from the registered default was
used to distinguish the possible values on both reference lanes; repeated runs
in each lane produced identical normalized G-code.

- `extruder_offset`: saved override `10x5`, registered default `0x0`. An empty
  `--extruder-offset` produces output identical to the registered-default
  control, not the saved `10x5` offset. Ares already returns the deterministic
  registered default from `crates/ares-core/src/project_slice/gcode_emit/offset.rs`
  when the vector is empty.
- `overhang_fan_threshold`: saved override `0%`, registered default `95%`. An
  empty `--overhang-fan-threshold` produces the same `M106` fan schedule as the
  `95%` save and differs from the `0%` save by the overhang transition lines.
  Ares already selects `RawOverhangFanThreshold::default()` (`95%`) in
  `crates/ares-core/src/project_slice/gcode_emit/motion/options/build/fields/assemble.rs`
  when the vector is empty.

Upstream these two sites use `ConfigOptionVector::get_at` (`Config.hpp:675-681`),
which has only a compiled-out assertion before falling back to `values.front()`
on an empty vector. The stale values observed in Native are a Native result
from undefined behavior, not a stable contract. Both measured outcomes are
stable across lanes and runs and no native crash occurs, so the port reproduces
the measured results through explicit registered-default fallbacks and never
reproduces the stale-read mechanism.

The remaining empty vectors do not index empty storage: `bed_exclude_area`,
`head_wrap_detect_zone`, and `start_end_points` are iterated or size-checked by
their consumers, `start_end_points` falls back when its size is not two, and
`extruder_nozzle_volume_type` has no slicing consumer.

## Ares boundary

`crates/ares-cli/src/args/points_groups.rs::parse_points_operand` already passes
an empty operand through to the lenient core decoder, but
`crates/ares-cli/src/args/print_options.rs::resolve` rejects any empty collected
non-integer vector with
`<key>: float-or-percent vector override must contain at least one element`.

`crates/ares-cli/src/args/print_options/operands.rs::parse_enum_operand` and
`parse_enum_nullable_operand` call `parse_nullable_vector_operand`, which rejects
an empty item list with
`expected a comma-separated list with at least one element` before clap
admission.

The core wire decoder already accepts empty point and enum vectors
(`crates/ares-core/src/options/model_config_deserialize/wire.rs`). The config
footer serializer currently emits empty non-nullable enum vectors as an
ordinary empty token instead of marking them nil.

## Decision

1. The CLI accepts an exact empty operand for `Points`, `Enums`, and
   `EnumsNullable` as contributing zero elements, mirroring the existing
   empty-integer-vector operand behavior. Non-empty validation, trailing comma
   handling, and repeated-operand append order are unchanged. Empty
   `FloatsOrPercents` operands remain rejected.
2. The resolver permits an empty collected value for `Points`, `Enums`, and
   `EnumsNullable`, in addition to `Ints` and `IntsNullable`. Other option kinds
   keep the non-empty requirement.
3. Empty enum vectors are serialized as nil and omitted from the config footer,
   while empty point vectors keep an empty token and footer line. This applies
   to both typed and raw config entries.
4. Empty-vector downstream reads use the deterministic registered-default
   results measured above: `0x0` for `extruder_offset` and `95%` for
   `overhang_fan_threshold`. The measured-result rule is stable across both
   reference lanes and is the only property ported from the undefined-behavior
   sites.
