# Saved project without volumes with `--orient 1`: upstream SIGSEGV, typed refusal

## Native boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads a saved
project whose object has no model volumes (an empty `3D/Objects/<name>_<id>.model`
resource, `bbs_3mf.cpp:4361-4392`; `ModelObject::volumes` stays empty) and runs
the `--orient 1` action (`OrcaSlicer.cpp:5268-5288`): `orientation::orient` on
that object. With no model-part volume the mesh is empty and the orientation
machinery dereferences missing geometry, crashing Native with `SIGSEGV`
(observed rc `-11`, no archive, `x10_saved_no_volumes_orient1`). The same
project without `--orient` (`--arrange 1` or the default export) succeeds in
Native (rc 0, archive written).

The crash is a property of the upstream program on malformed geometry; its
result is not a defined value, so it is not a parity target.

## Ares destination

`crates/ares-core/src/project/export/saved_presets/orient.rs:14-21`
(`orient_supported`) requires every object to have at least one instance and
at least one volume; the unsliced export path returns the existing typed
refusal `unsupported 3MF export option --orient`
(`saved_presets/orient.rs:5-7`, CLI result `-2`, exit `254`). The arrange
path (`arrange_supported`) does not require volumes, and
`assign_geometric` in `saved_presets/plates.rs` treats an object with no
model-part volumes as the default zero bounding box
(`ModelObject::instance_convex_hull_bounding_box`, `Model.cpp:1803-1813`,
`BoundingBox.hpp:24`), so `--arrange 1` and the default unsliced export
succeed and match Native (`x10_saved_no_volumes_arrange1`,
`x8_saved_no_volumes`).

## Included and deferred

- Included: saved project with an empty split model member under
  `--export-3mf` without `--orient` succeeds (both `--arrange 1` and default);
  `--orient 1` keeps a typed refusal with no output archive, documented here
  instead of reproducing the upstream crash.
- Deferred: no orientation of volume-less objects; any upstream fix for the
  crash is out of scope. Sliced-route volume-less admission stays on the
  sliced export path.


## Embedded filament preset with an empty `filament_settings_id`

`bbs_3mf.cpp:2882-2888` reads `filament_settings_id` from an embedded
`Metadata/filament_settings_N.config` into `ConfigOptionStrings` and takes
`filament_names->values[0]`. An empty array (or an empty scalar that clears the
vector) leaves `values` empty, so Native's `values[0]` is undefined behaviour.
Native 2.5.0 happens to produce an empty preset name on the probed archive
(`{"filament_settings_id":[]}` -> `"name": ""`), but the access is not a defined
contract.

Ares refuses the archive with the typed `SliceError::EmbeddedFilamentPresetEmptyId`
(CLI exit `1`, message `embedded filament preset has an empty filament_settings_id`,
no output archive) instead of reading `values[0]` from an empty list.

## Legacy `print_setting_N.config` INI

`bbs_3mf.cpp:2067-2069,2846` loads legacy `Metadata/print_setting_N.config`
members with `ConfigBase::load_from_ini` (boost property_tree `read_ini`,
`Config.cpp:1175-1191`). Ares follows its sections (text up to the first `]`,
trailing text ignored), duplicate-key / duplicate-section / missing `=` /
empty-key / unmatched-`[` errors, and keeps non-empty sections as top-level
entries with an empty value so a section named like a String option sets it
to `""` and one named like a numeric option reports Native's
`Invalid value provided for parameter <key>: `. Root options with non-UTF-8
values that Native parses as numbers report the same Native invalid-value
message.

For a text option (`String`/`Strings`, e.g. `notes`, `print_settings_id`, a
G-code) carrying non-UTF-8 bytes, Native reaches `nlohmann::json` serialization
and aborts (`type_error.316`, SIGABRT); Ares cannot store non-UTF-8 in its
`String` model, so it returns the typed `SliceError::EmbeddedPresetIni`
(CLI exit 250, message `legacy INI text value for <key> is not valid UTF-8`,
no archive) with its own wording instead of reproducing the crash. Unknown
options with non-UTF-8 values stay ignored.
