# Arranged export keeps every instance: unplaced items keep their transform

Upstream arrangement never drops an item from export. The nest result is
copied back onto every `ArrangePolygon`
(`Arrange.cpp:1329-1337` in v2.5.0); applying it goes through the setter
installed by `get_arrange_poly` (`ModelArrange.cpp:105-118`), which calls
`apply_arrange_result` only when the item `is_arranged()`
(`bed_idx != UNARRANGED`, `Arrange.hpp:112`). An item the nester could
not place therefore keeps its loaded instance transform, and
`export_models` writes every object regardless of placement outcome
(`OrcaSlicer.cpp:8332-8358`; `store_stl` cannot fail on mesh state,
`Format/STL.cpp:49-50`). Measured on the four census inputs: oversized
sparse-runtime (2000 mm after conversion) and float-volume (44000 mm)
export byte-identical arranged and `--arrange 0`; tiny-cube and tiny are
placed by Native in both lanes, with and without harness presets.

Ares' arranged STL export instead collects placements only from plate
membership (`arranged_instance_placements`) and refuses the whole run
when the count differs from the object count
(`project/export_stl.rs:176`). Two measured shapes reach that refusal:

- The item was arranged and applied (tiny-cube: nest translation
  (100,100) mm reaches the instance) but plate membership is lost in
  the post-arrange plate rebuild, so no placement is collected.
- The item was never packed (sparse-runtime, float-volume after
  x1000 conversion: too large for the bed at either profile) — the
  nester leaves it unarranged and Ares' finalize applies the
  virtual-bed move instead of upstream's keep-original-transform.

## Ares destination

In `arranged_instance_placements` (`project_slice/cli_stl.rs`), every
model instance yields a placement: plate members as today; instances
missing from all plates are appended with the transform upstream's
setter semantics leave behind — the post-arrange project transform when
the item was arranged and applied but lost membership, otherwise the
pre-arrange snapshot taken before `load_profile_slice` (the loaded
instance transform the setter no-op preserves). No transform is
invented: both values are the project's own instance matrices before
and after the existing arrange.

Deferred by name: nothing for these inputs. The CLI arrange must not
run the GUI job's `check_unprintable` classification (area/height,
`ArrangeJob.cpp:697-720`): upstream's CLI arrange
(`OrcaSlicer.cpp:5619` ff.) classifies by the printable flag only, so
oversized items stay selected, the nester leaves them unarranged
(`bed_idx == UNARRANGED`), `postprocess_arrange_polygon` returns
without a stride shift (`PartPlate.cpp:7923` ff.), and the setter
leaves their transform untouched. Genuine unprintable items keep the
upstream virtual-bed move (`OrcaSlicer.cpp:6075-6085`). The slice-route
arrange shares the CLI classification; the raw `--repair` domain is
untouched.
