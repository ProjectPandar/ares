#define NANOSVG_IMPLEMENTATION
#include <nanosvg/nanosvg.h>
#include "libslic3r/ClipperUtils.hpp"
#include "libslic3r/ExPolygon.hpp"
#include "libslic3r/Format/STL.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Tesselate.hpp"
#include "libslic3r/TriangleMeshSlicer.hpp"
#include <array>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iostream>
#include <string>

using namespace Slic3r;

int main(int argc, char **argv)
{
    if (argc < 2) { std::cerr << "usage: sinking-contour-actions <matrix-and-stl.txt>\n"; return 2; }
    std::ifstream in(argv[1]);
    if (!in) { std::cerr << "cannot open input\n"; return 1; }
    std::array<double, 16> values{};
    for (double &v : values) if (!(in >> v)) { std::cerr << "need 16 matrix numbers\n"; return 1; }
    std::string path;
    std::ws(in);
    std::getline(in, path);
    Transform3d transform = Transform3d::Identity();
    for (int row = 0; row < 4; ++row)
        for (int col = 0; col < 4; ++col)
            transform.matrix()(row, col) = values[col * 4 + row];
    // load_stl() centers the mesh in its bounding box, so every input STL must have
    // its bounding-box center at (0, 0, 0) and the matrix carries the intended shift.
    Model model;
    if (!load_stl(path.c_str(), &model) || model.objects.empty() || model.objects[0]->volumes.empty()) {
        std::cerr << "cannot load STL\n"; return 1;
    }
    const indexed_triangle_set &its = model.objects[0]->volumes[0]->mesh().its;
    MeshSlicingParams params;
    params.trafo = transform;
    const Polygons polygons = union_(slice_mesh(its, 0.0f, params));
    const Polygons expanded = expand(polygons, float(scale_(0.25f)));
    const Polygons shrunk = shrink(polygons, float(scale_(0.25f)));
    const ExPolygons band = diff_ex(expanded, shrunk);
    uint64_t triangles = 0;
    for (const ExPolygon &e : band) {
        const std::vector<Vec3d> tri = triangulate_expolygon_3d(e);
        for (size_t i = 0; i + 2 < tri.size(); i += 3) {
            ++triangles;
            for (size_t k = 0; k < 3; ++k) {
                const Vec3f p = tri[i + k].cast<float>() + 0.015f * Vec3f::UnitZ();
                uint32_t bits[3];
                std::memcpy(bits, p.data(), sizeof(bits));
                for (int axis = 0; axis < 3; ++axis) {
                    if (axis) std::cout << ' ';
                    std::cout << std::hex << bits[axis] << std::dec;
                }
                std::cout << ' ';
            }
            std::cout << '\n';
        }
    }
    std::cerr << "triangles " << triangles << "\n";
    return 0;
}
