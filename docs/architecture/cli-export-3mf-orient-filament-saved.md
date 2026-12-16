# Unsliced 3MF export `--orient 1`: filament admission, previews and precision

## Multi-filament saved projects with `--orient 1`

Upstream's orient loop calls `orientation::orient` per flagged object without
consulting filament count (`OrcaSlicer.cpp:4973-5001`, `:5271-5285`), and sets
`oriented_or_arranged` when any object is oriented (`:5268-5280`). Drop the
`one_filament` conjunct from `saved_presets` `orient_supported` while retaining
nonempty objects and at least one instance per object; `arrange_supported` and
the saved writer's own empty-plate/object/instance/volume refusals are
unchanged. On the relaxed-admission census, the 579 filament-set inputs classify as
134 exact, 361 inherited plain-`project_settings.config` differences, 78
specific, and six writer errors (`expected saved part settings`; TODO168
coverage FIXME rows remain untouched). The 78 specific rows are: 61 saved
preview/metadata rows (`filament-group-flush-geometry`, `per-head-retraction`,
`validation/print-bed-two-plates`, etc.), one saved-part matrix precision row
(`cli-saved-unsliced-overrides/saved.3mf`), one first-instance bed drop row
(`saved-multipart-affine-instances/scaled-duplicate.3mf`), 14 symmetric
orientation ties, and one `assemble_item` nondeterminism row
(`h2c-static-flush-mixed-slot/control.3mf`). The inherited settings differences
(including `filament_retract_length_nc`, `filament_retract_after_wipe`,
`filament_retract_length_toolchange`,
`filament_retract_restart_extra_toolchange`,
`filament_long_retractions_when_cut` and absent
`compatible_process_expression_group`/`compatible_printers` keys) are not
asserted; comparisons filter `Metadata/project_settings.config`. The 61
preview/metadata rows follow the shared route-neutral preview and auxiliary
policy already present on this branch
(`docs/architecture/unsliced-saved-preview-aux-policy.md`); multi-filament
admission must preserve that behavior and the preview witnesses below verify
the orient member set.

Witnesses: tracked inputs with multiple filaments, including
`painted-fuzzy/stock-fuzzy-painted-prime-tower-two-filaments.3mf`,
`saved-nonordinary-volumes/modifier.3mf`,
`saved-multipart-affine-instances/rotated-duplicate.3mf`,
`print-order-as-obj-list/three-instance-default.3mf`,
`bbl-type1-tower/support-caps-change-filament-extruder.3mf`,
`bed-type-selection/textured-pei.3mf`,
`sequential-first-layer-nozzle-temperature/second-tool.3mf`, and
`validation/allow-mix-temp/mixed.3mf` are resaved by Native
(`--arrange 0 --export-3mf resaved.3mf saved.3mf`) and exported with
`--orient 1 --export-3mf export.3mf resaved.3mf` in both lanes; ordered
archive-member compare covers all members for these exact rows.

The six writer-error rows keep their current `expected saved part settings`
result under TODO168; they are not asserted or normalized here.

## Saved orient preview and metadata filtering

For `--orient 1` on this route, Native sets `oriented_or_arranged` true
(`OrcaSlicer.cpp:5268-5288`). At the headless thumbnail stage it copies a
loaded primary preview path only when `oriented_or_arranged` is false
(`OrcaSlicer.cpp:7430-7434`), while still copying the loaded no-light, top and
pick previews independently (`:7459-7462`, `:7480-7484`). `PartPlateList`
stores secondary thumbnail data without primary thumbnails
(`PartPlate.cpp:8422-8449`); the writer emits each plate's secondary preview
files while omitting primary/small members, and omits the `thumbnail_file`
field while retaining `thumbnail_no_light_file`, `top_file` and `pick_file`
(`bbs_3mf.cpp:6530-6625`, `:8542-8563`, `:6864-6893`, `:7045-7118`).

Thus, when orientation runs without arrangement, the shared saved preview and
auxiliary policy keeps the three secondary preview members
(`plate_no_light_N.png`, `top_N.png`, `pick_N.png`) and their metadata fields,
and omits `plate_N.png`, `plate_N_small.png`, the `thumbnail_file` field and
cover-thumbnail root relationships (rel ids 2, 4 and 5). That route-neutral
policy (`PreviewPolicy::unsliced`,
`docs/architecture/unsliced-saved-preview-aux-policy.md`) is already present
on this branch; this follow-on does not add or weaken a second policy.
Multi-filament admission must preserve it for multi-filament saved projects as
well as the single-filament control.

Witnesses: Native-resaved
`seam-position-random/x1c-seam-position-random.3mf`,
`per-head-retraction-column/x2d_pla_variant_order_stream.3mf` and
`validation/print-bed-two-plates.3mf`, exported with `--orient 1` in both lanes
and compared with `Metadata/project_settings.config` excluded. The first is a
single-filament control; the other two have multiple filaments. The 61 census
rows (60 single-primary preview rows plus the two-plate row) share this
metadata diff and are handled by the shared policy; these witnesses verify
multi-filament admission preserves it. Multi-object preview rows whose Native
output also reorders saved `assemble_item` entries are not ordered-archive
witnesses here (see the final section).

## Saved part matrix composition and first-instance bed drop

The saved writer composes a volume's part matrix as
`volume->get_matrix() * volume->source.transform.get_matrix()`
(`bbs_3mf.cpp:8362-8364`), an Eigen affine `Transform` product whose grouping
is `Transform.h:1428-1445`: rows 0-1 associate left (`((a + b) + c)`), row 2
associates right (`a + (b + c)`), and the linear-times-translation product is
added to the left translation last. Ares `Transform3d::then` summed linearly in
all rows, giving a 1-ULP difference in the row-2 translation for
`tests/parity/cli-saved-unsliced-overrides/saved.3mf` (Native
`-12.819086196783953`, old Ares `-12.819086196783955`). Mirror the Eigen
grouping in `Transform3d::then`; the row grouping is selected by row index.

`ModelObject::min_z` delegates to `update_min_max_z`, which uses only
`instances.front()` (`Model.cpp:1644-1671`) and computes each model-part
volume's transformed Z from that instance's matrix; `ensure_on_bed` then adds
`-min_z` to every instance (`Model.cpp:1896-1921`). Ares previously folded the
minimum over every instance, shifting `saved-multipart-affine-instances/`
`scaled-duplicate.3mf` to the wrong bed Z (Native 5, old Ares 7.5). Restrict
the `project/domain/auto_orient.rs` minimum to the first instance while leaving
the object-wide translation of all instances unchanged.

Witnesses: Native-resaved `cli-saved-unsliced-overrides/saved.3mf` (ordered
archive compare excluding inherited `Metadata/project_settings.config`) and
`saved-multipart-affine-instances/scaled-duplicate.3mf` (full ordered archive
compare), exported with `--orient 1` in both lanes.

## Deterministic exclusions for this set

The 14 symmetric orientation ties are excluded under
`docs/architecture/ard-auto-orientation-determinism.md`; no test asserts their
equality or inequality against Native. They are four `auto-brim-object-adhesion`
rows (`auto_brim-petg.3mf`, `auto_brim-pla.3mf`, `no_brim-petg.3mf`,
`no_brim-pla.3mf`), four `skirt-minlength-multitool` rows (`tools1-minimum0`,
`tools1-minimum10`, `tools2-minimum0`, `tools2-minimum10`), three
`type1-nozzle-depth-spacing` rows (`h2c-rectangle-40`, `h2c-rectangle-80`,
`h2c-zero-ramming-80`), one
`load-filament-variant-normalize/absent-variant-keys.3mf`, and two
`mixed-filament-runtime` rows (`multi-gap-control`, `multi-owned-gap`). The
`h2c-static-flush-mixed-slot/control.3mf` row and multi-object preview rows
such as
`filament-group-flush-geometry/x2d_pla_auto_map_first_head_area_excludes_left_object.3mf`
differ in saved `assemble_item` ordering, a pending user decision; they
receive no normalizer and no assertion here.
