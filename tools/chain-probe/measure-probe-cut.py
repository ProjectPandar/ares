#!/usr/bin/env python3
"""Cut the original neighbor/normal functions verbatim for the Measure probe."""
import pathlib
import re
import sys


def skip_literal(text, index):
    quote = text[index]
    if text.startswith('"""', index):
        end = text.find('"""', index + 3)
        return len(text) if end < 0 else end + 3
    if quote in "'\"":
        index += 1
        while index < len(text):
            if text[index] == "\\":
                index += 2
            elif text[index] == quote:
                return index + 1
            else:
                index += 1
        return len(text)
    return index + 1


def definition_span(text, marker, template=False):
    matches = [m.start() for m in re.finditer(re.escape(marker), text)]
    if len(matches) != 1:
        raise SystemExit(f"expected one marker {marker!r}, found {len(matches)}")
    start = matches[0]
    if template:
        start = text.rfind("template", 0, start)
        if start < 0 or text.count("\n", start, matches[0]) > 2:
            raise SystemExit(f"template marker missing for {marker!r}")
        start = text.rfind("\n", 0, start) + 1
    else:
        start = text.rfind("\n", 0, start) + 1
    brace = text.find("{", matches[0])
    parens = 0
    index = matches[0]
    while index < brace:
        if text[index] == "(":
            parens += 1
        elif text[index] == ")":
            parens -= 1
        index += 1
    if brace < 0 or parens != 0:
        raise SystemExit(f"no definition body for {marker!r}")
    depth = 0
    index = brace
    in_line = in_block = False
    while index < len(text):
        char = text[index]
        nxt = text[index + 1] if index + 1 < len(text) else ""
        if in_line:
            if char == "\n":
                in_line = False
            index += 1
        elif in_block:
            if char == "*" and nxt == "/":
                in_block = False
                index += 2
            else:
                index += 1
        elif char == "/" and nxt == "/":
            in_line = True
            index += 2
        elif char == "/" and nxt == "*":
            in_block = True
            index += 2
        elif char in "'\"":
            index = skip_literal(text, index)
        elif char == "{":
            depth += 1
            index += 1
        elif char == "}":
            depth -= 1
            index += 1
            if depth == 0:
                return text[start:index]
        else:
            index += 1
    raise SystemExit(f"unterminated definition for {marker!r}")


def main():
    triangle_mesh = pathlib.Path(sys.argv[1]).read_text()
    mesh_split = pathlib.Path(sys.argv[2]).read_text()
    parts = [
        "// Generated verbatim by measure-probe-cut.py; do not edit.\n",
        '#include "libslic3r/TriangleMesh.hpp"\n',
        '#include "libslic3r/Execution/ExecutionSeq.hpp"\n',
        '#include "libslic3r/Execution/ExecutionTBB.hpp"\n',
        "namespace Slic3r {\n",
    ]
    template_body = definition_span(
        mesh_split,
        "template<class ExPolicy>\nstd::vector<Vec3i32> create_face_neighbors_index(ExPolicy &&ex, const indexed_triangle_set &its)\n{",
    )
    parts.append("\n// MeshSplitImpl.hpp create_face_neighbors_index\n" + template_body + "\n")
    for marker in [
        "void VertexFaceIndex::create(const indexed_triangle_set &its)",
        "std::vector<Vec3i32> its_face_neighbors(const indexed_triangle_set &its)",
        "std::vector<Vec3i32> its_face_neighbors_par(const indexed_triangle_set &its)",
        "std::vector<Vec3f> its_face_normals(const indexed_triangle_set &its)",
    ]:
        parts.append(f"\n// TriangleMesh.cpp {marker}\n" + definition_span(triangle_mesh, marker) + "\n")
    parts.append("} // namespace Slic3r\n")
    pathlib.Path(sys.argv[3]).write_text("".join(parts))


if __name__ == "__main__":
    main()
