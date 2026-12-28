# Filament map entry compatibility

## OrcaSlicer v2.5.0 boundary

Source pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `OrcaSlicer.cpp:6973-6980` only grows a short project `filament_map` with
  default entries and resets every entry to 1 for a single-extruder machine.
  The CLI override path separately replaces `-1` entries at `:6773-6807` with
  the first concrete value (or 1). No source path validates that project map
  entries are positive or within the physical extruder count.
- `PrintConfig.cpp:140-155` (`get_extruder_index`,
  `nozzle_diameter_for_filament`) and `:14158-14209`
  (`bed_exclusion_extruder_for_filament`) resolve map entries through
  `ConfigOptionVector::get_at` (`Config.hpp:676-680`) or explicit range guards.
  An entry `0`, `-1`, or one above the printer extruder count therefore falls
  back to the first configured array element (or the filament-id fallback in
  bed exclusion) rather than failing option loading.
- `PrintConfig.cpp:11855-11935,11970-12060` applies the same `get_at` fallback
  while building per-filament variant indices; invalid map entries select the
  first `extruder_type` / `nozzle_volume_type` entry instead of returning an
  error.
- `Print.cpp:2565-2571` builds the validation nozzle bounds from used filament
  indices into `nozzle_diameter.get_at`, so invalid map entries do not reject
  the print during extrusion width validation.

## Rust boundary

- `crates/ares-core/src/project/effective_config/cardinality.rs` rejected
  non-positive or out-of-range source entries before materialization and again
  after materialization. Remove those checks; keep only the existing grow /
  single-extruder normalization in `options/project_variants.rs`.
- `crates/ares-core/src/project/effective_config/phases.rs` called the removed
  source-entry precheck.
- `crates/ares-core/src/options/update_printer_extruders/multiple_filament.rs`
  rejected non-positive map entries while resolving variant indices. Match the
  source `get_at` fallback instead: out-of-range mapped indices read the first
  extruder/nozzle-volume entry.
- `crates/ares-core/src/print/validate/extrusion_width.rs` errored with
  `invalid nozzle_diameter` when a mapped entry could not index
  `nozzle_diameter`; fall back to the first nozzle diameter like
  `ConfigOptionVector::get_at`.

## Verification

Use `inward-displacement/orthogonal-grid-beam1.3mf` (two-head Snapmaker J1)
with project `filament_map` values `0`, `-1`, and `3` in the first slot, and a
one-head fixture with values `0` and `2`. Each case runs both Native and Ares
with `--slice 0 --export-3mf o.3mf --export-settings s.json`; compare exit
status, stdout, stderr, result report, exported settings, and the sliced 3MF
metadata/G-code (normalizing only the generated-by line).
