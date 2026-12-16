# Unsliced 3MF export `--orient 1` for single-object saved projects

## Scope

Support `--orient 1` on the unsliced `--export-3mf` route for saved Bambu-family
projects whose loaded project has one filament and nonempty objects, each with
at least one instance, and which the plain unsliced writer already admits.
`--orient 1` rotates every object's volumes through the existing Auto Orient
port before the saved project is written.

Deferred, keeping today's `unsupported 3MF export option --orient` refusal
(result `-2`): multi-filament saved projects (its plain-route settings output
already differs from Native in `filament_retract_length_nc`, written unset by
Native and filled with the default by Ares when the saved project lacks the key
— a separate pre-existing gap), non-saved plain 3MF inputs, orient values other
than 1, and the sliced export route (already supported there). Shape-matching
saved projects the plain writer defers (multi-nozzle, additional archive
members, saved metadata/transforms, painted meshes, flattened preset
selections) surface the writer's existing refusal unchanged after the shape
check. Request load and configuration validation failures surface as on the
plain route. `--arrange 1` on this route is unchanged by this spec.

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

## Arrange on the same route and shape

Premise (Native, official lane, argv `--arrange 1 --export-3mf export.3mf <input>`,
two runs each, CPUs pinned): ordered archive members are identical between the
two runs on all three representatives (`tests/adaptive/d15.3mf`,
`tests/parity/3mf-resource-build/control.3mf`,
`tests/parity/3mf-resource-item-ignore/control.3mf`). Against the plain output
of the same input, arrange changes nothing on the cube (`d15`) and, on the two
resource fixtures, changes only `3D/3dmodel.model`: the single build item's
transform gains the packer's axis alignment (a 90° Z rotation) at the unchanged
translation (`110 110 7.5`). `Metadata/model_settings.config` (plate/instance
records) and `Metadata/project_settings.config` (including wipe tower
positions) are unchanged on all three — with one object and one filament there
is no wipe-tower polygon (`OrcaSlicer.cpp:5739-5748` needs more than one
filament, or smooth timelapse) and plate membership is already final.

Support `--arrange 1` on this route for the same shape as orient above (one
plate, one object, one instance, one normal part, one filament), without a
volume/source transform identity condition. The unsliced writer emits each
volume's component and source matrices verbatim
(`project/export/geometry/saved_part.rs:105-107`) and admits finite invertible
affine build transforms (`project/export/saved/transform.rs`,
`supports_build_transform`; the volume/source identity checks apply only when
`sliced_route` is true). The two resource fixtures above carry a Z-offset
volume transform and arrange them on the same route. After load
and the shape check (non-matching shapes keep the named
`unsupported 3MF export option --arrange` refusal, result `-2`), apply the
existing saved-project arrange (`plater::arrange_cli_saved_project`,
`plater/arrange_job/cli.rs:81-96`, the same call the sliced route makes at
`project_slice/state.rs:172-185` for `OrcaSlicer.cpp:5619-6270` with plate
rebuild at `:6093`), with the CLI arrange options, after any orient above
(upstream order: orient at `:5270-5288` before arrange at `:5619`). The real
`export_saved` then runs; its refusals surface unchanged. Multi-filament
shapes keep the named refusal (tower semantics plus the pre-existing
`filament_retract_length_nc` gap above).

Witnesses: six single-filament identity-volume inputs whose Native arrange
changes the build transform (`tests/parity/arachne-alternate-extra-wall/two-islands-off.3mf`,
`tests/parity/arachne-extra-overhang/arachne-control.3mf`,
`tests/parity/arachne-near-self-intersections/short-step.3mf`,
`tests/parity/auto-brim-rotated-instance/quarter-auto.3mf`,
`tests/parity/auto-brim-rotated-instance/unrotated-auto.3mf`, and
`tests/parity/classic_three_hole_wall_order/three_holes.3mf`), translated
single-object fixtures (`tests/parity/3mf-resource-build/positive.3mf`, matrix
Z offset 7.5, and `tests/parity/adaptive-cubic-bodies/k1-adaptive.3mf`, matrix
X/Y/Z offset), and the identity control `tests/adaptive/d15.3mf`, run with
`--arrange 1` in both lanes against live Native, ordered archive-member
compare, plus the plain control. The arrange result's rotated instance
transform reaches the writer through the build item
(`project/export/saved/instances.rs:14-29` admits supported rotated instances,
as the plain route already does for saved rotated instances).

## STL inputs with `--orient 1` and default arrangement

Premise: the 70 tracked STL inputs are refused on this route only because the
STL orient admission requires `Placement::None`, while the default placement
without `--arrange 0` is arrangement. Upstream orients before arranging for
every input kind (`OrcaSlicer.cpp:5270-5288` before `:5619-6270`), and the
Ares STL export branch already composes both: orient is applied before
placement/arrangement in `load_and_place_with_preparation`
(`project_slice/profile_entry.rs:195-215`), reached from
`export_imported_stl_3mf_with_arrange_options`
(`project/export/stl.rs:65-78`).

Drop the placement conjunct from the STL orient admission (keeping the
single-input, unsliced, and no-default-filament-refresh conditions). The
sliced route, orient values other than 1, and the refresh-without-loads
combination keep their current refusals.

Witnesses: six tracked STL inputs (`tests/parity/arachne/hole.stl`,
`neck.stl`, `short-branch.stl`, `wide.stl` in the same directory,
`tests/parity/irregular-tetrahedron.stl`, and
`tests/parity/non-symmetric-wedge.stl`), run as
`--orient 1 --export-3mf export.3mf <input>` in both lanes against live
Native with ordered archive-member compare, plus the plain control.

## Multi-object saved projects with `--orient 1` (B1)

Upstream orients each object independently: the loop at
`OrcaSlicer.cpp:5270-5283` calls `orientation::orient(o)` per `ModelObject`.
Per object, scoring uses the merged mesh over all of that object's instances
(`Model.cpp:1675-1685`), `rotate` rotates that object's volumes and
recentres over its raw (model-part) bounds (`Model.cpp:1692-1701`,
`:1967-1976`), and `ensure_on_bed` shifts that object's instances by the
object-wide `-min_z` (`Model.cpp:1896-1921`). The Ares port mirrors this per
object (`plater/auto_orient/project.rs:49-62`, object-wide min over model-part
volumes and instances in `project/domain/auto_orient.rs:13-37`). Versus the
single-object shape above, the only differences are that the loop body runs
once per object and `ensure_on_bed` is computed per object, never across
objects.

Support `--orient 1` for saved projects with one plate, at least one object
(each with at least one instance and exactly one normal model part), and one
filament — the multi-object extension of the shape above; arrange admission
is unchanged. Multi-part and non-normal volumes are specified in the
multi-part section below; multi-plate projects are specified after that.

Witnesses: six two-object single-filament inputs (the tracked corpus has no
single-part-per-object multi-object inputs with more than two objects at one
filament), run with `--orient 1` in both lanes against live Native with
ordered archive-member compare.

## Arrange for multi-object/multi-instance saved projects (B1)

Premise (Native, official lane, `--arrange 1 --export-3mf export.3mf <input>`,
two runs each): ordered members identical on three representatives
(1 object/2 instances, 1 object/2 parts, 2 objects). Against plain, arrange
changes only build-item transforms in `3D/3dmodel.model` (instance positions
and axis rotations on the single bed; plate records in
`model_settings.config` follow the new instance order on the two-object
input). Settings are unchanged: one filament means no wipe-tower polygon
(`OrcaSlicer.cpp:5739-5748`).

Support `--arrange 1` for saved projects with one plate, any number of
objects (each with at least one instance and only normal model parts),
and one filament, without a volume/source transform identity condition. The
unsliced writer emits each volume's component and source matrices verbatim
(`project/export/geometry/saved_part.rs:105-107`) and its per-object
admission requires a finite invertible affine build transform without
restricting the volume/source transforms (`project/export/saved/transform.rs`,
`supports_build_transform`; the identity checks apply only when
`sliced_route` is true). The translated resource fixtures above are admitted
on the same route. Multi-part objects are
admitted now that the unsliced writer seeds `source_offset_*` for second
and later parts (previous section). The existing saved-project arrange
core (`plater::arrange_cli_saved_project`, the same core the STL route and
the single-object arrange use) packs every instance on the one bed
(`OrcaSlicer.cpp:5698-5760`, `:6011`) and rebuilds plate membership
(`:6093`); orient, if also requested, still runs first. Non-normal parts
(B2), multi-plate projects (C), and multi-filament projects keep the named
`--arrange` refusal.

Witnesses: six inputs spanning object/instance counts — 1 object with
2 instances (`belt-contoured-toolpaths/control`, `belt-placement/across`,
`belt-placement/staggered`), 2 objects (`belt-placement/by-object`,
`crosshatch-ordering/target`, `crosshatch-ordering/target-decim`) — run with
`--arrange 1` in both lanes against live Native, ordered archive-member
compare, plus the plain control, the multi-part
`auto-brim-exact-group-assignment/overlap-auto` input, and translated
multi-object `tests/parity/arachne/default-prisms.3mf` under `--arrange 1`.

## Source offsets for multi-part objects on the plain unsliced route

Upstream, loading a saved volume centres its mesh and records the shift in
`source.mesh_offset` (`ModelVolume::center_geometry_after_creation`,
`src/libslic3r/Model.cpp:2793-2808`, reached from the 3MF importer via
`object.add_volume(...)` at `src/libslic3r/Format/bbs_3mf.cpp:5346`); saved
`source_offset_*` metadata then overwrites it where present
(`bbs_3mf.cpp:5446-5451`). The writer emits `source.mesh_offset` whenever the
volume has source provenance (`bbs_3mf.cpp:8384-8386`). Ares already mirrors
this precedence (centring shift seeded first, loaded provenance overwriting
in `saved_part.rs`), but its seeding decision
(`project/export/source_offsets.rs::seeds`) returns no seeds for a
multi-volume object on the unsliced route, so second and later parts write
`source_offset_*` as `0` where Native writes the centring shift (e.g.
`overlap-auto` part 2: Native `(5,5,1)`, Ares `(0,0,0)`; the input carries no
source metadata for that part).

Drop the unsliced multi-volume early return so the existing fresh-split
seeding rule (`bbs_3mf.cpp:5346-5374`: shared-mesh volumes do not seed) also
runs on the unsliced route. Single-volume and sliced behaviour are unchanged.
Multi-object projects keep their current seeding (seeds are single-object
only) — a separate gap.

Witnesses: six single-object multi-part inputs from the tracked corpus
(`auto-brim-exact-group-assignment/overlap-auto`,
`seam-paint-volumes/k1-stack-plain`, `mk4-stack-plain`, `x1c-stack-plain`,
`k1-stack-painted`, and `x1c-stack-painted` in the same directory), plain
`--export-3mf` in both lanes against live Native, ordered archive-member
compare. (Two further candidates were excluded: they differ from Native in
`retract_when_changing_layer` serialization, an unrelated plain-route gap.)

## Per-part source provenance for duplicate part ids

Upstream applies each volume's saved metadata positionally: the importer
assigns `source_*` fields from that volume's own metadata block
(`src/libslic3r/Format/bbs_3mf.cpp:5428-5455`), and the writer emits each
volume's own source block in volume order (`bbs_3mf.cpp:8376-8387`), even
when two parts of one object carry the same local part `id` (as in
`shared-mesh-centering/local-id-bfs`, whose two parts are both id `1` with
different `source_file` values). Ares's saved-part writer instead looks the
part settings up by volume id (`project/export/geometry/saved_part.rs`),
so the second duplicate-id part inherits the first part's provenance
(`source_file` written as `current-box` instead of `owner-box`).

Match part settings by occurrence among equal ids (the n-th volume with a
given id takes the n-th settings part with that id), preserving the
positional pairing the importer used. Corpus scan: three inputs carry
duplicate part ids with differing `source_file` (`local-id-bfs`,
`nested-bfs`, `same-path-repeat`). The plain route exports all three:
unreachable split members are dropped and each object's component model
files are resolved transitively, so the additional-members check no longer
refuses the latter two. `local-id-bfs` and `same-path-repeat` on the plain
route are the witnesses. `nested-bfs` matches Native on the plain route
without the occurrence lookup, so it is a control, not a witness.

## Multi-plate saved projects with `--orient 1`

Upstream's orient request marks every object of every loaded model
(`OrcaSlicer.cpp:4973-5001`), and the orient loop runs over every flagged
object (`OrcaSlicer.cpp:5270-5288`) before plate-specific processing. Each
object's mesh, rotation, recentring and bed shift depend only on that object's
volumes and instances (`Model.cpp:1675-1701`, `:1896-1921`, `:1967-1979`);
plate membership is not consulted. The saved export still stores every loaded
plate after orientation: the CLI builds `plate_data_list` from all plates
(`OrcaSlicer.cpp:7344-7345`), `export_project` passes it to the exporter
(`OrcaSlicer.cpp:8377-8405`), and the exporter writes each plate's metadata
and assigned instances (`bbs_3mf.cpp:8433-8449`, `:8575-8611`).

Drop the one-plate condition from saved-project orient admission while keeping
the other shape requirements (nonempty objects, each with at least one
instance, and one filament). The unsliced route already admits orientation
through `orient::apply` (`project/export/saved_presets.rs:129`), and the object
loop in `apply_cli_orientation` (`plater/auto_orient/project.rs:49-62`) does not
depend on plates. The saved writer emits every plate through `saved_plates`
(`project/export/saved_presets/plates.rs:40-72`) and geometric assignment
(`:106-132`). Multi-filament projects keep the named
`unsupported 3MF export option --orient` refusal.

Witnesses: Native-resaved inputs from the eleven tracked clean multi-plate
projects (`tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf`,
`tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf`,
`auto-brim-on-first-plate.3mf`, `auto-brim-on-second-plate.3mf` in the same
directory, `tests/parity/custom-gcode-overview/two-plates.3mf`,
`tests/parity/object-layer-profiles/selected-plate-absent.3mf`,
`selected-plate.3mf` in the same directory,
`tests/parity/planar-cut/align-cross-plate-two-objects.3mf`,
`distribute-three-objects-two-plates.3mf` in the same directory,
`tests/parity/shared-mesh-centering/default-scope.3mf`, and
`plate-local.3mf` in the same directory). Each input is first resaved by
Native with `--arrange 0 --export-3mf resaved.3mf saved.3mf`, then exported
with `--orient 1 --export-3mf export.3mf resaved.3mf` in both lanes against
live Native with ordered archive-member compare. Two inherited-settings rows
(`tests/parity/validation/cli-exit/empty-plate.3mf`,
`tests/parity/validation/print-bed-two-plates-min.3mf`) differ on plain
`Metadata/project_settings.config` and are not asserted.
`tests/parity/validation/print-bed-two-plates.3mf` remains refused on the
filament condition.

## Multi-part and non-normal saved projects with `--orient 1`

Upstream's orient loop runs per model object without inspecting volume count or
type (`OrcaSlicer.cpp:4973-5001`, `:5270-5288`). Scoring builds
`ModelObject::mesh()` from `raw_mesh()`, which merges only `is_model_part()`
volumes (`Model.cpp:1675-1701`); rotation turns every volume
(`Model.cpp:1967-1976`) and recentres on the raw model-part bounds
(`Model.cpp:1883-1894`); `ensure_on_bed` shifts instances by the model-part
minimum Z (`Model.cpp:1896-1921`). Ares already mirrors the scoring filter
(`plater/auto_orient/project.rs:65-105`) and bed drop
(`project/domain/auto_orient.rs:7-38`); its saved writer emits every volume's
subtype, provenance and component/source matrices
(`project/export/geometry/saved_part.rs`).

Drop the single-normal-part conjunct from `orient_supported`, retaining
nonempty objects, each with at least one instance, and one filament. The saved
writer's own refusal still runs after orientation for missing plates, objects,
instances or volumes. This admits additional model parts and modifier,
negative, support-blocker and support-enforcer volumes; `--arrange` admission is
unchanged.

Native computes geometric plate membership when loading the 3MF
(`OrcaSlicer.cpp:4699-4701`, `PartPlate.cpp:8537`, `:8690` via
`reload_all_objects`, `:7490-7544`, `instance_convex_hull_bounding_box`,
`Model.cpp:1803-1813`, and `intersect_instance`, `PartPlate.cpp:4619-4638`) and
the orient loop never rebuilds it. Ares recomputed membership in `saved_plates`
after orientation (`saved_presets/plates.rs:40-72`, `:106-132`), dropping
instances moved off the plate (missing `<model_instance>` records in
`Metadata/model_settings.config`). Snapshot the pre-orient plate records in
`orient::apply` and pass them to the saved writer when orientation runs without
arrangement; arranged exports still recompute membership from the arranged
geometry. On the 302-row modelpart set, relaxing admission gives 158
admitted inputs: 39 exact matches, 58 inherited plain-settings differences, and
61 specific differences. The 49 specific membership rows are fixed by the
snapshot; the remaining 12 are symmetric tie cases below.

Witnesses: Native-resaved inputs from the 39 clean rows (including multi-part
`painted-fuzzy/stock-fuzzy-painted-two-model-parts`, modifier
`...painted-modifier-fuzzy-settings`, negative `...negative-volume`, support
`...support-volume-blocker`/`...enforcer`, `saved-nonordinary-volumes/mixed`,
`shared-mesh-centering/local-id-bfs`, `zaa-modifier-ironing-admission/mixed`,
and multi-instance/multi-part rows) and specific membership rows such as
`bbl-eager-enforce/all-surfaces`, `modifier-bottom-shell/classic-one`,
`negative-volume-seam-occlusion/negative-target`, `fan-layer-tag/control`,
`ironing-equivalent-span/equal-angle-target`, and
`object-layer-ranges/modifier-range`. Each is resaved by Native with
`--arrange 0 --export-3mf resaved.3mf saved.3mf`, then exported with
`--orient 1 --export-3mf export.3mf resaved.3mf` in both lanes; membership
witnesses compare all members except inherited `Metadata/project_settings.config`.
The 58 inherited-settings rows (including `adaptive-octree-spacing/*`,
`seam-paint-volumes/*`, `belt-placement/ir3-v2-*`) are not asserted on plain
settings. The 144 remaining refused rows require multiple filaments and keep
the named refusal.

Twelve specific rows differ only from symmetric orientation ties, not transform
application: three under `auto-brim-exact-group-assignment`
(`overlap-auto`, `separated-auto`, `separated-none`),
`coints-comma-regression/seam-variant`, two under
`front-edge-numeric-cursor`, and six under `spiral-lift-printable-area`.
Native's own candidate scan reports equal costs for the +/-Y directions and
chooses one sign while Ares deterministically chooses the other. Per
`docs/architecture/ard-auto-orientation-determinism.md`, symmetric or tied
meshes verify only Ares reproducibility and worker-count invariance; no test
asserts equality or inequality against Native, and selection order is not tuned
to standard-library container iteration.
