# Filename `scale` placeholder formatting

## Upstream contract

`PrintBase::update_object_placeholders` (`src/libslic3r/PrintBase.cpp:37-77`)
builds one `scale` entry per object that has a printable instance, taking
the last printable `ModelInstance` in iteration order (`PrintBase.cpp:45-62`).
For that instance it reads the absolute axis scales from
`Transformation::get_scaling_factor` (`src/libslic3r/Geometry.cpp:513-517`),
multiplies each by 100, converts each double with
`boost::lexical_cast<std::string>(double)`, and joins the axes as
`x:<x>% y:<y>% z:<z>%` (`PrintBase.cpp:57-59`). The resulting strings are
stored in the `ConfigOptionStrings` value `scale` (`PrintBase.cpp:68`).

`boost::lexical_cast<std::string>(double)` produces the C++ defaultfloat
representation at `max_digits10` precision, i.e. 17 significant digits with
`%g` notation thresholds and without insignificant trailing zeros. It is not
the shortest round-trip decimal that Rust `f64` `Display` emits. For an
instance scale of 0.55, `0.55 * 100` is the double whose shortest form is
`55.00000000000001`, while the upstream lexical conversion writes
`55.000000000000007`. A 1.1 instance scale multiplies to
`110.00000000000001`, whose shortest form already has 17 significant digits,
so it is not a distinguishing witness for this conversion.

`scale` is a vector-valued placeholder (`ConfigOptionStrings`). A scalar
`{scale}` reference is rejected by the upstream placeholder parser
(`src/libslic3r/PlaceholderParser.cpp`) with the vector-versus-scalar type
error; filename templates must index an element such as `{scale[0]}`.
Scalar `{scale}` parsing is therefore outside this formatting fix.

Other placeholders in the filename overlay do not use this double conversion.
`PrintBase::output_filename` (`PrintBase.cpp:81-104`) adds the string
`version` (`PrintBase.cpp:86`), timestamp and user strings or integers
(`PrintBase.cpp:87-88`, `PlaceholderParser.cpp:120-149`), and the object
placeholders (`PrintBase.cpp:89`). `Print::output_filename`
(`src/libslic3r/Print.cpp:5651-5681`) adds integer counts, plate and model
strings, and formatted `plate_number`. Print-statistics values are literal
`{key}` strings before G-code finalization
(`PrintStatistics::placeholders`, `Print.cpp:5848-5857`). Once numbers are
available (`PrintStatistics::config`, `Print.cpp:5825-5845`), the double
options are rendered by `PlaceholderParser`'s default `std::ostringstream`
at precision 6 (`PlaceholderParser.cpp:358-385`), which is mirrored by the
existing Ares precision-6 `ostream` path, not by this filename conversion.
The exhaustive `boost::lexical_cast<std::string>` search in
`src/libslic3r` finds `PrintBase.cpp:57-59` as the only placeholder double
conversion; the remaining uses are integer mesh or process IDs.

## Rust destination

`crates/ares-core/src/project_slice/gcode_emit/filename.rs:62-84` already
mirrors the printable-instance selection, `get_scaling_factor` port, and
`* 100` axis scaling (`filename.rs:78-79`). At `filename.rs:80` it formats
the result with Rust `Display`, producing `55.00000000000001` where upstream
writes `55.000000000000007`. The existing
`motion::format::ostream_with_precision(value, 17)` helper in
`crates/ares-core/src/project_slice/gcode_emit/motion/format.rs:170-217`
already implements the C++ defaultfloat `%g` layout for a requested
significant-digit precision. Reuse it for each of the three axes, keeping
the `x:% y:% z:%` framing, per-object order, and vector storage unchanged.

The helper is currently `pub(super)` in `motion/format.rs:170`; widen only
its visibility to `pub(in crate::project_slice::gcode_emit)`, matching the
module's exposure in `motion.rs:14` and the sibling `ostream` helper at
`motion/format.rs:166`. Do not add a second formatter.

Included: formatting every `scale[i]` string element for printable objects
with arbitrary instance transforms, including fractional and integer scales,
using 17-significant-digit defaultfloat/`%g` conversion. Deferred: scalar
`{scale}` parser behavior, scale extraction and transform mathematics,
finished print-statistics double rendering, timestamp/user placeholders,
SLA output filenames, and GUI file dialogs.

## Public regression

Construct the witness at test time from the tracked fixture
`tests/parity/adaptive-cubic-bodies/k1-stock.3mf`; commit no Native output
archive. Run a Native resave with `--filename-format
'part_{scale[0]}.gcode'`, rewrite the saved build item transform in
`3D/3dmodel.model` to a 0.55 diagonal scale with translated origin
`110 110 2.089999974` (the second Native resave stores the translation as
`2.08999997`), then run a second Native resave with the same filename
format. Slice that witness with `--slice 1 --outputdir out` while a
directory already exists at `out/plate_1.gcode`, so
`PrintBase::output_filepath` (`PrintBase.cpp:106-119`) applies the filename
format. Compare official and seeded Native and Ares runs through equal exit
status, output inventory (including the generated filename bytes), result
report, and normalized G-code. Native emits
`part_x:55.000000000000007% y:55.000000000000007% z:55.000000000000007%.gcode`;
Ares must emit the same name. Existing integer-scale filename cases and
sibling placeholder cases remain unchanged.
