#!/usr/bin/env python3
"""Extract the upstream source blocks used by the window STL probes."""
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


def brace_end(text, start):
    brace = text.find("{", start)
    if brace < 0:
        raise SystemExit(f"no body after {start}")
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
                return index
        else:
            index += 1
    raise SystemExit("unterminated brace span")


def span_by_marker(text, marker, include_semicolon=False):
    matches = [m.start() for m in re.finditer(re.escape(marker), text)]
    if len(matches) != 1:
        raise SystemExit(f"expected one marker {marker!r}, found {len(matches)}")
    start = matches[0]
    end = brace_end(text, start)
    if include_semicolon:
        while end < len(text) and text[end] in " \t\r\n":
            end += 1
        if end < len(text) and text[end] == ";":
            end += 1
    return text[start:end]


def function_span(text, marker):
    return span_by_marker(text, marker)


def function_body(text, marker):
    span = function_span(text, marker)
    brace = span.find("{")
    return span[brace + 1 : -1]


def line_span(text, marker):
    matches = [m.start() for m in re.finditer(re.escape(marker), text)]
    if len(matches) != 1:
        raise SystemExit(f"expected one line marker {marker!r}, found {len(matches)}")
    start = matches[0]
    end = text.find("\n", start)
    return text[start:end]


def write(path, title, chunks):
    parts = [f"// Generated verbatim by export-stl-cut.py from {title}; do not edit.\n"]
    for name, body in chunks:
        parts.append(f"\n// {name}\n{body}\n")
    path.write_text("".join(parts))


def main():
    src = pathlib.Path(sys.argv[1])
    out = pathlib.Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    plater = (src / "src/slic3r/GUI/Plater.cpp").read_text()
    glcanvas = (src / "src/slic3r/GUI/GLCanvas3D.cpp").read_text()
    object_list = (src / "src/slic3r/GUI/GUI_ObjectList.cpp").read_text()
    selection = (src / "src/slic3r/GUI/Selection.cpp").read_text()
    gizmo_cut = (src / "src/slic3r/GUI/Gizmos/GLGizmoCut.cpp").read_text()
    multi_nozzle = (src / "src/slic3r/GUI/Widgets/MultiNozzleSync.cpp").read_text()
    partplate = (src / "src/slic3r/GUI/PartPlate.cpp").read_text()

    mesh_lambda = span_by_marker(
        plater,
        "    auto mesh_to_export_fff_no_boolean = [this](const ModelObject &mo, int instance_id) {",
        include_semicolon=True,
    )
    save_lambda = span_by_marker(
        plater,
        "    auto get_save_file = [file_type](std::string const & dir, std::string const & name) {",
        include_semicolon=True,
    )
    export_start = plater.index("void Plater::export_stl(bool extended, bool selection_only, bool multi_stls, FileType file_type)")
    export_span = function_span(plater, "void Plater::export_stl(bool extended, bool selection_only, bool multi_stls, FileType file_type)")
    dispatch_marker = "    TriangleMesh mesh;\n    if (selection_only) {"
    d = export_span.index(dispatch_marker)
    dispatch = export_span[d : -1].rstrip() + "\n"
    center_block = "            if (!type_3mf && !type_any_amf)\n                model_object->center_around_origin(false);"
    ensure_block = "            if (!model_object->instances.empty())\n                model_object->ensure_on_bed(is_project_file);"
    if center_block not in plater or ensure_block not in plater:
        raise SystemExit("load_files 3MF branch snippets not found")
    sort_line = line_span(plater, "        object->sort_volumes(true);")
    ensure_load_line = line_span(plater, "            object->ensure_on_bed(allow_negative_z);")

    # Edit helpers.
    cut_matrix_body = function_body(gizmo_cut, "Transform3d GLGizmoCut3D::get_cut_matrix(const Selection& selection)")
    cut_line = line_span(gizmo_cut, "        Cut cut(cut_mo, instance_idx, get_cut_matrix(selection), attributes);")
    cut_body = function_body(plater, "void Plater::cut_horizontal(size_t obj_idx, size_t instance_idx, double z, ModelObjectCutAttributes attributes)")
    cut_ctor = cut_line
    cut_perform = cut_body[cut_body.index("    const auto  new_objects = cut.perform_with_plane();") : cut_body.index("    apply_cut_object_to_model(obj_idx, new_objects);")]
    split_core = function_body(plater, "void Plater::priv::split_object(int obj_idx, bool auto_drop /* = true */)")
    # Assemble block from GUI_ObjectList.cpp.
    assemble_marker = "        // resulted objects merge to the one"
    assemble_start = object_list.index(assemble_marker)
    assemble_end = object_list.index("        //BBS: notify it before remove", assemble_start)
    assemble_block = object_list[assemble_start:assemble_end]
    # Empty cell methods from GLCanvas3D.cpp.
    empty_cells = function_body(glcanvas, "std::vector<Vec2f> GLCanvas3D::get_empty_cells(const Vec2f start_point, const Vec2f step)")
    nearest_cell = function_body(glcanvas, "Vec2f GLCanvas3D::get_nearest_empty_cell(const Vec2f start_point, const Vec2f step)")
    max_bed = function_body(glcanvas, "double GLCanvas3D::get_size_proportional_to_max_bed_size(double factor) const")
    # Paste objects from clipboard.
    paste_body = function_body(selection, "void Selection::paste_objects_from_clipboard()")
    copy_body = function_body(selection, "void Selection::copy_to_clipboard()")
    copy_start = copy_body.index("    for (const ObjectIdxsToInstanceIdxsMap::value_type& object : m_cache.content) {")
    copy_loop = copy_body[copy_start:]
    # Export name from Plater.cpp.
    export_path_body = function_body(plater, "fs::path Plater::priv::get_export_file_path(GUI::FileType file_type)")
    # 3MF pieces.
    seed_count = function_span(multi_nozzle, "void setExtruderNozzleCount(PresetBundle *preset_bundle, int extruder_id, NozzleVolumeType volume_type, int nozzle_count, bool clear_all)")
    seed_stats = function_span(multi_nozzle, "void seedExtruderNozzleStats(PresetBundle *preset_bundle)")
    reload_fn = partplate.index("int PartPlateList::reload_all_objects(bool except_locked, int plate_index)")
    reload_loop_start = partplate.index("for (i = 0; i < (unsigned int)m_model->objects.size(); ++i)", reload_fn)
    reload_loop_end = partplate.index("return ret;", reload_loop_start)
    reload_loop = partplate[reload_loop_start:reload_loop_end].rstrip()
    seed_block = plater[plater.index("    // PresetBundle::full_config_secure (PresetBundle.cpp:5769-5781) and") : plater.index("    if (config.option(\"plugins\"))\n        config.erase(\"plugins\");")] if "    // PresetBundle::full_config_secure (PresetBundle.cpp:5769-5781) and" in plater else ""

    for name, body in [
        ("export-stl-mesh.inc", mesh_lambda),
        ("export-stl-save.inc", save_lambda),
        ("export-stl-dispatch.inc", dispatch),
        ("export-stl-load-center.inc", center_block),
        ("export-stl-load-ensure.inc", ensure_block),
        ("export-stl-load-sort.inc", sort_line),
        ("export-stl-load-ensure-model.inc", ensure_load_line),
        ("export-stl-edit-cut-matrix.inc", cut_matrix_body),
        ("export-stl-edit-cut.inc", cut_ctor),
        ("export-stl-edit-perform.inc", cut_perform),
        ("export-stl-edit-split.inc", split_core),
        ("export-stl-edit-assemble.inc", assemble_block),
        ("export-stl-edit-empty.inc", empty_cells),
        ("export-stl-edit-nearest.inc", nearest_cell),
        ("export-stl-edit-max-bed.inc", max_bed),
        ("export-stl-edit-copy.inc", copy_loop),
        ("export-stl-edit-paste.inc", paste_body),
        ("export-stl-edit-export-path.inc", export_path_body),
        ("export-3mf-seed-count.inc", seed_count),
        ("export-3mf-seed-stats.inc", seed_stats),
        ("export-3mf-reload-loop.inc", reload_loop),
    ]:
        (out / name).write_text(f"// Generated verbatim by export-stl-cut.py; do not edit.\n{body}\n")
    _ = (seed_block, export_start)


if __name__ == "__main__":
    main()
