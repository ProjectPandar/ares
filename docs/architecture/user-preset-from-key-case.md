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

Source classification uses the shared preset key selection for distinct
ASCII-case spellings of `from` when the explicit file has a nonempty
lowercase `inherits`. `Config.cpp:940–941,965–966` traverses parsed JSON
members in `std::map` order and `emplace` keeps the first canonical
insertion. The smallest spelling by raw UTF-8 bytes supplies the marker.
For example, `FrOm=user` wins over `from=system`.

The existing `user`, `User`, and `system` marker values apply to collisions
and to the canonical spelling. For a lone noncanonical spelling, this slice
retains the accepted user marker handling. The scope is the CLI source
classification header. Other dispatch-loop keys and repeated identical JSON
members are deferred.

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

On `df5b741f31`, add `from=system` to the `FrOm=user` witness and keep
`inherits=root`. Only the explicit process should require the user bundle.
Native resolves the file and produces G-code. Base Ares exits 251 with
`return_code=-5` and produces no G-code. After the change, compare the
collision and both single-key controls with Native on exit status, the
complete normalized report, and the entire normalized G-code in each lane.
