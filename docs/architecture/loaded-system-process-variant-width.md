# Complete loaded system process variant vectors

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
resolves an explicitly loaded system process with nonempty `inherits` by
source file identity. The CLI delegates to the system resolver
(`OrcaSlicer.cpp:2121–2129,2145–2157`); the resolver copies the configuration
of the matching preset, using the vendor manifest loader when needed
(`libslic3r/PresetBundle.cpp:581–605,614–643`). A typed file without
inheritance bypasses this resolution.

The vendor loader builds a configuration from the parent or collection
defaults, listed includes, and the entry's own settings
(`PresetBundle.cpp:7796–7839`). It calls `extend_default_config_length`
before retaining or instantiating the configuration (`:7848–7865`).
`libslic3r/Preset.cpp:313–365` resizes present process variant options to
the resolved `print_extruder_variant` count, or one if absent. The option
set is `print_options_with_variant` (`libslic3r/PrintConfig.cpp:10105–10151`),
and the collection defaults provide one ID and one `Direct Drive Standard`
variant (`:6412–6424`). Resizing discards excess tail elements or grows a
nonempty vector by copying its first element (`libslic3r/Config.hpp:687–716`).

For a single head with one variant, `libslic3r/PrintApply.cpp:1421–1434`
does not gather process variants again. The G-code config block serializes
the already applied configuration (`libslic3r/GCode.cpp:4912–4917,8272–8274,
8369–8378`); it does not resize these values.

## Ares boundary

`LoadedPresetSources::populate` in
`crates/ares-core/src/profiles/catalog/source_records.rs` flattens the
vendor layers for source identity lookup. It completes vector length for
a machine record but not for a process record. Explicit system presets
are then admitted by identity and inserted as direct imports
(`profiles/catalog/store.rs`, `profiles/load_settings.rs`). Regular catalog
user process completion does not run on these imports
(`profiles/catalog/compose.rs`). Both the typed process and raw config can
therefore retain columns that the vendor loader drops upstream.

Apply the existing `preset_normalization::extend_default_config_length`
resize to the resolved system process on this source-identity route,
before handing the record to direct import. Use the resolved process
variant count and registered ownership, not printer nozzle count, longest
option vector, vendor, or acceleration names. The completed preset must
feed both typed options and raw settings. Keep inherited non-variant
settings and preset identity intact.

Do not change machine normalization, regular catalog or user preset
loading, standalone typed files, physical-printer variant selection,
whole-nil fallback policy, or G-code formatting. Upstream's same load
step also visits registered filament options, using
`filament_extruder_variant` (`Preset.cpp:327–328,352–365`). Ares currently
omits that step for system filament source records as well. Its fresh-STL
filament merge separately resizes loaded values during slot splicing
(`profiles/catalog/cli_slots.rs::splice_dense_variants`). The three stock
cases below load inherited system filaments and show no filament-output
difference. This change covers the demonstrated process discrepancy;
filament load-time behavior beyond these controls is not established.

## Whole-file parity

Slice the same synthetic 20 mm cube through the explicit system file route
with OrcaSlicer v2.5.0 official and seeded references. Compare every byte
except the generator banner, separately against each Native lane.

| Stock printer | Process and filament | Baseline |
| --- | --- | --- |
| Volumic EXO65 Stage 2 (0.6 nozzle) | `Normal speed (Stage 2) - 0.20mm`, `Volumic UNIVERSAL Ultra` | First difference at line 7320 |
| Volumic SH65 (0.4 nozzle) | `Normal speed - 0.15mm`, `Volumic UNIVERSAL Ultra` | First difference at line 9867 |
| Meltingplot MBL 136 1.2 nozzle | `0.56mm Optimal 1.2 nozzle @Meltingplot MBL`, `Meltingplot PLA` | Whole-file equal in both lanes |

Both Volumic processes inherit `fdm_process_volumic_common`, which authors
nine two-zero acceleration vectors
(`resources/profiles/Volumic/process/fdm_process_volumic_common.json:16–51`).
Native emits one `0` per option;
Ares emits `0,0`. All nine differences are in the config block, starting
with `bridge_acceleration`. The Meltingplot control is outside this group
but uses the same inherited system preset route. After completion, both
Volumic cases must match the whole file and the control must remain equal.

Add a public E2E regression via `ares_core::slice_with_load_settings`
using a synthetic manifest-backed system process that inherits an
oversized vector. Give the extra column a distinct value and include a
registered non-acceleration option to check that the resize is generic.
Compare the complete API and CLI streams with both Native references,
and verify that an already-sized inherited setting remains unchanged.
Record fixture provenance and generate references at test time. The test
must expose the mismatch on the unchanged implementation before verifying
the corrected result; do not mask the config block.
