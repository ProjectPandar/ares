# ARD 0128: empty numeric vector elements and the INT_MAX nil sentinel

## Upstream boundary

- `OrcaSlicer/src/libslic3r/Config.hpp:932-958` (`ConfigOptionFloatsTempl::deserialize`)
  declares `double value; iss >> value;` and pushes `value` even on failbit. An empty item
  (`""` after `boost::trim`) fails before extraction writes, so the local `double` is read
  uninitialised (on the Native build it retains the previous stack value; an empty item
  repeats the previous element). This is undefined behaviour and stack-layout dependent.
- `Config.hpp:1116-1136` (`ConfigOptionIntsTempl::deserialize`) has the same uninitialised
  local `int value` for an empty item. A non-empty failed extraction stores 0; valid tokens
  keep their value; an overflowing token (`99999999999`) saturates to `INT_MAX`.
- `Config.hpp:1083,1140-1147`: non-nullable `ConfigOptionInts`/`ConfigOptionInt` uses
  `INT_MAX` as `nil_value()`; `serialize_single_value` throws
  `ConfigurationError("Serializing NaN")` for `INT_MAX`. Parsing keeps the value; only
  serialization throws. Native surfaces this as an uncaught abort (`-6`) in:
  - project/preset settings export (`ConfigOptionInts::serialize()`),
  - 3MF project export (`write_raw`/config serialization),
  - the G-code config block (`GCode.cpp:8244-8354` applied full-config serialization),
  - range-validation message formatting: `PrintConfig.cpp:12649-12660` calls
    `opt->serialize()` for any out-of-range `coInts` (e.g. `nozzle_temperature` max 1500),
    reached by `m_print_config.validate(true)` at `OrcaSlicer.cpp:4277` before every CLI
    action, including `--info`,
  - CLI override comparison/diff serialization (`Config.cpp:1953-1955`, `vserialize` in
    `same_value`/`OrcaSlicer.cpp:4203-4204`), so `--filament-map 1,99999999999` aborts on
    every route before actions.
- Native slice resets a single-extruder `filament_map` to `1` at
  `OrcaSlicer.cpp:6973-6980` before validation/slicing, so the same overflowing map slices
  normally on a one-extruder machine; `--info` for that option also succeeds because
  `filament_map` has no range metadata.

## Native evidence (2.5.0, `--debug 0`)

| Case | Native result |
|---|---|
| 3MF `filament_density [" 1.5 ","","0.85","1.24"]`, `--export-settings` | exit 0, exports `["1.5","1.5","0.85","1.24"]` (empty repeats previous) |
| 3MF `z_hop ["0.4","","","1.25"]`, `--export-3mf` | exit 0, exports `["0.4","0.4","0.4","1.25"]` |
| 3MF `filament_map ["1","99999999999"]` (or `2147483647`), `--slice 0/1`, `--info` | exit 0, G-code `; filament_map = 1` (or `1,1` for two filaments) |
| 3MF `filament_map ["1","99999999999"]`, `--export-settings`/`--export-3mf` | SIGABRT `-6`, `Serializing NaN` |
| Preset `machine.json filament_map ["+1","99999999999"]`, `--export-settings`/`--export-3mf` | SIGABRT `-6` |
| 3MF `nozzle_temperature ["220","99999999999"]`, any route including `--info`/`--slice` | SIGABRT `-6` (validation range message serialize) |
| Preset `pla.json nozzle_temperature ["220","99999999999"]`, every route | exit 0 (only first element used; `nozzle_temperature = 220,230`) |
| `--filament-map 1,99999999999`, every route | SIGABRT `-6` (CLI override diff serialization) |
| Preset `pla.json filament_density ["1.24","nil","","1.24"]`, all routes | exit 251 (`CLI_CONFIG_FILE_ERROR`, stderr empty, logged generic exception) |
| Preset with an empty numeric element | Native does not throw; Ares typed refusal (below) |

## Decision

- **Empty numeric vector element (UB):** embedded 3MF refuses at load with
  `option <key> has an empty numeric element; Native reads an uninitialized value
  (undefined behaviour)` (CLI exit 1 for slice/settings, 243 for `--export-3mf`).
  Preset files carry a typed `PresetOptionFailure { key, file, error }`, where `error`
  is the shared `LexicalError` (also returned by `wire::decode` and the numeric element
  decoders; `Ints` scalar CLI parsing uses the same `int_vector_element` decimal-prefix
  parser). `LexicalError::EmptyNumericElement` is the refusal: CLI prints the same
  `Error: option <key> has an empty numeric element; ...` on stderr and exits 1 (embedded
  route behavior), while core/API `Display` carries the readable refusal. Native-defined
  preset exceptions (`nil` in a non-nullable vector, invalid wire tokens) are the other
  lexical errors; core/API expose `profile option JSON is invalid: invalid Orca
  option <key>: <reason>`, while the CLI logs the Native generic-exception lines with the
  failing `file` label, keeps stderr empty, and exits 251.
- **`INT_MAX`/overflow:** parsed as the non-nullable integer value (no parse-time refusal),
  kept through slicing so single-extruder reset matches Native. The shared core
  `nil_sentinel_serialization_error(key)` (and `INTEGER_NIL_SENTINEL` constant for
  `INT_MAX`'s decimal spelling) produces the typed refusal
  `option <key> has an integer element equal to the nil sentinel; Native aborts serializing
  (Serializing NaN)` at the serialization/comparison boundaries listed above:
  - `options/config_export/value.rs` non-nullable `Ints` serializer (config block/collector,
    CLI override comparison),
  - `project/raw_settings/numeric.rs` raw config-block fallback,
  - `project/settings_export.rs` and `project/export/project_settings.rs` JSON export,
  - `options/validation/loaded.rs` range-validation error serialization (`PrintConfig.cpp:12660`),
  - CLI `--filament-map`/`--filament-nozzle-map`/`--filament-volume-map` sentinel check at
    setup (`Config.cpp:1953-1955`).
- **Included/deferred:** included typed refusals, single-extruder map reset before
  wipe-tower estimate/config block, CLI override parse saturation, and Native parity tests
  for the exit-0 cases. Deferred: Native's SIGABRT and stack-repeat UB output.
