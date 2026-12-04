# Legacy conversion of inherited CLI preset layers

## Upstream behavior

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Config.cpp:600–615` calls `PrintConfigDef::handle_legacy`
for every authored key before it binds that key's value. The JSON loader
routes strings through this binding (`:985–987`) and applies legacy
handling for arrays as well (`:1008–1058`). For example,
`PrintConfig.cpp:9978–9979` renames `extruder_clearance_max_radius` to
`extruder_clearance_radius` without changing the value.
`PresetBundle.cpp:7796–7839` starts with the resolved parent (or the
collection default at the root), applies ordered include diffs, and
applies the preset's own values last. An alias in a parent can therefore
replace a canonical value from an earlier ancestor, and a child can
replace it in turn.

## Ares boundary

In `crates/ares-core/src/profiles/catalog/source_records.rs`,
`LoadedPresetSources::populate` prepares the manifest-backed records
admitted by source identity for `--load-settings`. It starts with the
collection defaults and extends one map with `Catalog::resolved_layers`.
A parent without includes can supply the old spelling unchanged. In the
flattened record that key is separate from the canonical default or an
ancestor's canonical key. The later typed load sees both in key order,
so the canonical value overwrites the legacy assignment regardless of
which layer authored it. For example, the P1P inherits `68` from
`fdm_bbl_3dp_001_common`, but Ares keeps the canonical default `40`. The
Neptune 3 Pro inherits `68` from `fdm_elegoo_common` over the root's
canonical `65`; Ares keeps `65`.

Use `ProjectSettingsRaw::handle_legacy` in
`crates/ares-core/src/project/raw_settings.rs`, Ares's existing raw preset
conversion for `PrintConfigDef::handle_legacy`, on every authored layer
before it is overlaid in `LoadedPresetSources::populate`. Apply it to all
authored keys in each manifest-backed machine, process, or filament layer,
not only to the clearance-radius alias. Where existing include resolution
already converts the authored keys, preserve that result and the include
diff order rather than treating the resolved include data as new input.
Preserve precedence across defaults, ancestors, includes and the leaf,
including the existing order when both spellings occur in one layer.
Do not normalize the final flattened record in lieu of the per-layer
conversion. The resolved values must reach slicing and export through
the normal config path. This adds no conversion rules and changes neither
source admission, include selection, nor variant completion.

## Verification

Use direct STL CLI slices with the stock machine and one compatible stock
process and filament, a 20 mm cube, and no prime tower. Compare complete
ordered G-code with only generator-line normalization. On the baseline,
Bambu Lab P1P 0.4 and Elegoo Neptune 3 Pro 0.4 differ only on
`extruder_clearance_radius` (`68` versus `40` and `68` versus `65`,
respectively, Native first). Bambu Lab A1 0.4 authors the legacy key on
its leaf; both sides emit `73` and the whole files already match.
Verify that both inherited cases become whole-file equal without changing
the leaf control or a child's explicit override of an inherited radius.
Include a second legacy spelling in an inherited layer so a radius-only
special case cannot satisfy the contract. Keep unrelated stock differences
separate from that check.
