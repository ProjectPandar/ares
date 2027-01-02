#!/usr/bin/env python3
"""Extract pinned bed-shape functions verbatim from BedShapeDialog.cpp."""
import pathlib
import re
import sys

SIGNATURES = [
    r"BedShape::BedShape\(const Pointfs& points\)",
    r"BedShape::PageType BedShape::get_page_type\(\)",
    r"wxString BedShape::get_name\(PageType type\)",
    r"void BedShapePanel::update_shape\(\)",
    r"void BedShapePanel::load_stl\(\)",
    r"void BedShapePanel::load_texture\(\)",
    r"void BedShapePanel::load_model\(\)",
]

def skip_literal(text, index):
    quote = text[index]
    index += 1
    while index < len(text):
        if text[index] == "\\":
            index += 2
        elif text[index] == quote:
            return index + 1
        else:
            index += 1
    return len(text)

def definition_span(text, signature):
    pattern = re.compile(r"^" + signature + r"\s*$", re.M)
    matches = list(pattern.finditer(text))
    if len(matches) != 1:
        raise SystemExit(f"expected one definition for {signature}, found {len(matches)}")
    start = matches[0].start()
    brace = text.find("{", start)
    if brace < 0:
        raise SystemExit(f"no body for {signature}")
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
    raise SystemExit(f"unterminated body for {signature}")

def main():
    source_dir = pathlib.Path(sys.argv[1])
    output = pathlib.Path(sys.argv[2])
    text = (source_dir / "src/slic3r/GUI/BedShapeDialog.cpp").read_text()
    parts = ["// Generated verbatim by bed-shape-cut.py; do not edit.\n"]
    for signature in SIGNATURES:
        parts.append(f"\n{definition_span(text, signature)}\n")
    output.write_text("".join(parts))

if __name__ == "__main__":
    main()
