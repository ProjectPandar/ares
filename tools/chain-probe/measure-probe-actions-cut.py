#!/usr/bin/env python3
"""Cut the original 2.5.5 action and Geometry definitions verbatim for the probe."""
import pathlib, re, sys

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

def definition_span(text, marker):
    matches = [m.start() for m in re.finditer(re.escape(marker), text)]
    if len(matches) != 1:
        raise SystemExit(f"expected one marker {marker!r}, found {len(matches)}")
    m = matches[0]
    start = text.rfind("\n", 0, m) + 1
    brace = text.find("{", m)
    parens = 0
    i = m
    while i < brace:
        if text[i] == "(":
            parens += 1
        elif text[i] == ")":
            parens -= 1
        i += 1
    if brace < 0 or parens != 0:
        raise SystemExit(f"no definition body for {marker!r}")
    depth = 0
    i = brace
    in_line = in_block = False
    while i < len(text):
        c = text[i]; n = text[i+1] if i+1 < len(text) else ""
        if in_line:
            if c == "\n": in_line = False
            i += 1
        elif in_block:
            if c == "*" and n == "/":
                in_block = False; i += 2
            else: i += 1
        elif c == "/" and n == "/":
            in_line = True; i += 2
        elif c == "/" and n == "*":
            in_block = True; i += 2
        elif c in "'\"":
            i = skip_literal(text, i)
        elif c == "{":
            depth += 1; i += 1
        elif c == "}":
            depth -= 1; i += 1
            if depth == 0: return text[start:i]
        else:
            i += 1
    raise SystemExit(f"unterminated definition for {marker!r}")

def main():
    gizmo = pathlib.Path(sys.argv[1]).read_text()
    geometry = pathlib.Path(sys.argv[2]).read_text()
    parts = [
        "// Generated verbatim by measure-probe-actions-cut.py; do not edit.\n",
        '#include "assembly-probe.hpp"\n',
        "namespace Slic3r {\n",
        "namespace Geometry {\n",
    ]
    for marker in [
        "void translation_transform(Transform3d& transform, const Vec3d& translation)",
        "Transform3d translation_transform(const Vec3d& translation)",
        "void rotation_transform(Transform3d& transform, const Vec3d& rotation)",
        "Transform3d rotation_transform(const Vec3d& rotation)",
        "Vec3d extract_euler_angles(const Eigen::Matrix<double, 3, 3, Eigen::DontAlign>& rotation_matrix)",
        "Vec3d extract_euler_angles(const Transform3d& transform)",
        "void rotation_from_two_vectors(Vec3d from, Vec3d to, Vec3d& rotation_axis, double& phi, Matrix3d* rotation_matrix)",
        "static std::pair<Transform3d, Transform3d> extract_rotation_scale(const Transform3d& trafo)",
        "static Transform3d extract_rotation_matrix(const Transform3d& trafo)",
        "static Transform3d extract_scale(const Transform3d& trafo)",
        "Transform3d Transformation::get_rotation_matrix() const",
        "void Transformation::set_rotation(const Vec3d& rotation)",
        "Transform3d Transformation::get_matrix_no_offset() const",
        "Transformation Transformation::operator * (const Transformation& other) const",
        "Transformation mat_around_a_point_rotate(const Transformation &InMat, const Vec3d &pt, const Vec3d &axis, float rotate_theta_radian)",
    ]:
        parts.append(f"\n// Geometry.cpp {marker}\n" + definition_span(geometry, marker) + "\n")
    parts.append("} // namespace Geometry\nnamespace GUI {\n")
    for marker in [
        "void GLGizmoMeasure::set_distance(bool same_model_object, const Vec3d &displacement, bool take_shot)",
        "void GLGizmoMeasure::set_to_parallel(bool same_model_object, bool take_shot, bool is_anti_parallel)",
        "void GLGizmoMeasure::set_to_reverse_rotation(bool same_model_object, int feature_index)",
        "void GLGizmoMeasure::set_to_around_center_of_faces(bool same_model_object, float rotate_degree)",
        "void GLGizmoMeasure::set_to_center_coincidence(bool same_model_object) {",
        "void GLGizmoMeasure::set_parallel_distance(bool same_model_object, float dist)",
    ]:
        parts.append(f"\n// GLGizmoMeasure.cpp {marker}\n" + definition_span(gizmo, marker) + "\n")
    parts.append("} // namespace GUI\n} // namespace Slic3r\n")
    pathlib.Path(sys.argv[3]).write_text("".join(parts))

if __name__ == "__main__":
    main()
