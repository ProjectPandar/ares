# Installed vendor selection for saved project exports

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` separates
installation discovery from the explicit data directory. This extends
`cli-default-resources.md` to cover `--datadir DIR` and the retained preset
lookups deferred by `cli-export-user-presets.md`.

`src/libslic3r/PresetBundle.cpp:403–481` chooses a vendor by the exact name
and kind in the installation's `profiles` lists. `resolve_system_preset`
(lines 724–758) uses `DIR/system` if that vendor has a regular JSON or cache
file there. Otherwise it keeps the installed bundle. `load_source_vendor`
(lines 654–688) loads the vendor and its optional filament library from the
same root. Failure to load that bundle or find the preset leaves the project
value intact. An unrelated vendor in `DIR/system` cannot claim the name.

Keep discovery and file reads in `ares-cli`. Pass the selected vendor's
separate catalog to `ares-core` for the system lookup, preserving the
installed catalog for other vendors. Keep explicit refresh files and
installation `profiles/BBL/*_full` reads ahead of this lookup. The original
machine supplies the upward compatibility report (`src/OrcaSlicer.cpp:535–551,
2517–2536,2770–2842`). Reuse the saved project refresh for settings and
3MF so the same dirty keys protect retained machine, process and filament
values (`OrcaSlicer.cpp:2793–2817,3167–3200,3216–3253,3348–3403`). Use the
same system selection when slicing a saved project. Remove the temporary
data-directory admission check. Keep the independent slice destination rule.

The JSON adapter recognizes a cache-only local vendor as present. Decoding
`.opc`, implicit platform user directories and changes to installation
layout remain outside this port. Keep user-file admission and explicit
source-manifest inheritance independent of system name lookup.

Use live references with the tracked X1 Carbon project and private copies
of the pinned vendor data. Check the four-wall process with `--uptodate`,
retention of two walls without it, absent and unrelated vendors, a missing
preset and invalid bundles. Compare reports, effective settings, exit status,
streams and output inventory. A data-local `machine_full` must have no effect.
