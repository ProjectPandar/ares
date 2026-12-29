# measure-probe — upstream Measure.cpp oracle

Standalone driver around OrcaSlicer `src/libslic3r/Measure.cpp` and
`src/libslic3r/Geometry/Circle.cpp` built by
`tools/chain-probe/measure-probe.nix` (the OrcaSlicer source pin is defined
only in that file). It compiles just those two upstream translation units plus
neighbour/normal functions cut verbatim out of `src/libslic3r/TriangleMesh.cpp`
and `src/libslic3r/MeshSplitImpl.hpp` by `measure-probe-cut.py` (which fails
the build if its marker lines are missing) with the release flags of the
original build (`-std=c++17 -O3 -DNDEBUG`, clang, TBB, Eigen 5, Boost,
cereal), not the whole libslic3r.

The probe prints exact double bit patterns (`0x%016llx`; floats `0x%08x`;
`"nan"`/`"inf"`) so Ares core can be compared bit-for-bit instead of with
tolerances. Input JSON carries f32 vertex bits, f64 transform/click bits, and
a pair filter (`"all"`, `"none"`, or `[minType,maxType]` lists; Point=1,
Edge=2, Circle=4, Plane=8).

## Live parity test

The comparison test lives in
`crates/ares-cli/tests/orca_parity/measure/` and constructs every input mesh
(cube, wedge, square ring, open sheet, non-manifold fan, 5/8-gon prisms,
9/24/120-point circles, tube, two disjoint tilted cylinders, D arc, small
rejected arc) in Rust. It feeds the same JSON to this probe and to
`ares_core::measure` and compares the output live; no recorded probe outputs
or fixture JSON are committed.

It runs when `ARES_ORCA_MEASURE_BIN` names the built probe (missing variable
skips, like other parity probes). Build and restore it through
`scripts/ci/build-oracle.sh measure-probe` / `scripts/ci/restore-oracles.sh`.

## Build

```
export ORCA_PROCGCODE_NIXPKGS=/nix/store/9qzkr0n1671awz5sjrmbgzmbp0y58wpc-source
export ORCA_BUILD_TASKSET=60-63 ORCA_BUILD_CORES=4
nix build --impure --cores 4 --max-jobs 1 --no-link --print-out-paths \
  --file tools/chain-probe/measure-probe.nix
```
