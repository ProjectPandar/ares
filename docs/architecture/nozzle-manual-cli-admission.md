# Admit explicit Nozzle Manual maps in the CLI

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads the explicit CLI settings into `m_extra_config` (`src/OrcaSlicer.cpp:1352`)
and applies them over loaded print settings (`:4166–4168`). In the plate's
multiple-extruder branch it reads the explicit map mode or the effective
plate mode (`:6724–6734`). The explicit filament-to-extruder map takes
precedence over the plate map (`:6768–6812`). Replace missing entries marked
`-1` with the first resolved extruder or with extruder `1` if all are missing.

The CLI considers a printer rack-capable if any effective max nozzle count
is greater than one and differs from the nullable sentinel (`:6819–6825`).
For a rack-capable printer, `Nozzle Manual` with a specific plate requires
all of `--filament-map`, `--filament-nozzle-map`, and `--filament-volume-map`
(`:6829–6836`). The supplied maps take precedence over embedded maps
(`:6866–6871`). `--slice 0` can use the embedded maps. The multiple-extruder
branch rejects `Nozzle Manual` on a printer without rack capability
(`:6873–6877`). Each rejection uses the selected one-based plate index,
`CLI_INVALID_PARAMS` (`src/libslic3r/Utils.hpp:44`), and
`Invalid parameters to the slicer.` (`src/OrcaSlicer.cpp:196`). No plate
G-code is produced for the rejected input.

Keep explicit map arguments in `ares-cli`'s Orca-compatible argument and
project slice path. Forward their values and presence to the plate
configuration boundary in `ares-core` before print validation and tool
ordering. Reuse the CLI failure report path for the exit status and result
JSON. The generic public API and `ares slice` use the saved project maps.
Same-head Type1 ramming and the `Manual` multi-nozzle grouping algorithm
are adjacent `libslic3r` boundaries for a subsequent slice.

Check both Native lanes with a two-filament 3MF on a rack-equipped head.
Embedded maps alone or any pair of explicit maps must yield the reported
failure for `--slice 1`. All three maps admit that same plate. `--slice 0`
admits the embedded maps. Exercise explicit map precedence, rejected
`Nozzle Manual` on a printer without rack capability, and the tower-off
control. Compare the CLI status, result JSON fields and G-code presence.
