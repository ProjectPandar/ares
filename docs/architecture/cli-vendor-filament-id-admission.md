# Explicit vendor filament ID admission

## Upstream rule

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
loads the explicit source manifest and its base filament library through
`PresetBundle::load_source_vendor` (`libslic3r/PresetBundle.cpp:614–686`).
Within the manifest's `filament_list`, its resolver uses the entry's authored
ID, or, if empty, the available `inherits` parent's ID. Check the previous
local registrations first and then the base `OrcaFilamentLibrary` map, even
when configuration came from a same-name local parent without an ID
(`:7794–7817,8040–8095,8113–8118`). Registration uses the decoded child name
and walks the manifest rows in installation order. `include` layers only
config and never supplies the ID (`:7830–7847`). Do not infer an ID from
printer keys, names, a compatibility list, or an unrelated filament.

The vendor JSON reader gets the authored ID from the ordinary reserved-key
metadata dispatch (`Config.cpp:932–963`; `PresetBundle.cpp:8434,8455–8460`).
The first case-insensitive spelling in parsed key order wins after exact
repeats collapse. An empty string and an absent member are both empty for
ID resolution.

A config-only non-Template row can have no ID; when it has a resolved ID it
registers it for later children. Each installed system filament needs a
nonempty resolved ID unless the vendor stem is exactly `Template`
(`PresetBundle.cpp:7858–7862,7970–7976,8003–8012`). Check all filament rows,
not just the explicit selection. Failure aborts source vendor resolution
(`:8057–8064`); `OrcaSlicer.cpp:2238–2241` returns the configuration-file
error. A successful explicit `--load-filaments` slot still reports the ID
from the authored file, not the resolved vendor ID (`:2244–2248,2452–2454`).

## Rust boundary and exclusions

Add the ID admission check to the explicit manifest installation in
`crates/ares-core/src/profiles/catalog/source_records.rs`, before admission
by source file identity. Retain the base-library IDs needed by subsequent
vendor installs; use ordered registration for the current catalog. Return
`SliceError::InvalidPresetFile` so the existing CLI mapping writes a full
`return_code=-5` report (shell exit 251) with no G-code. Leave config layering,
parent selection, CLI authored output IDs, flat/user presets, typed catalog
transport, and optional resource discovery unchanged. This slice does not
change other vendor validation or recover from unresolved config parents.

## Verification

Use the pinned official and seeded CLI lanes, Native first. On
`3de8299c919a8a7d685115d5215141110d5d95ab`, four cases reject in Native and
slice in Ares: omitted ID, empty ID, include-only ID, and a missing ID on an
unselected installed sibling. After the fix, match exit 251, no G-code and
the complete normalized rejection report in every case. Require success
controls for an authored ID, a local inherited ID, a base-library ID when
the same-name local parent has no ID, and a filament-only `Template` vendor
whose display name is not `Template`. Compare exit status, full G-code
with only generator-banner normalization, and full `result.json` with only
the existing wall-clock normalization. Keep prior inherited reserved-key
and explicit authored-ID witnesses green.
