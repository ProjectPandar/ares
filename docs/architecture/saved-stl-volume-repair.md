# Repair saved project volumes before STL assembly

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths below are relative to `src`.

## Transform and export order

`OrcaSlicer.cpp:5246–5259` applies `--repair` to each volume before the
export actions run. `libslic3r/Model.cpp:3029–3046` repairs a copy and
only replaces the mesh when repair succeeds and changes it. The volume
retains its painting through that replacement.

Both STL actions add default instances and export one binary file per
object (`OrcaSlicer.cpp:6398–6413,8332–8358`, `libslic3r/Format/STL.cpp:45–56`).
`ModelObject::raw_mesh` applies each model part's volume transform and merges
the parts in order. `ModelObject::mesh` then transforms a copy for each
instance and merges the copies (`libslic3r/Model.cpp:1675–1702,3184–3187`).
Running shell selection on the assembled mesh could discard a separate
part or instance.

## Rust boundary

In `crates/ares-core/src/project/export_stl`, forward the explicit repair
choice to the saved project loader. Use `Project::repair_volumes` after
loading and validating the project, before traversing objects and instances.
Keep its annotation remapping and error handling. Apply the later raw mesh
repair only to meshes from other inputs. Preserve placement, output names,
face order and the existing restrictions on orientation, unit conversion,
cut information and forced arrangement.

## CLI parity

Compare all relative STL filenames and every output byte against live
OrcaSlicer for `--export-stl` and `--export-stls`, with and without repair.
Use Native resaves of the four hole-to-polyhole projects, both instance name
projects and the Kobra wipe project. Also duplicate one triangle in the first
of two independent parts and in a part with two translated instances. The
latter cases exercise preservation of both parts and both copies.
