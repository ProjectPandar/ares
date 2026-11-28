# Byte-exact compression for saved plate previews

## Native boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Format/bbs_3mf.cpp:6530–6542` sends a valid primary
thumbnail buffer to `_BBS_3MF_Exporter::_add_thumbnail_file_to_archive` with
small-preview generation enabled. At `:6959–7013`, the exporter passes
four RGBA channels, vertical flip, and `MZ_DEFAULT_COMPRESSION` to bundled
miniz for both the primary image and its 128×128 box-downsampled companion.
Both PNGs are written with ZIP Store. The input decoder, downsample, and
copy-through preview paths are covered by [saved archive extras](saved-archive-extra-members.md).

`deps_src/miniz/miniz.h:230–239` defines `MZ_DEFAULT_COMPRESSION = -1` and
`MZ_DEFAULT_LEVEL = 6`. The PNG helper takes an **unsigned** `mz_uint level`.
It indexes `s_tdefl_png_num_probes[MZ_MIN(10, level)]`, so `-1` selects level
**10**, not 6 (`deps_src/miniz/miniz.c:2102–2136`). That selects **1500** hash
probes and `TDEFL_WRITE_ZLIB_HEADER` (`0x1000`), with no other flags. The
helper feeds filter byte `0` and then the RGBA bytes of each bottom-up buffer
row in reverse row order, with no flush between inputs, then finishes the
stream. It emits `IHDR`, one `IDAT`, and `IEND`, with CRCs. The compressed
stream starts with `78 01` and ends in Adler-32 (`miniz.c::tdefl_flush_block`,
`:1232–1314`; `tdefl_write_image_to_png_file_in_memory_ex`, `:2137–2177`).

G-code uses the **same helper**, but `src/libslic3r/GCode/Thumbnails.cpp:62–67`
(`compress_thumbnail_png`, selected at `:261–266`) passes
`MZ_DEFAULT_LEVEL`, so its PNG thumbnail blocks use **128** probes. It uses
the same flip, filters, and framing. These routes must not share a single
compression level.

## Premise and Rust destination

A differential probe compared the exact baseline Rust encoder and the pinned
C helper on 76 synthetic RGBA images, including 36 512×512 primaries and
36 128×128 box averages. Both C invocations and all probed Rust settings
produced the same inflated scanlines, zlib header, and Adler-32 for each
image. Native archive `-1` matched explicit level 10 in every case. Baseline
Rust matched Native G-code in all 76 but differed from Native archive in
40; `miniz_oxide` with 1500 probes matched Native archive IDAT bytes in all
76. A 512×512 solid RGBA image and its small companion distinguish the two
levels. This shows the probe budget accounts for the observed compressed
byte differences in the synthetic corpus; no additional block-splitting,
filter, or framing change is indicated. It is not a proof over all inputs.

Keep one PNG writer in `crates/ares-core/src/gcode_thumbnails/png.rs` and the
pinned `miniz_oxide` dependency. Give it two named internal entry points:
retain `encode` at 128 probes for `gcode_thumbnails/export.rs` and add
`encode_saved_preview` at 1500 probes for both calls in
`project/export/saved_assets/preview.rs::regenerate`. Only the probe budget
changes in the shared writer. Keep `TDEFL_WRITE_ZLIB_HEADER`, the existing
Native zlib header override, Adler-32, row feeding, and PNG chunk output.
Do not expose an option or add a dependency or a compressor port.

This changes only re-encoding of supported saved primary and small images.
Keep admission, placement, downsampling, ZIP metadata, auxiliary members,
and secondary no-light/top/pick payloads unchanged. Missing-preview
rendering, other export paths, model paths, and settings are out of scope.

## Verification

- Extend the synthetic saved-archive asset CLI cases with a 512×512 solid
  RGBA primary written with non-Native input compression. Use the existing
  Native saved-preview route and retain a nonuniform downsample control.
  Require successful exports. In each lane, the test-only endpoint must
  expose primary and companion PNG differences with identical inflated
  scanlines; record both differences from the emitted archives even if the
  unchanged whole-archive comparator stops at the primary. After the fix,
  require strict whole-archive equality without altering its checks.
- Add a level-discriminating solid RGBA frame (128×128) to the existing
  caller-supplied PNG public-slice comparison. Compare the full G-code
  thumbnail block against the pinned Native observer for that frame. Require
  it to pass before and after the fix, along with existing PNG controls.
- Run the focused archive case test-only and fixed in both Official and
  Seeded lanes. Pair the adjacent saved/sliced-export cases and run the native
  and WASM static gates on the exact commits. Synthetic inputs and the Native
  comparisons define expectations; do not use saved user-project bytes.
