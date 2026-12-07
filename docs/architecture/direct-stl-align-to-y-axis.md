# Align direct STL arrangement to the Y axis

Upstream: OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
This follows [direct STL arrangement rotation](direct-stl-allow-rotations.md)
at `f94bc5f4e7b3264717721af34d4827059524a1a6` but controls a different step:
axis alignment of selected objects before packing, not the packer's permitted
rotations.

## Native contract

`libslic3r/PrintConfig.cpp:13207–13211` declares `--align-to-y-axis` as a
boolean. A bare flag means true without consuming the next positional input.
An equals value uses the case-insensitive Native boolean spellings (`1`/`0`,
`true`/`false`, `yes`/`no`, `on`/`off`, `enabled`/`disabled`); a repeated scalar
uses the last value (`libslic3r/Config.cpp:1758–1780,1811–1820,1847–1855,1900–1906`).

`OrcaSlicer.cpp:1600–1603` consults `m_given_option_keys`: only an explicit
option overrides the default. In global arrangement, an omitted option
aligns on `printer_structure == psI3` and does not align on other structures
(`OrcaSlicer.cpp:5978–5982`). The value is not itself an arrange action.
The CLI calls `update_selected_items_axis_align` before packing (`:5984–5987`);
that function skips the transform when false and otherwise turns each selected
object based on its footprint's principal axis (`libslic3r/Arrange.cpp:249–349`).
It does not require `--allow-rotations`.

## Ares routing and scope

Add an optional boolean to `DirectArrangeArgs`. Absence, explicit true, and
explicit false are distinct. Thread the value through the existing direct
loaded-settings multi-STL slice route. At `arrange_cli_stl`, use it to override
`ArrangeSettings::align_to_y_axis` only when present. When absent, keep
`PlaterSession::default_arrange_settings` and its existing `PrinterStructure::I3`
fallback. The arranger already forwards the setting to
`ArrangeParams::align_to_y_axis` and calls the axis-alignment transform. Do not
add a transform, replace the packer, or apply GUI popup normalization to the
CLI setting.

Included: top-level slicing of two or more STL inputs with loaded machine,
process and filament presets, when using the existing global arranger. Explicit
`--arrange 0` still bypasses arrangement and therefore alignment. No change to
arrangement eligibility, plate selection, the no-packing-rotations diagnostic,
or the existing `--allow-rotations` route.

Deferred: single-input STL, saved 3MF and selected-plate arrangement, CAD and
assembly, archive export, options-only/defaults and profile APIs, and GUI/WASM
entry points.

## Public verification

Use an asymmetric notched prism and a small second STL with the same loaded
presets in all cases, varying the effective `printer_structure` between a
non-i3 structure and `i3`. Both placements must slice. The prism must have an
identifiable long edge whose direction changes, so a translated but unrotated
prism cannot satisfy the witness. Run the same argv on both engines with
`--arrange 1 --slice 1` and no packing-rotation flag:

| Loaded structure | Bare `--align-to-y-axis` | `--align-to-y-axis=0` | Omitted |
| --- | --- | --- | --- |
| Non-i3 | Aligns; differs in orientation from omission | Keeps orientation; matches omission | Keeps orientation |
| i3 | Aligns; matches omission | Keeps orientation; differs from omission | Aligns |

The existing i3 fallback was verified with the loaded `i3` setting: in both
reference lanes omission already matches Native's full G-code, and Native
omission matches explicit true but not false. Preserve the passing omitted
controls when adding the explicit overrides. Before implementation, both
flag-bearing forms are rejected by Ares at argument parsing.

For every case in both official and seeded lanes, require success exit and
result codes, the requested plate's output, and the entire ordered G-code byte
stream using only the existing producer and vendor timestamp normalization.
Use the edge direction to confirm what the witness measures, not in place of
the byte comparison. Do not commit Native output.
