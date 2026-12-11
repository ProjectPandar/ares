# CLI `--info` action

## Owning upstream boundary

This slice follows OrcaSlicer v2.5.0 at commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/libslic3r/PrintConfig.cpp:12857-12860` declares `info` as a boolean CLI action in `CLIActionsConfigDef`, next to `inspect_mesh` (`:12862`).
- `src/OrcaSlicer.cpp:6335-6340` is the action body: for each loaded model it calls `add_default_instances()` and then `print_info()`, in argv action order among the other actions (`:6297`). Unlike `--inspect-mesh`, `--info` does not terminate the run; later actions still execute.
- `src/libslic3r/Model.hpp:1858` forwards `Model::print_info()` to each object. `src/libslic3r/Model.cpp:2564-2603` is `ModelObject::print_info()`: it prints the input-file basename in brackets, then from the raw mesh (`raw_mesh()`, `Model.cpp:1690-1701`: model-part volumes merged under their volume transforms, no instance transform) the fixed-six `size_*`, `min_*`, `max_*`, `number_of_facets`, `manifold = yes|no`, `number_of_parts =  ` (two spaces) and `volume`.
- `src/libslic3r/Model.cpp:805-812` is `add_default_instances()`: objects without instances gain one.
- Statistics come from `TriangleMesh::fill_initial_stats` (`src/libslic3r/TriangleMesh.cpp:62-70`): `its_volume` (`:1479-1498`, signed area-times-height accumulation in float), face neighbors from `create_face_neighbors_index` (`src/libslic3r/MeshSplitImpl.hpp:233-272`, opposite-direction edge pairing), patches from `its_number_of_patches` (`:217-230`, components over that neighbor relation), and open edges from `its_num_open_edges` (`TriangleMesh.cpp:1575-1583`). `manifold()` is `open_edges == 0` (`src/libslic3r/TriangleMesh.hpp:60-70`).

## Rust destination boundary

`ModelObject::print_info` is a `libslic3r` model concept, so the text producer belongs in `ares-core`:

- `ProjectObject::print_info_text()` in `crates/ares-core/src/project/domain/` formats one object from its model-part volumes merged under their transforms (the `raw_mesh()` analog), with the header taken from the basename of `source_model_path`.
- `Project::add_default_instances()` ports `Model.cpp:805-812` for objects loaded without instances.
- The stats port computes bounding box, facet count, signed float volume by the `its_volume` accumulation, opposite-direction face neighbors for open-edge counting, and patch components for `number_of_parts`.

`ares-cli` only parses `--info`, loads the inputs through the existing STL routes, writes the returned text to stdout in argv action order relative to `--slice`, and writes the success `result.json` for the info-only route through the same action-result writer `--inspect-mesh` uses.

## Included behavior

1. Add the `--info` boolean to the top-level CLI args next to `inspect_mesh`; `--info` alone satisfies the slice-destination and input requirements.
2. Info-only route: for each STL input, load the project through the existing inspection loader, ensure default instances, and print each object's block. With no input, print nothing and succeed. Multi-input stdout order is part of the contract: the second input's block prints first (both lanes).
3. `--info` combined with the direct-STL `--slice` route prints in argv order relative to slicing (before slicing when `--info` precedes `--slice`, after otherwise), from the loader-transformed model, and slicing still runs.
4. `--inspect-mesh` combined with `--info` is rejected through the existing incompatible-action path, matching the upstream compatible-action set at `OrcaSlicer.cpp:1407-1410`.
5. Format is byte-exact: header line, fixed-six size/min/max, facet count, manifold line, parts line, volume line, each newline-terminated, no extra stdout text.

## Deferred behavior

- The `open_edges = ` line (printed upstream only when not manifold, `Model.cpp:2585-2586`) is computed from the same neighbor relation as the manifold state. The repaired-mesh diagnostics (`Model.cpp:2588-2600`) are summed from each model-part volume's import repair statistics (`MeshStatistics`, `crates/ares-core/src/project/domain/mesh.rs`) and printed in upstream order when any counter is positive (`TriangleMesh.hpp:50`).
- A merged facet with a repeated vertex index is degenerate for the raw mesh: Native STL import repair removes such facets before stats (`deps_src/admesh/connect.cpp:441-454`), for closed and open remainders alike (`docs/architecture/stl-import-degenerate-open.md`). The producer refuses with an error only for a degenerate facet that reaches it from outside that import repair, instead of omitting the line or printing divergent stats.
- `--info` combined with `--export-3mf`, `--export-stl`, or `--export-settings`, and info-only saved-3MF inputs, are deferred and rejected explicitly instead of silently dropping the info output.
- CLI transforms without a slice action, `--inspect-paint`, and `--load-assemble-list` are unchanged.

## Witnesses and verification

Use tracked inputs without committing Native output; compare Native and Ares status, stdout, stderr, `result.json`, and output inventory in both parity lanes:

- `tests/parity/irregular-tetrahedron.stl` and `tests/parity/non-symmetric-wedge.stl`: single-object info blocks.
- Both inputs in one invocation, in that argv order: multi-input block order.
- `tests/parity/stl-closed-import-repair/disconnected-inward.stl`: two-part mesh (`number_of_parts =  2`) after import repair.
- `tests/parity/stl-closed-import-repair/excluded-open.stl`: import-repaired open mesh printing a manifold block.
- `tests/parity/cli-info/cube10-open.stl` (generated by `tests/parity/cli-info/generate.py`): non-manifold block with `open_edges = 3`.
- `tests/parity/cli-info/cube10-flipped.stl` (generated): flipped winding repaired at import; no diagnostics lines, block equal to the clean cube.
- `tests/parity/cli-info/cube10-degenerate.stl` (generated): degenerate facet removed at import, leaving the 11-facet open remainder; info block matches Native.
- `--info` with no input: empty stdout, success result.
- `--arrange 0 <preset loads> --info --slice 0 --outputdir out <stl>`: info block on stdout plus complete sliced G-code.

## Size and implementation constraints

This is a small slice: one flag and dispatch in `ares-cli`, one core text producer reusing existing project/mesh accessors, and focused CLI E2E coverage. No new geometry algorithm beyond the cited neighbor/patch/volume statistics, and no widening into the deferred combinations above.
