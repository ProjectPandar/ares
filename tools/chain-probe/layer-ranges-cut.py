#!/usr/bin/env python3
"""Extract the pinned height range functions verbatim for the probe."""
import json
import pathlib
import re
import sys

SIGNATURES = [
    ("GUI_ObjectList.cpp", r"static double get_min_layer_height\(const int extruder_idx\)"),
    ("GUI_ObjectList.cpp", r"static double get_max_layer_height\(const int extruder_idx\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::copy_layers_to_clipboard\(\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::paste_layers_into_list\(\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::del_layer_from_object\(const int obj_idx, const t_layer_height_range& layer_range\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::del_layers_from_object\(const int obj_idx\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::layers_editing\(\)"),
    ("GUI_ObjectList.cpp", r"wxDataViewItem ObjectList::add_layer_root_item\(const wxDataViewItem obj_item\)"),
    ("GUI_ObjectList.cpp", r"DynamicPrintConfig ObjectList::get_default_layer_config\(const int obj_idx\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::del_layer_range\(const t_layer_height_range& range\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::add_layer_range_after_current\(const t_layer_height_range current_range\)"),
    ("GUI_ObjectList.cpp", r"wxString ObjectList::can_add_new_range_after_current\(const t_layer_height_range current_range\)"),
    ("GUI_ObjectList.cpp", r"void ObjectList::add_layer_item\(const t_layer_height_range& range,\s*\n\s*const wxDataViewItem layers_item,\s*\n\s*const int layer_idx /\* = -1\*/\)"),
    ("GUI_ObjectList.cpp", r"bool ObjectList::edit_layer_range\(const t_layer_height_range& range, coordf_t layer_height\)"),
    ("GUI_ObjectList.cpp", r"bool ObjectList::edit_layer_range\(const t_layer_height_range& range, const t_layer_height_range& new_range, bool dont_update_ui\)"),
    ("GUI_ObjectLayers.cpp", r"coordf_t LayerRangeEditor::get_value\(\)"),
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
    sources = {
        "GUI_ObjectList.cpp": (source_dir / "src/slic3r/GUI/GUI_ObjectList.cpp").read_text(),
        "GUI_ObjectLayers.cpp": (source_dir / "src/slic3r/GUI/GUI_ObjectLayers.cpp").read_text(),
    }
    parts = ["// Generated verbatim by layer-ranges-cut.py; do not edit.\n"]
    for file_name, signature in SIGNATURES:
        body = definition_span(sources[file_name], signature)
        parts.append(f"\n// {file_name}: {signature}\n{body}\n")
    header = (source_dir / "src/libslic3r/PrintConfig.hpp").read_text()

    def strip_comments(text):
        result = []
        index = 0
        while index < len(text):
            char = text[index]
            nxt = text[index + 1] if index + 1 < len(text) else ""
            if char == "/" and nxt == "/":
                while index < len(text) and text[index] != "\n":
                    index += 1
            elif char == "/" and nxt == "*":
                end = text.find("*/", index + 2)
                index = len(text) if end < 0 else end + 2
            elif char in "'\"":
                end = skip_literal(text, index)
                result.append(text[index:end])
                index = end
            else:
                result.append(char)
                index += 1
        return "".join(result)

    def class_keys(name):
        start = header.index(f"PRINT_CONFIG_CLASS_DEFINE(\n    {name},")
        depth = 0
        index = start
        while index < len(header):
            if header[index] == "(":
                depth += 1
            elif header[index] == ")":
                depth -= 1
                if depth == 0:
                    body = strip_comments(header[start:index + 1])
                    return re.findall(
                        r"\(\(\s*ConfigOption[A-Za-z0-9_]+(?:\s*<[^>]+>)?\s*,\s*([A-Za-z_][A-Za-z0-9_]*)\s*\)\)",
                        body,
                    )
            index += 1
        raise SystemExit(f"unterminated {name}")

    def literal_strings(text):
        return re.findall(r'"([A-Za-z_][A-Za-z0-9_]*)"', strip_comments(text))

    preset_lines = (source_dir / "src/libslic3r/Preset.cpp").read_text().splitlines()
    start = next(index for index, line in enumerate(preset_lines) if line.startswith("static std::vector<std::string> s_Preset_print_options"))
    end = next(index for index in range(start + 1, len(preset_lines)) if preset_lines[index].startswith("};"))
    print_options = re.findall(r'"([^"]+)"', "\n".join(preset_lines[start:end]))
    tab = (source_dir / "src/slic3r/GUI/Tab.cpp").read_text()
    layout = []
    for signature in (r"void TabPrint::build\(\)", r"void TabPrintModel::build\(\)"):
        layout.extend(literal_strings(definition_span(tab, signature)))

    def cpp_keys(name, keys):
        values = ", ".join(json.dumps(key) for key in dict.fromkeys(keys))
        return f"static const std::vector<std::string> {name} = {{{values}}};\n"

    parts.append("\n" + cpp_keys("k_print_options", print_options))
    parts.append(cpp_keys("k_object_class_keys", class_keys("PrintObjectConfig")))
    parts.append(cpp_keys("k_region_class_keys", class_keys("PrintRegionConfig")))
    parts.append(cpp_keys("k_layout_strings", layout))
    output.write_text("".join(parts))


if __name__ == "__main__":
    main()
