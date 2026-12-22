# Native wrapper pinning and conservative producer parallelism

OrcaSlicer v2.5.0-beta (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
`GCode::process_layers` builds a parallel pipeline
(`src/libslic3r/GCode/GCode.cpp:5241-5248`) whose generator filter calls
`resetPreviousPA` (`GCode.cpp:11484`) while `pa_processor_filter` calls
`AdaptivePAProcessor::process_layer` (`GCode.cpp:5210-5214`) on shared state
(`src/libslic3r/GCode/AdaptivePAProcessor.hpp:56,84`). The reference producer is
therefore defined only for a single permitted processor. Ares already
implements the deterministic one-processor result; the parity adapter must not
reuse a multi-processor Native output for that producer.

## Change

- `scripts/orca-parity.sh` requires `ORCA_REPLAY_CPU` to be numeric, rejecting
  missing or invalid values with exit 2 before library discovery or Native
  launch, and runs the Native child through `taskset -c "$ORCA_REPLAY_CPU"`
  before `setarch -R`. The outer library discovery and per-call AppDir
  isolation behavior stay intact.
- `scripts/ci/pin-runner.sh` exports `ORCA_REPLAY_CPU` for each test, so CI and
  local focused runs consistently select the same single CPU for the wrapper
  and its Native child.
- `cache_identity.rs` and the producer-identity cache context keep using the
  parent process `std::thread::available_parallelism()` for the `parallelism`
  component. They do not run `nproc` under `ORCA_REPLAY_CPU` and do not infer
  the child affinity.
- Processor identity numbers remain out of the cache key; producer schema and
  other components are unchanged.

## Why the key stays parent-based

`ORCA_REPLAY_CPU` is not proof that a launcher honors it. External launchers
supplied through `ARES_ORCA_BIN`, including separately built official runtime
launchers, may ignore the selector and execute Native with multiple CPUs.
Querying `taskset -c "$ORCA_REPLAY_CPU" nproc` would then record
`parallelism: 1` while Native actually ran with multiple CPUs, storing a racy
multi-CPU output under the single-CPU key and poisoning the canonical cache.

Keeping the parent `available_parallelism()` key is conservative: when the
wrapper pins a Native child while the parent has several CPUs, the stored key
overstates Native parallelism and can only cause a cache miss, never a wrong
hit. Under `scripts/ci/pin-runner.sh` the parent has one CPU and the wrapper
pins the Native child to one CPU, so both agree on `parallelism: 1`.

## Included and excluded

Included: repository official wrapper pinning, selector validation, and wrapper
tests.

Excluded: changes to `cache_identity.rs` or producer identity context, changing
the external official runtime launcher recipe, changing seeded launcher bytes,
selecting processor groups in `scripts/ci/pin-runner.sh`, or changing Native
binaries, resources, arguments or environment. External launchers cannot be
rewritten by repository code; pin-runner is mandatory for worker runs.

Because the repository wrapper bytes change, its launcher hash changes and
entries keyed by the previous wrapper hash are not claimed as hits. Entries
produced by the new wrapper use the same producer schema.

## Failure modes

- Missing or non-numeric `ORCA_REPLAY_CPU` in `scripts/orca-parity.sh` exits 2
  before library discovery or Native launch; missing `ORCA_APPDIR` still exits
  127 first.
- A launcher that ignores `ORCA_REPLAY_CPU` is not pinned by this wrapper and
  retains the conservative parent-based cache key; worker runs must go through
  `scripts/ci/pin-runner.sh`.
- Existing cache entries keyed by the old wrapper hash become misses after the
  wrapper byte change.

## Verification

Behavioral checks run the repository wrapper and the runner under a parent
restricted to two permitted processors while `ORCA_REPLAY_CPU` names one. The
fake Native child observes one available processor after the wrapper pin, while
the persisted producer component and identity context keep reporting the
parent's two processors. `wrapper_tests` and
`scripts/ci/check-orca-wrapper-isolation.sh` cover selector validation, exact
argument passthrough, wrapper isolation and `setarch` ordering.
