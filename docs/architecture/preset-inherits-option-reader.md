# `inherits` is a coString option, not preset metadata

## Boundary and authority

The CLI opens preset JSON through `ConfigBase::load_from_json` with
`load_inherits_to_config = true` (`Config.cpp:866-872`). The metadata branch
at `:974-976` therefore does not claim `inherits`; it falls into the normal
option branch at `:985-1063`. `inherits` is a `coString` definition
(`PrintConfig.cpp:5065`):

- a JSON string deserializes as its string value;
- a number, boolean, null or object is skipped with the `invalid json type`
  log entry, leaving the option's default empty string;
- `[]` and `[[]]` pass `parse_str_arr` with an empty wire, and the coString
  deserializer stores an empty string;
- arrays of strings go through the same comma-joined wire as other scalars.

## Ares boundary and rule

`profiles/load_settings/sanitize.rs` keeps `inherits` in the preserved
metadata set, so `ProfileDocument` later tries to deserialize the raw value
as a string and rejects numbers, booleans, objects and empty arrays with a
hard error. Remove `inherits` from that set (keeping `include`/`includes` as
profile document fields); it then follows the ordinary option branch:
non-string scalars/objects are dropped, empty and nested-empty arrays become
the empty wire text, and normal string arrays use the joined coString wire.
The same `sanitize_preset_document` failure path reports malformed arrays as
the preset config error.

## Failure model

Rejecting a number, boolean, object, `[]` or `[[]]` in a machine file, treating
`inherits` as metadata during project loads, or storing a non-empty value from
an ignored non-string type diverges.
