# Order scale and Z rotation on a selected saved 3MF plate

Accept `--scale FACTOR` and `--rotate DEGREES` together on the existing
`ares --slice N --outputdir DIR PROJECT.3mf` route for a positive plate of a
saved Orca/BBL project with retained presets. Apply the transforms in argv
order. Preserve standalone [scale](cli-saved-project-scale.md) and
[rotation](cli-saved-project-rotation.md), including X and Y when used alone.
Scale with X or Y, multiple rotation axes, explicit grounding, and other
input, preset, and action routes remain out of scope.

## Native order and math

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths below are relative to `src/`.

1. `DynamicConfig::read_cli` accepts split and equals values
   (`libslic3r/Config.cpp:1813–1820,1848–1855`). It appends the key to the
   supplied-key vector on its **first** occurrence and replaces the scalar
   value on repeats (`:1865–1872,1910–1917`). `OrcaSlicer.cpp:8203–8227`
   reads that vector as `opt_order` and appends transform keys to
   `m_transforms` in the same order. Defaults do not schedule operations.
2. The positive-plate importer admits the selected objects before transforms
   (`OrcaSlicer.cpp:1757–1769`, `libslic3r/Format/bbs_3mf.cpp:2200–2222`).
   The loop in `OrcaSlicer.cpp:4909` visits `m_transforms` in order and reads
   the final scalar for each key. Branch location does not imply precedence:
   Z rotation (`:5069–5073`) converts degrees to double-precision radians
   (`libslic3r/Geometry.hpp:312–316`), while scale (`:5142–5153`) narrows its
   factor to `float` before applying it.
3. Scale changes each volume's scaling factors but retains its offset; it
   does not recenter or change the instance translation
   (`libslic3r/Model.cpp:1950–1956,3054–3057`,
   `libslic3r/Geometry.cpp:525–532`). Rotation updates the volume rotations
   and immediately subtracts the center of the resulting full raw bounds
   from the volume offsets (`libslic3r/Model.cpp:1751–1757,1883–1894,
   1938–1946,1958–1965,3087–3101`, `libslic3r/Model.hpp:518`). There is no
   second recenter after a later scale.
4. Neither transform triggers arrangement. The `arrange` key, when present,
   sets the packing decision in the loop (`OrcaSlicer.cpp:5051–5066`); the
   plate check and optional packing follow the completed sequence
   (`:5291–5296,5619–5622,5814–5847,6011–6012`). The final slice action uses
   that model (`:6441–6445,6468–6477,6522–6532`). No packing occurs for the
   saved fixture below. The difference is volume recentering, not arranging
   after either step or translating a saved instance.

For the centered notched prism, the 45° rotation of the unscaled volume
before recentering has raw X bounds `−14/√2` and `20/√2` mm. Their midpoint
is `c = 3/√2 ≈ 2.1213 mm`. Scale first gives the subsequent rotation a
midpoint of `1.5c`, which that rotation subtracts in full. Rotate first
writes `−c` into the volume offset; scale then expands the rotated geometry
to midpoint `1.5c` but leaves `−c` unchanged. The second order therefore
leaves `(1.5 − 1)c ≈ 1.0607 mm` of X displacement. The saved instance pose
is the same in both cases.

## Rust destination

Replace the single-choice saved transform carrier with an ordered sequence
of the admitted operations for this route. Accept either order and preserve
split and equals values. Sort neither by flag name nor by the final scalar
occurrence: `--scale 1 --rotate 45 --scale 1.5` still scales first, using
`1.5`, then rotates once. While a repeated flag supplies a later value, it
does not schedule another operation. Preserve current saved-route checks
and reject the other deferred combinations without slicing.

Pass the sequence through `direct_project.rs` and the existing saved CLI
streaming source. After config admission, prepare the positive import scope
once, then apply each transform in sequence to those same loaded volumes.
Use the existing volume scaling, rotation and recentering operations at
their respective steps. Then run the existing optional selected-plate
packer and final plate projection. Do not reopen or rewrite the archive,
rotate saved instances, or add a final recenter or ground step. Keep the
existing result and G-code publication path.

## Public verification

Stage the existing off-center synthetic notched prism in a saved project
with stock Snapmaker U1 presets and retained plate membership. Pair Native
and Ares on the same saved bytes and argv for each case in the official and
seeded lanes. Use `--slice 1 --outputdir out` with no arrange flag.

| Added options | Native center (mm) | Native XY footprint (mm) | Native layers |
| --- | --- | --- | --- |
| Omitted | `(66,66)` | 28 × 12 | 10 |
| `--scale 1.5` | `(66,66)` | 42 × 18 | 12 |
| `--rotate 45` | `(66,66)` | 24.0416 × 28.2842 | 10 |
| `--scale 1.5 --rotate 45` | `(66,66)` | 36.0624 × 42.4264 | 12 |
| `--rotate 45 --scale 1.5` | `(67.0607,66)` | 36.0625 × 42.4264 | 12 |

Footprints are measured from the serialized polygon. Confirm the two Native
orders differ at the `EXCLUDE_OBJECT_DEFINE` center and polygon, and require
process and report success, `plate_index: 1`, and full ordered G-code parity
for each pair using only the existing producer/vendor timestamp normalization.
Before the change, both combined cases fail at Ares argv with exit `2` and
no report or G-code; the three controls pass. Register coverage in an
existing parity child module and do not commit Native output.
