# Automatic arrangement values for the top-level CLI

Native reference: OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
Use the same `--arrange` grammar on every top-level route. The selector changes
whether the existing arrangement logic runs, not how the packer works.

## Native selector

`libslic3r/PrintConfig.cpp:12933–12938` declares `--arrange` as `coInt`.
Represent the parsed value as `ArrangeMode::{Disable, Force, Auto}`:

| Extracted value | Mode | Effect in `OrcaSlicer.cpp:5051–5066` |
| --- | --- | --- |
| `0` | `Disable` | Set `need_arrange` false. |
| `1` | `Force` | Set `need_arrange` true. |
| Any other `i32` | `Auto` | Leave `need_arrange` unchanged. |

Omission does not apply the transform. `OrcaSlicer.cpp:8220–8226` builds the
transform list from supplied option keys, so the `coInt` default of `0` is not
an implicit `Disable`.

Read the value in either `--arrange VALUE` or `--arrange=VALUE` form. A leading
minus is part of the value, not another option (`libslic3r/Config.cpp:1813–1820,
1848–1855`). Match `ConfigOptionInt::deserialize` (`libslic3r/Config.hpp:1040–1050`):
skip leading whitespace, read an optional sign and the longest decimal digit
prefix, and check that the result fits `i32`. Do not require the entire token
to be an integer. Native accepts `2.75` as `2`, `0tail` as `0`, and `"  +2tail"`
as `2`. Both signed bounds (`-2147483648`, `2147483647`) are `Auto`.

Extraction fails without a digit after the optional sign (for example `word`),
or when the prefix is outside `i32` (`2147483648` or `-2147483649`). Native reports
`Invalid value for option --arrange` on stderr and exits `254` on Linux without
`result.json` or G-code (`libslic3r/Config.cpp:1910–1917`,
`OrcaSlicer.cpp:1329–1333,8204–8210`). Ares must reject these values before
slicing, not wrap, clamp, or map them to `Auto`. Exact error text and exit-code
parity for malformed arguments are deferred.

## Route semantics and Rust destination

`Auto` behaves as omission for arrangement on every route. Native direct STL
loading sets `need_arrange` true (`OrcaSlicer.cpp:1924–1927`). Saved Orca/BBL
3MF loading sets it false (`:1757–1769`). `Auto` leaves both decisions and
later triggers intact, including clearance changes on sequential-print plates
(`:5329–5342`). Native applies arrangement before exporting (`:5619–5622,
6423–6425`).

In `crates/ares-cli/src/direct_stl/arrange.rs`, keep `Option<ArrangeMode>` and
parse once through `parse_mode` and `ares_core::parse_cli_int`. Remove
`validate_route`, `supports_auto_arrange`, and the post-parse call in `args.rs`.
Update the flag help to describe the shared grammar. Do not replace the
narrow re-parse with per-route checks on the numeric value.

Keep the existing placement decisions in `direct_stl.rs`, `direct_project.rs`,
and `export_3mf.rs`. Explicit `0` and `1` retain their existing effects and
limitations. An explicit `Auto` still counts as a supplied transform where
compatibility checks depend on flag presence rather than mode. For example,
Native rejects a supplied `--arrange` with `--export-settings -` before
placement (`OrcaSlicer.cpp:1450–1467`). Accepting an integer does not enable
an unsupported action combination.

Saved-project `1` placement parity and archive metadata parity are out of
scope. Do not change action selection, the packer, plate eligibility, rotation,
or Y alignment. The separate Ares `slice` subcommand's assembly flag and the
profile APIs' `Placement` inputs are not this top-level selector.

## Public verification

In both the official and seeded Native lanes, use identical argv on both
engines. The three witnesses are `--arrange 2`, `--arrange -1`, and
`--arrange 2.75` on **each** of the following routes. All match omission in
Native. Before removal of the narrow re-parse, Ares exits `2` at argv for each
witness without a report, G-code, or archive.

| Route and synthetic fixture | Auto witness compared with omission | Explicit controls |
| --- | --- | --- |
| Single STL, `--slice 1`, loaded Snapmaker U1 presets | Whole G-code matches. Prism center is `(135.5,136)`. | `0` keeps `(66,66)` and differs at `EXCLUDE_OBJECT_DEFINE`. `1` matches omission. Both Ares controls match Native. |
| Saved 3MF, `--slice 1`, off-center prism with saved Snapmaker U1 presets | Whole G-code matches. Prism stays at `(66,66)`. | `0` also preserves the pose on both engines. Native `1` moves to `(135.5,136)`; use it only as a Native pose control. |
| Single STL, unsliced `--export-3mf`, default settings | Build translation is `(34,34,0)`. Compare all ordered uncompressed archive members. | `0` leaves the build transform at identity. `1` matches omission. Both Ares controls match Native. |
| Single STL, `--slice 1 --export-3mf`, synthetic partial machine preset | Build translation is `(34,34,0)`. Compare whole embedded G-code and the build transform. | `0` leaves the build transform at identity. `1` matches omission in pose and G-code. Both Ares controls match Native on those checks. |
| Saved 3MF, unsliced `--export-3mf`, off-center prism in a default-settings saved project | Build translation stays at `(66,66,1)`. Native ordered member payloads match omission. On Ares compare each witness archive to its own omission baseline and check the build transform against Native. | `0` preserves the build transform on both engines. Native `1` moves to `(100,100,1)`; use it only as a Native pose control. |
| Saved 3MF, `--slice 1 --export-3mf`, off-center prism with saved Snapmaker U1 presets | Build translation stays at `(66,66,1)`. Compare whole embedded G-code and the build transform. | `0` has the same pose and G-code on both engines. Native `1` moves to `(135.5,136,1)`; use it only as a Native pose control. |

Compare process and report success and plate `1` for sliced outputs or plate
`0` for unsliced exports. Compare whole ordered G-code with only the existing
producer and vendor timestamp normalization. Check embedded G-code checksums
against their own bytes. In the saved unsliced control, Ares and Native already
differ in `Metadata/project_settings.config`. Do not require cross-engine
metadata equality on that route or on sliced archives. Keep the existing
multi-STL witnesses and omission/`0`/`1` controls passing. Generate fixtures
from synthetic geometry and do not commit Native output.
