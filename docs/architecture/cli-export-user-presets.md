# User presets for direct exports

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` resolves
explicit presets before the action loop. `src/OrcaSlicer.cpp:2083–2157,
2222–2240,2283,3477` bypasses the bundle for typed standalone documents.
A user inheritance link loads AppConfig and the read-only bundle once.
`src/libslic3r/AppConfig.cpp:1911–1925,1969–1972` and
`PresetBundle.cpp:881–905,1411–1429,1505–1519,3313–3341` select
`DIR/system` and `DIR/user/<app.preset_folder or default>`.
`PresetBundle.cpp:581–611` checks file equivalence in the collection for
the requested kind. A second copy of the same JSON fails that check.

Reuse the CLI source reader for direct unsliced 3MF, STL, STLs, settings
and info on STL and saved 3MF inputs. Pass the same identities and sources
to core validation and composition, including arranged STL. Keep filesystem
access in `ares-cli`. Use the existing in-memory catalog in `ares-core` to
admit inherited machine, process and filament documents. Preserve the
explicit filament ID. A missing system directory or unmatched file reports
`CLI_CONFIG_FILE_ERROR` before any product is published. Print model info
only after admission (`OrcaSlicer.cpp:6335–6340`, `Model.cpp:2564–2603`).

For saved STL and STLs, keep the original machine snapshot before applying
replacement settings (`OrcaSlicer.cpp:1850–1896,2770–2842,3005`). Keep empty
filament slots in the vendor lookup so a replacement suppresses only its own
slot. Preserve the vendor log and the ordered upward-compatible machines in
the export report (`OrcaSlicer.cpp:535–551,3167–3200`, `PresetBundle.cpp:403–481`).

The empty data directory behaves like omission during setup, including
with `--slice` (`OrcaSlicer.cpp:8206–8241`, `utils.cpp:358–375`). Keep the
existing nonempty STL slice restrictions. Defer the installed vendor
preference for retained project settings and refresh to the catalog port.
Remove the temporary standalone header probe when the remaining saved
project routes are ready. Exercise both live references with tracked models
and user collections derived from tracked typed documents. Compare exits,
diagnostics, reports, inherited settings, geometry and output inventory.
