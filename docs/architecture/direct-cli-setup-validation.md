# Direct CLI setup validation

Base `e8145a92b7` and OrcaSlicer 2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`OrcaSlicer.cpp` runs `m_config.validate(true)` during setup (line 8230), prints the ordered diagnostics (line 8244), and returns `CLI_INVALID_PARAMS` from `CLI::run` (line 1329). `Utils.hpp:44` defines that status as `-2` (`254` on Unix). The check runs before loading the model or writing a result. `PrintConfig.cpp:10677` builds the full print config for validation. Its scalar enum checks start at line 12493 and its numeric bounds loop starts at line 12618.

The direct argv adapter in `crates/ares-cli/src/args/print_options.rs` will decode registered options and invoke the same `ConfigOverrides::validate_cli_config` and failure reporting as `slice --overrides`. The shared setup failure prints `Params in command line error:`, the existing ordered details, and `setup params error`, then exits `-2`. Use the existing core enum domain checks during CLI setup so a recognized but disallowed explicit enum value fails before loaded-config validation. The output directory remains empty for setup failures.

The slice covers registered print options. Unregistered direct scalar flags are a follow-up. Argv syntax errors retain their parser diagnostics. Loaded-config validation continues to use its distinct exit path. The nil travel feedrate case is tracked separately as S3.

## Parity witnesses

Run Native first with identical direct argv in official and seeded lanes. Assert the setup exit, complete stderr, and empty output inventory for float and integer vectors, a percent vector, a repeated nullable integer vector, and two simultaneous range failures supplied in reverse diagnostic order. Verify that the recognized `makerware` enum token fails during setup. At the base, the vectors exit `2` and the enum exits `-18` with `result.json`. Keep existing valid-vector and JSON override coverage as controls.
