# TreeAuto Default and TreeStrong support across belt placements

Reference is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Upstream paths are relative to `src/libslic3r/`.

`Support/SupportParameters.hpp:207–222` resolves the default tree style to organic. `Support/TreeSupport.cpp:687–694,1901–1921` records the strong-tree state and dispatches to the selected generator. `GCode/ToolOrdering.cpp:557–615` collects the tools the print uses. Ares checks multi-placement eligibility in `crates/ares-core/src/project_slice/belt.rs::admit`.

This slice covers automatic Default and TreeStrong support on two by-layer belt copies, with build-plate-only support and a single extrusion tool. Each style runs with one configured filament slot as the control and with two configured slots where the second is unused.

The failing-first run selects all four CLI tests in Official and Seeded reference modes. Each test checks Native base support before model extrusion and confirms the second slot is idle before comparing complete Ares G-code.
