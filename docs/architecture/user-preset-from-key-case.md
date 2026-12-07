# User preset `from` key source classification

## Exit-code diagnosis

The mixed-case user witness's observed shell exit **251 is not a panic or
abort**. On Linux it is the unsigned process-exit representation of Ares's
internal `-5` `CLI_CONFIG_FILE_ERROR`: `crates/ares-cli/src/failure.rs:45–58`
constructs `config_file_error` with `-5`, and
`crates/ares-cli/src/slice_plates.rs:355–375` maps non-`SliceError` failures
from preset-source loading to that constructor. The failure is flushed with
`std::process::exit(self.return_code)` at
`crates/ares-cli/src/failure/report.rs:329–335`; `-5 mod 256 = 251`.
This is a mapped input/admission error before slicing, not an uncaught Rust
panic. The mixed user case has no G-code output because source loading fails
before plate selection.

## Upstream behavior and Rust boundary

For `--load-settings`, Native loads the explicit file through
`OrcaSlicer/src/OrcaSlicer.cpp:2161–2241`. The public JSON loader fills the
metadata map with the case-insensitive `from` branch in
`OrcaSlicer/src/libslic3r/Config.cpp:965–966`; Native therefore classifies
`FrOm=user` as user and resolves the inherited file through the CLI user
bundle. The resolver selection and loaded-process handling are in
`OrcaSlicer.cpp:2125–2157` and `:2217–2241`.

The Ares user-source boundary is
`crates/ares-cli/src/preset_sources.rs:157–162`, where `load` calls
`preset_inheritance_source` before loading the user datadir. That parser is
`crates/ares-core/src/profiles/catalog/document.rs:172–198`; its temporary
header binds exact lowercase `inherits` and `from` fields. A user child with
lowercase `inherits` but `FrOm=user` is consequently not classified as a
user source. `sources_for_slice` converts that loading failure through
`slice_plates.rs:355–375` to the mapped `-5`/251 error above.

The production seam is user-source metadata classification, not vendor
subfile decoding. Fold one ASCII-case variant of `from` into the existing
source-classification header before matching `user`/`system`; keep exact
lowercase collision precedence, values, and the vendor route unchanged. The
vendor `FrOm=system` probe is a recorded NO GAP control. Mixed-case `from`
collisions, other dispatch-loop keys (`version`, `name`, `type`,
`setting_id`, `filament_id`, `description`, and `renamed_from`), direct CLI
metadata parsing beyond this source-classification header, and user-preset
`include` are deferred.

## Verification

Use the staged user `process/base/root.json` and explicit user process child
with the same machine, filament, and placed cube in both public CLIs. Keep
lowercase `inherits=root`; vary only the source marker between `from=user` and
`FrOm=user`.

Run Native first in official and seeded lanes on CPUs 12–15. The lowercase
control must return 0 and match whole normalized G-code, including the
inherited bookkeeping header. The witness must return 0 in Native and retain
the same output. On base
`64ff0907524a2ec79952939ae60f65c0583fd082`, Ares returns mapped exit 251
(internal `CLI_CONFIG_FILE_ERROR=-5`) before output. After the fix, the
witness must match Native and the lowercase control in both lanes.
