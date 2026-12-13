# Stock GUI painted fuzzy-skin public RED

Upstream8500fcdccaa10b5099ac20d252af3a7c560046f1; SPEC:
`docs/architecture/painted-fuzzy-skin-spec.md` (includes failure inventory).
Owners: bbs_3mf canonical carrier → PrintApply actual regions → fuzzy wrapper of
segmentation_by_painting → PrintObjectSlice apply → classic FuzzySkin masked apply.

Both fixed projects retain legacy-brim-ears/outer-only-legacy-disabled.3mf's stock cube geometry:
8vertices/12triangles, model/instances/preset container unchanged. Only original
project setting Disabled_fuzzy→None is changed in both inputs. The target also
annotates original triangles10/11 (local+X complete vertical face) with canonical
unprefixed paint_fuzzy_skin="4" (unsplit state1). This is source-constructible GUI
serializer-equivalent painting, NOT an actual interactive GUI-save claim.

GLGizmoFuzzySkin.cpp326–354 enables painting via None;367–410 stores/restores
fuzzy_skin_facets. TriangleSelector.cpp1692–1752, Model.cpp3545–3595 and
bbs_3mf.cpp330/7339–7346 own the encoding. Do not conflate painting with global
All or Disabled_fuzzy. No geometry/Native output constants or generated G-code
fixtures. Exact input identities, source and effective settings are in manifest.

Retained stock classic/Ripple/displacement: thickness0.2, point distance0.3,
15ripples,50%offset, spacing1; no first-layer fuzzy, support, tower or beam;
stock EFC0.1. Source Ripple branch is deterministic, no stochastic waiver.

The two additional projects (`stock-fuzzy-painted-face-ripple-extrusion`,
`stock-fuzzy-painted-face-ripple-combined`) are Native-round-tripped resaves
of the painted project with only `fuzzy_skin_mode` changed to `extrusion` /
`combined`. Mode has no effect on Ripple motion (loop and junction Ripple
branches return before the mode switch); these cases pin that admission and
full ordered output.

The six `stock-fuzzy-painted-face-noise-*` projects are Native-round-tripped
resaves of the painted project with only `fuzzy_skin_noise_type` changed
(`classic`, `perlin`, `billow`, `ridgedmulti`, `voronoi`, plus a
classic-noise `extrusion`-mode witness). Point placement for these noises
draws from the thread-local stream in the upstream source, so official
repeats differ; these cases are seeded-lane byte witnesses only (seeded
oracle as authority, excluded from the official profile), using the same
recorded boundary as the global fuzzy cases.

The six `stock-fuzzy-painted-face-arachne-noise-*` projects are
Native-round-tripped resaves of the same painted project with
`wall_generator=arachne` in addition (`classic`, `perlin`, `billow`,
`ridgedmulti`, `voronoi` in displacement mode, plus a classic-noise
`extrusion`-mode witness). On the junction path the point-placement
draws and, for classic noise, the uniform value draw from the same
thread-local stream (`fuzzy_extrusion_line`); these cases are likewise
seeded-lane byte witnesses only.

The Native-only preflight test runs reference/replay for BOTH cases, checks all
listed Native settings, positive model wall XY+extrusion and active paint motion.
Monofilament need not emit T0; a local wall-motion diagnostic checks real relative
extrusion, without inventing tool commands or using the MMU activity parser.

Public control/target use shared native_stream_case/NativeCase: actual Native
double replay before real validated byte API and real CLI. Both MUST succeed,
match complete ordered same-input Native bytes (only established generator-line
allowance) and raw API==CLI. Rejection must fail the test, not expected-error PASS.
Artifacts retain raw inputs/Native/API/CLI outputs and comparison/Native replay
JSON; on API rejection the shared seam still runs CLI and records its status.
Target comparison.json may lack case because the success assertion stops earlier:
bind its identity via the already-written native-replay.json and frozen input SHA.

Qualification must run the Native-only preflight in both official/seeded modes
before ANY public test calls. Replays/control/resource failures STOP/non-gate;
no normalization expansion or retries.

Tests register under painted_cases::painted_fuzzy (and painted_cases::painted_fuzzy_plate
for the plate-cardinality cases, painted_cases::painted_fuzzy_composition for the
volume/custom-code/raft/XY cases), via a grouping submodule.
Existing test paths remain unchanged; root registry397LOC, no squeezed blank lines.
Five Arachne cases (all Ripple, Native-resaved, same stock geometry except
thinwall) extend CASES: painted cube in displacement/extrusion/combined,
painted cube with spiral_mode=1 (upstream spiral dispatch falls back to the
classic generator), and a 0.9 mm thin fin (stock cube y vertices scaled to
+-0.45, +Y long-face triangles 6/7 painted instead of 10/11) whose Arachne
walls are open extrusions. The thinwall Native preflight additionally
asserts, from the Native G-code itself, non-closed outer/inner wall blocks
above the first layer carrying Ripple-subdivided points (the bare open
junction path has only a handful of points), proving painted fuzzification
acted on the open path. All other clauses of the frozen domain are retained.

The diagonal-prism cases paint triangles 5 and 11 of a prism mesh: the
painted boundary crosses two adjacent vertical walls diagonally, so the
classic masked Ripple segments have a moving endpoint at every layer.
Both inputs are single-volume, single-filament (every per-filament list
trimmed to one entry) and Native-resaved; they use the same retained
classic/Ripple/displacement settings as the cube pair above. See
`docs/architecture/painted-fuzzy-ripple-anchor-spec.md`.

Three plate-cardinality cases (all Ripple, classic, displacement,
Native-resaved, project settings unchanged from the painted stock
except where noted) extend the painted cases: two cube objects on one
plate with only the first painted; two painted cube objects where the
second carries per-object fuzzy thickness 0.35 and point distance 0.45
overrides against the project 0.2 / 0.3, so registration produces
distinct fuzzy configurations per object; and the painted cube placed
as two instances. All other clauses of the bounded domain are retained.

Eight composition cases (all Ripple, classic, displacement,
Native-resaved) extend the painted cases: a holed annulus block with
the outer and inner +X faces painted and zero compensation (control);
two model parts on one object, both painted; a modifier volume
overlapping the painted face carrying fuzzy thickness 0.35 and point
distance 0.45 overrides; a negative volume carving the same object; a
per-plate PausePrint custom G-code at z=5 (the Native output carries
the pause tag and machine pause code); a two-layer raft with support
off; xy contour compensation 0.15 on the painted cube; and xy hole
compensation 0.15 on the holed block. All other clauses of the bounded
domain are retained.

The five multifilament projects are Native-round-tripped resaves (classic
Ripple displacement, a single volume per object, support/raft/XY off) extending the
admitted domain: a prism with two distinct filament diameters; the stock
painted cube plus a second cube object on extruder 2 with the prime tower
on; a prism with MMU-painted facets plus fuzzy paint; the same prism with
the interlocking beam on; and the same prism with two diameters, prime
tower and MMU facets together. Exact input identities, sources and
effective settings are in manifest. All other clauses (one volume per
object, no custom plate G-codes, no support/raft, zero XY) are retained.

