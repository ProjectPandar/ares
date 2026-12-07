# Automatic arrangement values for direct STL slicing

Native reference: OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
This extends the CLI selector after [Y alignment](direct-stl-align-to-y-axis.md).
It does not change the arrangement settings or packer.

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
as `2`. Both signed bounds (`-2147483648`, `2147483647`) are `Auto`. In both
reference lanes those accepted spellings produce the same ordered G-code as
the corresponding integer mode.

Extraction fails without a digit after the optional sign (for example `word`),
or when the prefix is outside `i32` (`2147483648` or `-2147483649`). Native reports
`Invalid value for option --arrange` on stderr and exits `254` on Linux without
`result.json` or G-code (`libslic3r/Config.cpp:1910–1917`,
`OrcaSlicer.cpp:1329–1333,8204–8210`). Ares must reject these values before
slicing, not wrap, clamp, or map them to `Auto`. Exact error text and exit-code
parity for malformed arguments are deferred.

## Route semantics and Rust destination

| Route | Does it read `--arrange`? | What does `Auto` mean? |
| --- | --- | --- |
| Native direct STL | Yes, as a CLI transform. The direct model load sets `need_arrange` true (`OrcaSlicer.cpp:1924–1927`). | Keeps the default arrangement decision. With separate STL inputs and loaded presets it runs the same global arranger as omission or `Force` (`:5619–5622`). |
| Native saved Orca/BBL 3MF | Yes, as the same CLI transform. Saved project load sets `need_arrange` false (`OrcaSlicer.cpp:1757–1769`). | Normally keeps saved placement, unlike direct STL. It preserves existing automatic triggers, such as re-arrangement after a clearance change on a selected sequential-print plate (`:5329–5342`). It is not a blanket skip or force. |
| Profile and preset APIs | No. `--arrange` is a CLI transform, not a machine, process or filament preset key. Ares profile callers use `Placement` (`crates/ares-core/src/profiles/entry.rs`). | No CLI `Auto` mode. An explicit profile placement is not inferred from the CLI selector. |

In `crates/ares-cli/src/direct_stl/arrange.rs`, replace the `0..=1` `u8` selector
with `Option<ArrangeMode>`. Keep omission distinct from explicit `Auto` for
routing decisions.
In `direct_stl.rs`, for top-level G-code slicing of separate STL inputs with
loaded machine, process and filament presets, omission and `Auto` use the
existing eligibility decision. `Force` retains the explicit `1` route and
`Disable` retains `Placement::None`. The eligible arranged cases already use
`Placement::Arrange`. Resolve the selector before placement; do not pass it
into profiles, settings or the packer.

Ares shares the top-level parser with saved-project slicing and export.
`direct_project.rs` does not use this selector to arrange saved placements;
`export_3mf.rs` uses explicit `0` and `1` checks. Keep those decisions and
admit the new value forms only on the eligible direct STL route. Single STL,
CAD, options-only/defaults, and the separate `slice` subcommand's assembly
`--arrange` in `crates/ares-cli/src/args.rs` also keep their existing behavior.
No change to plate selection, rotation, or Y-alignment eligibility.

## Public verification

Use a synthetic notched prism and cube at distinct, printable input poses with
stock Snapmaker U1 presets and `--slice 1`. Run identical argv on both engines
in the official and seeded lanes:

| Selector | Native expectation | Ares before implementation |
| --- | --- | --- |
| Omitted | Arranges | Matches Native |
| `--arrange 0` | Keeps input pose | Matches Native |
| `--arrange 1` | Matches omission | Matches Native |
| `--arrange -1` | Matches omission | Rejects `-1` as an unexpected argument |
| `--arrange 2` | Matches omission | Rejects `2` as out of the `0..=1` range |

Compare successful process and result codes, requested plate, and whole
ordered G-code with only the existing producer and vendor timestamp
normalization. Check that the arranged prism moved relative to the `0` control:
the first Native G-code difference is the `EXCLUDE_OBJECT_DEFINE` center on
line 25. This rules out accepting the new values without arranging. The two
auto witnesses must pass after implementation and the three controls must keep
passing. Do not commit Native output.
