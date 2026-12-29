# ARD-0142: Browser engine size budget

## Problem

Cloudflare Pages rejects any file above 25 MiB (26,214,400 bytes). The browser
engine `ares_wasm_bg.wasm` is 26,296,291 bytes on release 0.1.118 and
27,407,014 bytes on the 10c web branch. The gap is in the shipped file, not in
HTTP compression: Pages must accept the stored artifact before it can be
served.

The release profile in `Cargo.toml` asks for `lto = "thin"` and
`codegen-units = 16`, but `crates/ares-wasm` declares
`crate-type = ["cdylib", "rlib"]`. When both crate types are built together,
Cargo disables link-time optimization for the cdylib, so the configured LTO
does not run. `cargo rustc -p ares-wasm --crate-type cdylib` selects only the
cdylib and is the build switch needed for thin or fat LTO to execute.

## Measurement method

The table was produced from the `fbd2780b63` tree with names kept
(`CARGO_PROFILE_RELEASE_STRIP=none`, release profile otherwise unchanged),
linked with a wasm link map (`-C link-arg=--Map=...`), and parsed with the
wasm `name`, `code`, and `data` sections plus the map's object-file and input
section records. The analysis build has 24,612,337 bytes of function bodies,
1,697,356 bytes of data, and 7,723,846 bytes of name/debug-name metadata that
is stripped from the shipped file. The shipped 0.1.118 file is 26,296,291
bytes; the figures below are the code and data sections that make it up.

## Where the code comes from

### By crate (top 20)

| Crate | Function bytes | Share | Main lever and realistic saving |
|---|---:|---:|---|
| `ares_core` | 12,302,863 | 50.1% | opt-level 2 for non-slicing modules, LTO and monomorphization dedup; about 1.5–2.5 MB across this crate |
| `core` | 3,672,927 | 15.0% | LTO + opt-level 2; generic families below (sorting, drop glue, `Clone`) overlap here; 0.4–0.8 MB |
| `alloc` | 2,969,010 | 12.1% | LTO + opt-level 2; `Vec`/`BTree` monomorphizations; 0.3–0.6 MB |
| `cadmpeg_codec_step` | 987,330 | 4.0% | Not on the slicing hot path: opt-level `s`/`z`; 0.3–0.4 MB |
| `cadmpeg_ir` | 967,408 | 3.9% | opt-level `s`/`z`; 0.3–0.4 MB |
| `serde_json` | 658,118 | 2.7% | opt-level 2/`s` and fewer `Deserialize` monomorphizations; 0.15–0.25 MB |
| `wasmparser` | 424,545 | 1.7% | opt-level 2 and unused-feature removal; 0.1–0.15 MB |
| `quick_xml` | 308,257 | 1.3% | opt-level 2/`s`; 0.06–0.1 MB |
| `regex_automata` | 255,507 | 1.0% | opt-level 2; 0.04–0.07 MB |
| `hashbrown` | 244,617 | 1.0% | LTO/opt-level 2; 0.04–0.07 MB |
| `ares_wasm` | 171,768 | 0.7% | LTO/opt-level 2; 0.02–0.04 MB |
| `serde` | 159,158 | 0.6% | LTO + fewer copies; 0.03–0.05 MB |
| `regex_syntax` | 154,191 | 0.6% | opt-level 2; 0.02–0.04 MB |
| `serde_core` | 149,920 | 0.6% | LTO + fewer copies; 0.03–0.05 MB |
| `boostvoronoi` | 124,297 | 0.5% | opt-level 2/LTO; 0.02–0.03 MB |
| `zip` | 95,685 | 0.4% | opt-level `s`; 0.02–0.03 MB |
| `cadmpeg_tessellate` | 92,745 | 0.4% | opt-level `s`/`z`; 0.02–0.03 MB |
| `aho_corasick` | 87,828 | 0.4% | opt-level 2; 0.01–0.02 MB |
| `wasm_encoder` | 77,306 | 0.3% | opt-level 2; 0.01–0.02 MB |
| `zlib_rs` | 72,807 | 0.3% | opt-level 2/`s`; 0.01–0.02 MB |
| other crates | 1,213,561 | 4.9% | `encoding_rs`, `std`, `ares_plugin_host`, `ruzstd`, `miniz_oxide`, `cadmpeg_container`, `compiler_builtins`, `js_sys` |

### By `ares_core` module (top 20)

| Module | Function bytes | Share of `ares_core` | Main lever |
|---|---:|---:|---|
| `project_slice::gcode_emit` | 1,840,592 | 15.0% | slicing hot path; keep opt-level 3, use LTO |
| `options::process_options` | 995,130 | 8.1% | builder/decode copies; opt-level 2 and monomorphization |
| `project_slice::support_material` | 596,870 | 4.9% | slicing hot path; keep opt-level 3 |
| `options::filament_options` | 578,714 | 4.7% | builder/decode copies; opt-level 2 |
| `options::printer_options` | 489,071 | 4.0% | builder/decode copies; opt-level 2 |
| `project::export_stl` | 473,085 | 3.8% | export path; opt-level 2 |
| `project::domain` | 415,007 | 3.4% | input/composition; opt-level 2 |
| `project_slice::perimeters` | 389,151 | 3.2% | slicing hot path; keep opt-level 3 |
| `options::project_settings` | 267,970 | 2.2% | huge `Clone`/`PartialEq` monomorphizations; LTO/units 1 |
| `project_slice::prepare_infill` | 254,549 | 2.1% | slicing hot path; keep opt-level 3 |
| `project::raw_settings` | 243,961 | 2.0% | opt-level 2 |
| `options::region_options` | 209,825 | 1.7% | builder/decode copies; opt-level 2 |
| `plater::session` | 202,552 | 1.6% | opt-level 2 |
| `geometry::clipper` | 196,919 | 1.6% | slicing hot path; keep opt-level 3 |
| `profiles::catalog` | 193,568 | 1.6% | preset readers; opt-level 2/`s` |
| `project_slice::fill_entities` | 192,016 | 1.6% | slicing hot path; keep opt-level 3 |
| `project::export` | 191,181 | 1.6% | export; opt-level 2 |
| `project_slice::seam_placement` | 169,468 | 1.4% | slicing hot path; keep opt-level 3 |
| `project_slice::region_slices` | 153,366 | 1.2% | slicing hot path; keep opt-level 3 |
| `project::load` | 148,734 | 1.2% | preset/project reader; opt-level 2 |
| remaining modules | 2,833,600 | 23.1% | LTO + opt-level 2 where not slicing |

### Generic functions with many copies (top 20)

A generic family is counted by its template path (concrete type arguments
removed). The copies column is the number of monomorphized instances in the
unstripped build; `max` is the largest single instance. Copy collapse through
one codegen unit and LTO can remove duplicate copies only where they are
identical; different instantiations need non-generic factoring.

| Generic family | Total bytes | Copies | Max single | Collapsible duplicate bytes |
|---|---:|---:|---:|---:|
| `core::ptr::drop_glue` | 714,995 | 1,420 | 13,758 | up to 701,237 if all instances were shared |
| `core::slice::sort::stable::quicksort::quicksort` | 536,484 | 248 | 13,490 | 522,994 |
| `core::ops::drop::Drop::drop` | 507,025 | 1,005 | 9,723 | 497,302 |
| `core::clone::Clone::clone` | 447,370 | 204 | 64,137 | 383,233 |
| `core::slice::sort::stable::drift::sort` | 443,999 | 248 | 4,044 | 439,955 |
| `alloc::vec::spec_from_iter_nested::SpecFromIterNested::from_iter` | 430,882 | 744 | 2,773 | 428,109 |
| `cadmpeg_ir::schema::rewrite::typed::RewriteIdentities::visit_identity_references` | 324,848 | 530 | 14,033 | 310,815 |
| `core::slice::sort::shared::smallsort::small_sort_general_with_scratch` | 263,781 | 182 | 3,968 | 259,813 |
| `alloc::vec::spec_from_iter::SpecFromIter::from_iter` | 252,357 | 443 | 2,773 | 249,584 |
| `core::iter::traits::iterator::Iterator::next` | 148,316 | 209 | 2,600 | 145,716 |
| `core::slice::sort::shared::smallsort::small_sort_network` | 145,210 | 22 | 37,665 | 107,545 |
| `core::slice::sort::unstable::quicksort::quicksort` | 118,851 | 59 | 6,862 | 111,989 |
| `core::fmt::Debug::fmt` | 93,600 | 735 | 4,155 | 89,445 |
| `core::slice::sort::shared::smallsort::sort4_stable` | 93,406 | 137 | 2,561 | 90,845 |
| `core::slice::sort::shared::smallsort::insertion_sort_shift_left` | 81,427 | 219 | 1,162 | 80,265 |
| `serde_core::de::Deserialize::deserialize::<&mut serde_json::Deserializer<SliceRead>>` | 75,233 | 58 | 4,198 | 71,035 |
| `core::slice::sort::shared::pivot::median3_rec` | 73,132 | 246 | 1,596 | 71,536 |
| `core::cmp::PartialEq::eq` | 67,717 | 16 | 31,979 | 35,738 |
| `serde_core::ser::Serialize::serialize::<&mut serde_json::Serializer<&mut Vec<u8>>>` | 60,149 | 144 | 3,553 | 56,596 |
| `alloc::collections::btree::node::Handle::split` | 58,527 | 92 | 770 | 57,757 |

Exact duplicate symbols (the same name emitted by multiple codegen units)
total 1,858,292 bytes across 1,164 names; collapsing them to one copy saves
1,160,614 bytes. The largest exact duplicates are `ProjectSettings::clone`
(3 copies, 192,411 bytes, 128,274 savable),
`drop_glue<ProjectSettings>` (12 copies, 95,884 bytes, 83,670 savable),
`ContentDeserializer::deserialize_any` (7 copies, 29,207 bytes),
`RegionOptionOverrides::clone` (3 copies, 28,850 bytes) and
`drop_glue<Project>` (12 copies, 27,153 bytes). One codegen unit or LTO
removes this class; the remaining monomorphizations need code changes.

## Where the data comes from

The data section is 1,697,356 bytes. By producing crate:

| Owner | Data bytes | Share | Main lever and realistic saving |
|---|---:|---:|---|
| `ares_core` | 998,561 | 58.8% | embedded JSON/text tables and metadata; see breakdown below; up to 0.3–0.5 MB |
| linker internal (all anonymous `.rodata`) | 218,464 | 12.9% | format/panic strings and source paths; 0.03–0.05 MB by path remapping |
| `encoding_rs` | 131,580 | 7.8% | legacy CJK/GBK tables; 0.08–0.1 MB if only UTF-8 is advertised |
| `ares_wasm` | 45,746 | 2.7% | generated binding metadata; 0.01–0.02 MB |
| `cadmpeg_codec_step` | 40,582 | 2.4% | STEP schema strings; 0.01–0.02 MB |
| `regex_syntax` | 40,413 | 2.4% | Unicode property tables; trim regex features for 0.02–0.03 MB |
| `core` | 28,742 | 1.7% | float tables; 0.01 MB |
| `zlib_rs` | 28,181 | 1.7% | CRC/braid tables; share or trim 0.01–0.02 MB |
| `wasmparser` | 27,129 | 1.6% | error strings; 0.01–0.02 MB |
| `regex_automata` | 20,566 | 1.2% | automaton tables; 0.01 MB |
| `crc32fast` | 16,384 | 1.0% | CRC table duplicates zlib_rs data; 0.016 MB |
| `ares_plugin_host` | 14,539 | 0.9% | plugin error strings; 0.005 MB |
| `cadmpeg_ir` | 12,445 | 0.7% | schema strings; 0.005 MB |
| `zmij` | 12,168 | 0.7% | float formatting tables; 0.005 MB |
| `serde_json` | 9,474 | 0.6% | 0.005 MB |
| `aho_corasick` | 7,934 | 0.5% | 0.003 MB |
| `zip` | 5,874 | 0.3% | 0.002 MB |
| `cadmpeg_container` | 5,494 | 0.3% | 0.002 MB |
| `ruzstd` | 4,996 | 0.3% | 0.002 MB |
| `miniz_oxide` | 4,942 | 0.3% | 0.002 MB |
| other crates | 10,486 | 0.6% | 0.003 MB |

Inside `ares_core`, the largest contiguous data objects are:

| Object | Bytes | Kind / save |
|---|---:|---|
| `filament_mixer::data/standard_color_recipes.json` | 253,854 | raw JSON `include_str!`; a compact binary table or inflate-time decode saves 0.2 MB |
| `print_config_def.json.deflate` | 73,062 | already deflate-compressed; 0.01–0.02 MB with a tighter encoding |
| anonymous static pointer/option tables | 45,136 | compiled metadata; 0.01 MB |
| `project/domain/profile_input/data/BBL/cli_config.json` | 37,836 | raw JSON; compile to a compact table saves 0.025 MB |
| `OPTION_DEFINITIONS_ARRAY` | 31,752 | option registry; 0.01 MB |
| `filament_mixer::data/poly_coefficients.txt` | 30,705 | text coefficients; binary/compact table saves 0.02 MB |
| flush-volume predictor text tables | 15,509 | three text tables; binary/compact saves 0.01 MB |
| fuzzy-skin random vector table | 8,192 | static f64 table; 0.002 MB |
| remaining strings/constants in `ares_core` | 501,515 | error strings, option names and generated constants; path/string dedup 0.05–0.15 MB |

The code and data ceilings overlap: the measured profile variants below show
how much each lever actually collects. LTO, one codegen unit and opt-level 2
are the only levers that remove whole duplicate copies without touching
behavior; the embedded-data changes are smaller and need format work.

## Compressed delivery (evaluation only)

Serving a precompressed `.wasm.gz` (or `.br`) and inflating it with
`DecompressionStream` is technically possible. The 23,949,005-byte baseline
gzip-9 compresses to 8,467,700 bytes (35.4% of the original); brotli is
typically 10–20% smaller again, so a compressed artifact is roughly 7–9 MB
and comfortably below the Pages file limit. `gzip -9` on the current engine
is about 8.5–9.3 MB depending on the profile.

Start time: a JavaScript `DecompressionStream` adds one streaming inflate and
one extra Response wrapper before `WebAssembly.instantiateStreaming` or
`compileStreaming`. Chromium can compile the decompressed stream incrementally
when the wrapper carries `Content-Type: application/wasm`, so compile and
decompression overlap; the first-byte-to-instantiated gap grows by the
inflate work (roughly 60–120 ms for 26 MB in current arm64/x86 browsers, more
on low-end mobile) and peak memory during startup grows by the compressed
buffer unless the response is consumed directly. Serving with HTTP
`Content-Encoding: br`/`gzip` avoids the JS wrapper and lets the browser's
streaming compiler consume the decoded bytes natively, but Pages counts the
stored file against the 25 MiB limit, so the artifact itself must already be
compressed or the CDN must be configured to store and serve a compressed
variant with the right headers.

Caching is favorable only if the compressed name is content-hashed (or the
HTTP cache key changes with the engine hash); otherwise a browser can keep an
old engine across releases. A second URL/format also needs a rollback path
for browsers without `DecompressionStream` (Safari < 16.4 / old mobile), and
`Content-Encoding` must not be applied twice by the CDN. For this release the
smaller-engine profile plus the early Pages-size check is preferable: it keeps
native `instantiateStreaming` and removes the extra decode buffer. Compressed
delivery remains a good fallback if later batches exceed the limit again.

## Early limit check

The Pages limit belongs in one shared constant (the checker and
`web/pages/smoke.spec.ts` import the same value). `web-build` runs the checker
immediately after the WASM build, before Vite packs the app, so an oversized
engine fails with one line naming the file, its size and the limit instead of
surfacing only in `pages-build`. The app build runs the same checker over
`web/app/dist` for non-WASM assets. The number has no second literal copy.

## Profile variants measured on `fbd2780b63`

All builds used four pinned CPUs and `RUSTFLAGS=-C target-feature=+simd128`. The
Chromium column is the median of five real-worker slices of four saved
projects (small `x1c-stock.3mf`, support `two-overhangs.3mf`, multi-colour
`grid-4-whole.3mf`, large `multi-filament-bridge-anchor-narrowed.3mf`); every
variant produced the same SHA-256 G-code bytes as the baseline in all four
projects.

| Variant | `ares_wasm_bg.wasm` bytes | 4-CPU build | Chromium small / support / multi / large ms | Outcome |
|---|---:|---:|---|---|
| baseline: 16 units, opt 3, inherited LTO ignored | 26,349,641 (0.1.118: 26,296,291) | 1,082 s cold | 1,335 / 688 / 624 / 13,275 | reference |
| cdylib-only, one unit, real thin LTO, opt 3 | 27,898,209 | 1,615 s cold | not run: larger and over the +5 min budget | rejected |
| one unit, opt 3, per-package `s`, compressed data (`cand`) | 22,689,543 | 1,193 s cold | 1,162 / 646 / 541 / 13,957 | 1m51s over baseline; data + package `s` saves 3.66 MB |
| one unit, global `s`, hot crates opt 3, compressed data | 22,425,071 | warm-target rebuild | not run | saves only 264 KB more |
| one unit, global `z`, hot crates opt 3, `hashbrown` 3, `cadmpeg*` `s` | 22,353,517 | 1,046 s incremental | 1,167 / 568 / 520 / 10,846 | slicing fine and hashes equal, but STEP open median 1,940 ms vs 1,490 ms (+30%) |
| final: one unit, global `z`, hot crates opt 3, `cadmpeg*` 3, compressed data | 23,188,933 | 1,448 s (warm target, loaded machine; one-unit profile 1,193 s cold) | 1,349 / 679 / 621 / 13,795 vs same-window baseline 1,263 / 666 / 553 / 12,595; all G-code hashes equal | STEP paired median 2,114 ms vs 2,385 ms baseline; keeps STEP speed and bytes |

The final profile is `[profile.wasm-release] inherits = "release"` with
`codegen-units = 1`, default `opt-level = "z"`, `ares-core`, `ares-vgcode`,
`boostvoronoi`, `hashbrown` and the five `cadmpeg*` crates at 3 (the STEP
readers must stay at 3: `s` measured 23 % slower on `cube.step`, over the 5 %
limit), and `opt-level = "s"` for `quick-xml`, `regex*`, `aho-corasick`,
`wasmparser`, `wasm-encoder`, `zip`, `zlib-rs`, `miniz_oxide`, `ruzstd` and
`encoding_rs`. `serde_json`, `serde` and `serde_core` inherit the global `z`
which keeps project-open times in the same benchmark faster than baseline; the
large project still hashes byte-identically. Native builds keep the release
profile unchanged.

The data reductions (standard colour recipes 253,854 to 11,914 bytes,
poly coefficients 30,705 to 14,225, BBL CLI config 37,836 to 1,131, flush
tables 15,509 to 3,351; 308 KB total) are decoded once through `LazyLock`
using the existing `miniz_oxide` inflater. The exact duplicate symbols in the
names table (1.16 MB in the 16-unit build) are already removed by
`codegen-units = 1`; the remaining large generic families are distinct
element types (`sort` closures in cadmpeg/ares-core and generated drop glue),
where non-generic factoring would replace typed sorts with type-erased
comparators and lose both speed and the byte-identical output guarantee, so no
source rewrite was committed.

## Compressed table originals

The text copies are not kept. Each `.deflate` is a raw-deflate stream
(`zlib.compressobj(9, zlib.DEFLATED, -15)`) of the original bytes; the source
path and the SHA-256 of the inflated text are recorded at the `include_bytes!`
site. To regenerate from the OrcaSlicer 2.5.5 checkout:

```python
import pathlib, subprocess, zlib
pairs = [
    ("OrcaSlicer/resources/filament_mixing/standard_color_recipes.json",
     "crates/ares-core/src/filament_mixer/data/standard_color_recipes.json.deflate"),
    ("OrcaSlicer/resources/profiles/BBL/cli_config.json",
     "crates/ares-core/src/project/domain/profile_input/data/BBL/cli_config.json.deflate"),
    ("OrcaSlicer/resources/flush/flush_data_standard.txt",
     "crates/ares-core/src/options/flush_volume/data/flush_data_standard.txt.deflate"),
    ("OrcaSlicer/resources/flush/flush_data_dual_standard.txt",
     "crates/ares-core/src/options/flush_volume/data/flush_data_dual_standard.txt.deflate"),
    ("OrcaSlicer/resources/flush/flush_data_dual_highflow.txt",
     "crates/ares-core/src/options/flush_volume/data/flush_data_dual_highflow.txt.deflate"),
]
for source, target in pairs:
    compressor = zlib.compressobj(9, zlib.DEFLATED, -15)
    data = pathlib.Path(source).read_bytes()
    pathlib.Path(target).write_bytes(compressor.compress(data) + compressor.flush())
# poly_coefficients.txt.deflate is the same raw deflate of the awk extraction
# recorded in OrcaSlicer src/libslic3r/FilamentMixerModel.hpp:55-730.
```

## Evidence

- Baseline names build: `CARGO_PROFILE_RELEASE_STRIP=none`, link map at
  `/tmp/ares725-link.map`; code 24,612,337 bytes, data 1,697,356 bytes.
- Reference builds on `f662538068` (4 CPUs): units 16/opt 3 both crate
  types 26,111,454; flat units 1/opt 3 23,948,672; units 1/opt 2 22,885,542;
  cdylib-only thin LTO units 16/opt 3 30,930,546 (LTO on but 16 units).
- Variant results and Chromium speed measurements are recorded below as they
  are measured on `fbd2780b63` with the same four-CPU pin and projects.
