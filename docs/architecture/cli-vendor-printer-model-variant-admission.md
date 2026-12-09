# Vendor printer model and variant admission

## Upstream rule

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) loads
an inherited explicit system preset's source bundle through
`PresetBundle::load_source_vendor` (`libslic3r/PresetBundle.cpp:654–688`).
The vendor's machine model records are loaded before its machine presets.
Each printer preset resolves its inherited config, ordered includes, and own
settings (`:7794–7839`). A row whose `instantiation` is exactly `"false"`
is config-only and returns before printer admission, except when the vendor
file stem is exactly `Template` (`:7856–7862`).

After normalization, `resolve_vendor_preset` checks the resolved printer
config (`:7865–7899`): both `printer_model` and `printer_variant` must be
nonempty. The model must match a model ID in the current vendor's model
list, and the variant must belong to that model. Neither a preset name nor
a numeric nozzle diameter substitutes for these lookups. Test every
instantiated machine row in the source manifest, even when a different
machine is selected. A failed check propagates through
`commit_vendor_preset` and `install_vendor_entries` to `failed_loading_error`
(`:7967–7970,8066–8071`).

## Rust boundary and exclusions

Check the machine rows at the shared `Catalog::push_vendor` boundary. That
covers CLI manifests, the one-shot JSON catalog, and incremental catalog
loads through `PresetCatalog.addVendor` in WASM. Reuse the catalog's model
decode and resolved configuration. Return `SliceError::InvalidPresetFile`
so the existing CLI mapping emits shell exit 251, a `return_code=-5` report,
and no G-code.

Config layering, missing and forward parent resolution, include resolution,
`Template` selection, filament-ID admission, and installed-printer filtering
retain their existing rules. The numeric diameter
consistency check at `PresetBundle.cpp:7901–7936` only runs in validation
mode and is outside this slice.

## Verification

Use pinned official and seeded CLI lanes, Native first. Keep the selected
machine, process, and filament unchanged. Add one unselected manifest
machine: an omitted and unresolved model, an empty variant, an unregistered
model, and an unregistered variant must all reject. Require successful
controls for a registered model/variant pair, both fields inherited from a
preceding machine, and an ordinary config-only row with an unregistered
model. At the incremental catalog API, assert that the vendor load rejects
an instantiated printer without a variant, independently of filtering an
imported printer against the installed variants. Compare CLI exit status,
whole G-code with only generator-banner
normalization, and whole `result.json` with only the existing wall-clock
normalization; distinguish an absent G-code file from an absent report.
