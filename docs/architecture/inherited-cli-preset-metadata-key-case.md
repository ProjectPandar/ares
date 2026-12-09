# Inherited CLI preset metadata key casing

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads the authored metadata of explicit `--load-settings` and
`--load-filaments` files in `OrcaSlicer.cpp:2205–2245`. The JSON reader
(`libslic3r/Config.cpp:932–980`) parses the object first, then matches
reserved keys with `ascii_iequals`, independently of whether the preset
inherits. The guarded `inherits` and `include` arms are separate. Exact
repeats have already collapsed to the last value in the parsed object;
for distinct spellings, `emplace` keeps the first in parsed key order.
`OrcaSlicer.cpp:2424–2454` checks the filament type and records the explicit
file's `filament_id` for the CLI slot.

In Ares, `crates/ares-core/src/profiles/load_settings/metadata.rs::parse`
applies its reserved-key fold only to flat files. Inherited explicit files
bypass it, so `load_settings.rs::parse_file` can see an empty type, and
`compose_with_project` can read an empty or wrong authored ID before applying the slot
override (`load_settings.rs:246–255,282–285`). Apply the existing fold to
both forms of explicit JSON. Keep one reserved-key list and one sorted fold;
reuse the existing exact-repeat object decode. Do not fold ordinary option
keys or the guarded `inherits` and `include` keys. The installed-user
source classifier and record loader keep their existing `from` rules.
Vendor child/index decoding, discovery, and vendor admission without a
resolved filament ID are outside this slice.

## Verification

Stage a manifest-backed Ender-3 and `Generic PLA @Creality` filament with
nonempty `inherits`. Vary only filament metadata: mixed-case `TyPe`,
mixed-case `FiLaMeNt_Id`, and distinct ID spellings with conflicting
values. Put the winning mixed spelling after the lowercase one in the
file to distinguish parsed key order from text order. Run the lowercase,
mixed `setting_id`, and mixed `renamed_from` controls on the same route.
The latter two check whole slice output, not metadata consumers elsewhere.

On base `61b77eaa6301902fe4efef9bcfb8ad793bdcedf1`, Native slices all
cases and matches the lowercase control. Ares exits 1 without outputs for
`TyPe`, uses an empty ID for mixed-only `FiLaMeNt_Id`, and uses the wrong
ID for the collision. Run both pinned oracle lanes Native first before
editing production. After the change, require matching exit status, full
G-code with only generator-banner normalization, and full `result.json`
using the existing wall-clock normalization. The controls and adjacent
flat, inherited, and vendor cases must stay green.
