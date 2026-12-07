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

Only one authored spelling per included key is covered. Both multiple
case spellings of one reserved field and repeated identical JSON members are
outside this change. Leave colliding spellings to the existing parsing path;
do not collapse them into a canonical key or replace existing duplicate-field
handling. Native `std::map::emplace` preserves the value first inserted for
the canonical key in **parsed JSON iteration order**, not necessarily the
first textual member; the `name` side effect in `Config.cpp:948–951` is also
independent of whether insertion succeeded. Do not infer a last-wins rule
from object reserialization or change the parser's duplicate-member policy.

## Verification

Use a placed STL and one flattened Creality Ender-3 0.4 machine/process/filament
trio via the public CLIs. Load the same authored files into live Orca and Ares
in the official and seeded lanes. Set process `layer_height` to `"0.21"`.
Use lowercase `name` and `type` controls, then replace exactly one process
key with `NaMe` or `TyPe`, keeping its value and all other inputs identical.
Live Orca admits all three inputs and produces the same `layer_height` footer
and identical G-code after removing only the existing generator banner. Ares
must match Native acceptance, report code and normalized G-code for each
input. Before the change, `NaMe` fails the required-name parse and `TyPe`
fails kind admission; the lowercase slice already matches.

A separate filament witness can replace only `filament_id` with
`FiLaMeNt_Id` in the explicit filament file and compare the emitted
`filament_ids` footer to live Native, with a nonempty lowercase ID control
(`OrcaSlicer.cpp:2250–2255,2449–2452,3616–3622`). Keep a case-sensitivity
control: a `LaYeR_HeIgHt` key with a different value must not override the
ordinary lowercase `layer_height`. Check the live Native footer rather than
comparing unknown-key diagnostics. Compare real outputs, not stored goldens;
register cases below the existing CLI parity module.
