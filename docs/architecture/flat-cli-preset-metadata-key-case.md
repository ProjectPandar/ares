# ASCII case matching of flat CLI preset metadata keys

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) uses the
same `load_config_file` lambda for explicit `--load-settings` and
`--load-filaments` files (`src/OrcaSlicer.cpp:2215–2238,2280–2284,2418–2430`).
The `ConfigBase::load_from_json` overload it calls passes
`load_inherits_to_config=true` (`src/libslic3r/Config.cpp:866–875`). Its
reserved-key loop compares keys with `ascii_iequals` and inserts the
canonical spellings into the metadata map. The comparator folds only ASCII
`A`–`Z` (`src/libslic3r/Utils.hpp:315–320`). The ordinary option branch uses
`it.key()` unchanged (`Config.cpp:939–984`); spelling variants of option
keys are not aliases.

In Ares, `crates/ares-core/src/profiles/load_settings.rs:103–120` parses the
external file into `ProfileDocument`. Its derived deserializer matches exact
keys (`profiles/catalog/document.rs:58–71`): `NaMe` leaves the required
`name` missing, and `TyPe` leaves `type` empty, failing kind admission.
Apply the matching rule at flat external preset admission, before interpreting
metadata or admitting the preset kind. Both CLI lists must agree. Do not
change the shared catalog schema, fragment parser, vendor manifests, source
record selection, resolved parent documents, or embedded 3MF metadata.

## Reserved fields

This rule applies only to top-level keys in self-contained CLI preset files
that need no parent or include resolution. Match the active reserved branches as
one set, using the names in `src/libslic3r/Preset.hpp:55–77,96`. Included keys
must be handled as their canonical lowercase spelling; keep the existing
meaning and validation of the corresponding lowercase value.

| Key | Native loop (`Config.cpp`) | Flat CLI disposition |
| --- | --- | --- |
| `version` | `:942–943`: metadata | Include; retain as metadata. Catalog user-record version checks are unchanged. |
| `is_custom_defined` | `:945–946`: skip, not an insertion | Recognize and ignore; do not deserialize it as an option or expose its value. |
| `name` | `:948–951`: metadata and special project-name check | Include for preset identity. The `"project_settings"` value's project-only side effect is not part of this slice. |
| `url` | `:953–954`: metadata | Include as metadata, not an option or a URL lookup. |
| `type` | `:956–957`: metadata | Include before kind admission, without changing which type values are accepted. |
| `setting_id` | `:959–960`: metadata | Include as metadata, not an option or a new preset lookup key. |
| `filament_id` | `:962–963`: metadata | Include; preserve the authored ID used for explicit filament slots. |
| `from` | `:965–966`: metadata | Include before source-value validation; keep existing `system`/`User`/`user` spelling rules and do not change inherited source discovery. |
| `description` | `:968–969`: metadata | Include as metadata, not an option. |
| `instantiation` | `:971–972`: metadata | Include before document admission; do not change the existing lowercase field's selectability policy or vendor resolution. |
| `inherits` | `:974–975`: metadata only when `load_inherits_to_config=false` | Not folded on this route. Keep existing exact-spelling inheritance semantics. |
| `include` | `:977–978`: dumps metadata only when `load_inherits_to_config=false` | Not folded on this route. Keep existing exact-spelling include semantics. |
| `renamed_from` | `:979–980`: Orca metadata | Include as metadata, without introducing a rename lookup or changing catalog alias resolution. |

The Ares callers that make key spelling observable are preset kind and name
admission, `from` validation and descriptors, explicit filament ID capture
(`profiles/load_settings.rs:94–95,103–120,192–215,233–241,292–314,355–364`),
and `instantiation` selectability (`profiles/catalog/store.rs:237–242`).
Other included fields are metadata, not registered settings; the separate
fragment metadata reader (`profiles/fragment/metadata.rs:205–231`) remains
unchanged. The header used for inherited source discovery
(`crates/ares-cli/src/preset_sources.rs:145–167`,
`profiles/catalog/document.rs:170–198`) is outside this flat-file rule.
Never fold ordinary option keys, nested keys, metadata values, filenames,
preset identities, or inheritance targets. In particular, a field tracked as
metadata elsewhere (such as `compatible_printers`) does not join this list.

## Collisions

This section supersedes the previous collision decision and replaces the
current `crates/ares-core/src/profiles/load_settings/metadata.rs:38–45,69–71`
plan to leave collisions on the original deserializer path. The old behavior
must not be retained: flat CLI metadata admission follows the upstream
iteration and insertion rule below.

For each top-level JSON object, sort the parsed member keys by their raw
UTF-8 bytes using ascending bytewise order. Walk that sorted sequence once.
For a reserved metadata key, compare the spelling with the existing ASCII
case-insensitive matcher. Keep the first member in each case-equivalent
reserved-key group and present its value under the canonical lowercase field.
Once a group has been kept, every later spelling in that group is consumed and
dropped. A losing spelling is **not** passed to `set_deserialize`, is not
reported as an ordinary unknown option, and cannot overwrite the retained
metadata value. The `is_custom_defined` group remains skipped entirely,
including its first member.

This is the direct Ares form of Orca's `nlohmann::json` default `std::map`
object order (`deps_src/nlohmann/json.hpp:490–510`) and
`Config.cpp:939–980` `key_values.emplace` behavior. `emplace` preserves the
first canonical insertion. Thus `NaMe` precedes `name`, `TyPe` precedes
`type`, and `FrOm` precedes `from`; those mixed-case values win when both
spellings are present. The rule is based on parsed object order after the
bytewise sort, not textual member order or a last-wins reserialization.
Repeated identical JSON members retain the JSON parser's existing handling;
this slice specifies differing spellings of one reserved key.

The reserved set is still only the flat CLI metadata set in the table above.
`inherits` and `include` remain outside this folding rule because the CLI
calls `load_from_json` with `load_inherits_to_config=true`; their guarded
upstream metadata arms are not entered on this route. Do not sort or fold
ordinary option names, nested keys, metadata values, filenames, preset
identities, inheritance targets, or vendor/project records. An ordinary key
such as `LaYeR_HeIgHt` remains authored and is not allowed to override
lowercase `layer_height`.

## Verification

Use a placed STL and one flattened Creality Ender-3 0.4 machine/process/filament
trio via the public CLIs. Load the same authored files into live Orca and Ares
in the official and seeded lanes, with Native run first in every case. Set
process `layer_height` to `"0.21"`.

The primary witness contains all three pairs in one process file:
`name` + `NaMe`, `type` + `TyPe`, and `from` + `FrOm`, with different values.
Set the mixed-case values to the valid process name, `process`, and `system`,
and the lowercase values to deliberately different values. Native must accept
the file using the mixed-case values selected by sorted first-wins admission.
Ares must accept the same file, report code 0, and produce identical whole
G-code after removing only the existing generator banner.

Controls are (1) the ordinary lowercase metadata file with no collisions and
(2) the same process file with a mixed-case ordinary `LaYeR_HeIgHt` value that
differs from lowercase `layer_height`; both must match Native acceptance,
report code, and normalized G-code. Do not accept a comparator that hides the
collision or checks only an error string. Compare real outputs, not stored
Native goldens; retain per-lane inputs and reports as repeatable artifacts.
