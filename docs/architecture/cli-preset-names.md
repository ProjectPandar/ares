# CLI `preset_names` intake (store-only)

Admit `--preset-names` through the existing `Strings` CLI option path. Upstream
defines `preset_names` as `coStrings` in `PrintConfig.cpp:1171-1176` and
`:1276-1281`; `PhysicalPrinter` owns the only bookkeeping consumer, rewriting
the option from its physical-printer preset set at `Preset.cpp:4729-4747` and
reading it back at `:4781-4789` in the GUI physical-printer dialog. No slicing
or G-code path reads the option; `DynamicConfig::read_cli`
(`Config.cpp:1784-1790,1849-1855,1873-1894`) stores CLI operands and the
standard footer serializes the resulting values.

Native CLI therefore exits `0` for `--preset-names=Preset A;Preset B` and
emits one footer line `preset_names = "Preset A";"Preset B"` in both lanes,
with no other G-code or result change relative to the same argv without the
option.

## Ares destination

- `crates/ares-cli/src/args/strings.rs`: remove the `preset_names` row from
  `REFUSED`; the existing verbatim operand parser, `;` join in
  `print_options::resolve`, and core single-token vector decode admit the
  measured quoted/semicolon spelling unchanged.
- `crates/ares-core/src/options/registry/definitions/table/late_tail_final.rs:12`
  already defines `preset_names` as `Strings`; the existing footer
  serialization carries it once the CLI value is stored, so no core change is
  needed.
- Native-backed parity test: `cli_preset_names.rs` runs the cache-only staged
  saved-project fixture with stock `BBL`/`OrcaFilamentLibrary` caches and a
  local bundle preset, supplies `--preset-names=Preset A;Preset B`, and checks
  exit status, stdout/stderr, inventory, result comparison bytes, the Native
  footer line, and full G-code equality.

## Deferred

- `PhysicalPrinter` preset-set bookkeeping and the GUI physical-printer
  dialog (`Preset.cpp:4678-4697,4729-4747,4781-4789`) are GUI-only and not
  reachable from CLI or 3MF input; only the CLI store-and-serialize boundary
  is ported.
- `preset_name` (legacy physical-printer compatibility slot,
  `PrintConfig.cpp:1284-1289`) is untouched; it is not this CLI option.
