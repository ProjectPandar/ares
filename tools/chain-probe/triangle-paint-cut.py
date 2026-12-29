#!/usr/bin/env python3
"""Extract the pinned TriangleSelectorPatch gap-fill methods verbatim for the probe."""
import pathlib
import re
import sys

FUNCTIONS = [
    "TrianglePatch::is_fragment",
    "TriangleSelectorPatch::update_selector_triangles",
    "TriangleSelectorPatch::update_triangles_per_patch",
]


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


def function_span(text, qualifier):
    pattern = re.compile(r"^[^\n]*\b" + re.escape(qualifier) + r"\s*\(", re.M)
    matches = list(pattern.finditer(text))
    definitions = []
    for match in matches:
        start = match.start()
        brace = start
        depth = 0
        in_line = False
        in_block = False
        parens = 0
        while brace < len(text):
            char = text[brace]
            nxt = text[brace + 1] if brace + 1 < len(text) else ""
            if in_line:
                if char == "\n":
                    in_line = False
            elif in_block:
                if char == "*" and nxt == "/":
                    in_block = False
                    brace += 1
            elif char == "/" and nxt == "/":
                in_line = True
                brace += 1
            elif char == "/" and nxt == "*":
                in_block = True
                brace += 1
            elif char == "(":
                parens += 1
            elif char == ")":
                parens -= 1
            elif char == "{" and parens == 0:
                if depth == 0:
                    break
            brace += 1
        header = text[start:brace]
        if ";" in header and "{" not in header:
            continue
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
                    definitions.append(text[start:index])
                    break
            else:
                index += 1
    if len(definitions) != 1:
        raise SystemExit(f"expected one definition for {qualifier}, found {len(definitions)}")
    return definitions[0]


def variable_line(text, name):
    pattern = re.compile(r"^[ \t]*float[ \t]+" + re.escape(name) + r"[ \t]*=[^\n]*;", re.M)
    lines = pattern.findall(text)
    if len(lines) != 1:
        raise SystemExit(f"expected one definition for {name}, found {len(lines)}")
    return lines[0]


def main():
    source = pathlib.Path(sys.argv[1]).read_text()
    output = pathlib.Path(sys.argv[2])
    parts = ["// Generated verbatim by triangle-paint-cut.py; do not edit.\n"]
    for qualifier in FUNCTIONS:
        body = function_span(source, qualifier)
        parts.append(f"\n// {qualifier}\n{body}\n")
    parts.append(
        "\n// TriangleSelectorPatch::gap_area\n"
        + variable_line(source, "TriangleSelectorPatch::gap_area")
        + "\n"
    )
    output.write_text("".join(parts))


if __name__ == "__main__":
    main()
