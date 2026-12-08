# Vendor index root scalar dispatch

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) parses each vendor root member in `PresetBundle.cpp:8232–8261` with one case-insensitive dispatch. The `version`, `url`, `description`, and `name` arms are all in the same loop; list dispatch begins afterward at `:8262`. Exact duplicate members have already collapsed in the nlohmann DOM, while distinct spellings are visited in parsed object order.

Port the four root scalar arms together at the raw `VendorManifest` boundary in `crates/ares-core/src/profiles/catalog/document.rs`:

- `name` is optional. When present it must be a string, and all case-equivalent spellings assign the root display name in parsed key order. An omitted name must not reject the manifest.
- `version` is optional. When present it must be a valid Orca semver and all case-equivalent spellings are validated and assigned in parsed key order. An omitted version is accepted. A malformed surviving value rejects the manifest even if another case-equivalent spelling follows it, matching Native's per-member validation.
- `url` is optional and case-insensitive. When present it must be a string, matching Native's `std::string` conversion. The explicit preset loader consumes the validation result. The URL is used by Native's preset updater.
- `description` is optional and case-insensitive. Native only logs its JSON value, so preserve acceptance of any JSON value and do not add a type restriction or discovery behavior.

Keep exact last-wins parsing, all four list dispatch arms, row `name`/`sub_path` handling, UTF-8 BOM support, and optional resource discovery semantics unchanged. Discovery remains out of scope; the explicit CLI caller is `crates/ares-cli/src/preset_sources.rs:295`.

## Verification contract

Use the staged Ender-3 manifest and pinned Native first in official and seeded lanes. Compare exit status, complete G-code after existing generator-banner normalization, and complete `result.json` after normalizing only existing wall-clock fields. Include lowercase controls, mixed-case `name`, omitted `name`, mixed-case valid `version`, omitted `version`, malformed mixed-case `version`, malformed version followed by a valid spelling, mixed-case URL and description, and malformed mixed-case URL. Native's successful outputs must match the lowercase control. Malformed version and URL must produce exit 251 and report −5 without G-code. Preserve exact-repeat and distinct-spelling controls.
