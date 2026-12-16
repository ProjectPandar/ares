# Validation error logs for saved projects

## Upstream behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `Print::validate` returns a typed message. `src/libslic3r/Print.cpp:2226–2275,2702–2716,2784–2806` covers incompatible nozzle temperatures, sequential and layered collisions, invalid line width and bed incompatibility.

`src/OrcaSlicer.cpp:7007–7045` handles a nonempty error before slicing. A layer height over the limit with `--no-check` produces a warning and continues. For a refusal, the CLI logs `got error when validate: ` followed by `err.string` at error severity, writes the same message without the prefix to stderr, then records the one-based plate and exits. Each write adds a line feed even when the message already ends in one. The report can use a different description. Generic validation maps to −51, bed incompatibility to −61, incompatible temperatures to −62, sequential collisions to −63 and layered collisions to −64.

`src/libslic3r/PrintConfig.cpp:13160–13171`, `src/OrcaSlicer.cpp:1524–1538` and `src/libslic3r/utils.cpp:160–200` define the destination and verbosity. The default level admits errors. The file is `00000.log` in the working directory unless redirected with `--logfile`. Earlier vendor diagnostics stay in order. At `--debug 0` the refusal creates no log.

## Rust boundary

Use the invocation's existing `DiagnosticLog::error` in `crates/ares-cli/src/diagnostics.rs::project_slice_error`. Pass the original `message` for `SliceError::Validate` (including the bed case), `FilamentsDifferentTemperature`, `SequentialPrintCollision` and `LayeredPrintCollision`. Both `failure/slicing.rs::selected_failure` and the all-plates loop in `slice_plates.rs` have the typed error before conversion to a CLI failure. The sink supplies the final line feed.

Preserve template and volume diagnostics, warning behavior, exit status, stderr and the report. Changes to validator wording, collision geometry, triangle limits, `--no-check` report detail and raw-input handling are outside this scope.

## Verification

Have Native resave tracked 3MF projects and give both CLIs the same saved bytes. Exercise `--slice 1` and `--slice 0` for all five exit families in the Official and Seeded lanes. Compare the entire log byte for byte, including trailing line feeds and earlier vendor records. Check an explicit nested logfile and suppression at level zero. Compare exit status, stdout, stderr, the working-directory inventory and the Linux report with only elapsed times normalized. A refusal publishes no G-code.
