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

## Profile variants measured on `b1cca52e21`

`A` is `b1cca52e21` as built by `build-wasm.mjs` (release, environment one
codegen unit, opt 3). `B` is `A` plus the compressed tables and
`opt-level = "s"` only for `quick-xml`, `regex`, `regex-automata`,
`regex-syntax`, `aho-corasick`, `wasmparser`, `wasm-encoder`, `ruzstd` and
`encoding_rs`; every other crate stays at release opt 3. `C` is the earlier
global-`z` profile with `ares-core`, `ares-vgcode`, `boostvoronoi`, `hashbrown`
and the five `cadmpeg*` crates at 3. Sizes are `ares_wasm_bg.wasm` after
`wasm-bindgen`; the Node timing used one pinned CPU, modules loaded alternately
A B C A B C for 15 rounds per project, `process.cpuUsage().user`, and the four
projects plus `cube.step` through `cadTriangleCount`.

| Engine | Bytes | vs A | Node minimum CPU ms: small / support / multi / large / step | Node median CPU ms: small / support / multi / large / step |
|---|---:|---:|---|---|
| A | 23,947,824 | 0 | 1,111 / 589 / 574 / 9,084 / 1,097 | 1,359 / 683 / 642 / 10,201 / 1,241 |
| B | 23,496,691 | -451,133 | 1,079 / 614 / 569 / 9,270 / 1,094 | 1,362 / 678 / 622 / 10,222 / 1,253 |
| C | 23,188,260 | -759,564 | 1,069 / 614 / 572 / 8,896 / 1,110 | 1,315 / 695 / 623 / 10,360 / 1,207 |
| final (A + compressed tables, no `s` overrides) | 23,641,701 | -306,123 | not timed separately (A code + tables) | not timed separately; four G-code SHA-256 hashes equal A |

B and C differ by 308,431 bytes, less than 0.5 MB, so B was initially chosen.
The review then removed the nine `opt-level = "s"` entries: of the 451,133
bytes between A and B the compressed tables alone are about 307 KB (338 KB of
text to 31 KB), while the `s` crates bring only about 144 KB and the support
minimum paid 3.7-4.1 % (26 ms) for them. With 2.5 MB of headroom and TODO 741
taking another 4.1 MB out, speed wins: `wasm-release` is now only
`inherits = "release"` + `codegen-units = 1`, the engine is A plus the
compressed tables (measured **23,641,701 bytes**, -306,123 from A), and no `s`
package override remains. The measured rows above stay as the comparison
basis. Every measured G-code SHA-256 is identical across A, B, C and the final
table-only build, and B's STEP median 1,253 ms vs 1,241 ms for A (+1.0 %) is
inside the 5 % limit.

The earlier profile variants measured on `fbd2780b63` are retained in the
review history: true thin LTO on one unit was 27,898,209 bytes and 1,615 s
(larger and slower, rejected); the global-`z` profile was 23,188,260 bytes but
the STEP-only comparison showed `cadmpeg*` at `s`/`z` adds 23-30 % to
`cube.step`; keeping `cadmpeg*` at 3 is required. C's slicing hashes were also
byte-identical. The final profile is `[profile.wasm-release] inherits = "release"`
with only `codegen-units = 1`; no package has a lowered opt-level. Native builds
keep the release profile unchanged. The build scripts name the profile and no
longer set a `CARGO_PROFILE_RELEASE_CODEGEN_UNITS` environment variable.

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
# from OrcaSlicer src/libslic3r/FilamentMixerModel.hpp:55-730 (the removed text
# carried this command; it was not in the header):
#   awk '/END AUTO-GENERATED/{exit} /POWERS\[330/{s=1;next} /COEF\[330/{s=2;next} /INTERCEPT\[3/{s=3;next} /^};/{s=0;next} {gsub(/[{},]/," ")} s==1{p[n++]=$1" "$2" "$3" "$4" "$5" "$6" "$7} s==2{print p[m++]" "$1" "$2" "$3} s==3{i=i (i==""?"":" ") $1} END{print i}' FilamentMixerModel.hpp
```

## Evidence

- Baseline names build: `CARGO_PROFILE_RELEASE_STRIP=none`, link map at
  the names-build link map (kept outside the repository); code 24,612,337 bytes, data 1,697,356 bytes.
- Reference builds on `f662538068` (4 CPUs): units 16/opt 3 both crate
  types 26,111,454; flat units 1/opt 3 23,948,672; units 1/opt 2 22,885,542;
  cdylib-only thin LTO units 16/opt 3 30,930,546 (LTO on but 16 units).
- Variant results and Chromium speed measurements are recorded below as they
  are measured on `fbd2780b63` with the same four-CPU pin and projects.
