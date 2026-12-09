# Qhull in the seeded OrcaSlicer oracle

The official OrcaSlicer v2.5.0 executable embeds `qhull_r 8.0.2`. The seeded oracle uses the same upstream release (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). In that release, `deps_src/qhull/CMakeLists.txt:13` calls `find_package(Qhull 7.2 QUIET)` and falls back to the bundled Qhull 7.2.0 when CMake cannot find the package.

The shared `tools/chain-probe/orca-release/default.nix` recipe exposes nixpkgs Qhull 2020.2 (8.0.2) to CMake for `seed-replay` and the other variants that import it. Matching the official Qhull version matters because Qt triangulation and facet order affect the exact normals and plane centers reported by `--inspect-mesh`.
