# Direct CLI print-config overrides

## Rewrite boundary

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Port the command-line input side of `libslic3r/Config.cpp:265–282,1784–1916`
(`ConfigOptionDef::cli_args`, `DynamicConfig::read_cli`) as a registry lookup
and dispatch by option kind. Use the existing port of `ConfigBase::apply_only`
(`:484–524`) to apply the parsed values. The adapter call sites are `OrcaSlicer.cpp:8203–8247`
(`CLI::setup`) and `:1352–1353,4157–4226,6924–6932` (`CLI::run`). This
adds a way to populate `ConfigOverrides`, not another configuration store
or slicing flow. This design comes from W6 `97ad1729d0d46017f9ba1aa718291d03ab758990`; the delivery scope below is for B85.

## Native option admission and parsing

- `DynamicPrintAndCLIConfig::PrintAndCLIConfigDef`
  (`libslic3r/PrintConfig.hpp:2528–2540`) combines print, action, transform
  and miscellaneous definitions. An empty `ConfigOptionDef::cli` derives
  a spelling by replacing `_` with `-`; an explicit string supplies
  `|`-separated spellings; `ConfigOptionDef::nocli` supplies none. Being a
  known project key is not enough. For example, `different_settings_to_system`
  and `extruder_variant_list` are `nocli` (`PrintConfig.cpp:2255–2258,6326–6331`).
- `cli_params` is a help metavariable (`Config.cpp:430–434`), not a hidden
  set. The print-option help section is commented out in
  `OrcaSlicer.cpp:8319–8327`; accepted print keys need not appear in help.
  The sets at `:1409,1432,1455` are separate, action-local compatibility
  allowlists, not part of `read_cli`. The inspect actions check other
  actions; `--export-settings -` checks actions and transforms and rejects,
  for example, `--slice` or `--scale`. A print override is not an action or
  transform. `CLIActionsConfigDef` (`PrintConfig.cpp:12711–12894`) owns
  `slice`, `help`, `inspect-mesh`, `inspect-paint` and `export-settings`;
  `CLITransformConfigDef` (`:12896–13062`) owns such flags as `arrange`,
  `rotate` and `scale`; `CLIMiscConfigDef` owns `load-settings`,
  `load-filaments`, and `outputdir` (`:13064–13153`). None belong in the
  print override map. `CLI::setup` classifies the action/transform options
  using their definition membership, in first-occurrence order.
- `read_cli` accepts `--key value` and `--key=value`. Native also strips a
  single leading dash; `--` ends option parsing. Repeated scalars replace
  the previous scalar. `coPercent` reads a number with optional `%` and
  writes it with `%` (`Config.hpp:1253–1272`); enum values are the defined
  serialized names, not display labels. Scalar strings do not get a second
  unescape pass after the shell. Other scalars use `set_deserialize_nothrow`
  with forward-compatibility substitution disabled.
- For `coBool` and `coBools`, bare means true; a nonempty `=value` uses
  `normalize_cli_bool_value` (`Config.cpp:1754–1782`). Native recognizes
  `1/0`, `true/false`, `yes/no`, `on/off` and `enabled/disabled`, ignoring
  case and trimming each item. A separate token after a bool flag is not
  consumed as its value. `--no-<key>` is not implicit negation: that branch
  is commented out, so a `no-` spelling must be a literal definition.
- The first vector occurrence clears its default. Repeated occurrences
  append in argv order via `deserialize(value, true)`, not by appending to
  the subsequently loaded preset. `coInts` and `coFloats` use comma-separated
  elements; `coFloats` trims elements and permits `nil` only for nullable
  definitions (`Config.hpp:932–956`). `coStrings` instead uses `;` with
  C-style unescaping inside quoted fields (`Config.hpp:1225–1229`,
  `Config.cpp:173–232`); commas in strings are not delimiters. Boolean
  vectors append true for a bare occurrence or deserialize a normalized
  comma list. Returned false or a vector deserialize exception produces
  `Invalid value for option --<key>` on stderr.
- An unknown spelling, including a print definition with no CLI spelling,
  produces `Invalid option --<spelling>`. A value-taking option with no
  value token at the end produces `Need values for option --<spelling>`.
  For `read_cli` failures, `CLI::setup` adds a blank stderr line and prints
  help to stdout; `CLI::run` adds `setup params error` on stderr and returns
  `CLI_INVALID_PARAMS` (`-2`, POSIX status `254`;
  `OrcaSlicer.cpp:1329–1333,8203–8211,8297–8332`,
  `libslic3r/Utils.hpp:26`). This path does not write `result.json` or slice
  output. Typed values rejected by the subsequent `validate(true)` instead
  use the `Params in command line error:` diagnostic at `:8228–8247`, still
  before model or preset loading. An action-local rejection after setup can
  have the same status but writes `result.json` on Linux.

## Application and output

`m_extra_config.apply(m_config, true)` and `normalize_fdm()` at
`OrcaSlicer.cpp:1352–1353` prepare the print-side input; they do not modify a
loaded project. The effective order is defaults and the saved project,
then explicitly loaded machine/process/filament presets, then the direct
CLI edits. STL has no saved project settings and uses the selected explicit
presets. The late write is `m_print_config.apply(m_extra_config, true)`
(`:4168`, after preset-loading and composition); plate config is applied
and then CLI values reapplied to the plate copy at `:6924–6926`. This is
not an object/region override. It is independent of where load flags appear
relative to print flags in argv.

The late write records `different_settings_to_system` before the next FDM
normalization (`:4157–4226`). Only supplied print keys participate. An
absent loaded key counts as changed; an equal one does not. Vectors compare
serialized elements, falling back to the first element for an out-of-width
index. Changed keys are appended once, in sorted key order, to the preset
owner's columns (process, all filament slots, or printer), preserving
existing entries. Saved-project export carries this config and dirty state
into the archive; reopening can then retain changes rather than restoring
system preset values. Archive writing itself is outside this slice.

The G-code config block serializes the applied print configuration, including
the overridden values and the dirty columns, through
`libslic3r/GCode.cpp:4913–4928,8272–8376` (`GCode::append_full_config`). This
is not a change to footer formatting. Linux `result.json` reports numeric
`layer_height`, `wall_loops` and `sparse_infill_density` from the global
`m_print_config`, not from the argv strings or the plate copy
(`OrcaSlicer.cpp:535–574,6924–6932,8132–8136`). The result does not dump all
print keys; `brim_type` and `nozzle_temperature` are not new result fields.

## Saved-route print option admission

The existing registry-driven intake owns option-kind admission, operand grammar,
`ConfigOverrides` construction, and the shared numeric-vector decoder. This
change does not add a parser, decoder, key-specific flag, or alter the existing
direct-STL route. On the current main tree, widen only route admission and
handoff for the existing saved-project consumers below.

- Admit the already-supported shared print-option bag for a positional saved
  3MF with ordinary `--slice 0` or positive `--slice N --outputdir out`, for
  `--slice N --export-3mf exported.3mf` using the existing selectors, for
  unsliced `--export-3mf exported.3mf`, and for `--export-settings=-` (or an
  explicit settings destination) without a slice action. Preserve each
  route's current action, selector, output, refresh, load, arrangement, and
  `--min-save` restrictions. Do not widen STL, CAD, inspect, resident-session,
  multi-model, output-directory, or new preset/replacement combinations.
- Reuse `DirectSliceArgs.print_overrides` as the one validated bag. The saved
  route must combine it with existing dedicated filament-map and
  nozzle-volume arguments without a second parser or configuration store.
  Apply the bag after the loaded project and existing preset/refresh
  composition, before validation and slicing; for selected plates reapply the
  same effective bag at the existing plate-local stage. Native's order is the
  contract: `OrcaSlicer.cpp:4157–4225` applies CLI edits after loaded presets
  and records generic dirty ownership, while `:6924–6932` reapplies the CLI
  edit after plate-local settings. Existing action flags remain route
  controls, not print keys.
- Pass the same effective configuration through ordinary saved slicing,
  sliced saved 3MF export, unsliced saved 3MF export, and effective-settings
  export. It must drive G-code, reports, project-settings archives, and dirty
  columns from one application. Do not patch an archive or report after
  serialization. Existing sliced-export archive rules remain: strict member
  count/order and headers, independent G-code MD5, complete normalized G-code
  and report, original plate IDs, no loose G-code, and only the standing
  complete-object
  permutation allowance.
- Preserve the existing parser diagnostics and unsupported-kind boundary on
  these routes. A recognized option with a registry-admitted vector kind is
  the primary witness; scalar kinds observed in the measured Native premise
  are evidence only and are not added unless the existing parser already
  admits them. Unknown, hidden, deferred-kind, malformed, and missing-operand
  behavior remains unchanged. Validate before opening the positional project
  or preset files.

### Saved-route witnesses

Use the measured premise's saved single-plate X1 Carbon fixture and
`tests/parity/custom-gcode-overview/two-plates.3mf`; run identical argv
Native-first in official and seeded lanes. Retain omission controls and
rerun the existing direct-STL vector controls on every newly admitted saved
consumer. The primary witness is `--filament-density 1.4`, a registry
`Floats` vector, on:

- `--debug 0 --slice 1 --outputdir out --filament-density 1.4 saved.3mf`,
  with two-plate `0` and `2` selector controls;
- `--debug 0 --slice 1 --export-3mf exported.3mf --filament-density 1.4 saved.3mf`,
  retaining the existing selectors and archive assertions;
- `--debug 0 --export-3mf exported.3mf --filament-density 1.4 saved.3mf`; and
- `--debug 0 --export-settings=- --filament-density 1.4 saved.3mf`.

Native changes effective filament density and its filament dirty column; the
selected sliced routes change all selected plate payloads while retaining
original IDs. Ares must produce the same settings, dirty columns, G-code,
reports, and archive payloads under the existing comparators. Include a
second already-admitted registry kind, such as `--nozzle-temperature 215`,
and repeat the existing single, joined, repeated, reverse, and equal-value
vector controls where that route consumes G-code. Do not claim scalar
`--wall-loops` or `--layer-height` support from the premise alone.

## B85 slice 1: Float vectors on direct STL

Admit only non-nullable `coFloats` definitions in the common/FFF registry with a Native CLI spelling. Scope: one STL with explicit preset lists, top-level `--slice 0 --arrange 0 --outputdir DIR`, and no export. Explicit filament-slot selection remains available. Both `--key value` and `--key=value` accept complete finite numeric tokens, comma-separated where needed. Clear the argv vector defaults on first occurrence; append in argv order without appending to the preset values.

- Derive spellings from `ConfigOptionDef::cli` in `scripts/gen-configdef/{fields,parser,output}.mjs` via `gen-configdef.mjs`. Honor `nocli` and explicit aliases, not preset-only aliases. Keep CLI spellings alongside the compact core option registry without changing compressed UI metadata. Classify with `option_definition` and `option_metadata`. Filament density and cost are witnesses, not an allowlist.
- Extend the shared top-level Clap command used for the first parse and the destination/orientation diagnostic reparses in `args.rs` and `args/saved_transform.rs`. Existing CLI action, transform and preset flags keep ownership. Preserve positionals and the `--` terminator; no per-key Clap fields, subcommand registration or change to action order.
- Collect an ordered string array per supplied key. Pass the map to `ConfigOverrides::from_json` and `validate_cli_config` before input or preset I/O. Pass it to the existing loaded-preset `LoadSettingsSliceRequest` in `direct_stl.rs`. `project/domain/profile_input/stl_settings.rs::compose` already applies the overrides and records dirty columns. Do not add another merge or change the saved route’s dedicated override construction.
- Unknown and `nocli` spellings and registered but **deferred kinds** keep the current rejection (exit 2, no artifacts). Reject coFloats overrides on unadmitted routes rather than discarding them. Reject missing or malformed operands before input or preset loading.

Deferred: `Float`, `FloatOrPercent`, `Percent`, `Int`, enum, scalar bool, string and point kinds, and vector kinds not covered by the B85 slices below (including other nullable vector kinds and quoted `coStrings`); SLA; single-dash spellings; empty or partial numeric token compatibility and exact Native setup diagnostics; saved 3MF, CAD, default-profile, multi-model, arranged, nonzero selector, exports and inspect actions, per-object edits, and the `ares slice` subcommand. JSON `--overrides` is unchanged.

## Slice 1 witnesses

Use the two-slot Ender-3 direct-STL fixture with `--load-filament-ids 2`. Both official and seeded lanes compare identical argv (except executable), complete G-code after only producer-banner removal, full JSON after only elapsed-time normalization, exit, and exact inventory. Check serialized vector order and `different_settings_to_system` in the footer. Include omission, single and joined `--filament-density`, repeats across `--slice`, reverse joined and reverse repeat (including attached syntax). Use a whole-output single `--filament-cost` control (PrintConfig.cpp:3627) to guard against a density-only adapter. `--filament-start-gcode` remains rejected with exit 2 and no artifacts. Check missing/malformed values and unsupported routes before opening the model; guard known flags, positionals and `--`.

Qualify new premises Native-first in both lanes with identical argv. After the spec commit, add tests only, compile-check the parity binary, and report both lanes’ failing-first results before production edits. Keep core override and preset-loading fixtures unchanged.

## B85 slice 2: Integer vectors on direct STL

Starting from `722ef63f7d`, admit non-nullable `coInts` (`OptionValueKind::Ints`) on exactly the slice 1 route. Keep generated spellings, dedicated flag precedence, append order, and the `ConfigOverrides` handoff. Choose the operand decoder in `args/print_options.rs` by registry kind; no key list, new action field, or growth to the 400-line `args.rs`. Do not change preset/project wire decoders or other kinds. `Config.cpp:1843–1894` consumes the operand and appends each occurrence after clearing defaults once; `Config.hpp:1116–1155` supplies the comma-separated integer decoder.

Accept complete signed decimal `i32` elements, with surrounding whitespace trimmed, except the reserved `INT_MAX` sentinel. Support both `--key value` and `--key=value`. Pass the ordered string arrays through `ConfigOverrides::from_json` and `validate_cli_config` before I/O. A representable value outside an option's bounds, such as `--nozzle-temperature -1,220`, reaches the shared range gate rather than being treated as a malformed operand (`OrcaSlicer.cpp:8228–8247`). Scoped setup rejections still exit `2` without artifacts; exact Native setup diagnostics stay deferred.

Native edge behavior intentionally outside this slice:

- `210,nope` was accepted as `210,0` in both Native lanes: the stream extraction in `Config.hpp:1129–1135` stores the value without checking failure. Defer this coercion because `nope` is malformed input. Empty elements and partial decimal tokens are also deferred.
- `2147483648` aborted in both Native lanes with exit `134` and `ConfigurationError: Serializing NaN`. Defer this overflow crash path; reject values that do not fit in `i32` without porting the abort.
- `INT_MAX` is `nil_value()` even for this instantiation (`Config.hpp:1083`), and serializing that value for a non-nullable vector throws (`:1143–1150`). Exclude the numeric sentinel and literal `nil` rather than admitting a configuration that enters that error path. Nullable integer vectors remain deferred.

Use the slice 1 two-slot fixture in both lanes. Require full-output parity for single, joined, repeated, reverse joined and reverse repeated `--nozzle-temperature` (`PrintConfig.cpp:8064`), including `+210` and attached syntax. Check the footer and that the slot-2 nozzle command changes from `M104 S220` to `M104 S210` in reverse order. Equal `200,200` keeps empty dirty columns. `--cool-plate-temp=55` (`PrintConfig.cpp:1351`) is the different-key control of the same kind and changes `M140` as well as the footer. Retain omission and float-vector controls, plus Ares-only early rejection for malformed, overflow, reserved sentinel, missing and out-of-range operands.

## B85 slice 3: Boolean vectors on direct STL

Starting from `2224a07e5e`, admit non-nullable `coBools` (`OptionValueKind::Bools`) on the same explicitly preset-loaded direct-STL route. In `args/print_options.rs`, select the optional attached-value grammar by registry kind, preserving generated spellings and dedicated flag precedence. A bare flag or explicit empty `=` appends one true element. No following token is consumed as a value (`Config.cpp:1830–1849,1864–1894`). A nonempty attached list uses the existing `booleans::native_bool` vocabulary on each trimmed, case-insensitive element: `1/0`, `true/false`, `yes/no`, `on/off`, and `enabled/disabled` (`Config.cpp:1754–1782`). Canonicalize to `1`/`0` for `ConfigOptionBoolsTempl::deserialize` (`Config.hpp:2017–2067`). Repeat in argv order; replace rather than extend the loaded preset vector. Reuse the existing `ConfigOverrides` path and scoped validation. Do not change numeric argv grammar, core decoders, action flags, or `args.rs`.

Two measured Native differences remain deferred:

- **Invalid values:** `--enable-pressure-advance=treu` and `=nil` produce Native `Invalid value for option --enable-pressure-advance`, exit `254`, no artifacts. Ares rejects with exit `2` and no artifacts. This slice does not change Ares's setup status or match Native's diagnostic text.
- **Detached token:** `--enable-pressure-advance false` leaves `false` positional. On the measured route Native rejects the resulting inputs at exit `254` and writes **only** `result.json` with `return_code: -2` and `Invalid parameters to the slicer.` Ares also keeps the token positional, but rejects the unadmitted route with exit `2` and no artifacts. Do not port Native's report-only route here.

Unknown spellings such as `--no-enable-pressure-advance` remain unknown. Implicit negation, nullable booleans, scalar bools, malformed list edge cases and other deferred kinds are out of scope. In both lanes, compare complete normalized output for bare, `=On`, empty `=`, joined and repeated pressure-advance values in both orders, equal `0,0`, and the independent `--slow-down-for-layer-cooling=0` control (`PrintConfig.cpp:2946,2304`). Forward `0,1` produces the active slot's `M900 K0.04` absent in reverse `1,0`; equal values leave dirty columns empty. Retain omission/int-vector controls and assert early Ares rejections without artifacts or datadir creation.

## B85 slice 4: Percent vectors on direct STL

Starting from `c525a73340`, admit non-nullable `coPercents` (`OptionValueKind::Percents`) on the same explicitly preset-loaded single-STL route. Use the existing kind dispatch in `args/print_options.rs`, generated spellings, dedicated flag precedence and `ConfigOverrides` handoff. No witness-key list, widened route, or changes to preset/project wire decoders or `args.rs`.

Accept `--key value` and `--key=value` with complete finite comma-separated numbers, allowing one trailing `%` per element and trimming surrounding whitespace. `%` is optional syntax for this kind, not a distinction between absolute and relative values. `Config.hpp:1281,1298–1329` inherits the numeric vector decoder (`:932–957`) and always serializes concrete elements with `%`. Preserve order within and across occurrences; the first occurrence replaces the preset vector instead of appending to it (`Config.cpp:1843–1894`; `OrcaSlicer.cpp:4157–4226` applies the resulting override). Well-formed values outside the option's bounds reach the existing range gate (`OrcaSlicer.cpp:8228–8247`, `PrintConfig.cpp:12620–12661`), still before input I/O.

Deferred Native behavior:

- **Malformed-prefix stream coercion:** Native accepts `100%,99.5%junk` and serializes it as `100%,99.5%`. Ares rejects partial or malformed elements rather than replicating that extraction behavior.
- **Nil and missing-operand diagnostics:** For `100%,nil` and a terminal `--filament-shrink` without an operand, Native exits `254` without artifacts and prints `Invalid value for option --filament-shrink` or `Need values for option --filament-shrink`, respectively. Ares keeps its early exit `2` with no artifacts; exact Native diagnostics and setup status are deferred.

Use the two-slot fixture in both lanes. Compare complete normalized outputs for `--filament-shrink` (`PrintConfig.cpp:3295–3306`): single, joined, repeated, reverse joined, reverse repeated, and equal `+100,100%` with no dirty columns. Check canonical percent footer, both dirty filament columns for changed values, and the order-dependent first XY move. The independent `--retract-before-wipe=35%` (`:6118–6124`) changes the machine dirty column and motion. Retain omission and boolean-repeat controls, plus early Ares rejection for malformed prefix, nil, missing and out-of-range operands.

### Shrinkage selection before transforms

The parser-only tip preserves both vector elements and the dirty columns but previously disabled compensation whenever any configured slots disagreed. Port `Print::update_shrinkage_compensation` (`PrintApply.cpp:1267–1334,1947–1959`) separately from argv transport. Keep the uniform configured-pair fast path. Otherwise, before building print-object transforms, collect the conservative logical-slot union for printable objects: all six feature assignments on every model part, on each layer-range overlay, and on each modifier applied to those parents, irrespective of feature enablement or geometric overlap (`PrintObject.cpp:4395–4450`). Include volume/object assignments, painted slots, positive layer-range selectors, enabled support/raft selectors, and plate tool changes (`Model.cpp:2690–2742`, `Print.cpp:706–805`). Expand mixed slots, add an eligible wipe-tower slot, then expand again (`FilamentMixer.cpp:520–537`, `Print.cpp:795–803`).

If that union is nonempty and its XY/Z pairs agree, take both factors from its first slot (per-vector out-of-width fallback to the first element). Otherwise, use identity. Resolve the pair once from the applied settings and reuse it for candidate transforms and Z planning/height validation. Do not use the later, feature-gated usage collector, special-case argv or rewrite preset vectors. Keep existing belt transform semantics. The four ordered two-slot shrink cases exercise this consumer with only slot 2 participating; keep their assertions unchanged.

## B85 slice 5: Concrete float-or-percent vectors on direct STL

Starting from `860145fd17`, admit `coFloatsOrPercents` (`OptionValueKind::FloatsOrPercents`) on the same explicitly preset-loaded STL route. All 13 definitions in the pinned registry are nullable. Select the kind in `args/print_options.rs` without a key list, while keeping the previous kinds non-nullable. Keep generated spellings, dedicated flag precedence, `ConfigOverrides`, and the existing route and setup validation.

Accept `--key value` and `--key=value` through the existing `wire.rs` `float_or_percent_vector_element` port. It trims comma elements, extracts the C-locale numeric prefix, retains the presence or absence of `%` anywhere in the element, writes zero for a nonempty element whose stream extraction fails, omits a trailing empty field, and preserves nullable `nil` in place. Unlike `coPercents`, the unit bit determines whether each element is absolute or relative (`Config.hpp:1420–1478,1531–1532`). Preserve element and occurrence order, replacing the preset vector (`Config.cpp:1843–1894`; `OrcaSlicer.cpp:4157–4226`). Native's general numeric range dispatch omits this vector kind (`PrintConfig.cpp:12620–12661`); do not add a separate bounds check. Leading or interior empty fields and a first/sole `nil` travel value are upstream UB and are rejected at the CLI boundary per `docs/architecture/2026-12-08-float-or-percent-vector-ub-addendum.md`. Tail/middle `nil`, singleton non-travel `nil`, prefixes, trailing junk, nonempty extraction failure and trailing delimiters are in scope. An empty detached operand contributes zero elements and preserves earlier occurrences. Reject a final zero-element vector before input I/O because indexed consumers require a first entry (`Config.hpp:676–682`). The attached-empty `=` case that consumes a subsequent option token is a separate `read_cli` behavior, outside this element port. Do not change consumers or project/preset wire handling.

Use both lanes and the same two-slot fixture. Compare the entire result for `--initial-layer-travel-speed` (`PrintConfig.cpp:4095–4104`) and `--small-perimeter-speed` (`:2712–2723`): absolute and percent singletons and mixed joins and repeats in both orders. Travel `35%`, `35`, and reversed `25,35%` distinguish `G1 Z.6 F3150`, `G1 Z.6 F2100`, and `G1 Z.6 F1500`. Explicit `100%` preserves motion but marks the process dirty column because the loaded process omits the key. The small-perimeter fixture leaves the threshold disabled; its footer and process dirty column witness application without claiming a motion change. Retain omission and repeated `coPercents` controls. Remove the earlier unknown-kind assertion for the concrete vector. Do not add the leading/interior-empty or first/sole-travel-nil UB inputs to parity fixtures.

## Shared float and percent vector intake on direct STL

OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` routes `ConfigOptionFloats` and `ConfigOptionFloatsNullable` to `ConfigOptionFloatsTempl::deserialize` (`Config.hpp:932–958,1015–1016`). `ConfigOptionPercents` and `ConfigOptionPercentsNullable` inherit that same deserializer and add `%` when serializing concrete elements (`Config.hpp:1281,1298–1309,1326–1335`). The Ares registry calls these four kinds `Floats`, `FloatsNullable`, `Percents`, and `PercentsNullable`. Admit their concrete operands through one parser selected by kind in the existing direct-STL print-option intake. Do not special-case keys or add a route. The float-or-percent union has its own Native deserializer (`Config.hpp:1420–1478`); its unit bit and existing intake stay unchanged.

For both attached and detached operands, split on commas without generating a field after a final delimiter. Trim and extract a finite C-locale numeric prefix per element, reusing the existing stream number parser. `Config.hpp:941–955` does not require extraction to consume the suffix, so `101%,99.5 percent,` has two elements. Normalize each concrete percent to a number with `%` regardless of input suffix; floats get no unit. Replace the preset vector once and preserve element order across occurrences (`Config.cpp:1865–1894`). Apply the existing `ConfigOverrides` setup validation before input I/O. A non-empty element with no numeric prefix is defined Native behavior: stream extraction stores zero, so `abc` and `x%` become `0` for floats or `0%` for percents before the existing range gate. Empty operands and empty comma fields are excluded as upstream undefined behavior by `docs/architecture/2026-12-08-float-or-percent-vector-ub-addendum.md`; the CLI keeps a typed refusal for them. Overflow, literal `nil` on non-nullable kinds, preset and project decoding, flag recognition outside the admitted route, and downstream consumers do not change.

Use the synthetic two-slot fixture in both reference lanes. Compare status, inventory, complete normalized G-code and report. For `coPercents` exercise a final delimiter, a quoted unit word, repetition across `--slice`, text after `%`, and the second key `retract_before_wipe` (`PrintConfig.cpp:3295–3306,6118–6123`). Keep omission and canonical operand comparisons and early malformed, nil, missing and range rejection checks. Cover each other instantiation with a numeric-prefix and final-delimiter operand: `filament_density` (float, `PrintConfig.cpp:3499`), `filament_ironing_spacing` (nullable float, `:4203–4213`), and `filament_ironing_flow` (nullable percent, `:4191–4201`). Assert canonical footers and dirty columns; the shrinkage cases also check the first XY move, and the wipe case checks the retract feedrate.
## Scalar Float kind on direct STL and saved routes

Admit `OptionValueKind::Float` definitions in the same registry-driven dispatch. The pinned registry holds 200 `Float` definitions and none of them is `nocli`; the dispatch admits each one that carries a generated spelling not already owned by a dedicated argument, so no count is hard-coded and no key list is introduced. A spelling already owned by a dedicated argument keeps that argument.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `layer_height` (`PrintConfig.cpp:1134-1140`, `coFloat`, minimum 0) is accepted as `--layer-height`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key value` and `--key=value` (`:1816-1820`), rejects unknown spellings (`:1825-1828`), and records supplied keys in argv order (`:1865-1871`). `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8203-8211`); CLI values are applied to the print config after loaded presets (`:4166-4168`).

Route coverage declared before implementation: the shared dispatch parses the spelling on every route, but on the base used for this slice the saved-project route rejects print options at the route gate in `resolve()` unless the saved-route admission described in the preceding section is present. This slice therefore builds on that saved-route admission; without it, scalar admission covers only the direct-STL loaded-preset route. No additional saved-route work is included here beyond reusing that admission and the existing `ConfigOverrides` handoff. The saved witness below is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the vector slices.

Accept one complete finite numeric operand per occurrence, detached or `=`-attached, with surrounding whitespace trimmed. Repeated scalar occurrences are last-wins: only the final operand is applied, matching scalar storage in `read_cli` and the existing scalar handling for enums in `resolve()`. A comma inside the operand is not a list delimiter for this kind; a malformed or non-finite operand is rejected before input or preset loading, with no artifacts. Values outside a definition's bounds travel the existing loaded-config validation path; the dedicated `layer_height` range check (`PrintConfig.cpp:12418-12424`) is deferred unless a witness needs it.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--layer-height 0.3` detached, `--layer-height=0.3` attached, repeated `--layer-height 0.25 --layer-height 0.3` (last wins), and the omission control, on both the saved Ender-3 project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `layer_height` footer value and the changed-key column. Deferred: every other scalar kind, malformed-operand stream coercion, exact Native setup diagnostics and exit status for invalid values, single-dash spellings, and routes beyond the two witnesses.

## Scalar Int kind on direct STL and saved routes

Admit `OptionValueKind::Int` definitions in the same registry-driven dispatch. The pinned registry holds 52 `Int` definitions; 47 of them carry a generated spelling not already owned by a dedicated argument and are newly admitted by this slice, so the total admitted Int key count is 47 and no count is hard-coded and no key list is introduced. A spelling already owned by a dedicated argument keeps that argument.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `wall_loops` (`PrintConfig.cpp:5968-5974`, `coInt`, minimum 0, maximum 1000, default 2) is accepted as `--wall-loops`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key value` and `--key=value` (`:1816-1820`), rejects unknown spellings (`:1825-1828`), and records supplied keys in argv order (`:1865-1871`). `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8203-8211`); CLI values are applied to the print config after loaded presets (`:4166-4168`). The scalar integer value itself is read with stream extraction into an `int` (`Config.hpp:1018,1039-1049`), so no vector nil sentinel applies to this kind.

Route coverage declared before implementation: this slice builds on the saved-route admission and the scalar Float slice already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness below is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the vector slices.

Accept one complete signed 32-bit integer operand per occurrence, detached or `=`-attached, with surrounding whitespace trimmed. Repeated scalar occurrences are last-wins: only the final operand is applied, matching scalar storage in `read_cli` and the existing scalar handling for enums and floats in `resolve()`. A comma inside the operand is not a list delimiter for this kind; a malformed operand is rejected before input or preset loading, with no artifacts. Values outside a definition's bounds travel the existing loaded-config validation path; exact Native setup diagnostics and exit status for invalid values are deferred.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--wall-loops 3` detached, `--wall-loops=3` attached, repeated `--wall-loops 1 --wall-loops 3` (last wins), and the omission control, on both the saved Ender-3 project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `wall_loops` footer value and the changed-key column. Deferred: every other scalar kind, malformed-operand stream coercion, exact Native setup diagnostics and exit status for invalid values, single-dash spellings, and routes beyond the two witnesses.

## Scalar Percent kind on direct STL and saved routes

Admit `OptionValueKind::Percent` definitions in the same registry-driven dispatch. The pinned registry holds 28 `Percent` definitions and none of them carries a `nocli` override; all 28 carry a generated spelling not already owned by a dedicated argument and are newly admitted by this slice, so the total admitted Percent key count is 28 and no count is hard-coded and no key list is introduced. A spelling already owned by a dedicated argument keeps that argument.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `sparse_infill_density` (`PrintConfig.cpp:3691-3699`, `coPercent`, minimum 0, maximum 100, default 20) is accepted as `--sparse-infill-density`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key value` and `--key=value` (`:1816-1820`), rejects unknown spellings (`:1825-1828`), and records supplied keys in argv order (`:1865-1871`). `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8203-8211`); CLI values are applied to the print config after loaded presets (`:4166-4168`). The scalar percent value is read by `ConfigOptionPercent::deserialize` (`Config.hpp:1262-1273`), which streams a double and ignores an optional trailing `%`, so the bare `40` form reads the same value as `40%`; `serialize` (`:1253`) always appends `%`, so the stored value is carried in canonical `N%` wire form and the serialized footer and config value read `40%` exactly like Native.

Route coverage declared before implementation: this slice builds on the saved-route admission and the scalar Int slice already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness below is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the vector slices.

Accept one complete finite numeric operand per occurrence, detached or `=`-attached, with surrounding whitespace trimmed and an optional trailing `%` accepted and canonicalized to `N%` wire form. Repeated scalar occurrences are last-wins: only the final operand is applied, matching scalar storage in `read_cli` and the existing scalar handling for enums, floats and ints in `resolve()`. A comma inside the operand is not a list delimiter for this kind; a malformed or non-finite operand is rejected before input or preset loading, with no artifacts. Values outside a definition's bounds travel the existing loaded-config validation path; exact Native setup diagnostics and exit status for invalid values are deferred.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--sparse-infill-density 40%` detached, `--sparse-infill-density=40%` attached, the bare `--sparse-infill-density 40` form, repeated `--sparse-infill-density 20% --sparse-infill-density 40%` (last wins), and the omission control, on both the saved Ender-3 project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `sparse_infill_density` footer value and the changed-key column. Deferred: every other scalar kind, malformed-operand stream coercion, exact Native setup diagnostics and exit status for invalid values, single-dash spellings, and routes beyond the two witnesses.
## Scalar Bool kind on direct STL and saved routes

Admit `OptionValueKind::Bool` definitions in the same registry-driven dispatch. The pinned registry holds 136 `Bool` definitions; 125 of them carry a generated spelling not already owned by a dedicated argument and are newly admitted by this slice, so the total admitted Bool key count is 125 and no count is hard-coded and no key list is introduced. The 11 definitions that stay unadmitted carry no CLI spelling at all: eight have no metadata row and three (`bbl_use_printhost`, `printhost_ssl_ignore_revoke`, `use_3mf`) carry an explicit empty spelling override.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `gcode_comments` (`PrintConfig.cpp:4718-4725`, `coBool`, default false) is accepted as `--gcode-comments`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), and `CLI::setup` (OrcaSlicer.cpp:8206) applies the parsed values to the print configuration after loaded presets (`OrcaSlicer.cpp:4168`).

Route coverage declared before implementation: this slice builds on the saved-route admission and the scalar Float/Int slices already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work.

Grammar follows the upstream `coBool` branch (`Config.cpp:1900-1905`) with the value normalization at `Config.cpp:1758-1777` (already ported as `native_bool` for the `Bools` vector): a bare `--key` or an empty `--key=` occurrence is true and consumes no following token, because only non-Bool options take the next token as their value (`Config.cpp:1849`) — a bare flag immediately before the input path must therefore leave the path positional. An attached `--key=value` accepts `1`, `true`, `yes`, `on`, `enabled` for true and `0`, `false`, `no`, `off`, `disabled` for false, case-insensitively, with surrounding whitespace trimmed. The detached form `--key value` never consumes the value; the following token stays positional. Repeated scalar occurrences are last-wins: only the final operand is applied, matching scalar storage in `read_cli` and the existing scalar handling for enums, floats and ints in `resolve()`. A value outside the accepted spellings is rejected before input or preset loading, with no artifacts. Exact Native setup diagnostics and exit status for invalid values are deferred.

Witnesses, both lanes and whole G-code after only the producer banner is masked: bare `--gcode-comments` immediately before the input path (must not swallow the path), `--gcode-comments=1`, `--gcode-comments=true`, `--gcode-comments=0` (footer 0; equal to the omission control on the saved route, while the direct route still records the explicit CLI edit in the changed-key column), repeated `--gcode-comments=0 --gcode-comments=1` (last wins), and the omission control, on both the saved project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `gcode_comments` footer value and the changed-key column. Deferred: every other scalar kind, the `--no-` negation prefix (disabled upstream, `Config.cpp:1826`), malformed-value stream coercion, exact Native setup diagnostics and exit status for invalid values, single-dash spellings, and routes beyond the two witnesses.

## Scalar String kind on direct STL and saved routes

Admit `OptionValueKind::String` definitions in the same registry-driven dispatch. The pinned registry holds 52 `String` definitions; a spelling already owned by a dedicated argument keeps that argument, no count is hard-coded, and no key list is introduced.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `notes` (`PrintConfig.cpp:5749-5758`, `coString`, default empty) is accepted as `--notes`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key value` and `--key=value` (`:1816-1820`), rejects unknown spellings (`:1825-1828`), and records supplied keys in argv order (`:1865-1871`). `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8203-8211`); CLI values are applied to the print config after loaded presets (`:4166-4168`). The scalar string value is stored verbatim by the `coString` branch (`Config.cpp:1907-1910`): "Do not unescape single string values, the unescaping is left to the calling shell". No unescaping and no comma splitting happen at intake — `ConfigOptionString::deserialize` (`Config.hpp:1180`, `unescape_string_cstyle`) is the preset wire form, not the CLI intake form — while `serialize` (`Config.hpp:1174`) escapes C-style for the stored form, so the serialized `notes` footer reads the entered text exactly like Native.

Route coverage declared before implementation: this slice builds on the saved-route admission and the scalar Float/Int/Percent/Bool slices already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness below is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the vector slices.

Accept one verbatim operand per occurrence, detached or `=`-attached, with no trimming, numeric validation, or comma splitting. Repeated scalar occurrences are last-wins: only the final operand is applied, matching scalar storage in `read_cli` and the existing scalar handling for enums, floats, ints, percents and bools in `resolve()`. A missing operand is rejected before input or preset loading, with no artifacts. Exact Native setup diagnostics and exit status for a missing operand are deferred.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--notes 'w3 probe'` detached, `--notes='w3 probe'` attached, `--notes 'a,b;c=d'` (comma, semicolon and equals preserved verbatim), repeated `--notes first --notes 'w3 probe'` (last wins), and the omission control, on both the saved project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `notes` footer value and the changed-key column. Deferred: `--makerlab-name` and `--makerlab-version` (absent from the pinned registry and effective only on the export-3MF route, `OrcaSlicer.cpp:8062-8067`), every other scalar kind, C-style escape operands, the empty attached form, exact Native setup diagnostics for a missing operand, single-dash spellings, and routes beyond the two witnesses.

## Scalar FloatOrPercent kind on direct STL and saved routes

Admit `OptionValueKind::FloatOrPercent` definitions in the same registry-driven dispatch. The pinned registry holds 24 `FloatOrPercent` definitions; those carrying a generated spelling not already owned by a dedicated argument are newly admitted by this slice, no count is hard-coded and no key list is introduced. A spelling already owned by a dedicated argument keeps that argument.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `outer_wall_line_width` (`PrintConfig.cpp:2690-2700`, `coFloatOrPercent`, `ratio_over` `nozzle_diameter`, minimum 0, maximum 1000, default `(0, false)`) is accepted as `--outer-wall-line-width`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key value` and `--key=value` (`:1816-1820`), and takes the next token as the value for non-Bool options (`:1849-1855`). `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8206`); CLI values are applied to the print configuration after loaded presets (`:4168`). The scalar value is read by `ConfigOptionFloatOrPercent::deserialize` (`Config.hpp:1381-1392`), which streams a double and records percent when the input contains `%`; `serialize` (`Config.hpp:1371-1379`) appends `%` exactly when percent is set, so an absolute operand is carried in plain wire form and a percent operand in canonical `N%` wire form, giving the serialized footer and config value the same forms Native writes. The existing core scalar decode already mirrors that rule, so this slice adds only the clap-side operand parser and the last-wins handling in `resolve()`.

Route coverage declared before implementation: this slice builds on the saved-route admission and the scalar Float/Int/Percent/Bool slices already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness below is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the vector slices.

Accept one complete finite numeric operand per occurrence, detached or `=`-attached, with surrounding whitespace trimmed and an optional trailing `%` accepted and canonicalized preserving its form (percent operands to `N%` wire form, absolute operands to plain wire form). Repeated scalar occurrences are last-wins: only the final operand is applied, matching scalar storage in `read_cli` and the existing scalar handling for enums, floats, ints, percents and bools in `resolve()`. A comma inside the operand is not a list delimiter for this kind; a malformed or non-finite operand is rejected before input or preset loading, with no artifacts. Values outside a definition's bounds travel the existing loaded-config validation path; exact Native setup diagnostics and exit status for invalid values are deferred.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--outer-wall-line-width 0.6` detached, `--outer-wall-line-width=0.6` attached, `--outer-wall-line-width 150%` (percent form; footer `150%` with moves equal to the absolute form at the fixture's 0.4 nozzle diameter), repeated `--outer-wall-line-width 0.5 --outer-wall-line-width 0.6` (last wins), and the omission control, on both the saved Ender-3 project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `outer_wall_line_width` footer value and the changed-key column. Deferred: every other scalar kind, malformed-operand stream coercion, definition range and `max_literal` setup diagnostics, exact Native setup diagnostics and exit status for invalid values, single-dash spellings, and routes beyond the two witnesses.

## Nullable bool vector kind on direct STL and saved routes

Admit `OptionValueKind::BoolsNullable` definitions in the same registry-driven dispatch. The pinned registry holds 7 `BoolsNullable` definitions; those carrying a generated spelling not already owned by a dedicated argument are newly admitted by this slice, no count is hard-coded and no key list is introduced. A spelling already owned by a dedicated argument keeps that argument.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `enable_overhang_speed` (`PrintConfig.cpp:1959-1966`, `coBools` with `nullable = true` and default `ConfigOptionBoolsNullable{true}`) is accepted as `--enable-overhang-speed`, and `filament_wipe` (listed in `filament_extruder_override_keys`, `PrintConfig.cpp:114-115`, generated nullable in the inherit loop at `PrintConfig.cpp:8783`) as `--filament-wipe`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`) and accepts `--key=value` (`:1816-1820`); `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8206`), and CLI values are applied to the print configuration after loaded presets (`:4168`).

Route coverage declared before implementation: this slice builds on the saved-route admission and the scalar FloatOrPercent slice already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the other vector slices.

Grammar covers the `=`-attached forms only. Vector values chain across repeated occurrences, with the default values cleared on first use (`Config.cpp:1874-1888`); each comma-separated element is normalised like the existing bool vector (`Config.cpp:1754-1782`: `1`/`true`/`yes`/`on`/`enabled` and `0`/`false`/`no`/`off`/`disabled`, case-insensitively, surrounding whitespace trimmed) and then deserialized through `ConfigOptionBoolsTempl<true>::deserialize_with_substitutions` (`Config.hpp:2016-2050`), which additionally accepts `nil` for the nullable sentinel (`:2026-2028`). Serialization writes `nil` for that sentinel and `1`/`0` otherwise (`Config.hpp:2051-2060`); a vector whose every element is `nil` serializes as `nil` and its footer line is omitted, while the changed-key column still records the supplied key. Surrounding whitespace per element is trimmed. An element matching neither an accepted spelling nor `nil` is rejected before input or preset loading, with no artifacts. Exact Native setup diagnostics and exit status for invalid values are deferred, as on the other vector kinds.

Non-ported upstream behaviour, recorded here so a later slice does not re-add it silently: the bare nullable form (`--filament-wipe` with no `=`) goes through `Config.cpp:1879-1881`, which casts the option to `ConfigOptionBools` (`ConfigOptionBoolsTempl<false>`, `Config.hpp:2066`) while the dynamic type is `ConfigOptionBoolsNullable` (`ConfigOptionBoolsTempl<true>`, `Config.hpp:2067`) — unrelated classes, so that conversion is undefined behaviour in C++. Upstream undefined behaviour is not ported (docs/workflow.md, standing rules), so the bare nullable form stays rejected and carries no witness; only the `=` forms above are admitted, and a detached operand is never consumed as a value for this kind.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--enable-overhang-speed=0`, `--enable-overhang-speed=true`, `--enable-overhang-speed=1,nil`, repeated `--enable-overhang-speed=0 --enable-overhang-speed=1`, the fully-nil `--enable-overhang-speed=nil` (footer line omitted, changed-key column still lists the key), `--filament-wipe=1`, `--filament-wipe=true`, `--filament-wipe=1,nil` and repeated `--filament-wipe=1 --filament-wipe=nil`, malformed `--enable-overhang-speed=maybe` rejected with no artifacts, and the omission control, on both the saved project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `enable_overhang_speed`/`filament_wipe` footer values and the changed-key column. Deferred: the bare nullable form (undefined behaviour, above), the detached operand form and its exact Native missing-input diagnostics, every other skipped kind (Enums, EnumsNullable, Strings, Points, PointsGroups), single-dash spellings, and routes beyond the two witnesses.

## Nullable enum vector kind on direct STL and saved routes

Admit `OptionValueKind::EnumsNullable` definitions in the same registry-driven dispatch. The pinned registry holds 3 `EnumsNullable` definitions; those carrying a generated spelling not already owned by a dedicated argument are newly admitted by this slice, no count is hard-coded and no key list is introduced. A spelling already owned by a dedicated argument keeps that argument. The admitted keys come from the registry definition and its metadata, reusing the same key list construction as the scalar `Enum` arm.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `nozzle_type` (`PrintConfig.cpp:4480-4495`, `coEnums` with `nullable = true`, keys map at `PrintConfig.cpp:624-631`) is accepted as `--nozzle-type`, and `filament_z_hop_types` / `filament_retract_lift_enforce` (listed in `filament_extruder_override_keys`, `PrintConfig.cpp:101-104`, generated nullable in the inherit loop at `PrintConfig.cpp:8783-8795` with the base key's enum map copied over) as `--filament-z-hop-types` / `--filament-retract-lift-enforce`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key=value` (`:1813-1821`), and takes the next token as the value for non-Bool options (`:1849-1855`); `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8206`), and CLI values are applied to the print configuration after loaded presets (`:4168`).

Route coverage declared before implementation: this slice builds on the saved-route admission and the nullable bool vector slice already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the other vector slices.

Grammar covers detached and `=`-attached forms. Vector values chain across repeated occurrences, with the default values cleared on first use (`Config.cpp:1874-1888`); each comma-separated element is trimmed and deserialized through `ConfigOptionEnumsGenericTempl<true>::deserialize` (`Config.hpp:2267-2289`), which splits with `std::getline` on commas, accepts `nil` for the nullable sentinel, and otherwise requires an exact key-map match. A final trailing comma emits no extra empty element, matching the existing `split_terminator` handling in `resolve()`. Serialization writes `nil` for the sentinel on nullable kinds (`Config.hpp:2292-2305`); a vector whose every element is `nil` serializes as `nil` and its footer line is omitted, while the changed-key column records the supplied key as on the other vector kinds. An element that is neither `nil` nor an admitted key is rejected before input or preset loading, with no artifacts. Exact Native setup diagnostics and exit status for invalid values are deferred, as on the other vector kinds.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--nozzle-type=brass`, detached `--nozzle-type brass`, `--nozzle-type=brass,nil`, repeated `--nozzle-type=brass --nozzle-type=nil`, trailing-comma `--nozzle-type=brass,`, the fully-nil `--nozzle-type=nil` (footer line omitted), `--filament-z-hop-types=Auto Lift`, `--filament-z-hop-types=nil`, `--filament-retract-lift-enforce=Top Only`, malformed `--nozzle-type=bogus` rejected with no artifacts, and the omission control, on both the saved project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `nozzle_type` / `filament_z_hop_types` / `filament_retract_lift_enforce` footer values and the changed-key column. Deferred: the non-nullable `Enums` kind (opposite `nil` rule), `Strings`, `Points` and `PointsGroups`, the empty attached form, exact Native setup diagnostics and exit status for invalid values, single-dash spellings, and routes beyond the two witnesses.

## Non-nullable enum vector kind on direct STL and saved routes

Admit `OptionValueKind::Enums` definitions in the same registry-driven dispatch, through the same comma-vector splitter as the nullable enum slice with the element rule tightened: `nil` is rejected. The pinned registry holds 7 `Enums` definitions; those carrying a generated spelling not already owned by a dedicated argument are newly admitted by this slice, no count is hard-coded and no key list is introduced. A spelling already owned by a dedicated argument keeps that argument: `--nozzle-volume-type` is owned by its dedicated argument and keeps it, so the generic arm newly admits the remaining keys. The admitted keys come from the registry definition and its metadata, reusing the same key list construction as the scalar `Enum` and nullable enum arms.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `overhang_fan_threshold` (`PrintConfig.cpp:1605-1614`), `z_hop_types` (`PrintConfig.cpp:6218-6231`), `retract_lift_enforce` (`PrintConfig.cpp:6256-6269`), `extruder_type` (`PrintConfig.cpp:6271-6282`), `nozzle_volume_type` (`PrintConfig.cpp:6284-6304`), `default_nozzle_volume_type` (`PrintConfig.cpp:6306-6328`) and `extruder_nozzle_volume_type` (`PrintConfig.cpp:6363-6379`) are accepted as their dashed spellings; none of the seven sets `cli = nocli`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key=value` (`:1813-1821`), and takes the next token as the value for non-Bool options (`:1849-1855`); `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8206`), and CLI values are applied to the print configuration after loaded presets (`:4168`).

Keys-source ruling for `extruder_nozzle_volume_type`: admission is by the upstream enum keys map, not the definition's display list. `ConfigOptionEnumsGenericTempl::deserialize` looks each element up in `keys_map` and returns false on a miss (`Config.hpp:2282-2284`), and this key's `keys_map` is `ConfigOptionEnum<NozzleVolumeType>` (`PrintConfig.cpp:6366`), whose static map includes `Hybrid` (`PrintConfig.cpp:724-732`), even though the key's own `enum_values` display list omits it (`PrintConfig.cpp:6367-6371`). Measured through the saved route, `--extruder-nozzle-volume-type=Hybrid` is accepted by the pinned build. The registry mirrors this split: the definition carries the full type keys while the metadata list omits `Hybrid`, so the shared key list construction (definition type keys when present, metadata list otherwise) is the admission source, as on the scalar and nullable enum arms.

Route coverage declared before implementation: this slice builds on the saved-route admission and the vector slices already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the other vector slices.

Grammar covers detached and `=`-attached forms. Vector values chain across repeated occurrences, with the default values cleared on first use (`Config.cpp:1874-1888`); each comma-separated element is trimmed and deserialized through `ConfigOptionEnumsGenericTempl<false>::deserialize` (`Config.hpp:2267-2289`), which splits with `std::getline` on commas, throws on the `nil` element for the non-nullable kind (`Config.hpp:2275-2279`, caught as an invalid value at `Config.cpp:1890-1893`), and otherwise requires an exact key-map match. A final trailing comma emits no extra empty element, matching the existing `split_terminator` handling in `resolve()`. An element that is `nil`, empty, or not an admitted key is rejected before input or preset loading, with no artifacts. Exact Native setup diagnostics and exit status for invalid values are deferred, as on the other vector kinds.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--overhang-fan-threshold=10%`, `--overhang-fan-threshold=10%,95%`, detached `--overhang-fan-threshold 10%`, `--extruder-type=Bowden`, `--default-nozzle-volume-type=High Flow`, `--z-hop-types=Auto Lift`, the comma form `--z-hop-types=Auto Lift,Normal Lift`, repeated `--z-hop-types=Auto Lift --z-hop-types=Normal Lift`, detached `--z-hop-types Auto Lift`, trailing-comma `--z-hop-types=Auto Lift,`, `--retract-lift-enforce=Top Only`, `--extruder-nozzle-volume-type=Hybrid`, malformed `--z-hop-types=bogus`, `--overhang-fan-threshold=nil` and the interior-empty `--z-hop-types=Auto Lift,,Normal Lift` rejected with no artifacts, and the omission control, on both the saved project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `overhang_fan_threshold` / `extruder_type` / `default_nozzle_volume_type` / `z_hop_types` / `retract_lift_enforce` / `extruder_nozzle_volume_type` footer values and the changed-key column. Deferred: `Strings`, `Points` and `PointsGroups`, the empty attached form, exact Native setup diagnostics and exit status for invalid values, single-dash spellings, and routes beyond the two witnesses.

## Points vector kind on direct STL and saved routes

Admit `OptionValueKind::Points` definitions in the same registry-driven dispatch. The pinned registry holds 6 `Points` definitions (`printable_area`, `bed_exclude_area`, `extruder_offset`, `head_wrap_detect_zone`, `wrapping_exclude_area`, `start_end_points`); none carries a generated spelling already owned by a dedicated argument, and no key list is introduced.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`), and parsing from `ConfigOptionPoints::deserialize` (`Config.hpp:1619-1642`): the operand is rejected only when it contains extended exclusion-volume syntax — `|`, `;` or `..` (`:1623-1625`) — and otherwise split on commas (`std::getline`, so a trailing comma emits no extra point) and on `x` within each point, with each coordinate extracted by stream insertion into a zero-initialized point (`:1627-1641`). Non-numeric or missing coordinates therefore read as `0`, an empty interior element reads as `0x0`, and text after a second `x` is ignored. Ares reuses its existing core decode for exactly this lenient parse (`crates/ares-core/src/options/decode.rs:347-360`, coordinate prefix extraction at `:93`); the CLI parser adds no coordinate validation of its own and rejects only the three extended-syntax markers.

Grammar covers detached and `=`-attached forms (`Config.cpp:1849-1855` consumes the next token for non-bool kinds with no `=` value). Vector values chain across repeated occurrences with defaults cleared on first use (`Config.cpp:1874-1888`), matching the existing `resolve()` comma accumulation. An operand containing `|`, `;` or `..` is rejected before input or preset loading, with no artifacts; exact Native setup diagnostics and exit status for invalid values are deferred, as on the other vector kinds.

Route coverage declared before implementation: the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--head-wrap-detect-zone=10x10,20x20`, detached `--head-wrap-detect-zone 10x10,20x20`, repeated `--head-wrap-detect-zone=10x10 --head-wrap-detect-zone=20x20`, trailing-comma `--head-wrap-detect-zone=10x10,20x20,`, lenient `--head-wrap-detect-zone=abcxdef` (serializes `0x0`), `--head-wrap-detect-zone=5` (serializes `5x0`) and `--head-wrap-detect-zone=10x10,,20x20` (serializes `10x10,0x0,20x20`), `--wrapping-exclude-area=10x10,20x20`, `--start-end-points=31x-3,54x245`, extended-syntax rejection for operands containing `|`, `;` and `..`, and the omission control, on both routes. Deferred: whole-file witnesses for `extruder_offset`, `bed_exclude_area` and `printable_area` (placement/body effects, including the degenerate printable area), the ignored text after a second `x`, `PointsGroups`, `Strings`, the empty attached form, single-dash spellings, and routes beyond the two witnesses.


## PointsGroups vector kind on direct STL and saved routes

Admit `OptionValueKind::PointsGroups` definitions in the same registry-driven dispatch. The pinned registry holds 1 `PointsGroups` definition (`extruder_printable_area`, PrintConfig.cpp:1027-1031, comAdvanced, one_string, empty default); it carries no generated spelling owned by a dedicated argument, and no key list is introduced.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`), and parsing from `ConfigOptionPointsGroups::deserialize` (`Config.hpp:1748-1771`): groups split on `#`, points on `,` (`std::getline` at both levels, so trailing separators emit no extra group or point, and an interior empty element becomes a `0x0` point), coordinates on `x` with each coordinate extracted by stream insertion into a zero-initialized point and segments past the second ignored. The deserialize always returns true, so no operand is rejected at intake. `serialize()` (`Config.hpp:1729-1746`) joins groups with `#`, points with `,`, coordinates with `x`. Grammar covers detached and `=`-attached forms (`Config.cpp:1849-1855` consumes the next token for non-bool kinds with no `=` value). Vector values chain across repeated occurrences with defaults cleared on first use (`Config.cpp:1864-1894`), each occurrence appending further groups (`Config.hpp:1748-1750`).

The lenient point extraction lives in core, in the single `Point2dGroups` decode, mirroring upstream's one deserialize for every route and the existing lenient `Point2dList` element parse. The strict `parse_point` (crates/ares-core/src/options/config_types/point.rs) has exactly two callers: the scalar `Point2d` deserialize (unchanged, still strict) and the `Point2dGroups` group closure (this slice). Every route that deserializes `Point2dGroups` therefore changes together:

- crates/ares-core/src/options/decode.rs:361-374 (typed render of serialized values, e.g. the G-code footer) — lenient point extraction per group element.
- crates/ares-core/src/options/model_config_deserialize/wire.rs:309 (`validate_lexical`, reached via `validate_model_config_value`) — preset/project settings validation and `ConfigOverrides` validation accept the lenient shapes upstream accepts.
- crates/ares-core/src/profiles/catalog/includes/equality.rs:40 (`compare::<Point2dGroups>`) — preset include equality compares leniently parsed groups.

Well-formed values parse identically under both decodes; only previously rejected spellings (garbage, single-coordinate, extra-`x`, empty interior element, trailing comma) change, and they change to the upstream result. No existing test asserts refusing a PointsGroups shape upstream accepts (audited: the preset-selection points-groups tests are positive-only and the option-coverage probes use well-formed groups). The encode path from typed JSON (crates/ares-core/src/options/encode.rs:112) constructs groups numerically and is unaffected.

In `resolve()` (crates/ares-cli/src/args/print_options.rs), PointsGroups operands are kept whole instead of comma-split: each operand's `#` groups (getline semantics, trimmed) are collected across occurrences and joined with `#` into the single entry token, so `ConfigOverrides` validation takes its single-token decode path and repeated occurrences append groups exactly as upstream. The CLI parser performs no normalization or rejection; leniency is entirely the core decode above.

Route coverage declared before implementation: the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--extruder-printable-area=0x0`, the closed-rectangle single group, the multi-group `#` form, detached multi-group, repeated occurrences (byte-equal to the `#` form), trailing-`#` and trailing-comma forms, and lenient garbage `--extruder-printable-area=abcxdef` (serializes `0x0`), `--extruder-printable-area=5` (`5x0`), `--extruder-printable-area=1x2x3` (`1x2`), spaces (serializes `10x20`) and empty element `--extruder-printable-area=10x10,,20x20` (`10x10,0x0,20x20`), on both routes. Deferred: degenerate multi-group operands measured to exit 139 downstream in Native (not ported, not witnessed); empty-operand spelling; single-dash spellings.

## Bare nullable bool vector form

The bare spelling of a `BoolsNullable` key (`--filament-wipe` with no `=`) appends a single `1` element and consumes no following token. Upstream reaches that result through the invalid cast recorded in [ard-0117-bare-nullable-bool-cli-form.md](ard-0117-bare-nullable-bool-cli-form.md); Ares ports the measured observable result only, with the missing-operand default fed through the existing validated element parser, so attached forms (including `nil`) are unchanged and no detached operand is consumed as a value for this kind. This supersedes the non-ported bare-form note in the nullable bool vector section above: outcomes depending on the invalid conversion beyond the measured append remain unported.

Witnesses, both lanes and whole G-code after only the producer banner is masked: bare `--filament-wipe`, bare `--enable-overhang-speed`, and bare plus attached repetition `--filament-wipe --filament-wipe=nil` (appending `1,nil`), on both the saved project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Deferred: the detached operand form, and every outcome beyond the measured append.

## Strings vector kind on direct STL and saved routes

Admit `OptionValueKind::Strings` definitions in the same registry-driven dispatch. The pinned registry holds 43 `Strings` definitions; 14 carry an empty generated CLI spelling (`compatible_machine_expression_group`, `compatible_printers`, `compatible_prints`, `compatible_process_expression_group`, `default_filament_profile`, `different_settings_to_system`, `extruder_variant_list`, `filament_ids`, `filament_vendor`, `inherits_group`, `print_compatible_printers`, `print_extruder_variant`, `printer_extruder_variant`, `upward_compatible_machine`) and are never admitted, matching `ConfigOptionDef::cli_args` (`Config.cpp:265-283`) where `cli = nocli` yields no spelling. Of the remaining 29 spelling-admissible keys, admission is split by whether the core actually consumes the value the way upstream does:

- Admitted (26): `adaptive_pressure_advance_model`, `default_filament_colour`, `extruder_ams_count`, `extruder_bed_exclude_volumes`, `extruder_colour`, `extruder_nozzle_stats`, `filament_change_extrusion_role_gcode`, `filament_colour`, `filament_colour_type`, `filament_dev_ams_drying_ams_limitations`, `filament_end_gcode`, `filament_mixed_components`, `filament_mixed_gradient_curve`, `filament_mixed_gradient_range`, `filament_mixed_sublayer_ratios`, `filament_multi_colour`, `filament_notes`, `filament_settings_id`, `filament_start_gcode`, `filament_type`, `imex_mode_active_tools`, `imex_mode_gcodes`, `imex_mode_names`, `parallel_printheads_bed_exclude_areas`, `post_process`, `volumetric_speed_coefficients`. Twenty-four have a typed core field consumed during slicing, G-code emission, or setup validation (for example `extruder_bed_exclude_volumes` in `crates/ares-core/src/options/bed_exclusion.rs`, `imex_mode_gcodes` in `crates/ares-core/src/project_slice/gcode_emit/template/imex.rs`, the mixed-filament keys in `crates/ares-core/src/options/validation/loaded/mixed_components.rs`), so a CLI-supplied value changes output as the corresponding preset value does. The other two are store-only: upstream stores and serializes them without a slicing consumer, so admission stores and serializes them the same way (section below).
- Refused (3): `plugins` (the plugin-capability manifest, `Config.cpp:1592-1601`), `slicing_pipeline_plugin` (pipeline plugin execution, `Print.cpp:3273-3276`), and `preset_names` (preset-bundle bookkeeping, `Preset.cpp:4741`). These keep a loud refusal at argument parsing naming the unported upstream effect, produce no artifacts, and are deferred; silently storing their values without the upstream effect would misreport success.

Grammar covers detached and `=`-attached forms (`Config.cpp:1849-1855` consumes the next token for non-bool kinds with no `=` value). Vector values chain across repeated occurrences with defaults cleared on first use (`Config.cpp:1874-1888`). The operand grammar is `ConfigOptionStrings::deserialize` (`Config.hpp:1225-1229`) via `unescape_strings_cstyle` (`Config.cpp:173-242`): elements split on `;`, leading spaces/tabs skipped per element, a quoted element unescapes `\r` and `\n` only (`\t` reads as `t`) and must end the element, an unquoted element is verbatim (spaces, backslashes and commas are content), and a trailing `;` emits one empty element. `serialize()` (`Config.cpp:99-148`) quotes elements containing space, tab, `;`, `\`, `"` or CR/LF. Ares already mirrors this grammar exactly in the core single-token decode (`crates/ares-core/src/options/model_config_deserialize/wire.rs:156-226`), so the CLI parser passes operands verbatim and rejection is the core decode's.

In `resolve()` (crates/ares-cli/src/args/print_options.rs), Strings operands are kept whole instead of comma-split and never trimmed: repeated occurrences are joined on the raw operands with `;` into the single entry token, so `ConfigOverrides` validation takes its single-token decode path and repeated occurrences append elements exactly as upstream (`Config.cpp:1882-1885` comment and append=true deserialize). Joining raw operands preserves each occurrence's own trailing `;` and significant spaces under append semantics. No core change to the multi-token join in `validate_entry`.

Reject shapes (unterminated quote, trailing escape, junk after a quoted element) fail upstream in `read_cli` (`Config.cpp:1893-1896`) and setup exits 254 (`OrcaSlicer.cpp:1329-1332`). Ares routes the same core decode failures through the setup-validation path (`ConfigOverrides::validate_cli_config`, `crates/ares-core/src/options/overrides.rs`, reached from `crates/ares-cli/src/failure.rs`): exit 254 on Unix, stderr `Params in command line error: \n<key>: <reason>\nsetup params error`, and no artifacts, for both routes. Accepting shapes are unaffected: the deferred error is recorded only when the single-token core decode itself fails, which is exactly the upstream false-return set.

Route coverage declared before implementation: the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--filament-type=PETG`, the `;` form `--filament-type=PETG;ABS`, the quoted form `--filament-type="PETG;ABS"` (serializes `"PETG;ABS"`), quoted space, `\"` and `\n` escapes, `\t` reading as `t`, unquoted backslash, trailing-`;`, empty interior element, comma-as-content, detached and repeated forms (byte-equal to the `;` form), spaced `--filament-type= PETG ; ABS `, reject forms for unterminated quote and junk after a quoted element (exit 254, setup stderr, no artifacts), `--filament-colour=#112233`, `--filament-notes=hello`, and the omission control, on both routes. Deferred: empty-operand spelling, single-dash spellings, whole-file witnesses for the admitted keys beyond the measured footer keys, and routes beyond the two witnesses. The three refused keys keep loud parser refusals in code and carry no parity witnesses, because their upstream effects are not ported: `plugins` capability manifest (Config.cpp:1592-1601), `slicing_pipeline_plugin` execution (Print.cpp:3273-3276), and `preset_names` bookkeeping (Preset.cpp:4741).

## CLI post_process intake (store-only)

Admit `post_process` (`PrintConfig.cpp:5985-5996`, coStrings, comAdvanced, GUI-reachable absolute script paths separated by `;`) through the Strings parser above, removing only its row from the refusal list in `crates/ares-cli/src/args/strings.rs`; the other refused keys at that time stay refused, are deferred below, and carry no refusal tests. Storage and serialization already exist (typed field `crates/ares-core/src/options/process_options/print_source.rs:42`; the footer line is byte-identical in both omission controls), so admission needs no new grammar, no new join, and no core change beyond confirming the gate ordering below.

Why Ares runs nothing: upstream script execution lives in the GUI layer. `run_post_process_scripts` (`src/slic3r/GUI/PostProcessor.cpp:522-526`, impl `:348`) is called only from `BackgroundSlicingProcess.cpp:296,871,1017` and `Plater.cpp:20616`. The CLI export path in `OrcaSlicer.cpp` carries the call commented out at `:7235-7236` (`// Run the post-processing scripts if defined.` / `//run_post_process_scripts(outfile, print->full_print_config());`), so Native CLI stores the value, applies it at `OrcaSlicer.cpp:4168`, and serializes it into the footer without executing anything. Ares ports exactly that CLI boundary: the operand is stored and serialized, and no script runs on either binary.

Gate ordering is unchanged and import-only: upstream rejects a non-empty *embedded* `post_process` under `normative_check` at `OrcaSlicer.cpp:1800-1810`, before CLI overrides apply at `:4168`. Ares checks the loaded project before overrides through `crates/ares-core/src/profiles/entry/cli_presets.rs:38-52` (`admit`/`check_post_process` on the opened embedded project), with callers at `crates/ares-cli/src/main.rs:190`, `crates/ares-cli/src/direct_project.rs:153`, `crates/ares-cli/src/slice_plates.rs:56`, `crates/ares-core/src/project_slice/resident.rs:145`, and `crates/ares-cli/src/settings_export.rs:52` — each receives the admitted/loaded project, never the merged override config, so a CLI-supplied `--post-process` value cannot trip the embedded gate on either binary. The embedded-config rejection itself is untouched.

Call-site audit for the remaining `validate_post_process` readers (raw state at read time; CLI route that reaches the site). One predicate serves every site: `embedded_post_process_nonempty` (`crates/ares-core/src/project_slice/validated.rs`), evaluated once at load on the embedded raw settings and stored on `ProjectDocuments` (`crates/ares-core/src/project/domain/documents.rs`); `validate_post_process` reads only that stored verdict, never the merged raw. Capture points are the two loads that read embedded settings: `crates/ares-core/src/project/load.rs` (after embedded normalization, before `settings::resolve` merges overrides) and `crates/ares-core/src/project/load/archive.rs` (from the pre-override import raw); synthetic documents (STL/CAD/multipart/assembly) carry `false`. No site has a per-site variant and there is no merged-raw fallback.

| Site | Raw at read time | Native CLI route |
| --- | --- | --- |
| `entry/cli_presets.rs:49` (via `check_post_process` callers above) | Embedded only (`LoadedProfileProject::open` uses empty overrides) | Every admission-gated 3MF route (slice, exports, settings export) |
| `project/export/saved_presets.rs:31` | Embedded only (`open_for_export`, empty overrides) | Unsliced `--export-3mf` saved route |
| `project/export/sliced.rs:245` | Embedded only (loaded project) | Sliced `--export-3mf` route (caller `crates/ares-cli/src/export_3mf/saved.rs:24`) |
| `profiles/project_refresh.rs:269` | Merged on the imported-3MF refresh branch (import load applies overrides into raw); embedded-only on `refresh.load` (empty-override loads) | Refresh slices (`--uptodate-*` native refresh, imported-3MF refresh) |
| `project/domain/profile_input/three_mf.rs:54` | Embedded only on profile-composed loads (`into_profile_project`/`load_project_for_profiles`, empty overrides); merged only via the imported-3MF entry | Profile-composed slices incl. `--load-settings` composition |
| `project_slice/state.rs` (`load_project_source`) | Merged (checked after `ProjectInput::load` applied overrides, e.g. `apply_project_config`) | All `slice_source` routes (saved slice, load-settings slice) |

Before the stored verdict, the `state.rs` check rejected CLI-supplied values on the saved slice route (exit 237 = -19, measured); the other sites were embedded-only except the imported-3MF refresh branches. With the stored verdict every site reads the imported config exactly as `OrcaSlicer.cpp:1800-1810` does, on both lanes and every route above.

Witnesses, both lanes and whole G-code after only the producer banner is masked, on the saved route: omission control (`post_process = ` empty), `--post-process=foo` (`post_process = foo`, two-line footer diff vs control), detached `--post-process foo` (byte-equal to the attached form), joined `--post-process=a;b`, repeated `--post-process=a --post-process=b` (byte-equal to the joined form), and the marker case `--post-process=<abs script>` where the script appends a marker line to its first argument if run (whole G-code equal including the footer path line, and the marker text absent from both outputs, proving neither binary executes it). Export-route witnesses, both lanes: sliced `--export-3mf` (archive settings `post_process = ["foo"]` on both binaries and whole-archive comparison), unsliced `--export-3mf` (same settings assertion), and `--export-settings=-` (stdout JSON identical, `post_process = ["foo"]`).

Deferred: the three remaining refused keys with their upstream lines above (`plugins` capability manifest `Config.cpp:1592-1601`, `slicing_pipeline_plugin` execution `Print.cpp:3273-3276`, `preset_names` bookkeeping `Preset.cpp:4741`); print-option admission on the `--export-stl` route (measured: Native accepts `--post-process=foo` and `--filament-type=PETG` there, exit 0 both lanes, with the STL bytes unchanged; Ares refuses every print option at the `resolve()` route admission, `crates/ares-cli/src/args/print_options.rs`, which excludes `--export-stl` — a key-agnostic admission gap, not the gate predicate; `--export-stl` reaches no validate site at all). The `--load-settings` slice route is admitted by the preset-replacement section below; GUI/web script execution (`PostProcessor.cpp` GUI call sites) including environment-variable and failure semantics; the web merged-config gate timing on its own route; empty-operand spelling; single-dash spellings; direct-STL loaded-preset witnesses (the shared resolve() machinery carries the admission; only the saved route is witnessed here).

## Print-option admission on the preset-replacement saved slice route

Admit direct print options on the saved-project slice route when preset replacement files are supplied (`--load-settings` and/or `--load-filaments` with a saved 3MF, a plate selection and `--outputdir`). The route admission in `crates/ares-cli/src/args/print_options.rs` (`saved_project_route`, consumed by `resolve()`) is an Ares admission shell: upstream has no equivalent refusal, because `DynamicConfig::read_cli` (`Config.cpp:1784`) accepts every defined print key and `CLI::run` applies the typed values after the loaded presets at `OrcaSlicer.cpp:4168` (`m_print_config.apply(m_extra_config, true)`, "command line options override --load files"), ahead of `different_settings_to_system` recording (`:4170-4226`), normalization (`:4229`) and validation (`:4277`). Loaded machine/process/filament configs merge into `m_print_config` earlier (`:3243,3256,3393,3406,3510` via `update_full_config`), so a direct option wins over the same key in a `--load-settings` file exactly as it wins over the embedded value on the saved route. This slice narrows the Ares shell to match that ordering for the replacement route; the shell itself stays, for every route not named here.

Predicate: the new arm is the narrowest admission that serves the shapes the downstream routes actually consume, mirroring `supports_saved_slice` (`crates/ares-cli/src/args/saved_transform.rs:146-156`) with the load-file conditions inverted: exactly one saved 3MF input, a plate selection of 0 or more, `--outputdir` present, no `--export-3mf`, no `--export-settings`, not `--uptodate`, and `--load-settings` or `--load-filaments` present. Both downstream consumers already accept the resulting overrides: a positive plate goes through preset replacement (`crates/ares-cli/src/direct_project/presets.rs:71`, `ProjectPresets::Replace`, then `crates/ares-cli/src/direct_project/replacement.rs:57` with `overrides`), and plate 0 goes through the plates runner with loaded files (`crates/ares-cli/src/slice_plates.rs`, `CliPlatesSettings::Files`). `supports_saved_slice` is unchanged, so transform, orientation and time-limit eligibility keep their current narrower shape, and `--uptodate` refresh combinations stay refused by this admission (deferred). The stored embedded `post_process` verdict above already covers this route: load-settings composition reaches `three_mf.rs:54`/`state.rs` with the stored verdict, so no new validate site appears.

Witnesses, both lanes and whole G-code after only the producer banner is masked, on a Native-resaved saved input (the tracked `tests/parity/validation/load-settings-3mf/compatible-input.3mf`, sha256 `7950914db476139a458ea87704ee4558a06438689768e47794b78bd4b0838798`, re-saved by the Native binary at test time with the same `--load-settings`/`--load-filaments` files the slice then loads, `--arrange 0`): the omission control (byte-parity with Native), `--layer-height=0.3` (Float; body and footer change), `--extruder-type=Bowden` (Enum; footer `extruder_type = Bowden`), `--filament-type=PETG` (Strings; footer `filament_type = PETG`), and `--gcode-comments=1` (Bool; footer `gcode_comments = 1` with comment text in the body), each against the same-argv Native run.

Deferred: print-option admission on the `--export-stl` route (upstream applies the config at `:4168` before arrange (`:5051-5066,5346,5619`) and validation (`:4277`), so keys can reach placement or exit status there even though the measured representative keys leave the STL bytes unchanged; the direct-route default-arrange export is not byte-parity yet); `--uptodate` combined with load files; single-dash spellings; load-filaments-only and plate-0 witnesses beyond the shared downstream predicate.

## Scalar Point kind on direct STL and saved routes

Admit `OptionValueKind::Point` definitions in the same registry-driven dispatch. The pinned registry holds 4 `Point` definitions (`best_object_pos`, `bed_mesh_min`, `bed_mesh_max`, `bed_mesh_probe_distance`); a spelling already owned by a dedicated argument keeps that argument, no count is hard-coded, and no key list is introduced.

Native admission comes from `ConfigOptionDef::cli_args` (`Config.cpp:265-283`): an empty `cli` derives the spelling by replacing `_` with `-`, so `best_object_pos` (`PrintConfig.cpp:4525-4529`, `coPoint`, default `0.5,0.5`) is accepted as `--best-object-pos`. `DynamicConfig::read_cli` builds that map over every definition (`Config.cpp:1784-1790`), accepts `--key value` and `--key=value` (`:1816-1820`), rejects unknown spellings (`:1825-1828`), and records supplied keys in argv order (`:1865-1871`). `CLI::setup` runs this parse before model or preset loading (`OrcaSlicer.cpp:8203-8211`); CLI values are applied to the print config after loaded presets (`:4166-4168`). A scalar `coPoint` operand falls to the final else branch of `read_cli` (`Config.cpp:1909-1918`): `set_deserialize_nothrow` deserializes it through `ConfigOptionPoint::deserialize` (`Config.hpp:1557-1568`), which accepts either the comma form `" %lf , %lf %c"` or the `x` form `" %lf x %lf %c"` and fails unless exactly two conversions succeed; `serialize` (`Config.hpp:1548-1554`) always writes the comma form, so both measured operand forms (`0.6x0.4` and `0.6,0.4`) serialize to the identical footer `0.6,0.4`.

Route coverage declared before implementation: this slice builds on the saved-route admission and the scalar Float/Int/Percent/Bool/String/FloatOrPercent slices already present on its base, so the shared dispatch and the existing `ConfigOverrides` handoff serve both the direct-STL loaded-preset route and the saved-project route with no additional route work. The saved witness below is a saved-project `--slice` run, and the direct-STL witnesses use the same two-slot loaded-preset fixture as the vector slices.

Accept one operand per occurrence, detached or `=`-attached, validated as exactly two finite coordinates joined by `,` or `x` (surrounding whitespace trimmed per coordinate), matching the ported `Point2d` deserialize (`config_types/point.rs`): the downstream scalar decode already accepts `x,y` or `xXy` (`options/decode.rs`, `model_config_deserialize/wire.rs`) and serializes back to the comma form, so no new decode wiring is needed. Repeated scalar occurrences are last-wins: only the final operand is applied, matching scalar storage in `read_cli` and the existing scalar handling for enums, floats, ints, percents, bools and strings in `resolve()` — adding `Point` to that scalar list is also what prevents comma-splitting the `x,y` form. A malformed operand (`bogus`) or a missing operand is rejected before input or preset loading, with no artifacts; Native exits 254 for the malformed form, but exact Native setup diagnostics and exit status are deferred. Values outside a definition's bounds travel the existing loaded-config validation path.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--best-object-pos '0.6x0.4'` detached, `--best-object-pos='0.6x0.4'` attached, `--best-object-pos '0.6,0.4'` (comma form equal to the `x` form), repeated `--best-object-pos '0.1x0.1' --best-object-pos '0.6x0.4'` (last wins), `--bed-mesh-probe-distance '60x60'` (second `Point` key; measured two-line Native change on the tracked fixture), a malformed operand rejection, and the omission control, on both the saved project fixture (`--slice 1 --outputdir out`) and the direct-STL loaded-preset route. Check the serialized `best_object_pos` / `bed_mesh_probe_distance` footer values and the changed-key column (machine column, last). Deferred: every other scalar kind, `scale_to_fit` (`coPoint3`, `PrintConfig.cpp:13040`, absent from the pinned registry), `sscanf` prefix/trailing-junk oddities, the empty attached form, exact Native setup diagnostics for malformed or missing operands, single-dash spellings, and routes beyond the two witnesses.

## CLI store-only Strings intake for AMS drying limitations and parallel printhead exclude areas

Admit `filament_dev_ams_drying_ams_limitations` and `parallel_printheads_bed_exclude_areas` through the Strings parser above, removing only their rows from the refusal list in `crates/ares-cli/src/args/strings.rs`; the three remaining refused keys stay refused, are deferred below, and carry no refusal tests. Admission reuses the same store-only path as `post_process`: the verbatim operand parser, the `;` join in `resolve()`, and the single-token core decode, with no new grammar and no new mechanism. Neither key has an import gate like `post_process`, so removing the rows is the whole code change.

No slicing consumer exists upstream for either key. `filament_dev_ams_drying_ams_limitations` is a coStrings definition with default `{""}` and no label or mode GUI field (`PrintConfig.cpp:8758-8759`, typed field `PrintConfig.hpp:1945`); its only upstream appearances are preset categorization as a filament option (`Preset.cpp:1524`, `:1584`) and the vendor device-option set (`PrintConfig.cpp:10295`), with no `libslic3r` slicing or G-code emission read. `parallel_printheads_bed_exclude_areas` is a coStrings printer definition (`PrintConfig.cpp:1047-1051`, typed field `PrintConfig.hpp:1998`) categorized as a printer option (`Preset.cpp:1606`); its only behavioral consumer is GUI edit synchronization, which copies the per-count area into the `bed_exclude_area` field when the count or areas option is edited (`Tab.cpp:2613-2619`), an edit-time GUI effect with no CLI or slicing read. Native CLI therefore accepts both operands, exits `0`, and changes only the two footer lines (the key line and `different_settings_to_system`) relative to the omission control; Ares ports exactly that boundary by storing and serializing the values. Storage already exists: the registry `Strings` definitions, the typed printer field `crates/ares-core/src/options/printer_options/remaining.rs:55` with its wire entries, and the footer serialization exercised by the witnesses below.

Witnesses, both lanes and whole G-code after only the producer banner is masked, on the saved route: omission control (empty `filament_dev_ams_drying_ams_limitations = ""`), `--filament-dev-ams-drying-ams-limitations=1` (two-line footer diff vs control), the joined form `--filament-dev-ams-drying-ams-limitations=1;0`, the detached form (byte-equal to the attached form), the repeated form `--filament-dev-ams-drying-ams-limitations=1 --filament-dev-ams-drying-ams-limitations=0` (byte-equal to the joined form), and the polygon string `--parallel-printheads-bed-exclude-areas=0x0,10x0,10x10,0x10`. Direct loaded-preset route witnesses, both lanes and whole G-code: the single form of each key. Sliced `--export-3mf` witnesses, both lanes: archive settings carry the admitted values on both binaries and the whole archives compare equal.

Deferred: `plugins` (needs a plugin-host audit of the capability manifest selection, `Config.cpp:1592-1601`), `slicing_pipeline_plugin` (the same plugin-host audit, `Print.cpp:3273-3276`), and `preset_names` (needs the preset bookkeeping port that rewrites the option from the physical-printer preset set, `Preset.cpp:4741`); empty-operand spelling; single-dash spellings.

## Trailing comma on comma-separated vector operands

The Floats, Percents, Ints and Bools vector parsers in
`crates/ares-cli/src/args/print_options.rs` share the one
`split_terminator` item split already used by
`parse_nullable_vector_operand` and by `resolve()`, instead of a plain
`split(',')` per parser. Upstream `ConfigOptionFloatsTempl::deserialize`
(`Config.hpp:932-953`, inherited by `ConfigOptionPercentsTempl`),
`ConfigOptionIntsTempl::deserialize` (`Config.hpp:1116-1136`) and
`ConfigOptionBoolsTempl::deserialize_with_substitutions`
(`Config.hpp:2016-2043`) all enumerate items with
`std::getline(is, item_str, ',')`, reached from `read_cli`
(`Config.cpp:1873-1896`) with append semantics. `std::getline` enumerates
every comma-separated field that is present in the operand:

- a trailing comma (`1.31,`) yields one item: after the delimiter is
  extracted the stream is at EOF, so the next `getline` fails without
  producing an item. The vector is `[1.31]`, and Ares admits it.
- an empty operand yields no items (`getline` fails on the empty stream
  immediately), a leading comma yields an empty first item, and `1,,2`
  yields an empty interior item. Ares keeps rejecting all three shapes at
  the CLI parser: the shared splitter collects the enumerated items, an
  operand with no items fails, and every enumerated item must validate, so
  the enumerated empty item fails. No refusal tests are added for these
  shapes; the existing parser posture is unchanged.

Witnesses, both lanes and whole G-code after only the producer banner is
masked: trailing-comma `--filament-density=1.31,` (footer `1.31`),
`--filament-shrink=99.5%,` (footer `99.5%`) on the direct-STL route and the
load-settings saved-slice route, `--nozzle-temperature=220,` (footer
`220`), and `--enable-pressure-advance=1,` on the direct-STL route. The
code commit touches no test files.

Deferred: registration of the `Point`, `FloatsNullable` and
`PercentsNullable` kinds in the same dispatch (measured separately), the
saved-lane `nil` float-or-percent feedrate divergence, and the empty
attached operand shape (`--key=`), which upstream `read_cli` resolves by
consuming the next argv token for non-bool kinds (`Config.cpp:1843-1849`)
and which binding stays rejected.

## Point, nullable floats and nullable percents kinds on direct STL and saved routes

Admit the remaining registry kinds `Point` (4 definitions), `FloatsNullable`
(56) and `PercentsNullable` (3) in the same registry-driven dispatch, with
no per-key lists. Upstream nullable creation lives in
`ConfigOptionDef::create_empty_option` (`Config.cpp:284-292`): a nullable
`coFloats` def creates `ConfigOptionFloatsNullable` and a nullable
`coPercents` def creates `ConfigOptionPercentsNullable` (for example
`bridge_speed` at `PrintConfig.cpp:2043-2055` and `filament_ironing_flow`
at `PrintConfig.cpp:4191`). The floats deserialize loop
(`Config.hpp:932-953`) streams each comma item, maps the `nil` sentinel to
the NaN value for nullable types and ignores the trailing optional `%``
for percents; percents serialize with `%` unless nil
(`Config.hpp:1300-1329`). Nullable vector operands therefore go through
the shared `parse_nullable_vector_operand` splitter with the same single
float and percent element rules the plain `Floats` and `Percents` kinds
use; no second copy of either element rule is introduced.

`Point` is the `coPoint` single 2D point (`Config.hpp:1534-1570`): its
deserialize accepts both the `x,y` and the `xXy` spelling (the two
`sscanf` forms) and serialize emits `x,y`. The CLI parser validates the
operand through the core decoder (`decode_config_value` with
`OptionValueKind::Point`, `crates/ares-core/src/options/decode.rs:285`),
which is the one implementation of that deserialize; no CLI-side `sscanf`
clone is added. `Point` joins the scalar last-operand rule in `resolve()`
so the comma spelling is kept as one operand instead of being split.

Witnesses, both lanes and whole G-code after only the producer banner is
masked: direct-STL `--best-object-pos=0.5x0.5` and `--best-object-pos=0.5,0.5`
(both footer `0.5,0.5`), `--bed-mesh-min=-100x-100`, `--bridge-speed=30`,
`--bridge-speed=nil` (no footer line), `--filament-ironing-flow=85%` and
`--filament-ironing-flow=nil` (no footer line); saved-slice
`--best-object-pos=0.5x0.5`, `--bridge-speed=30` and
`--filament-ironing-flow=85%`.

Deferred: nil elements that reach bridge or outer-wall speeds on the
saved route, and nil-containing outer-wall operands, hit the existing
non-finite feedrate guard in Ares while Native slices them; those shapes
stay excluded from the witnesses and tied to the separate
float-or-percent nil feedrate localization. Invalid-operand exit and text
parity and the empty attached operand shape stay as they are.
## Scalar Float and Percent numeric-prefix operands

This section supersedes the "one complete finite numeric operand" sentences of the scalar Float and scalar Percent sections above. Both kinds share one prefix parser at CLI intake, mirroring `std::istringstream >> double` in `ConfigOptionFloat::deserialize` (`Config.hpp:844-855`); `ConfigOptionPercent` (`Config.hpp:1237-1273`) inherits it. The stream extraction on the CLI route is `DynamicConfig::read_cli` (`Config.cpp:1785-1925`): scalar values reach `set_deserialize_nothrow` (`:1914-1919`), so a failed extraction prints `Invalid value for option --<key>` and setup fails before any input is loaded.

Grammar, measured on the pinned Native build with `--infill-direction=<operand>` on a tracked fixture (each row also checked against the plain scalar it must equal):

- Leading C-locale whitespace is skipped (`" 45"` reads 45); trailing text after the number is ignored.
- An optional `+`/`-` sign (`+13` reads 13; `-45` reads -45 and then meets the same `[0, 360]` range gate on both engines).
- The mantissa is digits, digits with a fraction (`45.5`), a trailing decimal point (`45.`), or a leading decimal point with digits (`.5`, `+.5`); at least one digit is required overall, so a lone `.` fails extraction.
- An exponent marker commits the field: `45e-1` reads 4.5 and `1e2` reads 100, but `45e` and `45e+` fail extraction instead of falling back to the mantissa.
- Conversion is correctly rounded decimal: `45e-999` reads 0 and subnormal results round without failing (`2.3e-324` reads 0, `5e-324` reads the smallest subnormal), while overflow past the largest finite double (`45e999`) fails extraction.
- Hex and named forms are not numbers in this extraction: `0x10` and `0x1p4` read the decimal prefix `0`, and `inf`, `infinity`, `nan` and `nan(123)` fail extraction.
- Suffix junk after a complete mantissa or exponent is ignored: `45,90` reads 45, `45junk` reads 45, `45.5.5` reads 45.5, `+13#2` reads 13, and `1_000` reads 1. For Percent the same prefix scan applies and the stored form keeps the canonical `%` suffix, so `40junk%` and `40%,bad` read `40%`.

Implementation boundary: one shared prefix scanner in `ares-core` (the existing C-locale stream-number port behind scalar float validation) returns the matched prefix text or a conversion failure; the CLI Float parser returns that text and the CLI Percent parser returns it with `%` appended. A failed scan keeps the current clap rejection before input or preset loading, with no artifacts; range gates downstream are unchanged. No core wire decoding changes: saved settings already carry normalized numbers.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--layer-height 0.3junk`, `--layer-height=0.3,bad`, `--layer-height ' 0.3'`, `--infill-direction=0x10`, `--sparse-infill-density 40junk%`, `--sparse-infill-density 40%,bad`, and `--sparse-infill-density 40junk`, each checked against its plain-scalar footer value and the changed-key column, plus the existing omission and plain-value controls. Deferred: invalid-operand diagnostic text and exit status, scalar Int prefix operands, scalar FloatOrPercent registration, hex-float and incomplete-exponent operands beyond the grammar above (which must fail, not fall back), and routes beyond the two witnesses.

## Scalar Int numeric-prefix operands

This section supersedes the "one complete signed 32-bit integer operand" sentence of the scalar Int section above. The Int kind does not reuse the float prefix grammar: it mirrors `std::istringstream >> int` in `ConfigOptionInt::deserialize` (`Config.hpp:1040-1050`), reached on the CLI route through `DynamicConfig::read_cli` (`Config.cpp:1914-1919`), so a failed extraction prints `Invalid value for option --<key>` and setup fails before any input is loaded.

Grammar, measured on the pinned Native build with `--wall-loops=<operand>` on a tracked fixture (each accepted row also checked against the plain scalar it must equal, in both lanes):

- Leading C-locale whitespace is skipped (`" 3"` reads 3) and trailing text after the digits is ignored, including a trailing space (`"3 "` reads 3).
- An optional `+`/`-` sign is part of the number (`+3` reads 3).
- The value is the longest run of decimal digits after the sign: `1.5` reads 1 (the decimal point is suffix text, not a fraction), `3e1` reads 3 (not 30), `0x10` reads 0 (decimal extraction stops at `x`), and `2junk` reads 2.
- At least one digit is required, and the extracted value must fit in a signed 32-bit integer: `2147483648` and `-2147483649` fail extraction, while `-2147483648` extracts successfully and then meets the same downstream range check as the plain `-2147483648` operand.

Implementation boundary: the CLI Int parser consumes the existing decimal-integer prefix scanner in `ares-core` (the sign-plus-digits scanner behind vector Int decoding; no second int scanner is added), additionally requiring the matched prefix to parse in range as `i32`. A failed scan keeps the current clap rejection before input or preset loading, with no artifacts; downstream range checks are unchanged. No core wire decoding changes: saved settings already carry normalized numbers, and vector Int operands already prefix-parse.

Witnesses, both lanes and whole G-code after only the producer banner is masked: `--wall-loops 3junk`, `--wall-loops=1.5`, `--wall-loops=3,bad`, `--wall-loops=3e1`, `--wall-loops=0x10`, `--wall-loops=+3`, `--wall-loops ' 3'`, and `--wall-loops=3 `, each checked against its plain-scalar footer value and the changed-key column, plus the existing omission and plain-value controls. Deferred: invalid-operand diagnostic text and exit status (including the overflow forms above), scalar Int operands beyond the two witnesses, and routes beyond the two witnesses.
