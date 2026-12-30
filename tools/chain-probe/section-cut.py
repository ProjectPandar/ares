#!/usr/bin/env python3
"""Cut the original MeshClipper section code verbatim for the section probe."""
import pathlib, re, sys

def skip_literal(text, index):
    quote = text[index]
    if text.startswith('"""', index):
        end = text.find('"""', index + 3)
        return len(text) if end < 0 else end + 3
    if quote in "'\"":
        index += 1
        while index < len(text):
            if text[index] == "\\": index += 2
            elif text[index] == quote: return index + 1
            else: index += 1
        return len(text)
    return index + 1

def definition_span(text, marker):
    matches = [m.start() for m in re.finditer(re.escape(marker), text)]
    if len(matches) != 1:
        raise SystemExit(f"expected one marker {marker!r}, found {len(matches)}")
    m = matches[0]
    start = text.rfind("\n", 0, m) + 1
    brace = text.find("{", m)
    parens = 0; i = m
    while i < brace:
        if text[i] == "(": parens += 1
        elif text[i] == ")": parens -= 1
        i += 1
    if brace < 0 or parens != 0: raise SystemExit(f"no definition body for {marker!r}")
    depth = 0; i = brace; in_line = in_block = False
    while i < len(text):
        c = text[i]; n = text[i+1] if i+1 < len(text) else ""
        if in_line:
            if c == "\n": in_line = False
            i += 1
        elif in_block:
            if c == "*" and n == "/": in_block = False; i += 2
            else: i += 1
        elif c == "/" and n == "/": in_line = True; i += 2
        elif c == "/" and n == "*": in_block = True; i += 2
        elif c in "'\"": i = skip_literal(text, i)
        elif c == "{": depth += 1; i += 1
        elif c == "}":
            depth -= 1; i += 1
            if depth == 0: return text[start:i]
        else: i += 1
    raise SystemExit(f"unterminated definition for {marker!r}")

def main():
    header = pathlib.Path(sys.argv[1]).read_text()
    cpp = pathlib.Path(sys.argv[2]).read_text()
    parts = ["// Generated verbatim by section-cut.py; do not edit.\nnamespace Slic3r { namespace GUI {\n"]
    for marker in ["class ClippingPlane", "class MeshClipper"]:
        parts.append("\n// MeshUtils.hpp " + marker + "\n" + definition_span(header, marker) + ";\n")
    for marker in [
        "void MeshClipper::set_behaviour(bool fill_cut, double contour_width)",
        "void MeshClipper::set_plane(const ClippingPlane& plane)",
        "void MeshClipper::set_limiting_plane(const ClippingPlane& plane)",
        "void MeshClipper::set_mesh(const indexed_triangle_set& mesh)",
        "void MeshClipper::set_mesh(AnyPtr<const indexed_triangle_set> &&ptr)",
        "void MeshClipper::set_transformation(const Geometry::Transformation& trafo)",
        "void MeshClipper::recalculate_triangles()",
    ]:
        parts.append("\n// MeshUtils.cpp " + marker + "\n" + definition_span(cpp, marker) + "\n")
    parts.append("\n}}\n")
    pathlib.Path(sys.argv[3]).write_text("".join(parts))
if __name__ == "__main__": main()
