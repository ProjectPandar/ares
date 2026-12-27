# Belt purge prism in CLI arrangement

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `slic3r/GUI/Jobs/ArrangeJob.cpp:149-152` defines `is_belt_purge_prism()` from
  the object's `belt_purge_tower_object` setting.
- `slic3r/GUI/Jobs/ArrangeJob.cpp:363-364` (`prepare_all`) and
  `:560-561` (`prepare_partplate`) skip marked prism objects. Those two
  functions belong to the GUI job, including its
  `init_arrange_params` belt fields (`:989-1040`) and
  `prepare_belt_regions` reservations (`:176-235,332,413,598`).
- `OrcaSlicer.cpp:5688-5728` (global CLI arrange) and `:5814-5870`
  (saved-plate CLI arrange) build the selected set directly from the model
  instances. Neither path calls `is_belt_purge_prism()`, and the CLI arrange
  configuration leaves `ArrangeParams::is_belt` at its default false: CLI
  arrangement moves every printable instance, including an object marked
  `belt_purge_tower_object`, on the ordinary bed grid.
- `OrcaSlicer.cpp:5526-5537,6011-6012` apply the resulting placement to all
  instances. The lone prism fixture therefore moves from its saved build
  item transform when `--arrange=1` is passed.

## Ares destination boundary

- `crates/ares-core/src/plater/arrange_job/prepare.rs`
  (`prepare_all`, `prepare_partplate`)
- `crates/ares-core/src/plater/arrange_job.rs`
  (`arrange_job`, `ArrangeOrigin`)
- `crates/ares-core/src/plater/arrange_job/cli/saved_plate.rs`
  (`arrange_saved_plate`)

## Included behaviour

- The `is_belt_purge_prism` skip applies only to GUI arrangement
  (`ArrangeOrigin::Gui`); `prepare_all` and `prepare_partplate` receive that
  decision explicitly.
- CLI global arrangement (`prepare_all`) and CLI saved-plate arrangement
  (`prepare_partplate` called from `arrange_saved_plate`) include marked
  belt purge prism objects as ordinary printable instances, matching the
  upstream CLI loops.
- GUI arrangement keeps skipping marked prism objects, including the
  existing `skips_the_belt_purge_prism_when_arranging` session test.
- CLI arrangement still uses its existing non-belt arrange parameters and
  does not add GUI belt regions or the GUI purge-prism strip; those remain
  GUI-only as in upstream.

## Deferred

- No change to belt slicing, active belt purge planning, purge-prism mesh
  generation, GUI belt strips, or non-belt arrangement.
- No change to upstream CLI `--allow-rotations`, `--repetitions` or
  multi-input routing beyond including the prism in the normal selected set.

## Failure modes

- Applying the GUI prism skip to CLI arrangement leaves a lone prism at its
  saved build transform instead of arranging it, changing its machine
  position, layer count and `max_z_height`.
- Passing `--belt-purge-tower-object=1` as a CLI object option marks every
  object as a prism; the GUI skip then leaves the whole plate unarranged
  when it should be arranged normally.
- Removing the skip from GUI arrangement changes the existing GUI-only
  placement of a marked prism.
- Initializing GUI belt parameters or belt regions in the CLI job changes
  upstream CLI placement on all belt projects.
