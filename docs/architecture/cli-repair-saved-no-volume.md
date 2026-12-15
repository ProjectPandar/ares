# Preserve saved volumes when repair finds no shell

When `--repair` leaves no shell for a volume in a saved 3MF, keep that
volume and continue with the next one. Apply the same rule to slicing,
`--export-3mf`, `--export-stl` and `--export-stls`. The STL exporters merge
parts and instances after per-volume repair.

## Source and scope

OrcaSlicer v2.5.0 `src/libslic3r/MeshRepair.cpp` lines 1119–1145 and
1202–1205 report failure when the final shell set is empty. In
`src/libslic3r/Model.cpp` lines 3029–3048, `ModelVolume::repair` repairs a
copy. Failure returns before replacing the mesh or restoring paint onto a
new mesh. `src/OrcaSlicer.cpp` lines 5246–5259 log a warning and continue
through the volumes before the export actions at lines 6398–6425.

Keep the original geometry, face order, properties and paint on `NoVolume`.
An empty remainder alongside a surviving shell is a successful repair.
Propagate unsupported operations and invalid inputs. Neither establishes
that shell resolution completed with an empty result.

## Live comparisons

Have Native save `arrange-hull/duplicate-minimal.stl` with the stock
Snapmaker U1 presets and `--arrange 1`. Have it resave
`duplicate-original.3mf` and `mirror-minimal.3mf` directly. Give each saved
file to both programs for all three exports with and without repair.

Expect success and compare stdout, stderr, report, output inventory, all
archive members and the complete binary STL files. Native writes two
Qhull precision diagnostics on import even without repair. Check both
against the unrepaired control and compare the remaining stderr exactly.
The three meshes retain 25, 56 and 15 triangles respectively.
