# Assign filament slots to direct STL inputs

The top-level direct STL slice accepts `--load-filament-ids ID[,ID...]`.
Each positional STL has one signed ID. A positive ID selects the one-based
slot in the loaded filament list. Zero and negative IDs leave the STL on its
default slot. Repeated occurrences append in argument order.

## OrcaSlicer behavior

References use OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`src/libslic3r/PrintConfig.cpp:13191–13195` declares the signed integer vector
and `src/libslic3r/Config.cpp:1865–1898` handles repeated vector options.
`src/OrcaSlicer.cpp:1692–1706` checks vector length and requires a filament
list before loading inputs. `OrcaSlicer.cpp:1927–1936` checks positive IDs
against the list length during STL loading. Each invalid case returns exit
254 and writes `result.json` with return code −2, plate index 0, and error
string `Invalid parameters to the slicer.`

`OrcaSlicer.cpp:1969–1972` sets `extruder` on each loaded `ModelObject`,
including clones created from that input. `src/libslic3r/Model.cpp:631–647`
sets the default slot when constructing an STL object. Use the existing
object region override for `extruder` in Ares so volume configuration and
filament usage inherit the selected slot. The direct STL CLI validates the
vector in a child module. The imported model carries the slot into both the
single-model and batch project constructors in `crates/ares-core/src/project/domain/`.

This slice covers direct STL slicing with loaded presets. Saved-project
selection and assembly have separate routes. The STL used-slot set also
sizes a virtual tower in an arrangement path (`OrcaSlicer.cpp:5732–5746`).
Tower sizing parity for that path is outside this slice.

## Parity cases

Use the asymmetric STL, centered Ender-3 bed, and no-brim process. Compare
whole normalized G-code, normalized reports, and output inventory in both
reference profiles. One-preset ID 0 and ID 1 match the omission control.
With two byte-identical presets, ID 2 must change the emitted filament slot
from 1 to 2. Compare exit status, inventory, and stable report fields for a
mismatched vector length, missing filament list, and out-of-range ID.
