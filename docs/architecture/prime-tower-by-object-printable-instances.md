# Prime tower normalization counts printable instances in by-object mode

## Source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`), upstream
`f207dfe7` (`Fix prime tower slicing failure in print by object mode with
multi-instances`):

- `PrintApply.cpp:1384,2264`: both `normalize_fdm_2` calls receive
  `num_object_instances()`, the sum of instances of all print objects
  (`Print.cpp:808-814`), instead of `objects().size()`.
- `GCode/WipeTowerEstimate.cpp:40-60`: `prime_tower_is_printed` takes the
  plate's effective `PrintSequence` and `num_instances`; by-object sequencing
  disables the tower when there is more than one printable instance.
- PartPlate's IDEX/IQEX placement check uses the plate's own sequence and
  printable instance count, and GUI object-list insertion registers every
  instance. Those are GUI-local consumers of the same rule; the core CLI
  slice has no PartPlate placement check and keeps all instances registered.

## Rust boundary

- `crates/ares-core/src/project/effective_config/grouping.rs`: expose the
  total printable instance count (`sum(instance_indices.len())` over grouped
  print objects), distinct from `effective_print_object_count`.
- `crates/ares-core/src/project/effective_config/phases.rs`: pass that
  instance count to `normalize_fdm_2` in both the first-late and post-region
  passes, replacing the print-object count. A by-object plate with one
  multicolor object and two printable copies therefore clears
  `enable_prime_tower` exactly like `Print::apply`, while a single copy keeps
  it. One object with two instances still yields one grouped print object;
  two objects with one instance each still yield two printable instances.

## Verification

`crates/ares-cli/tests/orca_parity/print_validation/prime_tower_by_object_instances.rs`
uses a project with one two-filament object printed twice by object: v2.5.0
prints a prime tower, v2.5.5 clears the tower and slices without
`;TYPE:Prime tower`; the test compares the complete result and G-code with
official v2.5.5. A control keeps one printable copy and compares the same
way.
