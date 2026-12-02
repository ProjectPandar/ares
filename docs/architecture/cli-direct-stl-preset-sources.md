# Resolve system preset sources for direct STL slicing

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) calls
`load_config_file` from the `--load-settings` and `--load-filaments` loops
(`src/OrcaSlicer.cpp:2205–2242,2280–2286,2418–2428`). The resolver allows a
source manifest for an inherited `from=system` file (`:2110–2161`).
`PresetBundle::resolve_preset_config` locates the vendor manifest from the
source path and selects the corresponding instantiated preset after loading
its vendor and filament library (`src/libslic3r/PresetBundle.cpp:614–686`).

The top-level STL entry in `ares-cli/src/direct_stl.rs` already reads explicit
preset files and passes their source identities into the shared core profile
composition, but leaves its source bundle empty. Use the existing CLI
`preset_sources` loader to populate the bundle from those explicit files
before composition. Keep file-identity matching, preset precedence, and the
existing arrangement and slicing paths unchanged. The same explicit inputs
supply the direct STL settings action when it is requested. Saved 3MF,
assembly, and data-directory preset selection are outside this slice.

Compare the complete plate G-code from a public cube sliced with the stock
Snapmaker U1 machine, process, and filament presets using
`--arrange 1 --slice 0`. Both CLIs must produce the selected plate successfully;
only the producer banner is removed from the comparison.
