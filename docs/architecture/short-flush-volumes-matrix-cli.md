# Short flush volumes matrix CLI overrides

## Decision

A short scalar `--flush-volumes-matrix 0.5` on a two-nozzle H2D project makes
Native OrcaSlicer 2.5.0 terminate with SIGSEGV while the Ares CLI exits 0 and
emits unchanged G-code. The upstream read is undefined behavior in the
per-nozzle matrix split. Ares uses the existing typed input error
`Flush volumes matrix do not match to the correct size!`, exits 1, and writes no
G-code. The CLI matrix override is also retained across the flush matrix rebuild
for all reachable lengths.

Upstream revision: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream behavior

- `src/OrcaSlicer.cpp:3865-3866`: the flush rebuild runs when the filament
  palette grew, a CLI filament colour was selected, the saved
  `flush_volumes_matrix` is missing, the extruder count changed, or the nozzle
  volume type vector changed.
- `src/OrcaSlicer.cpp:3944-3949`: the rebuild resizes
  `flush_volumes_matrix` to `filament_count^2 * new_extruder_count` and
  `flush_multiplier` to `new_extruder_count`.
- `src/OrcaSlicer.cpp:4168`: `m_print_config.apply(m_extra_config, true)` applies
  command-line overrides after the rebuild, so a supplied
  `--flush-volumes-matrix` replaces the rebuilt matrix.
- `src/libslic3r/PrintConfig.hpp:2689-2700`: `get_flush_volumes_matrix` splits the
  flat matrix by `nozzle_nums` using integer floor division
  (`fv_matrix.size() / nozzle_nums`). With two nozzles and a one-entry vector,
  each per-nozzle block is empty.
- `src/libslic3r/Print.cpp:5349-5358`: wipe-tower preparation copies
  `flush_matrix.begin() + i * number_of_extruders` from each per-nozzle block;
  the empty block is an out-of-bounds read (Native SIGSEGV).
- `src/libslic3r/GCode.cpp:8275-8301`: full-config footer scaling scales only
  when the matrix size equals `filament_count^2 * heads_count`; otherwise the
  one-filament case leaves the matrix unchanged and a multi-filament case throws
  `Flush volumes matrix do not match to the correct size!`.
- `src/libslic3r/Config.hpp:932-937` (or empty text handling in
  `ConfigOptionFloats::deserialize`): an empty CLI value becomes a single zero
  element, so zero-length CLI matrices are not reachable; measured CLI lengths
  are 1-4.

## Ares boundary

- `crates/ares-core/src/options/flush_matrix/preparation.rs::rebuild_matrix`:
  when `overrides` contains `flush_volumes_matrix`, skip the rebuild's matrix
  resize and cell recomputation. The materialized CLI override already holds
  the final applied vector, matching the upstream apply-after-rebuild order.
  Multiplier handling remains unchanged.
- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/filament_group/context.rs::build_filament_group_context`:
  a one-filament project whose matrix has fewer entries than heads gets the
  matrix-size error, because the export check skips one filament. This
  preserves Native-safe floor-segmented lengths on two-nozzle printers (lengths
  2-4 for one filament) and single-nozzle lengths 1-4, while rejecting the
  unsafe one-entry matrix on H2D. With more filaments `FlushTable` reads the
  missing entries as zero until the export refuses the matrix
  (`GCode.cpp:8294-8297`), so the original's earlier refusals keep their order.
- `crates/ares-core/src/options/config_export/transform.rs::scaled_flush_matrix`:
  unchanged footer scaling retains the upstream one-filament exception. H2D
  emits `0,1` for length 2 and raw `0.5,0.6,0.7` / `0.5,0.6,0.7,0.8` for
  lengths 3 and 4. Single-nozzle K1 and CORE ONE emit `0` for length 1 and raw
  vectors for lengths 2-4.

## Failure modes and verification

- H2D length 1: Native SIGSEGV (observed exit 139, no G-code); Ares exits 1 with
  the existing typed matrix-size error and no G-code or result. This crash case
  is not a parity row.
- H2D lengths 2-4: live Native parity rows compare exit code, streams,
  inventory, `00000.log`, result metadata, and generator-normalized G-code; both
  engines succeed with matching footers and G-code.
- K1 and CORE ONE lengths 1-4: live Native controls verify single-nozzle scaled
  and raw vector behavior.
- Included: CLI matrix override preservation across rebuild, preparation
  validation, and existing footer scaling. Deferred: no new consumer-side
  guards and no changes to wipe-tower geometry, dynamic flush, or matrix
  calculation.
- Fixtures: the H2D fixture keeps the saved matrix `[0,0]` and normalizes
  `nozzle_volume_type` to two `High Flow` entries so the volume-type rebuild
  trigger runs with clean logs; K1 and CORE ONE fixtures retain the saved
  project bytes.
