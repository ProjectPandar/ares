# Reset malformed values in embedded project settings

A saved 3MF with a valid `Metadata/project_settings.config` JSON object
can contain an individual option the decoder cannot read. For the two
failures below, replace only that option with its definition default and
record a configuration substitution. Load all other options normally,
including those that follow the malformed key. See
[the architecture decision](ard-project-settings-malformed-reset.md).

## OrcaSlicer boundary

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- `src/libslic3r/Format/bbs_3mf.cpp:2791–2810` reads the embedded project
  options through `ConfigBase::load_from_json`. `src/libslic3r/Config.cpp:886–895,1052–1058`
  detects inconsistent JSON array element types, logs the error and stops
  loading options; `:1151–1155` still returns success.
- `src/libslic3r/Config.hpp:1225–1229` clears a string vector before
  deserializing a non-append wire value. An unterminated quoted token fails
  `Config.cpp:173–212`. The throw in `:618–622` and catch in `:1166–1171`
  return a config-load error, but the archive member extractor logs the
  error without failing model import (`bbs_3mf.cpp:2042–2045,2805–2810,9571–9582`).
- Use the substitution model, not those recovery paths.
  `Config.hpp:240–280` defines `ForwardCompatibilitySubstitutionRule`,
  `ConfigSubstitution` (option definition, old wire value, replacement
  option) and `ConfigSubstitutionContext`. `Config.cpp:685–711` shows how a
  supported substitution uses the option definition default and records
  the original wire and cloned replacement. Native enables the rule for
  CLI project load (`src/OrcaSlicer.cpp:1378–1380,1737–1758`) and prints
  substitutions at `:1992` via `:520–533`, which also adds
  `config_value_substituted` to the result report. Native does not use
  this substitution mechanism for the two malformed inputs above.

## Rust destination

Apply the rule at the embedded 3MF settings read in
`crates/ares-core/src/project/load.rs`, using the per-option decoding and
`ConfigSubstitution` support in
`crates/ares-core/src/options/json_deserialize/substitutions.rs`.

1. For a recognized option with a definition default, recover from a
   rejected array with inconsistent element types, or a rejected string
   wire for a `coStrings` option. Reuse the array encoder and wire decoder
   to identify the failures; do not reinterpret a valid array as an error.
   Replace the whole option, not just a bad element, with the registered
   `PrintConfigDef` default decoded to that option's shape. For
   `upward_compatible_machine` and `different_settings_to_system`, both
   defaults are empty vectors (`src/libslic3r/PrintConfig.cpp:2220–2224,2256–2258`).
   Keep the default as a value, not as a missing key. Normal preset
   composition, resizing, validation and caller overrides still apply
   after the embedded settings load.
2. Make the repaired values available before copying embedded settings or
   extracting upward-machine metadata in `project/load.rs`. The stored
   settings, raw views used by profile selection, and the diagnostic-only
   `project_config_substitutions` read must agree. Any retained-project or
   upward-metadata path that reads that archive member separately and
   decodes these values uses the same embedded repair. Do not change the
   existing order of legacy handling or unrelated substitutions for valid
   values; do not reinterpret external preset reads as archive reads.
3. Record each reset once with the option key, original wire text (for an
   array, its compact JSON representation), and the serialized definition
   default. Preserve the existing substitution record ordering and warning
   timing. The CLI uses the existing `PositionalWarnings` stderr and Linux
   `config_value_substituted` result records. No new diagnostic channel.

## Routes and exclusions

The rule belongs to the shared archive reader, not a particular CLI
action or browser state. It covers `load_project` / `load_project_with`
and the `LoadedProfileProject` path: CLI `--export-settings` to file or
stdout, direct and subcommand saved-3MF slicing (embedded or explicit
presets, selected or all plates), and project exports that load those
settings rather than passing an archive through unchanged. In WASM it
covers saved-project scene loading, `profileSettings` and plater creation
with profiles through the shared core loader. Web `invalidValues` reports
post-load validation, not load substitutions (`PlaterSession::invalid_values`,
`web/app/src/state/actions.ts::invalidValuesWarning`); web display of resets
is deferred. Do not add UI or turn that validation API into a warning
channel for substitutions.

Malformed JSON documents or archives, unknown option names, other wire or
typed-value failures, standalone and embedded preset documents, model and
plate settings, and caller overrides keep their current handling. No
change to valid input serialization or diagnostic output.

## Verification

Generate a synthetic two-filament project at runtime. Include
`upward_compatible_machine: ["ok", 1]` and, in a separate variant,
`different_settings_to_system` containing an opening quote without a
closing quote. Use a known, non-default valid option before and after the
malformed key in lexical order; include a valid counterpart with only the
malformed option replaced by its definition default.

Run the same saved archive through Native and Ares settings export. Check
positive equality for every option actually preserved by Native before
the cutoff, using the Native valid counterpart to distinguish preserved
values from later defaulting or recomposition. Check all non-reset output
options against the valid counterpart, including the suffix Native loses.
Check each reset against the actual definition default at load and against
the valid counterpart after ordinary export composition. Verify the
`old_value` / `new_value` substitution and one CLI warning per reset
separately from the settings comparison; do not expect Native's log or
partial-config output for the recovered fields. Verify the saved-3MF slice
and shared core load against the valid counterpart, including a typed
default and preserved suffix. Keep existing whole-output comparisons for
valid inputs unchanged and run paired settings, project load and CLI
parity, including both Native configurations.
