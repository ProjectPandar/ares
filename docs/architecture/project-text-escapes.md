# Project text setting escapes

## Upstream boundary

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) loads every JSON text
setting through `ConfigBase::load_from_json` (`src/libslic3r/Config.cpp:875-1171`):

- A JSON string reaches `set_deserialize` (`Config.cpp:983-990`), whose
  `ConfigOptionString::deserialize` (`Config.hpp:1177-1181`) calls
  `unescape_string_cstyle` (`Config.cpp:150-171`). Backslash-`n` and
  backslash-`r` become LF and CR, any other escaped character loses the
  backslash, and a trailing backslash makes `deserialize` return false. The
  option was already created with its default (`Config.cpp:1725-1745`), so
  the failed `set_deserialize` aborts `load_from_json` at that key: keys read
  before it keep their loaded values, later keys are not read, and the load
  returns -1 (`bbs_3mf.cpp:2806-2810` records the error and continues).
- A JSON array of strings runs `parse_str_arr` (`Config.cpp:886-930`). For
  `coStrings` the escape flag is true (`Config.cpp:1035-1052`), each member is
  quoted and passed through `escape_string_cstyle`, joined with `;`, then
  `ConfigOptionStrings::deserialize` (`Config.hpp:1189-1214`) runs
  `unescape_strings_cstyle` (`Config.cpp:173-242`). This round trip preserves
  every member as parsed from JSON; it does not apply the scalar rule.
- `handle_legacy` and the substitution rule run between the JSON string and
  the option deserializer (`Config.cpp:596-617`).

`ConfigBase::save_to_json` (`Config.cpp:1557-1600`) writes ordinary scalar
strings raw (only `bed_custom_texture` and `bed_custom_model` are serialized),
while string vectors write `vserialize` (`Config.hpp:1219`, escaped). A saved
project can therefore have a scalar value that fails on reopen, such as a
single backslash; this is upstream behaviour and is preserved.

The same scalar text rule applies when preset JSON documents are loaded into
their raw configuration. Object, part and plate XML values, layer range XML,
custom G-code XML, and CLI print overrides use their existing typed readers
(`options/model_config_deserialize`); they already decode at their own load
boundary.

## Ares destination

- `options/model_config_deserialize/wire.rs` owns the single scalar and
  vector C-style unescape implementation. `options/region_options/metadata.rs`
  delegates to it instead of keeping a second copy.
- `project/raw_settings/legacy.rs` and `project/load/settings.rs` decode scalar
  `OptionValueKind::String` values once at project-settings load, in the
  legacy-normalized key order, after `handle_legacy`. A trailing escape
  replaces that key with its registered default and interrupts the load,
  retaining only keys processed through the failing key.
- `profiles/catalog/document/child.rs` and `profiles/fragment.rs` decode scalar
  string values once for JSON preset documents and flattened preset files;
  cached preset fields and registered defaults already hold decoded values.
  `options/json_deserialize.rs` no longer decodes scalar strings a second time
  while building typed preset/project values.
- Everything downstream reads the decoded raw value: G-code template
  expansion, the configuration block, `--export-settings`, saved 3MF
  `project_settings.config`, and the web API loaders that use the same project
  loader.

## Included and deferred

Included: scalar `coString` decode for embedded project settings, preset JSON
documents, `--load-settings` overlays on projects, and default/substitution
state on a trailing escape; array `coStrings` identity rule; raw scalar save
and the resulting reopen failure behaviour; one shared decoder.

Deferred: no new decoding for XML readers whose typed readers already match
Native, and no repair of upstream save/reopen backslash loss.
