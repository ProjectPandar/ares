// Source probe for `its_smooth_corner_normals` (TriangleMesh.cpp:1634).
#include "libslic3r/TriangleMesh.hpp"
#include <nlohmann/json.hpp>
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
    Json out = Json::object();
    Json values = Json::array();
    for (const Vec3f &normal : normals)
        values.push_back(Json::array({normal.x(), normal.y(), normal.z()}));
    out["normals"] = std::move(values);
    std::cout << out.dump() << "\n";
    return 0;
}
