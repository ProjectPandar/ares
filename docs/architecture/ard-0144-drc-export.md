# ARD-0144: DRC export

## Upstream source

`src/libslic3r/Format/DRC.cpp:127-177` (`store_drc`) builds one Draco `Mesh`
with a single float32 `POSITION` attribute, sets `SetSpeedOptions(0, 0)` and
`SetAttributeQuantization(POSITION, drc_bits)`, and encodes it. `Plater.cpp:20378-20412`
routes `FT_DRC` through the same `mesh_to_export` call as `FT_STL`;
`MainFrame.cpp:3030-3181` owns the File menu rows and `Plater.cpp:10507-10640`
the suggested file name. `drc_bits` comes from `Preferences.cpp:1786-1795`
(`AppConfig.cpp:394-395`), default 0 (lossless), lossy values 8..30.

## Boundary

- `crates/ares-core/src/project/drc.rs::write` is a thin encoder over
  `draco-core` 2.6.0 (`encoder`, `edgebreaker_valence_encode`,
  `legacy_bitstream_encode`): speed 0, quantization = `drc_bits`.
- `crates/ares-core/src/project/export/window_stl.rs` owns both STL and DRC
  selection/all export; both use the existing merged-mesh function, so there
  is no second merge path. `window_stl/names.rs` applies `FT_DRC` naming
  (`get_export_file_path` without the STL single-object exception).
- `crates/ares-wasm/src/plater/export.rs` exposes `exportDrc`; the web page
  adds the File and object-menu rows and the Draco quality preference.

## Native comparison

The official v2.5.5 probe (`tools/chain-probe/export-stl.cpp`, source pin
`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`) links the original
`Slic3r::store_drc` and runs it through the extracted export dispatch. The
Playwright oracle compares the browser bytes with the probe bytes for
`one-part`, `several-parts`, `several-instances` and `negative-volume`
(merged mesh, Boolean notice) at `drc_bits` 0, 8 and 24, for File all-one and
DRCs ZIP, and for object-one, multi-selection one and multi-selection DRCs. The
upper limit 30 is compared for `one-part` only: there the original's encoder
needs 3.4 GB of memory, and 21 GB for `several-parts`.
All compared files are byte-identical; the negative-part notice matches.
Evidence: `target/web-e2e/file-drc-export/{file,selection}-official.json`.

## Browser engine size

Measured with `wasm-opt -Oz --enable-simd --enable-bulk-memory
--enable-bulk-memory-opt --enable-nontrapping-float-to-int` (the flag set
required by the engine's SIMD and bulk-memory output). On the
`1103fa16e5` batch 10c base: before 23,891,677 bytes, after 24,151,438 bytes;
the encoder adds 259,761 bytes (raw bindgen files 25,852,980 -> 26,135,797,
+282,817). The shared Cloudflare Pages limit is 26,214,400 bytes per file.
