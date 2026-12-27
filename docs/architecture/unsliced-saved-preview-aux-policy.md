# Saved preview and auxiliary members on unsliced 3MF export

## Native boundary

In OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), headless CLI export loads the
first saved 3MF with auxiliary data (`src/OrcaSlicer.cpp:1723-1758`) and
exports the loaded project through `CLI::export_project` and
`Slic3r::store_bbs_3mf` (`OrcaSlicer.cpp:8081,8377-8405`;
`src/libslic3r/Format/bbs_3mf.cpp:9723-9738`).

The unsliced writer emits a member set selected by the loaded state, not by
copying source members verbatim:

- When any object is oriented, `oriented_or_arranged` becomes true
  (`OrcaSlicer.cpp:5268-5288`). Arrangement also sets it
  (`OrcaSlicer.cpp:5343`) and clears the four loaded plate preview paths from
  `plate_data_src` (`:5346-5370`).
- The headless thumbnail stage only copies a loaded primary preview path when
  `oriented_or_arranged` is false (`OrcaSlicer.cpp:7430-7434`), while it still
  copies the loaded `no_light`, `top`, and `pick` paths independently of that
  flag (`:7459-7462,7480-7484`). Without an OpenGL context it cannot render
  replacements. `PartPlateList::store_to_3mf_structure` writes the secondary
  paths only from valid in-memory thumbnail data
  (`src/slic3r/GUI/PartPlate.cpp:8422-8485`).
- On a plain saved export the complete five-member preview group is written:
  primary, derived small companion, then no-light, top, and pick PNGs
  (`bbs_3mf.cpp:6530-6627,6959-7024`). On `--orient 1` the primary and small
  companion are absent and only the three secondary PNG members and their
  `model_settings.config` fields remain; on `--arrange 1` every plate preview
  member and all four preview fields are absent. The plate record's field
  order stays `thumbnail_file`, `thumbnail_no_light_file`, `top_file`,
  `pick_file` where present (`:8537-8563`).
- Root relationships are rebuilt from the writer state, never copied from the
  input (`bbs_3mf.cpp:7045-7118`; `_rels/.rels` at `:6864-6893`). A written
  plate preview contributes rel-2 thumbnail, rel-4 cover-middle, and rel-5
  cover-small targets. On the unsliced root branch
  (`export_plate_idx < 0`), when the input carries
  `Auxiliaries/.thumbnails/thumbnail_3mf.png`, the auxiliary walker records it
  as `data._3mf_thumbnail` (`:224-226,9136-9193`) and that path replaces the
  plate target for rel-2. A stored middle or small cover replaces the plate
  target of rel-4 or rel-5 when the loaded relationships name it, or name no
  such cover and the file has the default name (`:6337-6341,9179-9185`); the sliced selected-plate branch (`:7104-7118`) always writes the
  selected plate's cover targets. Loaded `Thumbnail_Middle` and
  `Thumbnail_Small` model metadata are
  preserved independently of whether those output members or relationships
  exist (`:1967-1970,6337-6341,7224-7314`).
- The auxiliary directory walker re-emits regular files under the
  `Auxiliaries/` tree for every export route, in breadth-first directory order
  with equal-depth sibling order supplied by the file system's directory
  iteration (`bbs_3mf.cpp:9136-9193`). The auxiliary block follows
  `Metadata/filament_sequence.json` and precedes `_rels/.rels`
  (`:6864-6893`). PNG auxiliary members use ZIP Store and other file-backed
  auxiliary members use Deflate (`:6912-6919`).

## Ares destination and scope

`project/export/saved_assets.rs` already validates and loads the recognized
saved preview and auxiliary assets for the sliced route, and
`docs/architecture/saved-archive-extra-members.md` records those admitted
kinds. Extend the shared loader's result and package writer with one
route-neutral policy consumed by every unsliced saved export:

- Plain unsliced export keeps the complete preview set and its cover
  relationships exactly as today.
- Orientation keeps only the three secondary preview members and their three
  `model_settings.config` fields. It drops the primary preview, derived small
  preview, `thumbnail_file` field, and plate cover relationships while keeping
  loaded root metadata unchanged.
- Arrangement drops every preview member, all four preview fields, and plate
  cover relationships. Orientation followed by arrangement uses the
  arrangement result.
- The unsliced admission rule lets recognized auxiliary directory members
  reach the shared loader instead of refusing them before path validation.
  The shared loader still validates the recognized auxiliary groups and
  records their source order; the package writer emits them in Native's
  position and compression method on plain, orient, and arrange routes.
  Unknown auxiliary paths continue to be refused by the shared loader.
- The package writer's root relationship builder gives an emitted
  `Auxiliaries/.thumbnails/thumbnail_3mf.png` the rel-2 thumbnail target on the
  unsliced root branch, a stored middle or small cover rel-4 or rel-5, and
  uses the plate targets for the rest only when a plate cover is written. Sliced selected-plate outputs always keep the
  selected plate's rel-2/rel-4/rel-5 targets.

Do not change orient or arrange admission shapes, the sliced route's selected
plate preview behavior, unknown-member refusal for non-auxiliary paths, or
other output members. Do not add a renderer or generate replacement previews.
Deferred: other partial or stale preview combinations, unrenderable preview
replacement, other auxiliary path or payload kinds, and multi-plate selected
preview rendering.

## Verification

Preview witnesses start from tracked single-filament project
`tests/parity/seam-position-random/x1c-seam-position-random.3mf`, resaved once
with live Native `--arrange 0 --export-3mf` so the input carries the complete
five-member Native preview set. Run `--orient 1 --export-3mf` and
`--arrange 1 --export-3mf` with both executables in both parity lanes and
compare ordered archive members and payloads through the existing export
harness normalization. Assert the Native witness itself has the expected
three-secondary orient set and empty arrange preview set so the comparison
cannot pass on two equally wrong outputs.

An auxiliary witness starts from the same Native-resaved project, inserts
`Auxiliaries/.thumbnails/thumbnail_3mf.png` and
`Auxiliaries/Model Pictures/picture.webp` with invented nonempty payloads,
round-trips that seed once more through live Native plain export, and uses the
resulting Native-resaved archive as the input to plain, `--orient 1`, and
`--arrange 1` comparisons in both lanes. Assert the Native outputs contain
both auxiliary members, the auxiliary cover relationship replaces plate rel-2,
and the route-specific preview behavior above. Keep the existing plain
preview witness and no-preview control in the paired regression cohort.
