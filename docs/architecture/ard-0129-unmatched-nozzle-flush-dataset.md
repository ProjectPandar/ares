# ARD-0129: Unmatched nozzle flush dataset and short `nozzle_volume_type` boundary (superseded)

Superseded for the v2.5.5 target by [ARD-0137](ard-0137-orca-255-command-line.md): v2.5.5 defines one volume type per nozzle, sizes short stored lists, and reads column 0 for an unlisted printer variant. The v2.5.0 observations below are retained as history.

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/OrcaSlicer.cpp:1830-1846`: captures `current_nozzle_volume_type` at the
  stored length (`0` if absent, `1` if `["Standard"]`), while
  `current_extruder_variants` reads per-nozzle values safely via `get_at`.
- `src/OrcaSlicer.cpp:3418-3442` and `:3865-3866`: without an explicit CLI
  `--nozzle-volume-type`, `new_nozzle_volume_type` is sized to
  `new_extruder_count` (`nvtStandard`), whereas `current_nozzle_volume_type` is
  resized only when empty. A non-empty short `nozzle_volume_type` (such as
  `["Standard"]` on a two-nozzle printer) therefore triggers flush-matrix
  reconstruction at `:3866` on plain `--slice`, `--uptodate`,
  `--export-settings`, and `--load-settings` alike.
- `src/OrcaSlicer.cpp:3951-3979` and `src/libslic3r/PrintConfig.cpp:860-867,10830-10884`:
  during reconstruction, the CLI copies `nozzle_flush_dataset` (zero-filled to
  `new_printer_variant_count` or `1`), `extruder_type` (or `resize(1,
  etDirectDrive)` if absent), and `nozzle_volume_type` (or `resize(1,
  nvtStandard)` if absent), then loops `eidx = 0..new_extruder_count` with two
  unchecked `std::vector::operator[]` reads:
  1. **Before-start read (`OrcaSlicer.cpp:3978`)**: when
     `DynamicPrintConfig::get_index_for_extruder` finds no matching printer
     variant it returns `-1` (`PrintConfig.cpp:10832`), and
     `nozzle_flush_dataset_full[-1]` reads the four bytes before the vector
     data (the upper half of the glibc chunk size, `0` for every allocation
     below 4 GiB). Stock printers have this shape: Snapmaker J1 lists one
     variant for two nozzles, and Xplorer IDEX/IQEX list only
     `Direct Drive High Flow` while their nozzles are `Standard`.
  2. **Past-end read (`OrcaSlicer.cpp:3969,3977`)**: whenever
     `printer_extruder_id` and `printer_extruder_variant` are present and
     `volume_types.size() < new_extruder_count` (either a stored 1-entry
     `nozzle_volume_type` or an absent key resized to `1` at `:3969`, e.g.
     Direct STL with stock X2D presets), `volume_types[eidx]` reads
     uninitialized heap memory past the end of the vector. Under
     `ulimit -v 16000000`, `00000.log` records
     `get_extruder_variant_string, unsupported NozzleVolumeType=21840`
     (`0x5550`) with ASLR off, and randomized heap pointer upper halves with
     ASLR on (`23472, 24688, 24122, 22884, 25881, 24082` on official and
     `25327, 22854, 22806, 24742, 22279, 22776` on seeded across six runs of
     `idex-primary-generated.3mf`; `22797, 24063, 22649, 23712, 23953, 25299,
     25106, 22141, 24417` across short/absent X2D and Direct STL X2D runs).
     Values `> 5` return `""` (`PrintConfig.cpp:862-865`), causing
     `get_index_for_extruder` to return `-1` and `:3978` to read dataset `0`,
     even though `OrcaSlicer.cpp:6981-6985` and `Print::apply` use safe
     `get_at` clamping and write `nozzle_flush_dataset = 1,1` or `2,2`.

## Ares destination boundary

- `crates/ares-core/src/options/flush_matrix/calculation.rs`: `dataset` returns
  `i32` (`0` when `get_index_for_extruder` finds no variant) and keeps safe
  `at(&values, nozzle)` clamping (`values[0]`) for `extruder_type` and
  `nozzle_volume_type`.
- `crates/ares-core/src/options/flush_matrix/preparation.rs`: keeps the
  reconstruction trigger (`:124-136`) and explicit short CLI
  `--nozzle-volume-type` refusal (`:57-65`) unchanged, and limits the
  malformed-matrix decline (`o8-x2d-scalar-flush-context.md`) to printers where
  a head beyond `nozzle_volume_type.len()` has its own printer variants.
- `crates/ares-core/src/options/flush_matrix/table.rs`: consumes `dataset`
  directly without optional unwrapping.

## Decision

1. **Unmatched printer variant (`index == -1`)**: Ares defines the flush data
   set as `0`, matching the initial zero vector (`OrcaSlicer.cpp:3951,3955,3957`)
   and the observed Linux behavior on stock J1/IDEX/IQEX profiles. The project
   is neither refused nor left with its stale matrix.
2. **Short or absent stored `nozzle_volume_type` (past-end read at `:3977`)**:
   Ares does **not** emulate the past-end OOB read to force data set `0` on
   printers with non-zero data sets (X2D/H2D/H2C), and does **not** refuse stock
   Direct STL multi-nozzle runs or valid-matrix short `nozzle_volume_type`
   inputs. Instead, per-nozzle lookup keeps safe `get_at` clamping (`values[0]`,
   matching `OrcaSlicer.cpp:1843-1844` and `Print::apply`).
3. **Preserved refusals**:
   - Explicit CLI `--nozzle-volume-type` shorter than the extruder count stays
     refused ([cli-nozzle-volume-short-vector.md](cli-nozzle-volume-short-vector.md)).
   - A short stored `nozzle_volume_type` combined with a malformed supplied
     matrix on a printer whose extra head has its own variants keeps declining
     reconstruction so the downstream size guard rejects it
     ([o8-x2d-scalar-flush-context.md](o8-x2d-scalar-flush-context.md)).

## Included vs deferred behavior

- **Included**: rebuilding flush matrices with data set `0` for unmatched
  variants on stock Xplorer IDEX/IQEX and Snapmaker J1 projects across plain
  `--slice`, `--uptodate`, `--export-settings`, and `--load-settings`; safe
  `get_at` clamping for absent/short stored `nozzle_volume_type` on valid-matrix
  and Direct STL inputs.
- **Deferred**: Native numerical parity for multi-nozzle printers with non-zero
  `nozzle_flush_dataset` (e.g. X2D/H2D/H2C) when `nozzle_volume_type` is short
  or absent and colours hit `flush_data_*.txt` (Native's nozzle-1 matrix cells
  depend on the `:3977` past-end UB read).
