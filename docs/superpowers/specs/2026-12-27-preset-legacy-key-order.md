# Preset legacy-key checks run per key in load order

## Upstream boundary

`ConfigBase::load_from_json` (`Config.cpp:939-1058`) reads the preset JSON
object in key order. For each entry it calls `handle_legacy` and then
`set_deserialize` immediately (`Config.cpp:577-581,654-709`). Malformed scalar
numbers fail at that entry and stop the load; bool/enum substitutions are
recorded for that entry at that point, before any later key is read.

## Ares destination

`crates/ares-core/src/profiles/load_settings/sanitize.rs` implements that
per-entry boundary for `--load-settings`/`--load-filaments`. It previously
collected the whole `fields` map first and ran scalar checks and substitution
warnings in a second pass. When an old key and its current key both mapped to
one canonical key, the later BTreeMap insertion replaced the earlier value
before that value was checked. Bad old values could vanish, and two bad values
produced one warning instead of two.

## Contract

- Normalize scalar values, reject invalid bool-vector wires, and record
  bool/enum substitutions for each entry when it is read, in key order.
- Apply the same per-entry step to both JSON string and array branches after
  legacy key/value migration.
- Keep later keys overwriting earlier canonical keys, while preserving earlier
  failures and substitution warnings.
