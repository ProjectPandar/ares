# Unsliced 3MF export `--orient 1` for single-object saved projects

## Scope

Support `--orient 1` on the unsliced `--export-3mf` route for saved Bambu-family
projects whose loaded project has exactly one plate, one object, one instance,
one normal model part, and one filament, and which the plain unsliced writer
already admits (901 tracked corpus inputs). `--orient 1` rotates that object's
volumes through the existing Auto Orient port before the saved project is written.

Deferred, keeping today's `unsupported 3MF export option --orient` refusal
(result `-2`): the same shape with more than one filament (its plain-route
settings output already differs from Native in `filament_retract_length_nc`,
written unset by Native and filled with the default by Ares when the saved
project lacks the key — a separate pre-existing gap), every other saved shape
(multi-plate, multi-object,
multi-instance, multi-part, modifier/negative/support parts), non-saved
plain 3MF inputs, STL inputs under the default arrangement, orient values other
than 1, and the sliced export route (already supported there). Shape-matching
saved projects the plain writer defers (multi-nozzle, additional archive
members, saved metadata/transforms, painted meshes, flattened preset
selections) surface the writer's existing refusal unchanged after the shape
check. Request load and
configuration validation failures surface as on the plain route. `--arrange 1`
on this route is unchanged by this spec.

## Upstream behavior

References are to OrcaSlicer 2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. A first-file `.3mf` loads with
model, config, default instances, and auxiliary data
(`src/OrcaSlicer.cpp:1749-1758`); Bambu-family detection sets `is_bbl_3mf`
(`src/libslic3r/Format/bbs_3mf.cpp:4172-4188`) and clears `need_arrange`
(`OrcaSlicer.cpp:1768`). The `--orient` transform records a per-object
requirement (`OrcaSlicer.cpp:4973-5001`, value 1 forces, other values keep the
original logic). After the transforms, every required object is oriented before
arrangement and before the actions (`OrcaSlicer.cpp:5268-5288`):
`orientation::orient(ModelObject*)` scores `ModelObject::mesh()` (all instances
merged over model-part volumes, `src/libslic3r/Model.cpp:1675-1701`), rotates the
selected direction to `+Z`, rotates all volumes and recentres
(`Orient.cpp:625-636`, `Model.cpp:1967-1976`), and ensures bed contact unless
the object's `auto_drop` is false (`Model.cpp:1896-1921`). Arrangement is a
separate later block (`OrcaSlicer.cpp:5051-5066`, `:5619-6270`). The export
action writes the transformed model through
`CLI::export_project` → `Slic3r::store_bbs_3mf`
(`OrcaSlicer.cpp:8377-8405`, `bbs_3mf.cpp:9723-9738`).

## Ares boundary

Reuse the existing port, as the sliced route already does
(`project_slice/state.rs:140-142`): the unsliced export core
(`project/export/saved_presets.rs`, `CliUnsliced3mf`) receives the orient
request, builds the project through `project_for_3mf_export` exactly as the
plain route does, decides after load whether the project has the supported
shape (one plate, one object, one instance, one normal part, one filament),
and for that shape only calls
`plater::apply_cli_orientation` (`plater/auto_orient/project.rs:49-62`) before
`export_saved`, whose own refusals then surface unchanged. The CLI turns the
post-load decision back into the named
`unsupported 3MF export option --orient` refusal for every other shape, so
loadable non-supported inputs keep today's result code and message. Rotated
volume transforms reach the writer through the part matrix
(`project/export/geometry/saved_part.rs:106-107`); instances stay
translation-only (`project/export/saved/instances.rs:11-22`).

## Witness and controls

Six tracked corpus inputs with a single filament
(`tests/adaptive/d15.3mf`, `tests/adaptive/d30.3mf`,
`tests/parity/3mf-resource-build/control.3mf`,
`tests/parity/3mf-resource-build/positive.3mf`,
`tests/parity/3mf-resource-item-ignore/control.3mf`, and
`tests/parity/3mf-resource-item-ignore/positive.3mf`),
each run as `--orient 1 --export-3mf export.3mf <input>` in both additional
`ares` and live Native lanes (official and seeded). Compare exit status,
result reports, output inventory, and ordered archive members (names and
bytes, in order) — whole-archive bytes are not compared because Native stamps
zip entry times from the wall clock. Multi-filament inputs of the same shape
keep the named refusal on this route (see Scope) and are not witnesses here.
Controls: the same inputs without
`--orient` keep the plain output.
