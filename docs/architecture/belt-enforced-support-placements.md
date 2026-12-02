# Enforced support layers across belt placements

Reference is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The upstream paths are relative to `src/libslic3r/`.

`Print.cpp:2144–2150` rejects raft layers on belt printers while leaving ordinary support generation available. `PrintObject.cpp:1905–1965` retains `enforce_support_layers` in the per-object slicing parameters. `Support/SupportMaterial.cpp:1524–1534` selects the support layer interface for an enforced layer, and `:416–451` generates the support layers. The Rust destination is `crates/ares-core/src/project_slice/belt.rs::admit`, followed by the existing support preparation and layer schedule.

This slice admits `enforce_support_layers` for multiple by-layer belt placements under the existing single-nozzle, single-volume and automatic-support restrictions. The support geometry remains owned by each placement and uses the existing shared-layer schedule. Raft layers, tree styles, brim with support, multiple support tools, painted support regions, and sequential printing remain separate conditions.

The public CLI witness uses the synthetic cantilever support mesh on two copies across the belt. Native support and interface extrusions must appear before the object extrusion, and the complete Ares G-code must match in Official and Seeded reference modes. The test remains at the CLI parity boundary and does not inspect internal support structures.
