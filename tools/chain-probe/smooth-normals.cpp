// Source probe for `its_smooth_corner_normals` (TriangleMesh.cpp:1634).
#include "libslic3r/TriangleMesh.hpp"
#include <nlohmann/json.hpp>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

int main(int argc, char **argv)
{
    if (argc != 2) {
        std::cerr << "usage: smooth-normals-actions <request.json>\n";
        return 2;
    }
    std::ifstream in(argv[1]);
    if (!in) {
        std::cerr << "cannot open request: " << argv[1] << "\n";
        return 3;
    }
    Json request;
    in >> request;
    indexed_triangle_set its;
    for (const auto &vertex : request.at("vertices")) {
        const auto p = vertex.get<std::array<float, 3>>();
        its.vertices.emplace_back(p[0], p[1], p[2]);
    }
    for (const auto &triangle : request.at("triangles")) {
        const auto t = triangle.get<std::array<int, 3>>();
        its.indices.emplace_back(t[0], t[1], t[2]);
    }
    const double threshold = request.value("threshold_degrees", 5.0);
    const std::vector<Vec3f> normals = its_smooth_corner_normals(its, threshold);
    std::cout << "{\"normals\":[";
    for (size_t index = 0; index < normals.size(); ++index) {
        const Vec3f &normal = normals[index];
        char x[32], y[32], z[32];
        std::snprintf(x, sizeof(x), "%.9g", double(normal.x()));
        std::snprintf(y, sizeof(y), "%.9g", double(normal.y()));
        std::snprintf(z, sizeof(z), "%.9g", double(normal.z()));
        if (index != 0)
            std::cout << ',';
        std::cout << '[' << x << ',' << y << ',' << z << ']';
    }
    std::cout << "]}\n";
    return 0;
}
