# Belt multi-placement brim admission removal

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.

## Upstream boundary

- `Print.cpp:857-868` has no multi-placement belt brim refusal; a non-tilted
  belt simply generates no belt brim.
- `PrintObject.cpp:1369-1393` defines `PrintObject::has_belt_brim` and
  `belt_brim_filament`.
- `BeltBrim.cpp:391-448,507-595` clips every object's brim against all
  objects' layers and its own installed support fills and generates
  `OuterOnly`, `InnerOnly`, `OuterAndInner`, and `AutoBrim` uniformly across
  arbitrary placement and slot counts.
- `PrintApply.cpp:1956-1959` creates one belt `PrintObject` per printable
  instance, so each placement owns its own brim plan.

## Ares destination boundary

- `crates/ares-core/src/project_slice/belt/admission.rs`
- `crates/ares-core/src/project_slice/belt/brim/mod.rs`

## Included

- Remove the `multi_placement_brim` refusal and the `brim::admits_placements`
  predicate. Keep the shared `has_belt_brim`, `has_tilted_belt`, and
  `admits_support_brim` helpers used by the remaining support admission path.
- Convert the enforced-support brim refusal test to a Native comparison and
  add the `auto-brim-on-both-plates.3mf --arrange 1` slice-0, slice-1,
  slice-2, and `--repetitions 2` comparisons.

## Deferred

- No additional belt brim geometry changes; the existing `BeltBrim` generator
  remains the implementation boundary.
