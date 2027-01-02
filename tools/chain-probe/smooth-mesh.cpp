// Reference oracle for Slic3r::TriangleMeshDeal::smooth_triangle_mesh (original libslic3r source).
#include "TriangleMeshDeal.hpp"
#include <cstdint>
#include <fstream>
#include <iostream>
#include <vector>
using namespace Slic3r;
int main(int argc, char **argv) {
    if (argc != 3) {
        std::cerr << "usage: smooth-mesh IN.raw OUT.raw\n";
        return 2;
    }
    std::ifstream in(argv[1], std::ios::binary);
    if (!in) return 3;
    uint32_t nv = 0, nt = 0;
    in.read(reinterpret_cast<char *>(&nv), 4);
    std::vector<Vec3f> vertices(nv);
    in.read(reinterpret_cast<char *>(vertices.data()), nv * 12);
    in.read(reinterpret_cast<char *>(&nt), 4);
    std::vector<Vec3i32> indices(nt);
    in.read(reinterpret_cast<char *>(indices.data()), nt * 12);
    if (!in) return 4;
    indexed_triangle_set its;
    its.vertices = std::move(vertices);
    its.indices = std::move(indices);
    TriangleMesh mesh(its);
    bool ok = false;
    TriangleMesh result = TriangleMeshDeal::smooth_triangle_mesh(mesh, ok);
    std::ofstream out(argv[2], std::ios::binary);
    uint32_t ov = static_cast<uint32_t>(result.its.vertices.size());
    uint32_t ot = static_cast<uint32_t>(result.its.indices.size());
    out.write(reinterpret_cast<char *>(&ov), 4);
    out.write(reinterpret_cast<char *>(result.its.vertices.data()), ov * 12);
    out.write(reinterpret_cast<char *>(&ot), 4);
    out.write(reinterpret_cast<char *>(result.its.indices.data()), ot * 12);
    std::cout << "{\"ok\":" << (ok ? "true" : "false") << ",\"vertices\":" << ov
              << ",\"triangles\":" << ot << "}\n";
    return 0;
}
