#!/usr/bin/env python3
"""Extract the pinned Plater calibration preparation bodies verbatim for the probe."""

import pathlib
import re
import sys

# Each cut names one upstream definition.  Adding a calibration slice adds only
# its names here; the generated include is compiled against calibration.cpp's
# stand-ins so the oracle runs the original preparation code, not a copy.
CUTS = [
    ("src/slic3r/GUI/Plater.cpp", r"^template <typename T, typename OptionType>\nstatic void set_config_values\("),
    ("src/slic3r/GUI/Plater.cpp", r"^static void zero_pressure_advance_where_disabled\("),
    ("src/slic3r/GUI/Plater.cpp", r"^static bool belt_calib_rotation_params\("),
    ("src/slic3r/GUI/Plater.cpp", r"^static std::string belt_temp_tower_asset\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::_calib_apply_belt_mode\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_temp\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::_calib_temp_belt_sectioned\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::cut_horizontal\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::apply_cut_object_to_model\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::changed_objects\("),
    ("src/slic3r/GUI/Plater.cpp", r"^static bool has_junction_deviation\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_pa\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::_calib_pa_tower\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::_calib_pa_pattern\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::_calib_pa_pattern_gen_gcode\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::_calib_pa_select_added_objects\("),
    ("src/slic3r/Utils/CalibUtils.cpp", r"^void update_speed_parameter\("),
    ("src/slic3r/Utils/CalibUtils.cpp", r"^std::vector<double> generate_max_speed_parameter_value\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void adjust_settings_for_flowrate_calib\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_flowrate\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_retraction\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_max_vol_speed\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_VFA\("),
    ("src/slic3r/GUI/Plater.cpp", r"^static void belt_calib_flip_ringing_tower\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_input_shaping_freq\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::calib_input_shaping_damp\("),
    ("src/slic3r/GUI/Plater.cpp", r"^void Plater::Calib_Cornering\("),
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


def definition_span(text, pattern, source):
    matches = list(re.finditer(pattern, text, re.M))
    if len(matches) != 1:
        raise SystemExit(f"{source}: expected one cut for {pattern!r}, found {len(matches)}")
    start = matches[0].start()
    brace = matches[0].end() - 1
    in_line = in_block = False
    parens = 0
    while brace < len(text):
        char = text[brace]
        nxt = text[brace + 1] if brace + 1 < len(text) else ""
        if in_line:
            if char == "\n":
                in_line = False
            brace += 1
        elif in_block:
            if char == "*" and nxt == "/":
                in_block = False
                brace += 2
            else:
                brace += 1
        elif char == "/" and nxt == "/":
            in_line = True
            brace += 2
        elif char == "/" and nxt == "*":
            in_block = True
            brace += 2
        elif char in "'\"":
            brace = skip_literal(text, brace)
        elif char == "(":
            parens += 1
            brace += 1
        elif char == ")":
            parens -= 1
            brace += 1
        elif char == "{" and parens == 0:
            break
        else:
            brace += 1
    if brace >= len(text):
        raise SystemExit(f"{source}: no opening brace for {pattern!r}")
    index = brace
    depth = 0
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
                return text[start:index] + "\n"
        else:
            index += 1
    raise SystemExit(f"{source}: unterminated body for {pattern!r}")


def main():
    if len(sys.argv) < 3:
        raise SystemExit("usage: calibration-cut.py <source-root> <output.inc>")
    root = pathlib.Path(sys.argv[1])
    output = pathlib.Path(sys.argv[2])
    texts = {}
    parts = ["// Generated verbatim by calibration-cut.py; do not edit.\n"]
    for filename, pattern in CUTS:
        if filename not in texts:
            texts[filename] = (root / filename).read_text()
        body = definition_span(texts[filename], pattern, filename)
        parts.append(f"\n// {filename}: {pattern}\n{body}\n")
    output.write_text("".join(parts))


if __name__ == "__main__":
    main()
