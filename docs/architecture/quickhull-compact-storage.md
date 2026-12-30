# QuickHull compact storage and buffer reuse

The ordered `Qt` port in `crates/ares-core/src/geometry/quickhull` keeps the exact
Qhull facet/vertex order. The change replaces the per-facet `Vec` lists and the
per-vertex `BTreeSet` incidence with compact inline storage, and reuses the
buffers that the merge and partition passes would otherwise allocate again:

- `qt/storage.rs`: inline facet lists (`SmallVec<[Id; 3]>` for vertices and
  neighbours, `SmallVec<[Id; 1]>` for outside/coplanar points), `Vec` ridge
  lists, sorted inline vertex incidence (`SmallVec<[Id; 8]>`), packed facet
  flags, and reusable pools for spilled facet buffers and ridge slots.
- `qt/queue.rs`, `qt/partition.rs`, `qt/matching.rs`, `qt/repair.rs`: reused
  merge-candidate queue, horizon-search buffer, and membership buffers.
- The `smallvec` crate (already in the lock file, 1.15.2) is the only added
  dependency.

Every comparison, tie order, vertex id and output order is unchanged. The
change was checked before and after against stored hashes of the vertex bits
and order, facet indices and normals for the table meshes (`ball.stl`,
`3DBenchy.drc`, `Stanford_Bunny.drc`, `frog_legs.obj`, `cube10.stl`,
`object-too-small.3mf`, `OrcaSliced.3mf`), the degenerate cases (including the
existing `qhull_qt` fixtures) and 200 deterministic random clouds; all hashes
matched. The temporary golden test was removed after the comparison because
its stored values were Ares' own pre-change output.

## CPU and memory (pinned to one core)

CPU seconds are medians of five alternating runs for ball and Benchy, one run
for the smaller fixtures, on the 24–27 CPU set; host load caused noticeable
run-to-run variance (the ball before range was 5.27–5.78 s and after
4.71–5.16 s). The original column is `its_convex_hull` in the pinned 2.5.5
binary. Peak RSS is the hull process peak on `ball.stl`.

| fixture | 2.5.5 original | Ares before | Ares after | after vs before |
|---|---:|---:|---:|---:|
| `ball.stl` | 5.96 s | 5.448 s | 5.070 s | -6.9% |
| `3DBenchy.drc` | 0.410 s | 0.425 s | 0.384 s | -9.6% |
| `Stanford_Bunny.drc` | 0.030 s | 0.033 s | 0.035 s | noise |
| `frog_legs.obj` | 0.010 s | 0.017 s | 0.015 s | -12% |
| `cube10.stl` | <0.01 s | 0.006 s | 0.006 s | noise |
| `object-too-small.3mf` | 0.010 s | 0.009 s | 0.010 s | noise |
| `OrcaSliced.3mf` | 2.19 s | 0.266 s | 0.255 s | -4.1% |

Peak RSS on `ball.stl`: 718.4 MiB before, 711.1 MiB after.

The third point, keeping the input vertices as `f32` instead of materialising
the widened `f64` array, was measured separately after points 1 and 2. It gave
4.919 → 4.884 s on ball (-0.7%) and 0.437 → 0.419 s on Benchy (-4.1%) in the
quiet run, below the required 10% on both, so it was left out.
