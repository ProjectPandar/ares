# ASCII STL facet terminator lines

Reference: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream boundary

`src/libslic3r/Format/STL.cpp:18–39` loads an STL through `TriangleMesh::ReadSTLFile` and `stl_open` (`src/libslic3r/TriangleMesh.cpp:228–235`). In the ASCII branch of `stl_read`, after scanning the three vertices, admesh reads the `endloop` line, skips whitespace, and reads the `endfacet` line. It compares only the marker (seven or eight bytes) and the immediately following byte, which must be a space (`0x20`), tab (`0x09`), CR (`0x0D`), or LF (`0x0A`). It deliberately ignores any text after that separator in the same read (`deps_src/admesh/stlinit.cpp:250–270`).

## Rust destination and scope

Port that recognition rule into the `endloop` and `endfacet` arms of `crates/ares-core/src/stl.rs::parse_ascii`. Currently the token-based checks at `:146–155` reject any extra token. Replace those checks with the exact marker and one-byte separator test at the existing terminator position. Ignore the remainder of the physical line after a valid separator. Use the input's actual separator, including a line ending; a missing byte, a glued suffix such as `endloopX`, or other whitespace as the immediate separator does not satisfy the rule. CR is a valid separator byte, not an instruction to split the input at every CR; physical lines still end at LF, including CRLF.

Keep the existing `endloop`/`endfacet` parser-state and three-vertex checks. Do not change how `vertex`, `facet normal`, `outer loop`, or solid boundaries are recognized and validated. Format probing, binary STL, mesh repair, numeric scanning, and CLI diagnostics are outside this slice.

The included domain is otherwise well-formed ASCII STL with short terminator lines. Defer the split at `fgets(buf, 2047, fp)`: that call reads at most 2046 bytes, so a longer line can leave unread text for the next scan rather than discard it. The earlier facet-count pass also reads in chunks with a separate 100-byte buffer (`stlinit.cpp:136–155`). Reproducing that interaction requires porting cursor and facet-count behavior, not just recognizing a marker and separator. Do not emulate the split or claim long-line parity here.

## Public CLI verification

Generate an outward-wound 10 mm ASCII STL cube with twelve facets. Run Ares and both pinned Native lanes using identical input bytes and argv `--arrange 0 --export-3mf out.3mf model.stl` for each case:

- **Annotated cube:** Append ` facet boundary` to the first `endloop`, and a tab followed by `triangle record` to the first `endfacet`. Require success with eight vertices and twelve triangles, and equality of the complete raw `3D/Objects/model.stl_1.model` and `3D/3dmodel.model` members with live Native in each lane.
- **Plain cube control:** Use the same cube without annotations. Require the same successful byte comparisons, and require the two Native model members to be unchanged between the plain and annotated cases in each lane.
- **Undelimited marker control:** Replace only the first `endloop` of the plain cube with `endloopX`. Both Native lanes reject this input. Require Ares and Native to exit unsuccessfully and produce no archive; exact exit statuses and diagnostic text are not compared.

Do not normalize the model members or commit generated Native outputs.
