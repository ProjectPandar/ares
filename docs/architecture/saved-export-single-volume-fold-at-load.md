# Saved export: single-volume offset fold happens at load only

## Decision

Remove the saved unsliced writer's second application of the
single-volume offset fold. Upstream folds once, in the importer; Ares
already ports that fold into its project loader. The writer copy can
never fire on loaded data, so removing it changes no output.

## Upstream boundary

Pinned Native OrcaSlicer is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `_BBS_3MF_Importer::_load_model_from_file`
  (`src/libslic3r/Format/bbs_3mf.cpp:1794-…`) folds once, at
  `:2337-2358`, after the objects and volumes exist. The fold applies to
  every object with exactly one volume:
  - it compares `(first_instance * volume).offset` with
    `first_instance.offset` using `isApprox` (`:2347`);
  - when they differ, every instance offset becomes
    `(instance * volume).offset` (`:2348-2353`) and the volume offset is
    zeroed (`:2354`).
- Every route that loads a 3MF passes through this importer: slicing,
  `--export-3mf` and `--export-stl`.
- `store_bbs_3mf` does not fold again. It writes the build items
  (`:7420-7426`) and the volume `matrix` metadata (`:8362-8375`) from the
  model as it stands.

## Ares boundary

- **The load-time fold.**
  `crates/ares-core/src/project/domain/volume_offsets.rs`
  (`normalize_volume_offsets`) ports `:2337-2358`, with the same `isApprox`
  test written in squared form. It runs in three places:
  - the project loader (`project/load.rs:250`);
  - the archive loader (`project/load/archive.rs:99`);
  - the geometry-only import (`project/domain/import_scope.rs:30`).

  The saved unsliced `--export-3mf` route loads through this loader
  (`profiles::project_for_3mf_export`).
- **The second copy.** The saved unsliced writer applies the fold again at
  write time:
  - `project/export/saved.rs`: `fold_volume`, plus the rewrite of
    `parts[0]`;
  - `project/export/saved/transform.rs`: `folded_volume_transform` and
    `folded_instance_transform`, with their offset helpers;
  - `project/export/saved/instances.rs`: the folded `effective` transform.

  It compares with exact `!=` rather than `isApprox`. It was added together
  with the unsliced affine single-volume admission
  (`unsliced-affine-single-volume-instances.md`). That admission (the
  `!sliced_route` arm of `supports_build_transform`) stays.

### Why the writer copy is unreachable

After load, every single-volume object either:

- has a zero volume offset, because the loader folded it; or
- has an offset within `isApprox` of the instance offset, because the
  loader skipped the fold.

Post-load CLI edits leave the volume offset at zero. `--scale` changes the
volume's linear part only, and rotate, orient and arrange move the
instance. The sliced route returns `None` before any comparison.

Two measurements on the base agree:

- **Corpus.** All 2169 tracked and generated `.3mf` inputs went through
  `load_project`. 2165 load (the other 4 are malformed-input fixtures).
  Their 2419 single-volume objects include none that meets the fold
  condition after load, under either the exact or the `isApprox` test.
- **Writer.** With logging added to the writer copy, 1251 official-lane
  parity tests ran over the saved, export, rotate and scale routes. The
  writer copy fired 0 times.

The `isApprox`-skip case is the one shape where the writer copy could
differ from upstream: it would fold where upstream does not. Removing it
removes that difference too.

## Included

- Delete the writer-side fold and its helpers.
- Saved instances are written from the loaded instance transform.
- Saved parts are written from the loaded volume transform.
- Rewrite the admission comment in `supports_build_transform` so that it
  cites the load-time fold.
- Correct the header citation of `volume_offsets.rs`, which still names
  the v2.4.2 lines `2187-2207`, to `2337-2358`.

## Deferred

- **The plain-3MF loaders.** They fold inside their own loaders, which is
  consistent with upstream folding at load:
  - `project/export/geometry/build_transform.rs` (`PlainBuildTransform::place`);
  - `project/export_stl/geometry.rs` (`plain`), with its
    `project/domain/stl_units.rs` helpers.

  Replacing them with the project loader would leave one loader, as
  upstream has. It does not preserve behaviour by construction: the
  admission sets differ, and so does the centering arithmetic. It needs
  its own premise and byte witnesses.
- **The `isApprox` skip in `PlainBuildTransform::place`.** That function
  folds unconditionally. Fixing it is not part of this slice.

## Witnesses

No new test. The slice deletes unreachable code. The witnesses are the
existing parity suites for the saved unsliced and sliced export routes, run
in both lanes on the base and on the change, with the same pass and fail
sets:

- `export_3mf::saved_*`, including `saved_affine_single_volume`,
  `saved_multivolume_affine`, `saved_orient` and `saved_arrange`;
- `export_3mf_sliced`;
- `option_coverage::single_volume_offset`;
- `plater_scale`.
