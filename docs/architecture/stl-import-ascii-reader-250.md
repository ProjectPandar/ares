# ASCII STL reader parity

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

| Upstream | Included behavior | Rust destination |
| --- | --- | --- |
| `deps_src/admesh/stlinit.cpp:129-155` | ASCII facet count from `fgets(linebuf, 100)` chunks: initial line count 1, lines of length <=4 skipped, lines starting with `solid` or `endsolid` skipped, `ASCII_LINES_PER_FACET = 7` (`stl.h:40`), integer division to facet count. | `stl/ascii.rs` cursor line count |
| `deps_src/admesh/stlinit.cpp:241-282` | Per-facet byte cursor over the original stream: optional leading `endsolid`/`solid` line skip, required `facet normal %31s %31s %31s`, optional `outer loop` literals (a literal mismatch still returns 0, so missing or partial `outer loop` is ignored), three `vertex %f %f %f` readings (with trailing whitespace), `endloop`/`endfacet` line checks with partial final lines accepted by `fgets` and trailing text ignored, and normal `sscanf("%f")` failure resetting the whole normal to zero. | `stl/ascii.rs` replaces `parse_ascii` in `stl.rs` |
| `deps_src/admesh/stlinit.cpp:297-308,337` (chain 2) | NaN vertex facets leave a zeroed slot; infinite coordinates are stored. | preserved by the new reader |
| `src/libslic3r/Model.cpp:353-356` (`.stl` extension dispatch) | STL files load without requiring a leading `solid` line; the binary/ASCII probe alone selects the reader. | `lib.rs::load_stl_model` falls through from `InputFormat::Unknown` to `stl::load` |

## Decisions

- Parse bytes directly, not UTF-8 strings: file names and trailing bytes may be
  non-UTF-8; only the byte tokens C `scanf` matches are interpreted.
- Match glibc `scanf`'s byte cursor and `strtof` conversion with one byte of
  lookahead for `%f` (sign, decimal forms, exponent requiring digits after
  optional sign, `inf`/`infinity` where `inf` followed by `i`/`I` requires the
  full `infinity`, `nan` with a valid closed `nan(...)` character sequence,
  hexadecimal floats including required `p` digits, and unmatched suffix left
  in the stream), and `%31s` token truncation.
- ASCII facet count is Native's `(1 + counted_lines) / 7`; extra facet blocks
  after that count are ignored and a too-small file fails on the first missing
  required facet line. This covers both directions: files Ares refused and
  Native loads (non-finite/junk normals, non-UTF-8 names, missing `solid`/
  `endsolid` markers, trailing text, hex numbers, multiple vertices on one
  line, truncated files), and files Ares accepted and Native refuses (blank
  space lines, long comment lines, very long names).
- The binary/ASCII probe remains the existing `stlinit.cpp:54-97` behavior:
  128 bytes after the header, high byte selects binary, otherwise a matching
  header facet count and file size selects binary.

## Deferred

No further STL reader behavior is deferred after this slice. Non-finite vertex
refusal behavior from chain 2 remains governed by ARD-0120.
